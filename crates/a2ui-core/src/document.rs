//! Renderer-side state: all surfaces, applying agent messages, and producing outbound messages.

use std::cell::RefCell;
use std::sync::Arc;
use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::agent::{AgentCalls, Block, BlockCell, Settled};
use crate::eval::{eval, eval_string, first_failed_check, EvalError, Scope};
use crate::functions::civil_from_days;
use crate::pointer;
use crate::regex_subset::RegexCache;
use crate::schema::{self, Catalog, Catalogs};
use crate::protocol::{self, Component, ParseError, ServerMessage, VERSION};

pub struct Surface {
    pub id: String,
    pub catalog_id: Option<String>,
    /// The catalogs the renderer held when the surface was created.
    pub catalogs: Catalogs,
    pub send_data_model: bool,
    pub components: HashMap<String, Component>,
    pub data: Value,
    /// Calls to functions the renderer does not implement, sent to the agent.
    pub calls: RefCell<AgentCalls>,
    /// `regex` patterns compiled for this surface's bindings.
    regexes: RefCell<RegexCache>,
}

impl Surface {
    fn new(id: String, catalog_id: Option<String>, catalogs: Catalogs, send_data_model: bool) -> Self {
        let calls = RefCell::new(AgentCalls::new(&id));
        let data = Value::Object(Map::new());
        let regexes = RefCell::new(RegexCache::default());
        Self { id, catalog_id, catalogs, send_data_model, components: HashMap::new(), data, calls, regexes }
    }

    /// The catalog of components and calls that name none (the basic catalog when the surface
    /// names none either).
    pub fn default_catalog(&self) -> &str {
        self.catalog_id.as_deref().unwrap_or(protocol::BASIC_CATALOG_ID)
    }

    /// The scope to evaluate this surface's bindings in (template scope `base`/`index`), with
    /// agent routing.
    pub fn scope<'a>(&'a self, base: &'a str, index: Option<usize>) -> Scope<'a> {
        Scope::new(&self.data, base, index)
            .routing(&self.calls, &self.catalogs, self.catalog_id.as_deref())
            .caching(&self.regexes)
    }

    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components.get(id)
    }

    /// The surface renders only once a component with id `root` exists.
    pub fn root(&self) -> Option<&Component> {
        self.components.get("root")
    }
}

/// What changed, for the UI layer.
#[derive(Debug, PartialEq)]
pub enum Change {
    SurfaceCreated(String),
    SurfaceDeleted(String),
    /// Components of the surface changed; the UI re-reconciles it.
    SurfaceUpdated(String),
    /// The data model changed at the given path (`"/"`: all of it); only bindings that read an
    /// overlapping path need updating.
    DataUpdated(String, String),
    /// An agent call of the surface was answered; its bindings are evaluated again.
    Reevaluate(String),
}

/// Result of applying input: UI changes plus renderer→agent envelopes (JSON) to send.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub changes: Vec<Change>,
    pub outbound: Vec<String>,
}

/// What a user activation of an `action` asks the host to do.
#[derive(Debug, PartialEq)]
pub enum ActionEffect {
    /// Send these envelopes to the agent: the `action`, `callAgentFunction`s it waits on, errors.
    Send(Vec<String>),
    /// Open this URL (basic-catalog `openUrl`).
    OpenUrl(String),
    /// Nothing to do (e.g. a local function without side effects, or a failed check).
    None,
}

pub struct Document {
    surfaces: HashMap<String, Surface>,
    /// Creation order, so hosts see surfaces in a stable order.
    order: Vec<String>,
    /// Unknown component types, functions and properties are validation errors.
    strict: bool,
    /// The catalogs new surfaces can use: the basic catalog and those the host added.
    catalogs: Catalogs,
}

impl Default for Document {
    fn default() -> Self {
        Self::with_basic_catalog(Arc::new(Catalog::basic()))
    }
}

impl Document {
    /// A document with the basic catalog compiled for it.
    pub fn new() -> Self {
        Self::default()
    }

    /// A document using an already compiled basic catalog (`Catalog::basic()`), so that
    /// documents can share one.
    pub fn with_basic_catalog(basic: Arc<Catalog>) -> Self {
        let catalogs = Catalogs::from([(basic.id.clone(), basic)]);
        Self { surfaces: HashMap::new(), order: Vec::new(), strict: false, catalogs }
    }

    /// Adds a catalog (a catalog document, `catalogId` naming it) for surfaces created from now
    /// on, and returns its id. Refused when the document is not a valid catalog or the id is
    /// taken.
    pub fn add_catalog(&mut self, json: Value) -> Result<String, String> {
        let catalog = Catalog::from_json(json, None)?;
        if self.catalogs.contains_key(&catalog.id) {
            return Err(format!("Catalog '{}' is already registered", catalog.id));
        }
        let id = catalog.id.clone();
        self.catalogs.insert(id.clone(), Arc::new(catalog));
        Ok(id)
    }

    /// The catalogs new surfaces can use.
    pub fn catalogs(&self) -> &Catalogs {
        &self.catalogs
    }

    /// Strict validation: components with a type, function or property the catalog does not
    /// declare are refused. Off by default, so agents built for a newer catalog keep working.
    pub fn set_strict(&mut self, strict: bool) {
        self.strict = strict;
    }

    pub fn strict(&self) -> bool {
        self.strict
    }

    /// The `a2uiRendererCapabilities` object: the ids of the catalogs held, and the added ones
    /// inline (`inlineCatalogs`) for agents that accept them.
    pub fn capabilities(&self) -> Value {
        let inline: Vec<&Value> =
            self.catalogs.values().filter(|c| c.id != protocol::BASIC_CATALOG_ID).map(|c| &c.json).collect();
        let mut capabilities = json!({ "supportedCatalogIds": self.catalogs.keys().collect::<Vec<_>>() });
        if !inline.is_empty() {
            capabilities["inlineCatalogs"] = json!(inline);
        }
        json!({ VERSION: capabilities })
    }

    pub fn surface(&self, id: &str) -> Option<&Surface> {
        self.surfaces.get(id)
    }

    pub fn surface_ids(&self) -> &[String] {
        &self.order
    }

    /// Parses and applies one agent→renderer envelope.
    pub fn apply_json(&mut self, json: &str) -> Result<Outcome, ParseError> {
        Ok(self.apply(protocol::parse(json)?))
    }

    pub fn apply(&mut self, message: ServerMessage) -> Outcome {
        let mut out = Outcome::default();
        match message {
            ServerMessage::CreateSurface(m) => {
                if self.surfaces.contains_key(&m.surface_id) {
                    out.outbound.push(error("INTEGRITY_ERROR", "surface already exists", Some(&m.surface_id)));
                    return out;
                }
                // No fallback to another catalog: an unknown one is refused.
                if let Some(catalog) = m.catalog_id.as_deref().filter(|c| !self.catalogs.contains_key(*c)) {
                    out.outbound.push(error("CATALOG_NOT_FOUND", &format!("unknown catalog {catalog}"), Some(&m.surface_id)));
                    return out;
                }
                if let Some(id) = duplicate_id(&m.components) {
                    out.outbound.push(error("INTEGRITY_ERROR", &format!("duplicate component id {id}"), Some(&m.surface_id)));
                    return out;
                }
                let catalogs = self.catalogs.clone();
                let mut surface = Surface::new(m.surface_id.clone(), m.catalog_id, catalogs, m.send_data_model);
                if !m.components.is_empty()
                    && let Some(e) = check(&surface, &m.components, self.strict)
                {
                    out.outbound.push(e);
                    return out;
                }
                if let Some(data) = m.data_model {
                    surface.data = data;
                }
                for component in m.components {
                    surface.components.insert(component.id.clone(), component);
                }
                self.order.push(m.surface_id.clone());
                self.surfaces.insert(m.surface_id.clone(), surface);
                out.changes.push(Change::SurfaceCreated(m.surface_id));
            }
            ServerMessage::UpdateComponents(m) => match self.surfaces.get_mut(&m.surface_id) {
                // One batch is applied whole or not at all.
                Some(_) if duplicate_id(&m.components).is_some() => {
                    let id = duplicate_id(&m.components).unwrap();
                    out.outbound.push(error("INTEGRITY_ERROR", &format!("duplicate component id {id}"), Some(&m.surface_id)));
                }
                Some(surface) if let Some(e) = check(surface, &m.components, self.strict) => out.outbound.push(e),
                Some(surface) => {
                    for component in m.components {
                        surface.components.insert(component.id.clone(), component);
                    }
                    out.changes.push(Change::SurfaceUpdated(m.surface_id));
                }
                None => out.outbound.push(unknown_surface(&m.surface_id)),
            },
            ServerMessage::UpdateDataModel(m) => match self.surfaces.get_mut(&m.surface_id) {
                Some(surface) => {
                    let path = m.path.unwrap_or_else(|| "/".to_string());
                    match pointer::set(&mut surface.data, &path, m.value) {
                        Ok(true) => out.changes.push(Change::DataUpdated(m.surface_id, path)),
                        Ok(false) => {}
                        Err(e) => out.outbound.push(error("DATA_ERROR", &e.0, Some(&m.surface_id))),
                    }
                }
                None => out.outbound.push(unknown_surface(&m.surface_id)),
            },
            // Deleting a surface that does not exist (any more) is not an error.
            ServerMessage::DeleteSurface(m) => {
                if self.surfaces.remove(&m.surface_id).is_some() {
                    self.order.retain(|id| id != &m.surface_id);
                    out.changes.push(Change::SurfaceDeleted(m.surface_id));
                }
            }
            ServerMessage::CallRendererFunction(m) => {
                // No renderer function is callable by agents in the basic catalog (M1).
                out.outbound.push(
                    json!({
                        "version": VERSION,
                        "rendererFunctionResponse": {
                            "functionCallId": m.function_call_id,
                            "error": { "code": "INVALID_FUNCTION_CALL", "message": "function is not callable by agents" }
                        }
                    })
                    .to_string(),
                );
            }
            ServerMessage::AgentFunctionResponse(body) => self.agent_response(&body, &mut out),
        }
        out.outbound.extend(self.take_agent_calls());
        out
    }

    /// An `agentFunctionResponse`: settles the call it answers (an unknown id is ignored). An
    /// error is reported as `EXPRESSION_ERROR` with the call's id.
    fn agent_response(&mut self, body: &Value, out: &mut Outcome) {
        let Some(id) = body.get("functionCallId").and_then(Value::as_str) else { return };
        let error = body.get("error");
        let result = match error {
            Some(_) => Err(()),
            None => Ok(body.get("value").cloned().unwrap_or(Value::Null)),
        };
        let found = self.order.iter().find_map(|surface_id| {
            let settled = self.surfaces.get(surface_id)?.calls.borrow_mut().settle(id, result.clone())?;
            Some((surface_id.clone(), settled))
        });
        let Some((surface_id, settled)) = found else { return };
        if let Some(error) = error {
            let message = error.get("message").and_then(Value::as_str).unwrap_or("agent function failed");
            out.outbound.push(function_error("EXPRESSION_ERROR", message, id));
        }
        match settled {
            Settled::Reactive => out.changes.push(Change::Reevaluate(surface_id)),
            Settled::Fire => {}
            Settled::Action(action) => out.outbound.extend(self.continue_action(&surface_id, action)),
        }
    }

    /// `callAgentFunction` envelopes queued by evaluations since the last call, all surfaces.
    pub fn take_agent_calls(&self) -> Vec<String> {
        self.order
            .iter()
            .filter_map(|id| self.surfaces.get(id))
            .flat_map(|surface| surface.calls.borrow_mut().take_outbound())
            .collect()
    }

    /// Drops the pending agent calls of a surface without reporting errors.
    pub fn cancel_agent_calls(&self, surface_id: &str) {
        if let Some(surface) = self.surfaces.get(surface_id) {
            surface.calls.borrow_mut().cancel();
        }
    }

    /// Two-way binding: an input component wrote `value` at `path` (already resolved against the
    /// template scope). Writing the current value changes nothing.
    pub fn write(&mut self, surface_id: &str, path: &str, value: Value) -> Outcome {
        let mut out = Outcome::default();
        if let Some(surface) = self.surfaces.get_mut(surface_id) {
            match pointer::set(&mut surface.data, path, value) {
                Ok(true) => out.changes.push(Change::DataUpdated(surface_id.to_string(), path.to_string())),
                Ok(false) => {}
                Err(e) => out.outbound.push(error("DATA_ERROR", &e.0, Some(surface_id))),
            }
        }
        out
    }

    /// The user activated `component_id` (evaluated in the template scope `base`/`index`).
    pub fn activate(&self, surface_id: &str, component_id: &str, base: &str, index: Option<usize>) -> ActionEffect {
        let Some(surface) = self.surfaces.get(surface_id) else { return ActionEffect::None };
        let Some(component) = surface.component(component_id) else { return ActionEffect::None };
        if let Some(checks) = component.prop("@checks")
            && first_failed_check(checks, &surface.scope(base, index)).is_some()
        {
            return ActionEffect::None;
        }
        let Some(action) = component.prop("action") else { return ActionEffect::None };
        self.run_action(surface_id, component_id, base, index, action)
    }

    /// Runs an `action` (an `event` to dispatch or a `functionCall`) for a user gesture on
    /// `component_id`.
    pub fn run_action(&self, surface_id: &str, component_id: &str, base: &str, index: Option<usize>, action: &Value) -> ActionEffect {
        let Some(surface) = self.surfaces.get(surface_id) else { return ActionEffect::None };
        let mut out = Vec::new();
        if let Some(event) = action.get("event") {
            let id = surface.calls.borrow_mut().start_action(component_id, base, index, event.clone());
            out = self.continue_action(surface_id, id);
        } else if let Some(call) = action.get("functionCall") {
            // A user gesture: functions that need user activation may run.
            let errors = RefCell::new(Vec::new());
            let scope = surface.scope(base, index).activated().reporting(&errors);
            if call.get("@call").and_then(Value::as_str) == Some("openUrl") {
                let url = call.get("args").and_then(|a| a.get("url")).map(|u| eval_string(u, &scope)).unwrap_or_default();
                if !url.trim().is_empty() {
                    if !crate::functions::url_allowed(&url) {
                        out.push(error("EXPRESSION_ERROR", &format!("Unsupported URL scheme: {url}"), Some(surface_id)));
                    } else {
                        return ActionEffect::OpenUrl(url);
                    }
                }
            } else {
                let _ = eval(call, &scope);
            }
            out.extend(error_envelopes(surface_id, errors.into_inner()));
        }
        out.extend(surface.calls.borrow_mut().take_outbound());
        if out.is_empty() { ActionEffect::None } else { ActionEffect::Send(out) }
    }

    /// Resolves the context and `userMessage` of pending event action `action` in order. Stops
    /// at the first entry that waits on the agent (it continues when the answer arrives) or
    /// fails; once all resolve, returns the `action` envelope. Returns the envelopes to send.
    fn continue_action(&self, surface_id: &str, action: u64) -> Vec<String> {
        let Some(surface) = self.surfaces.get(surface_id) else { return Vec::new() };
        let Some((component_id, base, index, event)) = surface
            .calls
            .borrow()
            .action(action)
            .map(|a| (a.component_id.clone(), a.base.clone(), a.index, a.event.clone()))
        else {
            return Vec::new();
        };
        let errors = RefCell::new(Vec::new());
        let block = BlockCell::default();
        let scope = surface.scope(&base, index).activated().in_action(action).reporting(&errors).blocking(&block);
        let finish = |mut out: Vec<String>, errors: Vec<EvalError>| {
            surface.calls.borrow_mut().finish_action(action);
            out.extend(error_envelopes(surface_id, errors));
            out
        };
        let mut context = Map::new();
        for (key, value) in event.get("context").and_then(Value::as_object).into_iter().flatten() {
            if is_malformed(value) {
                let message = format!("Action event context entry '{key}' is invalid");
                return finish(Vec::new(), vec![EvalError { code: "EXPRESSION_ERROR", message }]);
            }
            let value = eval(value, &scope);
            match block.get() {
                Block::Pending => return error_envelopes(surface_id, errors.into_inner()),
                Block::Failed => return finish(Vec::new(), errors.into_inner()),
                Block::None => {}
            }
            context.insert(key.clone(), value);
        }
        let mut body = json!({
            "name": event.get("name").and_then(Value::as_str).unwrap_or_default(),
            "surfaceId": surface_id,
            "sourceComponentId": component_id,
            "timestamp": now_iso8601(),
            "context": context,
        });
        if let Some(message) = event.get("userMessage") {
            let value = eval(message, &scope);
            match block.get() {
                Block::Pending => return error_envelopes(surface_id, errors.into_inner()),
                Block::Failed => return finish(Vec::new(), errors.into_inner()),
                Block::None => {}
            }
            match value {
                Value::Null => {}
                Value::String(text) => body["userMessage"] = Value::String(text),
                // userMessage must be a string (or absent).
                _ => {
                    let error = EvalError { code: "INVALID_ACTION", message: "userMessage must be a string".to_string() };
                    return finish(Vec::new(), vec![error]);
                }
            }
        }
        if !errors.borrow().is_empty() {
            return finish(Vec::new(), errors.into_inner());
        }
        finish(vec![json!({ "version": VERSION, "action": body }).to_string()], Vec::new())
    }

    /// The data model of one surface.
    pub fn data_model(&self, surface_id: &str) -> Option<&Value> {
        self.surfaces.get(surface_id).map(|s| &s.data)
    }

    /// The `a2uiRendererDataModel` object (protocol, "Renderer to agent updates"): the data
    /// models of the surfaces created with `sendDataModel: true`, keyed by surface id, for the
    /// host to put in the transport metadata of a message to the agent. `None` when no surface
    /// asked for it.
    pub fn renderer_data_model(&self) -> Option<Value> {
        let surfaces: Map<String, Value> = self
            .order
            .iter()
            .filter_map(|id| self.surfaces.get(id))
            .filter(|s| s.send_data_model)
            .map(|s| (s.id.clone(), s.data.clone()))
            .collect();
        (!surfaces.is_empty()).then(|| json!({ "version": VERSION, "surfaces": surfaces }))
    }
}

/// `error` envelopes for evaluation errors on a surface.
fn error_envelopes(surface_id: &str, errors: Vec<EvalError>) -> Vec<String> {
    errors.into_iter().map(|e| error(e.code, &e.message, Some(surface_id))).collect()
}

/// An `error` envelope for a function invocation (`functionCallId` instead of `surfaceId`).
fn function_error(code: &str, message: &str, function_call_id: &str) -> String {
    json!({ "version": VERSION, "error": { "code": code, "message": message, "functionCallId": function_call_id } }).to_string()
}

/// A dynamic value object with a single-`@` key that is no protocol directive (`{"@if": ...}`),
/// which the protocol rejects (`@@` escapes a literal key).
fn is_malformed(value: &Value) -> bool {
    value.as_object().is_some_and(|map| {
        map.keys().any(|k| k.starts_with('@') && !k.starts_with("@@") && k != "@path" && k != "@call")
    })
}

fn unknown_surface(surface_id: &str) -> String {
    error("INTEGRITY_ERROR", &format!("Surface not found for message: {surface_id}"), Some(surface_id))
}

/// Checks the components a message sends to `surface` (whole, before any is applied): each
/// against its catalog, the parent/child constraints of the links it makes, and in strict mode
/// the shape of the tree it leaves. The error envelope of the first problem.
fn check(surface: &Surface, batch: &[Component], strict: bool) -> Option<String> {
    let (catalogs, default) = (&surface.catalogs, surface.default_catalog());
    if let Err(e) = schema::check_components(batch, catalogs, default, strict) {
        return Some(protocol::path_error(e.code, &e.message, &surface.id, &e.path));
    }
    let constrained = catalogs.values().any(|c| c.constrained);
    if !constrained && !strict {
        return None;
    }
    let node = |component, sent| tree_node(component, catalogs, default, sent);
    let mut tree = schema::Tree::new();
    for component in surface.components.values() {
        tree.insert(component.id.as_str(), node(component, None));
    }
    for (i, component) in batch.iter().enumerate() {
        tree.insert(component.id.as_str(), node(component, Some(i)));
    }
    if constrained && let Err(e) = schema::check_composition(&tree) {
        return Some(protocol::path_error(e.code, &e.message, &surface.id, &e.path));
    }
    if strict && let Err(e) = schema::check_tree(&tree) {
        return Some(error(e.code, &e.message, Some(&surface.id)));
    }
    None
}

fn tree_node<'a>(component: &'a Component, catalogs: &'a Catalogs, default: &str, sent: Option<usize>) -> schema::Node<'a> {
    schema::Node {
        kind: &component.kind,
        catalog: schema::catalog_of(component, catalogs, default).ok(),
        refs: schema::references(component, catalogs, default),
        sent,
    }
}

/// The first component id that appears twice in one batch.
fn duplicate_id(components: &[Component]) -> Option<&str> {
    let mut seen = std::collections::HashSet::new();
    components.iter().map(|c| c.id.as_str()).find(|id| !seen.insert(*id))
}

/// A generic renderer→agent `error` envelope.
pub fn error(code: &str, message: &str, surface_id: Option<&str>) -> String {
    let mut body = json!({ "code": code, "message": message });
    if let Some(id) = surface_id {
        body["surfaceId"] = Value::String(id.to_string());
    }
    json!({ "version": VERSION, "error": body }).to_string()
}

/// Current UTC time as ISO 8601 with milliseconds.
pub fn now_iso8601() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = now.as_secs() as i64;
    let (y, mo, d) = civil_from_days(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    format!(
        "{y:04}-{mo:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        now.subsec_millis()
    )
}
