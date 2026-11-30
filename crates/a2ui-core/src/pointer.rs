//! JSON Pointer (RFC 6901) access to the data model, plus A2UI path resolution.
//!
//! Rules from the A2UI conformance suites (`data_model`, `data_model_pointers`, `data_deletion`):
//! empty segments collapse (`//a//b/` is `/a/b`); an array index is a decimal without leading
//! zeros and at most `MAX_INDEX`; `__proto__`, `constructor` and `prototype` are forbidden
//! segments; writing through a string, number or boolean fails; deleting an array element sets
//! it to `null` (indices stay stable) and deleting an absent path changes nothing.

use serde_json::{Map, Value};

/// The highest array index a path may name, so a write such as `/items/999999999` cannot make
/// the renderer allocate a huge array.
pub const MAX_INDEX: usize = 10_000;
const FORBIDDEN: [&str; 3] = ["__proto__", "constructor", "prototype"];

/// A write the data model refuses (reported to the agent as `DATA_ERROR`).
#[derive(Debug, PartialEq)]
pub struct DataError(pub String);

/// Splits a pointer into unescaped reference tokens. `""` and `"/"` both mean the whole document.
pub fn tokens(pointer: &str) -> Vec<String> {
    pointer.split('/').filter(|t| !t.is_empty()).map(|t| t.replace("~1", "/").replace("~0", "~")).collect()
}

/// Joins a binding path with the current scope: absolute paths (leading `/`) ignore the scope,
/// relative paths are appended to it, and `.` (or an empty path) is the scope itself.
pub fn resolve(scope: &str, path: &str) -> String {
    if path.starts_with('/') {
        return path.to_string();
    }
    let base = scope.trim_end_matches('/');
    if path.is_empty() || path == "." {
        if base.is_empty() { "/".to_string() } else { base.to_string() }
    } else {
        format!("{base}/{path}")
    }
}

fn numeric(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit())
}

/// An array index token: digits without leading zeros, at most `MAX_INDEX`.
fn array_index(token: &str) -> Result<usize, DataError> {
    if !numeric(token) || (token.len() > 1 && token.starts_with('0')) {
        return Err(DataError(format!("non-numeric segment '{token}' for a list")));
    }
    token
        .parse()
        .ok()
        .filter(|&i| i <= MAX_INDEX)
        .ok_or_else(|| DataError(format!("list index {token} exceeds the maximum of {MAX_INDEX}")))
}

pub fn get<'a>(root: &'a Value, pointer: &str) -> Option<&'a Value> {
    let mut current = root;
    for token in tokens(pointer) {
        if FORBIDDEN.contains(&token.as_str()) {
            return None;
        }
        current = match current {
            Value::Object(map) => map.get(&token)?,
            Value::Array(items) => items.get(array_index(&token).ok()?)?,
            _ => return None,
        };
    }
    Some(current)
}

/// Writes `value` at `pointer` (A2UI `updateDataModel` semantics): missing containers are
/// created, an array when the token into them is numeric, otherwise an object, and a `null`
/// placeholder on the way is replaced the same way. Writing `null` deletes. Returns whether the
/// model changed; on an error it is left unchanged.
pub fn set(root: &mut Value, pointer: &str, value: Value) -> Result<bool, DataError> {
    let tokens = tokens(pointer);
    if let Some(token) = tokens.iter().find(|t| FORBIDDEN.contains(&t.as_str())) {
        return Err(DataError(format!("Forbidden path segment: {token}")));
    }
    if value.is_null() {
        return Ok(remove(root, &tokens));
    }
    let Some((last, parents)) = tokens.split_last() else {
        let changed = *root != value;
        *root = value;
        return Ok(changed);
    };
    check_write(root, &tokens, pointer)?;
    let mut current = root;
    for (i, token) in parents.iter().enumerate() {
        let next_is_index = numeric(tokens[i + 1].as_str());
        if current.is_null() {
            *current = container(numeric(token));
        }
        current = match current {
            Value::Object(map) => {
                let slot = map.entry(token.clone()).or_insert(Value::Null);
                if slot.is_null() {
                    *slot = container(next_is_index);
                }
                slot
            }
            Value::Array(items) => {
                let i = array_index(token)?;
                if i >= items.len() {
                    items.resize(i + 1, Value::Null);
                }
                if items[i].is_null() {
                    items[i] = container(next_is_index);
                }
                &mut items[i]
            }
            _ => return Err(cannot_set(pointer)),
        };
    }
    if current.is_null() {
        *current = container(numeric(last));
    }
    match current {
        Value::Object(map) => Ok(map.insert(last.clone(), value.clone()).as_ref() != Some(&value)),
        Value::Array(items) => {
            let i = array_index(last)?;
            if i >= items.len() {
                items.resize(i + 1, Value::Null);
            }
            let changed = items[i] != value;
            items[i] = value;
            Ok(changed)
        }
        _ => Err(cannot_set(pointer)),
    }
}

/// The checks `set` makes on its way down, made first without changing anything, so a failing
/// write leaves no half-created containers behind.
fn check_write(root: &Value, tokens: &[String], pointer: &str) -> Result<(), DataError> {
    let mut current = Some(root);
    for token in tokens {
        current = match current {
            Some(Value::Object(map)) => map.get(token),
            Some(Value::Array(items)) => items.get(array_index(token)?),
            // Created by the write: an array when this token is numeric.
            Some(Value::Null) | None => {
                if numeric(token) {
                    array_index(token)?;
                }
                None
            }
            Some(_) => return Err(cannot_set(pointer)),
        };
    }
    Ok(())
}

/// Deletes the value at `tokens`: an object key is removed, an array element becomes `null`.
fn remove(root: &mut Value, tokens: &[String]) -> bool {
    let Some((last, parents)) = tokens.split_last() else {
        let empty = Value::Object(Map::new());
        let changed = *root != empty;
        *root = empty;
        return changed;
    };
    let mut current = root;
    for token in parents {
        current = match current {
            Value::Object(map) => match map.get_mut(token) {
                Some(next) => next,
                None => return false,
            },
            Value::Array(items) => match array_index(token).ok().and_then(|i| items.get_mut(i)) {
                Some(next) => next,
                None => return false,
            },
            _ => return false,
        };
    }
    match current {
        Value::Object(map) => map.shift_remove(last).is_some(),
        Value::Array(items) => match array_index(last).ok().and_then(|i| items.get_mut(i)) {
            Some(slot) if !slot.is_null() => {
                *slot = Value::Null;
                true
            }
            _ => false,
        },
        _ => false,
    }
}

fn container(array: bool) -> Value {
    if array { Value::Array(Vec::new()) } else { Value::Object(Map::new()) }
}

fn cannot_set(pointer: &str) -> DataError {
    DataError(format!("Cannot set path {pointer}: a value on the way is not an object or a list"))
}

/// True when a change at `changed` can affect a binding that reads `read`: one is a prefix of the
/// other (token-wise).
pub fn overlaps(changed: &str, read: &str) -> bool {
    let a = tokens(changed);
    let b = tokens(read);
    a.iter().zip(b.iter()).all(|(x, y)| x == y)
}
