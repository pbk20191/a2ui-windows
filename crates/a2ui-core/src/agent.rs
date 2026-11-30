//! Agent function calls (protocol, "`callAgentFunction`", "Function Location Resolution &
//! Fallback Routing"): a function the renderer does not implement is sent to the agent, and the
//! evaluation waits for the `agentFunctionResponse`.
//!
//! Evaluation stays synchronous. A routed call evaluates to `null` and marks the evaluation
//! pending; when the answer arrives the surface is evaluated again and the call now reads its
//! answer:
//!
//! - Reactive evaluations (bindings, checks) share one request per identical call (same catalog,
//!   function and arguments, compared with sorted keys) and keep the settled answer for the
//!   surface. A call the agent failed is not sent again until its arguments change.
//! - An action's `functionCall` sends a new request every time.
//! - An event action resolves its context entries in order: it sends the first call it meets,
//!   waits for the answer, then continues, and is dispatched once every entry has a value.

use std::cell::Cell;
use std::collections::HashMap;

use serde_json::{json, Map, Value};

use crate::protocol::VERSION;

/// What stops an evaluation from producing its value: an agent call still waiting for its
/// answer, or one that failed. An enclosing function does not run with such an argument.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Block {
    #[default]
    None,
    Pending,
    Failed,
}

/// Where the block state of one evaluation is kept.
pub type BlockCell = Cell<Block>;

enum Entry {
    Pending,
    Settled(Value),
    Failed,
}

enum Owner {
    /// A reactive call, by cache key.
    Reactive(String),
    /// An action's `functionCall`: its answer is not used.
    Fire,
    /// A call made while resolving a pending event action, by action id and cache key.
    Action(u64, String),
}

/// An event action waiting for agent calls in its context or `userMessage`.
pub struct PendingAction {
    pub component_id: String,
    pub base: String,
    pub index: Option<usize>,
    pub event: Value,
    /// Answers of this action's own calls (actions never use the reactive cache).
    answers: HashMap<String, Option<Value>>,
}

/// The agent calls of one surface.
pub struct AgentCalls {
    surface_id: String,
    next_call: u64,
    next_action: u64,
    cache: HashMap<String, Entry>,
    owners: HashMap<String, Owner>,
    actions: HashMap<u64, PendingAction>,
    /// `callAgentFunction` envelopes not yet sent.
    outbound: Vec<String>,
}

/// The most settled answers a surface keeps; beyond it, settled entries are dropped.
const MAX_CACHE: usize = 512;

impl AgentCalls {
    pub fn new(surface_id: &str) -> Self {
        Self {
            surface_id: surface_id.to_string(),
            next_call: 0,
            next_action: 0,
            cache: HashMap::new(),
            owners: HashMap::new(),
            actions: HashMap::new(),
            outbound: Vec::new(),
        }
    }

    /// The `callAgentFunction` envelopes queued since the last call.
    pub fn take_outbound(&mut self) -> Vec<String> {
        std::mem::take(&mut self.outbound)
    }

    fn send(&mut self, call_function: Value, owner: Owner) {
        self.next_call += 1;
        let id = format!("{}:call-{}", self.surface_id, self.next_call);
        self.outbound.push(
            json!({
                "version": VERSION,
                "callAgentFunction": { "surfaceId": self.surface_id, "functionCallId": id, "callFunction": call_function },
            })
            .to_string(),
        );
        self.owners.insert(id, owner);
    }

    /// A reactive call: its settled value, or `None` (pending or failed, as `block` says) after
    /// sending the request if there is none yet. A failed call is sent again for a `fresh`
    /// binding only.
    pub(crate) fn reactive(&mut self, call_function: Value, fresh: bool, block: &mut Block) -> Option<Value> {
        let key = canonical(&call_function);
        match self.cache.get(&key) {
            Some(Entry::Settled(value)) => return Some(value.clone()),
            Some(Entry::Pending) => *block = Block::Pending,
            Some(Entry::Failed) if !fresh => *block = Block::Failed,
            Some(Entry::Failed) | None => {
                if self.cache.len() >= MAX_CACHE {
                    self.cache.retain(|_, e| matches!(e, Entry::Pending));
                }
                self.cache.insert(key.clone(), Entry::Pending);
                self.send(call_function, Owner::Reactive(key));
                *block = Block::Pending;
            }
        }
        None
    }

    /// An action's `functionCall`: always a new request.
    pub(crate) fn fire(&mut self, call_function: Value) {
        self.send(call_function, Owner::Fire);
    }

    /// A call while resolving event action `action`: its answer when it has one, else a request
    /// (sent once) and `None`.
    pub(crate) fn for_action(&mut self, action: u64, call_function: Value, block: &mut Block) -> Option<Value> {
        let key = canonical(&call_function);
        let pending = self.actions.get(&action)?;
        match pending.answers.get(&key) {
            Some(Some(value)) => return Some(value.clone()),
            Some(None) => *block = Block::Pending,
            None => {
                self.actions.get_mut(&action).unwrap().answers.insert(key.clone(), None);
                self.send(call_function, Owner::Action(action, key));
                *block = Block::Pending;
            }
        }
        None
    }

    pub fn start_action(&mut self, component_id: &str, base: &str, index: Option<usize>, event: Value) -> u64 {
        self.next_action += 1;
        let action = PendingAction {
            component_id: component_id.to_string(),
            base: base.to_string(),
            index,
            event,
            answers: HashMap::new(),
        };
        self.actions.insert(self.next_action, action);
        self.next_action
    }

    pub fn action(&self, id: u64) -> Option<&PendingAction> {
        self.actions.get(&id)
    }

    pub fn finish_action(&mut self, id: u64) {
        self.actions.remove(&id);
    }

    /// Applies an `agentFunctionResponse` if `call_id` is one of this surface's calls.
    pub(crate) fn settle(&mut self, call_id: &str, result: Result<Value, ()>) -> Option<Settled> {
        let owner = self.owners.remove(call_id)?;
        Some(match owner {
            Owner::Reactive(key) => {
                if self.cache.contains_key(&key) {
                    self.cache.insert(key, result.map_or(Entry::Failed, Entry::Settled));
                }
                Settled::Reactive
            }
            Owner::Fire => Settled::Fire,
            Owner::Action(action, key) => match result {
                Ok(value) => {
                    if let Some(pending) = self.actions.get_mut(&action) {
                        pending.answers.insert(key, Some(value));
                    }
                    Settled::Action(action)
                }
                // The action stops at its first failure and is not dispatched.
                Err(()) => {
                    self.actions.remove(&action);
                    Settled::Fire
                }
            },
        })
    }

    /// Drops the pending calls (no error is reported); their reactive bindings send them again
    /// when evaluated. Answers already settled stay.
    pub fn cancel(&mut self) {
        self.cache.retain(|_, entry| !matches!(entry, Entry::Pending));
        self.owners.clear();
        self.actions.clear();
    }
}

/// What a settled response asks the document to do next.
pub(crate) enum Settled {
    /// Evaluate the surface again.
    Reactive,
    /// Nothing (an action's `functionCall`).
    Fire,
    /// Continue resolving this event action.
    Action(u64),
}

/// The `callFunction` object sent to the agent.
pub(crate) fn call_function(name: &str, catalog: &str, args: &Map<String, Value>) -> Value {
    json!({ "@call": name, "catalogId": catalog, "args": args })
}

/// JSON with object keys sorted (at every level), so equal calls get equal cache keys whatever
/// the order of their arguments. Written with an explicit stack.
pub(crate) fn canonical(value: &Value) -> String {
    enum Item<'a> {
        Value(&'a Value),
        Text(String),
    }
    let mut out = String::new();
    let mut stack = vec![Item::Value(value)];
    while let Some(item) = stack.pop() {
        match item {
            Item::Text(text) => out.push_str(&text),
            Item::Value(Value::Object(map)) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                stack.push(Item::Text("}".into()));
                for (i, key) in keys.iter().enumerate().rev() {
                    stack.push(Item::Value(&map[key.as_str()]));
                    let separator = if i == 0 { "" } else { "," };
                    stack.push(Item::Text(format!("{separator}{}:", Value::String((*key).clone()))));
                }
                out.push('{');
            }
            Item::Value(Value::Array(items)) => {
                stack.push(Item::Text("]".into()));
                for (i, item) in items.iter().enumerate().rev() {
                    stack.push(Item::Value(item));
                    if i > 0 {
                        stack.push(Item::Text(",".into()));
                    }
                }
                out.push('[');
            }
            Item::Value(other) => out.push_str(&other.to_string()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_sorts_keys_at_every_level() {
        let a = json!({ "b": [1, { "y": 2, "x": 1 }], "a": "s" });
        let b = json!({ "a": "s", "b": [1, { "x": 1, "y": 2 }] });
        assert_eq!(canonical(&a), canonical(&b));
        assert_eq!(canonical(&a), r#"{"a":"s","b":[1,{"x":1,"y":2}]}"#);
    }
}
