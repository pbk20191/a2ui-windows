//! Catalogs (protocol, "The component catalog") and component validation against them
//! ("Standard validation error format", "Composition validation rules"). Property types,
//! required properties, enum values, UAX #31 component ids and parent/child constraints are
//! always checked. Unknown component types, functions and properties are errors only in strict
//! mode: the default renderer accepts them, so an agent built for a newer catalog keeps working.
//!
//! A catalog's JSON Schema is not interpreted generically. It is compiled once into a small
//! type table:
//!
//! - `$ref`s to the protocol types `DataBinding`, `FunctionCall` and `ComponentId` become
//!   dedicated types (validators find structural links by these references, protocol "Catalog
//!   typing rules");
//! - `allOf` members are merged into one type;
//! - `oneOf`/`anyOf` become a choice made from the value's shape (`@path`, `@call`, JSON type,
//!   required keys), so validation never backtracks.
//!
//! Keywords the catalog uses only to describe values (`format`, `if`/`then`, `default`,
//! `propertyNames`, ...) are not checked. Compiling and validating both use explicit stacks.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::protocol::Component;

const BASIC: &str = include_str!("../../../spec/a2ui-1.0/basic_catalog.json");
const COMMON: &str = include_str!("../../../spec/a2ui-1.0/common_types.json");

/// The catalogs a surface can use, by catalog id.
pub type Catalogs = BTreeMap<String, Arc<Catalog>>;

/// A component that failed validation: the error code (`VALIDATION_FAILED`, `UNALLOWED_PARENT`,
/// `UNALLOWED_CHILD`, `CATALOG_NOT_FOUND`), the JSON pointer of the field within the message
/// body, and why.
#[derive(Debug, PartialEq)]
pub struct Invalid {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}

impl Invalid {
    fn new(path: String, message: String) -> Self {
        Self { code: "VALIDATION_FAILED", path, message }
    }
}

type TyId = usize;

const ANY: TyId = 0;
const BINDING: TyId = 1;
const CALL: TyId = 2;
const COMPONENT_ID: TyId = 3;

enum Ty {
    Any,
    /// A string; one of these values when there are any (`enum`/`const`).
    String(Vec<String>),
    Number { integer: bool, minimum: Option<f64> },
    Boolean,
    Array { items: TyId, min_items: usize },
    Object(Object),
    /// `{"@path": "..."}`.
    Binding,
    /// A function call, checked against the catalog function it names.
    Call,
    ComponentId,
    OneOf(Vec<TyId>),
}

#[derive(Default)]
struct Object {
    properties: Vec<(String, TyId)>,
    required: Vec<String>,
    /// The type of properties not listed (`additionalProperties` with a schema).
    additional: Option<TyId>,
    /// Unlisted properties are errors (in strict mode).
    closed: bool,
    /// The `default` values of properties that have one.
    defaults: Vec<(String, Value)>,
}

impl Object {
    fn property(&self, name: &str) -> Option<TyId> {
        self.properties.iter().find(|(n, _)| n == name).map(|(_, t)| *t).or(self.additional)
    }
}

struct ComponentDef {
    ty: TyId,
    /// `allowedParents`/`allowedChildren`: component type names (`Surface` for the top level).
    parents: Option<Vec<String>>,
    children: Option<Vec<String>>,
}

/// Who may call a catalog function (`allowedCallers`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callers {
    RendererOnly,
    AgentOnly,
    RendererOrAgent,
}

pub struct FunctionDef {
    /// The object type of its `args`.
    args: TyId,
    pub callers: Callers,
    pub requires_activation: bool,
}

/// One compiled catalog.
pub struct Catalog {
    pub id: String,
    /// The catalog document as given.
    pub json: Value,
    types: Vec<Ty>,
    components: HashMap<String, ComponentDef>,
    functions: HashMap<String, FunctionDef>,
    /// `ComponentCommon`: the envelope properties every component has.
    common: TyId,
    index_args: TyId,
    dynamic_value: TyId,
    /// Some component has `allowedParents` or `allowedChildren`.
    pub constrained: bool,
}

impl Catalog {
    /// The basic catalog (`BASIC_CATALOG_ID`), compiled.
    pub fn basic() -> Catalog {
        Catalog::from_json(serde_json::from_str(BASIC).unwrap(), None).unwrap()
    }

    /// Loads a catalog document; `id` overrides its `catalogId`. Refused (with the reason): no
    /// catalog id, a component, property, function or argument name that is not a UAX #31
    /// identifier, a `$ref` to anything but the catalog itself and `common_types.json`, and a
    /// function that needs user activation but may be called by the agent.
    pub fn from_json(json: Value, id: Option<&str>) -> Result<Catalog, String> {
        let Some(id) = id.or(json.get("catalogId").and_then(Value::as_str)).map(str::to_string) else {
            return Err("catalog_id must be provided or exist in catalog schema".into());
        };
        lint(&json)?;
        let common: Value = serde_json::from_str(COMMON).unwrap();
        let common = &common;
        let empty = Map::new();
        // A catalog whose `anyComponent`/`anyFunction` union lists entries offers only those.
        let listed = |union: &str, prefix: &str, entries: &Map<String, Value>| -> Vec<String> {
            match json.pointer(&format!("/$defs/{union}/oneOf")).and_then(Value::as_array) {
                Some(branches) => branches
                    .iter()
                    .filter_map(|b| b.get("$ref")?.as_str()?.strip_prefix(prefix))
                    .map(str::to_string)
                    .collect(),
                None => entries.keys().cloned().collect(),
            }
        };
        let strings = |value: Option<&Value>| -> Option<Vec<String>> {
            Some(value?.as_array()?.iter().filter_map(Value::as_str).map(str::to_string).collect())
        };
        let component_entries = json.get("components").and_then(Value::as_object).unwrap_or(&empty);
        let function_entries = json.get("functions").and_then(Value::as_object).unwrap_or(&empty);
        let mut c = Compiler {
            docs: [&json, common],
            types: vec![Ty::Any, Ty::Binding, Ty::Call, Ty::ComponentId],
            refs: HashMap::new(),
            queue: Vec::new(),
        };
        let mut components = HashMap::new();
        for name in listed("anyComponent", "#/components/", component_entries) {
            let Some(schema) = component_entries.get(&name) else { continue };
            let def = ComponentDef {
                ty: c.ty(CATALOG_DOC, schema),
                parents: strings(schema.get("allowedParents")),
                children: strings(schema.get("allowedChildren")),
            };
            components.insert(name, def);
        }
        let mut functions = HashMap::new();
        for name in listed("anyFunction", "#/functions/", function_entries) {
            let Some(schema) = function_entries.get(&name) else { continue };
            let args = schema.pointer("/properties/args").map_or(ANY, |args| c.ty(CATALOG_DOC, args));
            let callers = match schema.get("allowedCallers").and_then(Value::as_str) {
                Some("agentOnly") => Callers::AgentOnly,
                Some("rendererOrAgent") => Callers::RendererOrAgent,
                _ => Callers::RendererOnly,
            };
            let requires_activation = schema.get("requiresUserActivation") == Some(&Value::Bool(true));
            functions.insert(name, FunctionDef { args, callers, requires_activation });
        }
        let defs = &common["$defs"];
        let common_ty = c.ty(COMMON_DOC, &defs["ComponentCommon"]);
        let index_args = c.ty(COMMON_DOC, &defs["IndexSystemFunction"]["properties"]["args"]);
        let dynamic_value = c.ty(COMMON_DOC, &defs["DynamicValue"]);
        while let Some((ty, doc, schema)) = c.queue.pop() {
            c.compile(ty, doc, schema);
        }
        let types = c.types;
        let constrained = components.values().any(|d| d.parents.is_some() || d.children.is_some());
        Ok(Catalog { id, json, types, components, functions, common: common_ty, index_args, dynamic_value, constrained })
    }

    pub fn function(&self, name: &str) -> Option<&FunctionDef> {
        self.functions.get(name)
    }

    /// Checks the resolved arguments of `function` (one of this catalog's) against its schema,
    /// unknown properties of closed objects included, and fills in the defaults it gives.
    pub fn check_args(&self, function: &FunctionDef, args: &mut Value) -> Result<(), String> {
        let catalogs = Catalogs::new();
        let ctx = Ctx { catalogs: &catalogs, default: &self.id, strict: true };
        let empty = Value::Object(Map::new());
        let mut stack: Vec<Item> = vec![(self, function.args, &*args, String::new())];
        while let Some((catalog, ty, value, path)) = stack.pop() {
            check(&ctx, catalog, ty, value, path, &empty, &mut stack, &mut Vec::new()).map_err(|e| format!("{} ({})", e.message, e.path))?;
        }
        let mut stack = vec![(function.args, args)];
        while let Some((ty, value)) = stack.pop() {
            let ty = match &self.types[ty] {
                Ty::OneOf(branches) => match select(self, branches, value) {
                    Some(branch) => branch,
                    None => continue,
                },
                _ => ty,
            };
            let (Ty::Object(object), Value::Object(map)) = (&self.types[ty], value) else { continue };
            for (name, default) in &object.defaults {
                map.entry(name.clone()).or_insert_with(|| default.clone());
            }
            stack.extend(map.iter_mut().filter_map(|(key, item)| Some((object.property(key)?, item))));
        }
        Ok(())
    }

    pub fn has_component(&self, kind: &str) -> bool {
        self.components.contains_key(kind)
    }

    /// The component types `kind` may be placed under and may contain (`None`: any).
    pub fn constraints(&self, kind: &str) -> (Option<&[String]>, Option<&[String]>) {
        match self.components.get(kind) {
            Some(def) => (def.parents.as_deref(), def.children.as_deref()),
            None => (None, None),
        }
    }
}

/// The document a `$ref`'s file part names: this catalog (`""`) or the protocol's common types
/// (relative, or the absolute URL of a `common_types.json`). Anything else, such as another
/// catalog, is not supported.
fn ref_doc(file: &str) -> Option<usize> {
    match file {
        "" => Some(CATALOG_DOC),
        "common_types.json" => Some(COMMON_DOC),
        _ if file.contains("://") && file.ends_with("/common_types.json") => Some(COMMON_DOC),
        _ => None,
    }
}

/// The load-time checks of `Catalog::from_json` other than the id.
fn lint(json: &Value) -> Result<(), String> {
    let empty = Map::new();
    let entries = |key: &str| json.get(key).and_then(Value::as_object).unwrap_or(&empty);
    let property_names = |schema: &Value| -> Result<(), String> {
        let mut stack = vec![schema];
        while let Some(value) = stack.pop() {
            match value {
                Value::Object(map) => {
                    for key in map.get("properties").and_then(Value::as_object).into_iter().flat_map(|p| p.keys()) {
                        // `@`-prefixed keys are the protocol's (`@call`, `@checks`).
                        if !is_identifier(key.strip_prefix('@').unwrap_or(key)) {
                            return Err(format!("Invalid UAX #31 property identifier '{key}'"));
                        }
                    }
                    stack.extend(map.values());
                }
                Value::Array(items) => stack.extend(items),
                _ => {}
            }
        }
        Ok(())
    };
    for (name, schema) in entries("components") {
        if !is_identifier(name) {
            return Err(format!("Invalid UAX #31 component identifier '{name}'"));
        }
        property_names(schema)?;
    }
    for (name, schema) in entries("functions") {
        if !is_identifier(name) {
            return Err(format!("Invalid UAX #31 function identifier '{name}'"));
        }
        property_names(schema)?;
        for arg in schema.get("parameters").and_then(Value::as_object).into_iter().flat_map(|p| p.keys()) {
            if !is_identifier(arg) {
                return Err(format!("Invalid UAX #31 argument identifier '{arg}' of function '{name}'"));
            }
        }
        let callers = schema.get("allowedCallers").and_then(Value::as_str).unwrap_or("rendererOnly");
        if schema.get("requiresUserActivation") == Some(&Value::Bool(true)) && callers != "rendererOnly" {
            return Err(format!("Function '{name}': requiresUserActivation needs allowedCallers rendererOnly, not {callers}"));
        }
    }
    let mut stack = vec![json];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(map) => {
                if let Some(Value::String(reference)) = map.get("$ref") {
                    let file = reference.split_once('#').map_or(reference.as_str(), |(f, _)| f);
                    if ref_doc(file).is_none() {
                        return Err(format!("Unsupported external $ref: {reference}"));
                    }
                }
                stack.extend(map.values());
            }
            Value::Array(items) => stack.extend(items),
            _ => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Compiling

const CATALOG_DOC: usize = 0;
const COMMON_DOC: usize = 1;

struct Compiler<'a> {
    docs: [&'a Value; 2],
    types: Vec<Ty>,
    /// Referenced schemas already given a type, by `file#pointer`.
    refs: HashMap<String, TyId>,
    queue: Vec<(TyId, usize, &'a Value)>,
}

/// Whether `schema` is a `$ref` with nothing but annotations next to it.
fn only_ref(schema: &Value) -> Option<&str> {
    let map = schema.as_object()?;
    let reference = map.get("$ref")?.as_str()?;
    map.keys().all(|k| matches!(k.as_str(), "$ref" | "description" | "default" | "title")).then_some(reference)
}

impl<'a> Compiler<'a> {
    /// The document and schema a reference points to, with its key (`file#pointer`). A local
    /// `#/$defs/...` the catalog does not define is looked up in the common types (catalogs
    /// written against bundled schemas refer to `#/$defs/ChildList`).
    fn resolve(&self, doc: usize, reference: &str) -> Option<(usize, &'a Value, String)> {
        let (file, pointer) = reference.split_once('#').unwrap_or((reference, ""));
        let mut doc = if file.is_empty() { doc } else { ref_doc(file)? };
        let target = match self.docs[doc].pointer(pointer) {
            Some(target) => target,
            None if doc == CATALOG_DOC && pointer.starts_with("/$defs/") => {
                doc = COMMON_DOC;
                self.docs[doc].pointer(pointer)?
            }
            None => return None,
        };
        let name = if doc == CATALOG_DOC { "catalog.json" } else { "common_types.json" };
        Some((doc, target, format!("{name}#{pointer}")))
    }

    /// The type of `schema` (in document `doc`), compiled later from the queue.
    fn ty(&mut self, doc: usize, schema: &'a Value) -> TyId {
        if let Some(reference) = only_ref(schema) {
            let Some((doc, target, key)) = self.resolve(doc, reference) else { return ANY };
            if let Some(special) = special(&key) {
                return special;
            }
            if let Some(&id) = self.refs.get(&key) {
                return id;
            }
            let id = self.push(doc, target);
            self.refs.insert(key, id);
            return id;
        }
        self.push(doc, schema)
    }

    fn push(&mut self, doc: usize, schema: &'a Value) -> TyId {
        self.types.push(Ty::Any);
        self.queue.push((self.types.len() - 1, doc, schema));
        self.types.len() - 1
    }

    /// Compiles one queued schema: its `$ref`s and `allOf` members merged into one type.
    fn compile(&mut self, id: TyId, doc: usize, schema: &'a Value) {
        let mut kind: Option<&str> = None;
        let mut values: Vec<String> = Vec::new();
        let mut properties: Vec<(String, usize, &'a Value)> = Vec::new();
        let mut required: Vec<String> = Vec::new();
        let mut additional: Option<(usize, &'a Value)> = None;
        let mut closed = false;
        let mut open = false;
        let mut items: Option<(usize, &'a Value)> = None;
        let mut min_items = 0;
        let mut minimum = None;
        let mut choices: Vec<TyId> = Vec::new();
        let mut parts = vec![(doc, schema)];
        while let Some((doc, schema)) = parts.pop() {
            let Some(map) = schema.as_object() else { continue };
            if let Some(reference) = map.get("$ref").and_then(Value::as_str)
                && let Some((target_doc, target, key)) = self.resolve(doc, reference)
            {
                match special(&key) {
                    Some(special) => choices.push(special),
                    None => parts.push((target_doc, target)),
                }
            }
            for member in map.get("allOf").and_then(Value::as_array).into_iter().flatten() {
                parts.push((doc, member));
            }
            for key in ["oneOf", "anyOf"] {
                let Some(branches) = map.get(key).and_then(Value::as_array) else { continue };
                // Branches that only require keys (`length` needs `min` or `max`) are not checked.
                let constraints = branches.iter().all(|b| b.as_object().is_some_and(|b| b.keys().all(|k| k == "required")));
                if !constraints && choices.is_empty() {
                    choices = branches.iter().map(|b| self.ty(doc, b)).collect();
                }
            }
            if let Some(t) = map.get("type").and_then(Value::as_str) {
                kind = Some(t);
            }
            if let Some(Value::String(c)) = map.get("const") {
                values = vec![c.clone()];
            }
            if let Some(list) = map.get("enum").and_then(Value::as_array) {
                values = list.iter().filter_map(Value::as_str).map(str::to_string).collect();
            }
            for (name, sub) in map.get("properties").and_then(Value::as_object).into_iter().flatten() {
                if !properties.iter().any(|(n, _, _)| n == name) {
                    properties.push((name.clone(), doc, sub));
                }
            }
            for name in map.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                if !required.iter().any(|r| r == name) {
                    required.push(name.to_string());
                }
            }
            match map.get("additionalProperties") {
                Some(Value::Bool(false)) => closed = true,
                Some(sub @ Value::Object(_)) => additional = Some((doc, sub)),
                _ => {}
            }
            if map.get("unevaluatedProperties") == Some(&Value::Bool(false)) {
                closed = true;
            }
            // Keys allowed by pattern (`Extensions`) are not modelled: such an object stays open.
            if map.contains_key("patternProperties") {
                open = true;
            }
            if let Some(sub) = map.get("items") {
                items = Some((doc, sub));
            }
            if let Some(n) = map.get("minItems").and_then(Value::as_u64) {
                min_items = n as usize;
            }
            if let Some(n) = map.get("minimum").and_then(Value::as_f64) {
                minimum = Some(n);
            }
        }
        let ty = if !choices.is_empty() {
            Ty::OneOf(choices)
        } else if !values.is_empty() {
            Ty::String(values)
        } else {
            match kind {
                Some("string") => Ty::String(Vec::new()),
                Some("number") => Ty::Number { integer: false, minimum },
                Some("integer") => Ty::Number { integer: true, minimum },
                Some("boolean") => Ty::Boolean,
                Some("array") => Ty::Array { items: items.map_or(ANY, |(d, s)| self.ty(d, s)), min_items },
                Some("object") | None if !properties.is_empty() || kind.is_some() => Ty::Object(Object {
                    defaults: properties.iter().filter_map(|(name, _, s)| Some((name.clone(), s.get("default")?.clone()))).collect(),
                    properties: properties.into_iter().map(|(name, d, s)| (name, self.ty(d, s))).collect(),
                    required,
                    additional: additional.map(|(d, s)| self.ty(d, s)),
                    closed: closed && !open,
                }),
                _ => Ty::Any,
            }
        };
        self.types[id] = ty;
    }
}

/// The dedicated type of a protocol definition, by reference key.
fn special(key: &str) -> Option<TyId> {
    match key {
        "common_types.json#/$defs/DataBinding" => Some(BINDING),
        "common_types.json#/$defs/FunctionCall" => Some(CALL),
        "common_types.json#/$defs/ComponentId" => Some(COMPONENT_ID),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Validating

/// Whether `id` is a UAX #31 identifier (`_` may start it), as component ids and catalog names
/// must be.
pub fn is_identifier(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c == '_' || unicode_ident::is_xid_start(c)) && chars.all(unicode_ident::is_xid_continue)
}

/// The catalog a component resolves to: its `@catalogId`, else the surface's `default`
/// (protocol, "Mixable catalogs and component resolution logic").
pub fn catalog_of<'c>(component: &Component, catalogs: &'c Catalogs, default: &str) -> Result<&'c Catalog, String> {
    let id = component.prop("@catalogId").and_then(Value::as_str).unwrap_or(default);
    catalogs.get(id).map(Arc::as_ref).ok_or_else(|| format!("Catalog '{id}' is not available on this surface"))
}

struct Ctx<'c> {
    catalogs: &'c Catalogs,
    /// The surface's default catalog id, for calls that name none.
    default: &'c str,
    strict: bool,
}

/// Checks the components of one message (in message order) against their catalogs, `default`
/// being the surface's; the error names the first field that failed, as
/// `/components/<index>/...`.
pub fn check_components(components: &[Component], catalogs: &Catalogs, default: &str, strict: bool) -> Result<(), Invalid> {
    let ctx = Ctx { catalogs, default, strict };
    for (i, component) in components.iter().enumerate() {
        check_component(&ctx, component, &format!("/components/{i}"), &mut Vec::new())?;
    }
    Ok(())
}

/// The components `component` refers to (its children: the values of its `ComponentId`
/// properties), with the JSON pointer of each reference within the component.
pub fn references(component: &Component, catalogs: &Catalogs, default: &str) -> Vec<(String, String)> {
    let mut refs = Vec::new();
    // A component already accepted: an error only ends the walk early.
    let _ = check_component(&Ctx { catalogs, default, strict: false }, component, "", &mut refs);
    refs
}

type Item<'v, 'c> = (&'c Catalog, TyId, &'v Value, String);

fn check_component(ctx: &Ctx, component: &Component, base: &str, refs: &mut Vec<(String, String)>) -> Result<(), Invalid> {
    let catalog = catalog_of(component, ctx.catalogs, ctx.default)
        .map_err(|message| Invalid { code: "CATALOG_NOT_FOUND", path: format!("{base}/@catalogId"), message })?;
    if !is_identifier(&component.id) {
        let message = format!("Component id '{}' is not a Unicode identifier (UAX #31)", component.id);
        return Err(Invalid::new(format!("{base}/id"), message));
    }
    let schema = match catalog.components.get(&component.kind) {
        Some(def) => match &catalog.types[def.ty] {
            Ty::Object(object) => Some(object),
            _ => None,
        },
        None if ctx.strict => {
            let message = format!("Unknown component type '{}' in catalog {}", component.kind, catalog.id);
            return Err(Invalid::new(format!("{base}/component"), message));
        }
        None => None,
    };
    let Ty::Object(common) = &catalog.types[catalog.common] else { unreachable!() };
    let empty = Value::Object(Map::new());
    let mut stack: Vec<Item> = Vec::new();
    for (name, value) in &component.props {
        let path = format!("{base}/{}", escape(name));
        match schema.and_then(|s| s.property(name)).or_else(|| common.property(name)) {
            Some(ty) => stack.push((catalog, ty, value, path)),
            None if ctx.strict => {
                return Err(Invalid::new(path, format!("Unknown property '{name}' on {}", component.kind)));
            }
            None => {}
        }
    }
    for name in schema.map(|s| s.required.as_slice()).unwrap_or_default() {
        if name != "component" && name != "id" && !component.props.contains_key(name) {
            let message = format!("'{name}' is required on {}", component.kind);
            return Err(Invalid::new(format!("{base}/{}", escape(name)), message));
        }
    }
    while let Some((catalog, ty, value, path)) = stack.pop() {
        check(ctx, catalog, ty, value, path, &empty, &mut stack, refs)?;
    }
    Ok(())
}

/// One component of a surface's tree, for the tree and composition checks.
pub struct Node<'a> {
    pub kind: &'a str,
    /// Its catalog (`None`: not available; such a component was refused when sent).
    pub catalog: Option<&'a Catalog>,
    /// The components it refers to, with the JSON pointer of each reference in the component.
    pub refs: Vec<(String, String)>,
    /// Its index in the message being checked, if the message sends it.
    pub sent: Option<usize>,
}

/// A surface's components after a message, by id.
pub type Tree<'a> = BTreeMap<&'a str, Node<'a>>;

/// A problem with the shape of a surface's component tree: the error code and message.
#[derive(Debug, PartialEq)]
pub struct TreeError {
    pub code: &'static str,
    pub message: String,
}

/// The components the message sends, in message order.
fn sent<'t>(tree: &'t Tree) -> Vec<(&'t str, &'t Node<'t>, usize)> {
    let mut sent: Vec<_> = tree.iter().filter_map(|(id, node)| Some((*id, node, node.sent?))).collect();
    sent.sort_by_key(|(_, _, i)| *i);
    sent
}

/// Parent/child constraints (`allowedParents`, `allowedChildren`) of every link the message
/// makes or changes: a sent component under each of its parents (`Surface` for `root`), and a
/// sent component over each child it names. A component no longer referenced is not checked
/// against `Surface`; only `root` is.
pub fn check_composition(tree: &Tree) -> Result<(), Invalid> {
    let mut parents: HashMap<&str, Vec<(&str, &str)>> = HashMap::new();
    for (id, node) in tree {
        for (child, path) in &node.refs {
            parents.entry(child.as_str()).or_default().push((id, path));
        }
    }
    let at = |node: &Node, path: &str| format!("/components/{}{path}", node.sent.unwrap_or_default());
    let list = |names: &[String]| format!("[{}]", names.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", "));
    // One link: `parent` (None: the surface) refers to `child` at `path` in the parent.
    let link = |parent: Option<(&str, &Node)>, path: &str, child: (&str, &Node)| -> Result<(), Invalid> {
        let (parent_id, parent_kind) = parent.map_or(("Surface", "Surface"), |(id, node)| (id, node.kind));
        let (child_id, child_node) = child;
        let (allowed_parents, _) = child_node.catalog.map_or((None, None), |c| c.constraints(child_node.kind));
        // Reported where the message wrote the link: at the sent child, else at the reference.
        let in_parent = parent.filter(|(_, p)| p.sent.is_some()).map(|(_, p)| at(p, path));
        if let Some(allowed) = allowed_parents.filter(|a| !a.iter().any(|k| k == parent_kind)) {
            let message = format!(
                "Component '{child_id}' ({}) cannot be placed under parent '{parent_id}' ({parent_kind}). Allowed parents: {}.",
                child_node.kind,
                list(allowed)
            );
            let path = if child_node.sent.is_some() { at(child_node, "") } else { in_parent.unwrap_or_default() };
            return Err(Invalid { code: "UNALLOWED_PARENT", path, message });
        }
        let Some((_, parent_node)) = parent else { return Ok(()) };
        let (_, allowed_children) = parent_node.catalog.map_or((None, None), |c| c.constraints(parent_node.kind));
        if let Some(allowed) = allowed_children.filter(|a| !a.iter().any(|k| k == child_node.kind)) {
            let message = format!(
                "Container '{parent_id}' ({parent_kind}) cannot contain child '{child_id}' ({}). Allowed children: {}.",
                child_node.kind,
                list(allowed)
            );
            let path = in_parent.unwrap_or_else(|| at(child_node, ""));
            return Err(Invalid { code: "UNALLOWED_CHILD", path, message });
        }
        Ok(())
    };
    for (id, node, _) in sent(tree) {
        if id == "root" {
            link(None, "", (id, node))?;
        }
        for (parent, path) in parents.get(id).into_iter().flatten() {
            link(Some((parent, &tree[parent])), path, (id, node))?;
        }
        for (child, path) in &node.refs {
            if let Some((child, child_node)) = tree.get_key_value(child.as_str()).filter(|(_, n)| n.sent.is_none()) {
                link(Some((id, node)), path, (child, child_node))?;
            }
        }
    }
    Ok(())
}

/// Strict-mode checks of a component tree: there is a `root`, every reference names a
/// component, no component contains itself, and every component the message sends is
/// reachable from `root`. Components sent earlier may be unreachable: replacing a placeholder
/// leaves the old one behind, as no message deletes components. Depth-first with an explicit
/// stack.
pub fn check_tree(tree: &Tree) -> Result<(), TreeError> {
    let integrity = |message: String| Err(TreeError { code: "INTEGRITY_ERROR", message });
    if !tree.contains_key("root") {
        return integrity("Missing root component".into());
    }
    for (id, node) in tree {
        if let Some((missing, _)) = node.refs.iter().find(|(r, _)| !tree.contains_key(r.as_str())) {
            return integrity(format!("Component '{id}' references non-existent component '{missing}'"));
        }
    }
    // 1: on the current path, 2: done.
    let mut state: HashMap<&str, u8> = HashMap::new();
    for start in std::iter::once("root").chain(tree.keys().copied()) {
        if state.contains_key(start) {
            continue;
        }
        state.insert(start, 1);
        let mut path: Vec<(&str, usize)> = vec![(start, 0)];
        while let Some(&(node, next)) = path.last() {
            let refs = &tree[node].refs;
            let Some(child) = refs.get(next).map(|(id, _)| id.as_str()) else {
                state.insert(node, 2);
                path.pop();
                continue;
            };
            path.last_mut().unwrap().1 += 1;
            match state.get(child) {
                Some(1) if child == node => {
                    let message = format!("Self-reference detected: component '{node}' contains itself");
                    return Err(TreeError { code: "RECURSION_LIMIT_EXCEEDED", message });
                }
                Some(1) => {
                    let from = path.iter().position(|(id, _)| *id == child).unwrap();
                    let cycle: Vec<&str> = path[from..].iter().map(|(id, _)| *id).chain([child]).collect();
                    let message = format!("Circular reference detected: {}", cycle.join(" -> "));
                    return Err(TreeError { code: "RECURSION_LIMIT_EXCEEDED", message });
                }
                Some(_) => {}
                None => {
                    state.insert(child, 1);
                    path.push((child, 0));
                }
            }
        }
    }
    let mut from_root: HashSet<&str> = HashSet::new();
    let mut pending = vec!["root"];
    while let Some(id) = pending.pop() {
        if from_root.insert(id) {
            pending.extend(tree[id].refs.iter().map(|(r, _)| r.as_str()));
        }
    }
    match sent(tree).into_iter().find(|(id, _, _)| !from_root.contains(id)) {
        Some((orphan, _, _)) => integrity(format!("Component '{orphan}' is not reachable from 'root'")),
        None => Ok(()),
    }
}

/// Checks `value` against type `ty` of `catalog` itself and pushes what is nested in it;
/// component ids it meets go to `refs`.
#[allow(clippy::too_many_arguments)]
fn check<'v, 'c>(
    ctx: &Ctx<'c>,
    catalog: &'c Catalog,
    ty: TyId,
    value: &'v Value,
    path: String,
    empty: &'v Value,
    stack: &mut Vec<Item<'v, 'c>>,
    refs: &mut Vec<(String, String)>,
) -> Result<(), Invalid> {
    let strict = ctx.strict;
    let mismatch = |path: String| {
        let message = format!("'{}' must be {}, not {}", last(&path), describe(catalog, ty), kind_of(value));
        Err(Invalid::new(path, message))
    };
    match &catalog.types[ty] {
        Ty::Any => {}
        Ty::String(values) => match value.as_str() {
            None => return mismatch(path),
            Some(s) if !values.is_empty() && !values.iter().any(|v| v == s) => {
                let message = format!("'{}' must be {}, not '{s}'", last(&path), describe(catalog, ty));
                return Err(Invalid::new(path, message));
            }
            Some(_) => {}
        },
        Ty::Number { integer, minimum } => {
            let Some(n) = value.as_f64() else { return mismatch(path) };
            if *integer && n.fract() != 0.0 {
                return mismatch(path);
            }
            if let Some(min) = minimum
                && n < *min
            {
                return Err(Invalid::new(path.clone(), format!("'{}' must be at least {min}", last(&path))));
            }
        }
        Ty::Boolean if !value.is_boolean() => return mismatch(path),
        Ty::Boolean => {}
        Ty::Array { items, min_items } => {
            let Some(list) = value.as_array() else { return mismatch(path) };
            if list.len() < *min_items {
                return Err(Invalid::new(path.clone(), format!("'{}' needs at least {min_items} item(s)", last(&path))));
            }
            for (i, item) in list.iter().enumerate().rev() {
                stack.push((catalog, *items, item, format!("{path}/{i}")));
            }
        }
        Ty::Object(object) => {
            let Some(map) = value.as_object() else { return mismatch(path) };
            check_object(catalog, object, map, &path, strict, stack)?;
        }
        Ty::Binding => {
            if !value.get("@path").is_some_and(Value::is_string) {
                return mismatch(path);
            }
            if strict && let Some(key) = value.as_object().unwrap().keys().find(|k| *k != "@path") {
                return Err(Invalid::new(format!("{path}/{}", escape(key)), format!("Unknown property '{key}' in a data binding")));
            }
        }
        Ty::Call => {
            let Some(map) = value.as_object() else { return mismatch(path) };
            let Some(name) = map.get("@call").and_then(Value::as_str) else {
                return Err(Invalid::new(format!("{path}/@call"), "'@call' must be a function name".into()));
            };
            // The call runs in its own catalog, else the surface's (not the component's).
            let call_catalog = match map.get("catalogId") {
                None => ctx.catalogs.get(ctx.default),
                Some(Value::String(id)) => match ctx.catalogs.get(id) {
                    Some(c) => Some(c),
                    None => {
                        let message = format!("Catalog '{id}' of a call to {name} is not available on this surface");
                        return Err(Invalid { code: "CATALOG_NOT_FOUND", path: format!("{path}/catalogId"), message });
                    }
                },
                Some(_) => return Err(Invalid::new(format!("{path}/catalogId"), "'catalogId' must be a string".into())),
            };
            let call_catalog = call_catalog.map_or(catalog, Arc::as_ref);
            if strict && let Some(key) = map.keys().find(|k| !matches!(k.as_str(), "@call" | "args" | "catalogId")) {
                return Err(Invalid::new(format!("{path}/{}", escape(key)), format!("Unknown property '{key}' in a call to {name}")));
            }
            let args = map.get("args").unwrap_or(empty);
            let args_path = format!("{path}/args");
            let args_ty = if name == "@index" { Some(call_catalog.index_args) } else { call_catalog.function(name).map(|f| f.args) };
            match args_ty {
                Some(ty) => stack.push((call_catalog, ty, args, args_path)),
                None if strict => {
                    let message = format!("Unknown function '{name}' in catalog {}", call_catalog.id);
                    return Err(Invalid::new(format!("{path}/@call"), message));
                }
                // A function the catalog does not declare goes to the agent; its arguments may
                // still hold calls the renderer checks.
                None => {
                    let Some(args) = args.as_object() else { return Err(Invalid::new(args_path, "'args' must be an object".into())) };
                    for (key, arg) in args {
                        stack.push((call_catalog, call_catalog.dynamic_value, arg, format!("{args_path}/{}", escape(key))));
                    }
                }
            }
        }
        Ty::ComponentId => match value.as_str() {
            None => return mismatch(path),
            Some(id) if !is_identifier(id) => {
                let message = format!("'{id}' is not a component id (a Unicode identifier, UAX #31)");
                return Err(Invalid::new(path, message));
            }
            Some(id) => refs.push((id.to_string(), path)),
        },
        Ty::OneOf(branches) => match select(catalog, branches, value) {
            Some(branch) => stack.push((catalog, branch, value, path)),
            None => return mismatch(path),
        },
    }
    Ok(())
}

fn check_object<'v, 'c>(
    catalog: &'c Catalog,
    object: &Object,
    map: &'v Map<String, Value>,
    path: &str,
    strict: bool,
    stack: &mut Vec<Item<'v, 'c>>,
) -> Result<(), Invalid> {
    if let Some(name) = object.required.iter().find(|r| !map.contains_key(*r)) {
        return Err(Invalid::new(format!("{path}/{}", escape(name)), format!("'{name}' is required")));
    }
    for (key, item) in map {
        let item_path = format!("{path}/{}", escape(key));
        match object.property(key) {
            Some(ty) => stack.push((catalog, ty, item, item_path)),
            None if strict && object.closed => {
                return Err(Invalid::new(item_path, format!("Unknown property '{key}'")));
            }
            None => {}
        }
    }
    Ok(())
}

/// The branch of a `oneOf` that `value` has the shape of: a binding or call when it has
/// `@path` or `@call` and the choice allows one, else the first branch of its JSON type (and,
/// among objects, with its required keys).
fn select(catalog: &Catalog, branches: &[TyId], value: &Value) -> Option<TyId> {
    let mut flat = Vec::new();
    let mut pending: Vec<TyId> = branches.iter().rev().copied().collect();
    while let Some(branch) = pending.pop() {
        match &catalog.types[branch] {
            Ty::OneOf(inner) => pending.extend(inner.iter().rev()),
            _ => flat.push(branch),
        }
    }
    let wanted = if value.get("@path").is_some() {
        Some(BINDING)
    } else if value.get("@call").is_some() {
        Some(CALL)
    } else {
        None
    };
    if let Some(wanted) = wanted.filter(|w| flat.contains(w)) {
        return Some(wanted);
    }
    flat.into_iter().find(|&branch| match &catalog.types[branch] {
        Ty::Any => true,
        Ty::String(_) | Ty::ComponentId => value.is_string(),
        Ty::Number { .. } => value.is_number(),
        Ty::Boolean => value.is_boolean(),
        Ty::Array { .. } => value.is_array(),
        Ty::Object(object) => value.as_object().is_some_and(|map| object.required.iter().all(|r| map.contains_key(r))),
        Ty::Binding | Ty::Call | Ty::OneOf(_) => false,
    })
}

/// What type `ty` accepts, for messages ("a string, a data binding or a function call").
fn describe(catalog: &Catalog, ty: TyId) -> String {
    let one = |ty: TyId| match &catalog.types[ty] {
        Ty::Any => "any value".to_string(),
        Ty::String(values) => match values.as_slice() {
            [] => "a string".into(),
            [value] => format!("'{value}'"),
            values => format!("one of {}", values.join(", ")),
        },
        Ty::Number { integer: true, .. } => "an integer".into(),
        Ty::Number { .. } => "a number".into(),
        Ty::Boolean => "a boolean".into(),
        Ty::Array { .. } => "a list".into(),
        Ty::Object(object) => match object.required.first() {
            Some(key) => format!("an object with '{key}'"),
            None => "an object".into(),
        },
        Ty::Binding => "a data binding".into(),
        Ty::Call => "a function call".into(),
        Ty::ComponentId => "a component id".into(),
        Ty::OneOf(_) => "a value".into(),
    };
    match &catalog.types[ty] {
        Ty::OneOf(branches) => {
            let mut parts: Vec<String> = branches.iter().map(|b| one(*b)).collect();
            parts.dedup();
            match parts.split_last() {
                Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
                _ => parts.concat(),
            }
        }
        _ => one(ty),
    }
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

/// The last token of a JSON pointer, unescaped: the name of the field.
fn last(path: &str) -> String {
    path.rsplit('/').next().unwrap_or_default().replace("~1", "/").replace("~0", "~")
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::BASIC_CATALOG_ID;
    use serde_json::json;

    fn components(list: Value) -> Vec<Component> {
        serde_json::from_value(list).unwrap()
    }

    fn basic() -> Catalogs {
        Catalogs::from([(BASIC_CATALOG_ID.to_string(), Arc::new(Catalog::basic()))])
    }

    #[test]
    fn checks_types_and_leaves_unknown_elements_to_strict_mode() {
        let check = |list: &[Component], strict| check_components(list, &basic(), BASIC_CATALOG_ID, strict);
        let ok = components(json!([
            { "id": "root", "component": "Column", "children": ["b"] },
            { "id": "b", "component": "Button", "child": "t", "action": { "event": { "name": "go", "context": { "n": { "@path": "/n" } } } } },
            { "id": "t", "component": "Text", "text": { "@call": "formatString", "args": { "value": "${/n}" } } },
        ]));
        assert_eq!(check(&ok, true), Ok(()));
        let wrong = components(json!([{ "id": "root", "component": "Text", "text": { "@call": "formatNumber", "args": { "value": "x" } } }]));
        assert_eq!(check(&wrong, false).unwrap_err().path, "/components/0/text/args/value");
        let unknown = components(json!([{ "id": "root", "component": "Gauge", "extra": 1 }, { "id": "t", "component": "Text", "text": "", "x": 1 }]));
        assert_eq!(check(&unknown, false), Ok(()));
        assert_eq!(check(&unknown, true).unwrap_err().path, "/components/0/component");
        let elsewhere = components(json!([{ "id": "root", "component": "Gauge", "@catalogId": "other" }]));
        assert_eq!(check(&elsewhere, false).unwrap_err().code, "CATALOG_NOT_FOUND");
    }

    #[test]
    fn tree_checks() {
        let tree = |pairs: &[(&'static str, &[&str])], sent: &[&str]| -> Tree<'static> {
            let node = |id: &str, refs: &[&str]| Node {
                kind: "Box",
                catalog: None,
                refs: refs.iter().map(|r| (r.to_string(), String::new())).collect(),
                sent: sent.iter().position(|s| *s == id),
            };
            pairs.iter().map(|(id, refs)| (*id, node(id, refs))).collect()
        };
        let own = tree(&[("root", &["card"]), ("card", &["card"])], &["card"]);
        assert!(check_tree(&own).unwrap_err().message.starts_with("Self-reference"));
        // An earlier placeholder left behind is not an error; a component just sent is.
        let replaced: &[(&str, &[&str])] = &[("root", &["new"]), ("new", &[]), ("old", &[])];
        assert_eq!(check_tree(&tree(replaced, &["root", "new"])), Ok(()));
        assert_eq!(check_tree(&tree(replaced, &["old"])).unwrap_err().code, "INTEGRITY_ERROR");
    }
}
