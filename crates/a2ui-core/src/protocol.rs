//! A2UI v1.0 agent→renderer messages.

use serde::Deserialize;
use serde_json::{Map, Value};

pub const VERSION: &str = "1.0";
pub const BASIC_CATALOG_ID: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

/// One component of the flat adjacency list. Catalog-specific properties stay as JSON and are
/// read by the renderer for the component's type.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Component {
    pub id: String,
    #[serde(rename = "component")]
    pub kind: String,
    #[serde(flatten)]
    pub props: Map<String, Value>,
}

impl Component {
    pub fn prop(&self, name: &str) -> Option<&Value> {
        self.props.get(name)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CreateSurface {
    pub surface_id: String,
    pub catalog_id: Option<String>,
    #[serde(default)]
    pub send_data_model: bool,
    #[serde(default)]
    pub components: Vec<Component>,
    pub data_model: Option<Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateComponents {
    pub surface_id: String,
    pub components: Vec<Component>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDataModel {
    pub surface_id: String,
    pub path: Option<String>,
    /// Required by the schema; `null` removes the key at `path`.
    #[serde(default)]
    pub value: Value,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSurface {
    pub surface_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CallRendererFunction {
    pub function_call_id: String,
    pub surface_id: Option<String>,
    pub call_function: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ServerMessage {
    CreateSurface(CreateSurface),
    UpdateComponents(UpdateComponents),
    UpdateDataModel(UpdateDataModel),
    DeleteSurface(DeleteSurface),
    CallRendererFunction(CallRendererFunction),
    /// Response to a `callAgentFunction`; the renderer does not send those in M1.
    AgentFunctionResponse(Value),
}

/// The surface a renderer→agent message concerns (`action.surfaceId`, `error.surfaceId`, ...).
pub fn outbound_surface_id(json: &str) -> Option<String> {
    let value: Value = serde_json::from_str(json).ok()?;
    value.as_object()?.values().find_map(|v| v.get("surfaceId")?.as_str().map(str::to_string))
}

/// A message the renderer cannot accept, with the `error` envelope that reports it to the agent:
/// `VALIDATION_FAILED` with the JSON pointer of the offending field (protocol, "Standard
/// validation error format"), or `INVALID_FUNCTION_CALL` with the `functionCallId` for a
/// malformed `callRendererFunction`.
#[derive(Debug, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub envelope: String,
}

impl ParseError {
    fn validation(message: impl Into<String>, surface_id: &str, path: &str) -> Self {
        let message = message.into();
        let envelope = validation_error(&message, surface_id, path);
        Self { message, envelope }
    }

    fn function_call(message: impl Into<String>, function_call_id: &str) -> Self {
        let message = message.into();
        let envelope = serde_json::json!({
            "version": VERSION,
            "error": { "code": "INVALID_FUNCTION_CALL", "functionCallId": function_call_id, "message": message },
        })
        .to_string();
        Self { message, envelope }
    }
}

/// A `VALIDATION_FAILED` error envelope for the field at `path` (a JSON pointer within the
/// message body).
pub fn validation_error(message: &str, surface_id: &str, path: &str) -> String {
    path_error("VALIDATION_FAILED", message, surface_id, path)
}

/// An `error` envelope about the field at `path` of a message (`VALIDATION_FAILED`,
/// `UNALLOWED_PARENT`, `UNALLOWED_CHILD`, `CATALOG_NOT_FOUND`).
pub fn path_error(code: &str, message: &str, surface_id: &str, path: &str) -> String {
    serde_json::json!({
        "version": VERSION,
        "error": { "code": code, "surfaceId": surface_id, "path": path, "message": message },
    })
    .to_string()
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parses one envelope: a JSON object with `version` and exactly one message key.
pub fn parse(json: &str) -> Result<ServerMessage, ParseError> {
    let value: Value =
        serde_json::from_str(json).map_err(|e| ParseError::validation(format!("invalid JSON: {e}"), "", "/"))?;
    from_value(value)
}

pub fn from_value(value: Value) -> Result<ServerMessage, ParseError> {
    let Value::Object(mut map) = value else {
        return Err(ParseError::validation("message must be a JSON object", "", "/"));
    };
    let version = map.remove("version");
    if map.len() != 1 {
        return Err(ParseError::validation("message must contain exactly one message key", "", "/"));
    }
    let (key, body) = map.into_iter().next().unwrap();
    let surface_id = body.get("surfaceId").and_then(Value::as_str).unwrap_or_default().to_string();
    match version {
        Some(Value::String(v)) if v == VERSION => {}
        Some(other) => return Err(ParseError::validation(format!("unsupported version {other}"), &surface_id, "/version")),
        None => return Err(ParseError::validation("missing version", &surface_id, "/version")),
    }
    let typed = |body: Value| ParsedBody { key: key.clone(), surface_id: surface_id.clone(), body };
    Ok(match key.as_str() {
        "createSurface" => ServerMessage::CreateSurface(typed(body).parse()?),
        "updateComponents" => ServerMessage::UpdateComponents(typed(body).parse()?),
        "updateDataModel" => {
            let Value::Object(fields) = &body else {
                return Err(ParseError::validation("updateDataModel must be an object", &surface_id, "/"));
            };
            if !fields.contains_key("value") {
                return Err(ParseError::validation("updateDataModel requires value", &surface_id, "/value"));
            }
            if let Some(path) = fields.get("path")
                && !path.as_str().is_some_and(is_json_pointer)
            {
                return Err(ParseError::validation("path is not a JSON pointer", &surface_id, "/path"));
            }
            ServerMessage::UpdateDataModel(typed(body).parse()?)
        }
        "deleteSurface" => ServerMessage::DeleteSurface(typed(body).parse()?),
        "callRendererFunction" => ServerMessage::CallRendererFunction(call_renderer_function(body)?),
        "agentFunctionResponse" => ServerMessage::AgentFunctionResponse(body),
        other => return Err(ParseError::validation(format!("unknown message {other}"), &surface_id, &format!("/{other}"))),
    })
}

/// A message body with what its error report needs.
struct ParsedBody {
    key: String,
    surface_id: String,
    body: Value,
}

impl ParsedBody {
    fn parse<T: serde::de::DeserializeOwned>(self) -> Result<T, ParseError> {
        serde_json::from_value(self.body).map_err(|e| {
            let text = e.to_string();
            // serde names a missing field as "missing field `name`".
            let path = text
                .strip_prefix("missing field `")
                .and_then(|rest| rest.split('`').next())
                .map_or_else(|| "/".to_string(), |field| format!("/{field}"));
            ParseError::validation(format!("invalid {}: {text}", self.key), &self.surface_id, &path)
        })
    }
}

/// `""` or `/`-separated tokens whose `~` escapes are `~0` or `~1` (RFC 6901).
fn is_json_pointer(path: &str) -> bool {
    (path.is_empty() || path.starts_with('/'))
        && path.split('~').skip(1).all(|rest| rest.starts_with('0') || rest.starts_with('1'))
}

/// `callRendererFunction` needs a `functionCallId`, and a `callFunction` object naming its
/// function and catalog, with object `args` when present.
fn call_renderer_function(body: Value) -> Result<CallRendererFunction, ParseError> {
    let surface_id = body.get("surfaceId").and_then(Value::as_str).unwrap_or_default();
    let Some(id) = body.get("functionCallId").and_then(Value::as_str) else {
        return Err(ParseError::validation("callRendererFunction requires functionCallId", surface_id, "/functionCallId"));
    };
    let Some(call) = body.get("callFunction").filter(|c| c.is_object()) else {
        return Err(ParseError::function_call("callRendererFunction requires a callFunction object", id));
    };
    if !call.get("@call").is_some_and(Value::is_string) {
        return Err(ParseError::function_call("callFunction requires @call", id));
    }
    if !call.get("catalogId").is_some_and(Value::is_string) {
        return Err(ParseError::function_call("callFunction requires catalogId", id));
    }
    if call.get("args").is_some_and(|a| !a.is_object()) {
        return Err(ParseError::function_call("callFunction args must be an object", id));
    }
    Ok(CallRendererFunction {
        function_call_id: id.to_string(),
        surface_id: body.get("surfaceId").and_then(Value::as_str).map(str::to_string),
        call_function: call.clone(),
    })
}
