//! Evaluation of dynamic values: literals, `{"@path"}` bindings and `{"@call"}` function calls.
//!
//! Expressions are trees given by the agent; they are evaluated recursively with a depth limit
//! (`MAX_DEPTH`) so a malformed or hostile message cannot overflow the stack.

use std::cell::RefCell;

use serde_json::{Map, Value};

use crate::agent::{AgentCalls, Block, BlockCell};
use crate::regex_subset::RegexCache;
use crate::schema::Catalogs;
use crate::{functions, pointer};

pub const MAX_DEPTH: usize = 32;

/// Where an expression is evaluated: the surface's data model, the template scope (data path of
/// the current list item, `""` at the top level) and the item index inside a template.
///
/// With `reads` set, every data path read through the scope is recorded, so a renderer can tell
/// which bindings a later data change affects. With `errors` set, evaluation errors (an invalid
/// or unsafe `regex` pattern, ...) are recorded for the renderer to report; the failing call
/// evaluates to `null` either way.
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub data: &'a Value,
    pub base: &'a str,
    pub index: Option<usize>,
    pub reads: Option<&'a RefCell<Vec<String>>>,
    pub errors: Option<&'a RefCell<Vec<EvalError>>>,
    /// Evaluating for a user gesture (an action), so functions that need user activation
    /// (`openUrl`) may run.
    pub activated: bool,
    /// The surface's agent calls: functions the renderer does not implement are sent to the
    /// agent (see `agent.rs`). Without it, such a call is an error.
    pub agent: Option<&'a RefCell<AgentCalls>>,
    /// The surface's default catalog, for calls that name none.
    pub catalog: Option<&'a str>,
    /// The surface's catalogs: a routed call must resolve to one of them.
    pub catalogs: Option<&'a Catalogs>,
    /// Where `regex` keeps compiled patterns (the surface's); without it each call compiles.
    pub regexes: Option<&'a RefCell<RegexCache>>,
    /// Whether the evaluation waits on, or lost, an agent call.
    pub block: Option<&'a BlockCell>,
    /// The event action being resolved, whose agent calls are its own.
    pub action: Option<u64>,
    /// The binding is evaluated for the first time: an agent call that failed for another
    /// binding is tried again (an existing binding retries only when the call's arguments
    /// change).
    pub fresh: bool,
}

/// An evaluation error: the protocol error `code` (`EXPRESSION_ERROR`) and a message.
#[derive(Clone, Debug, PartialEq)]
pub struct EvalError {
    pub code: &'static str,
    pub message: String,
}

impl<'a> Scope<'a> {
    pub fn new(data: &'a Value, base: &'a str, index: Option<usize>) -> Self {
        Self {
            data,
            base,
            index,
            reads: None,
            errors: None,
            activated: false,
            agent: None,
            catalog: None,
            catalogs: None,
            regexes: None,
            block: None,
            action: None,
            fresh: false,
        }
    }

    pub fn root(data: &'a Value) -> Self {
        Self::new(data, "", None)
    }

    /// The same scope, recording the paths it reads into `reads`.
    pub fn recording(self, reads: &'a RefCell<Vec<String>>) -> Self {
        Self { reads: Some(reads), ..self }
    }

    /// The same scope, recording evaluation errors into `errors`.
    pub fn reporting(self, errors: &'a RefCell<Vec<EvalError>>) -> Self {
        Self { errors: Some(errors), ..self }
    }

    /// The same scope, evaluating for a user gesture.
    pub fn activated(self) -> Self {
        Self { activated: true, ..self }
    }

    /// The same scope, sending calls to functions it does not implement to the agent.
    pub fn routing(self, agent: &'a RefCell<AgentCalls>, catalogs: &'a Catalogs, catalog: Option<&'a str>) -> Self {
        Self { agent: Some(agent), catalogs: Some(catalogs), catalog, ..self }
    }

    /// The same scope, keeping compiled `regex` patterns in `regexes`.
    pub fn caching(self, regexes: &'a RefCell<RegexCache>) -> Self {
        Self { regexes: Some(regexes), ..self }
    }

    /// The same scope, with calls that name no catalog resolving to catalog `id` (when the
    /// surface has it): `formatString` template parts inherit the template's catalog.
    pub fn in_catalog(self, id: Option<&str>) -> Self {
        let catalog = id.and_then(|id| self.catalogs?.get_key_value(id)).map(|(k, _)| k.as_str()).or(self.catalog);
        Self { catalog, ..self }
    }

    /// The same scope, without agent routing (`formatString` template parts never route).
    pub fn local(self) -> Self {
        Self { agent: None, ..self }
    }

    /// The same scope, keeping the block state in `block`.
    pub fn blocking(self, block: &'a BlockCell) -> Self {
        Self { block: Some(block), ..self }
    }

    /// The same scope, for a binding's first evaluation.
    pub fn fresh(self, fresh: bool) -> Self {
        Self { fresh, ..self }
    }

    /// The same scope, resolving event action `action`.
    pub fn in_action(self, action: u64) -> Self {
        Self { action: Some(action), ..self }
    }

    pub(crate) fn take_block(&self) -> Block {
        self.block.map(|b| b.replace(Block::None)).unwrap_or_default()
    }

    pub(crate) fn add_block(&self, block: Block) {
        if let Some(cell) = self.block {
            cell.set(cell.get().max(block));
        }
    }

    pub fn fail(&self, code: &'static str, message: String) {
        if let Some(errors) = self.errors {
            errors.borrow_mut().push(EvalError { code, message });
        }
    }

    pub fn read(&self, path: &str) -> Value {
        let path = pointer::resolve(self.base, path);
        let value = pointer::get(self.data, &path).cloned().unwrap_or(Value::Null);
        if let Some(reads) = self.reads {
            reads.borrow_mut().push(path);
        }
        value
    }
}

/// Evaluates a dynamic value to a plain JSON value. Unknown functions and errors yield `null`.
pub fn eval(value: &Value, scope: &Scope) -> Value {
    eval_depth(value, scope, 0)
}

pub(crate) fn eval_depth(value: &Value, scope: &Scope, depth: usize) -> Value {
    if depth > MAX_DEPTH {
        return Value::Null;
    }
    match value {
        Value::Object(map) => {
            if let Some(Value::String(path)) = map.get("@path") {
                scope.read(path)
            } else if let Some(Value::String(name)) = map.get("@call") {
                // Arguments first (array elements included). A function whose arguments wait on,
                // or lost, an agent call does not run.
                let outer = scope.take_block();
                let args: Map<String, Value> = map
                    .get("args")
                    .and_then(Value::as_object)
                    .map(|args| args.iter().map(|(k, v)| (k.clone(), eval_arg(v, scope, depth + 1))).collect())
                    .unwrap_or_default();
                let inner = scope.take_block();
                let catalog = map.get("catalogId").and_then(Value::as_str);
                let value = if inner == Block::None {
                    functions::call(name, &args, catalog, scope, depth + 1)
                } else {
                    Value::Null
                };
                let after = scope.take_block();
                scope.add_block(outer.max(inner).max(after));
                value
            } else {
                value.clone()
            }
        }
        _ => value.clone(),
    }
}

fn eval_arg(value: &Value, scope: &Scope, depth: usize) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(|v| eval_depth(v, scope, depth)).collect()),
        other => eval_depth(other, scope, depth),
    }
}

/// Text shown for a value: `null` → empty, strings as-is, numbers and booleans as written,
/// objects and arrays as JSON.
pub fn display(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            // Whole floats (e.g. from arithmetic) read as integers: 1.0 → "1".
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", f as i64),
            _ => n.to_string(),
        },
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

pub fn eval_string(value: &Value, scope: &Scope) -> String {
    display(&eval(value, scope))
}

pub fn eval_bool(value: &Value, scope: &Scope) -> bool {
    truthy(&eval(value, scope))
}

pub fn eval_number(value: &Value, scope: &Scope) -> Option<f64> {
    number(&eval(value, scope))
}

/// A value as a `DynamicBoolean` (protocol, "Any value → boolean"): booleans as-is, validation
/// results by `valid`, the strings "true"/"false" in any case, numbers other than 0; everything
/// else (other strings, null, other objects and arrays) is false.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::Object(map) => map.get("valid").and_then(Value::as_bool).unwrap_or(false),
        Value::String(s) => s.eq_ignore_ascii_case("true"),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::Null | Value::Array(_) => false,
    }
}

pub fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Resolves every value of an action `context` object.
pub fn eval_object(map: &Map<String, Value>, scope: &Scope) -> Map<String, Value> {
    map.iter().map(|(k, v)| (k.clone(), eval(v, scope))).collect()
}

/// Result of a component's `@checks`: the first failing rule, if any.
pub fn first_failed_check(checks: &Value, scope: &Scope) -> Option<String> {
    let rules = checks.as_array()?;
    for rule in rules {
        let Some(condition) = rule.get("condition") else { continue };
        let block = BlockCell::default();
        let result = eval(condition, &scope.blocking(&block));
        match block.get() {
            // A rule waiting on the agent is not failing (yet).
            Block::Pending => continue,
            Block::Failed => {
                let message = rule.get("message").and_then(Value::as_str).unwrap_or("Invalid value");
                return Some(message.to_string());
            }
            Block::None => {}
        }
        if !truthy(&result) {
            // The agent's message for the rule wins; the function's own message is the fallback.
            let message = rule
                .get("message")
                .and_then(Value::as_str)
                .or_else(|| result.get("message").and_then(Value::as_str))
                .unwrap_or("Invalid value");
            return Some(message.to_string());
        }
    }
    None
}
