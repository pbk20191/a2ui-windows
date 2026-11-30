//! Golden files for the C# implementation (`dotnet/A2ui.WinUI.Managed`): for every spec example
//! and player sample (and the hostile inputs of `testdata/hostile`), what the Rust core sends to the agent and keeps, in normal and strict mode,
//! after each message and after a fixed script of user interactions. The C# tests run the same
//! script (`GoldenTests.cs`) and compare JSON values.
//!
//! ```text
//! cargo run -p golden-dump            # writes testdata/golden
//! cargo run -p golden-dump -- --check # fails when testdata/golden is out of date
//! ```
//!
//! Volatile or implementation-specific text is left out: action timestamps, and the `message` of
//! errors (codes, paths and ids are kept).

use std::path::{Path, PathBuf};

use a2ui_core::pointer;
use a2ui_core::{ActionEffect, Document};
use serde_json::{json, Map, Value};

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = root.join("testdata/golden");
    let mut inputs: Vec<PathBuf> = Vec::new();
    for dir in ["spec/a2ui-1.0/examples", "tools/a2ui-player/samples", "testdata/hostile"] {
        let mut files: Vec<PathBuf> = std::fs::read_dir(root.join(dir)).unwrap().map(|e| e.unwrap().path()).collect();
        files.sort();
        inputs.extend(files.into_iter().filter(|p| p.extension().is_some_and(|e| e == "json")));
    }
    let mut stale = Vec::new();
    for input in &inputs {
        let example: Value = serde_json::from_str(&std::fs::read_to_string(input).unwrap()).unwrap();
        let golden = json!({ "normal": run(&example, false), "strict": run(&example, true) });
        let name = input.file_name().unwrap().to_string_lossy().to_string();
        let path = out.join(&name);
        let text = serde_json::to_string_pretty(&golden).unwrap() + "\n";
        if check {
            // Compared as text (line endings aside): the hostile inputs nest deeper than serde_json
            // reads back by default.
            let current = std::fs::read_to_string(&path).ok().map(|t| t.replace("\r\n", "\n"));
            if current.as_deref() != Some(text.as_str()) {
                stale.push(name);
            }
        } else {
            std::fs::create_dir_all(&out).unwrap();
            std::fs::write(&path, text).unwrap();
        }
    }
    if check {
        if !stale.is_empty() {
            eprintln!("golden files out of date (run cargo run -p golden-dump): {}", stale.join(", "));
            std::process::exit(1);
        }
        println!("golden files up to date ({} files)", inputs.len());
    } else {
        println!("wrote {} golden files to {}", inputs.len(), out.display());
    }
}

/// The script: catalogs, messages, then one activation per component with an action and one
/// write per input bound to the data model, in surface order and component id order.
fn run(example: &Value, strict: bool) -> Value {
    let mut document = Document::new();
    document.set_strict(strict);
    let mut catalogs = Vec::new();
    for catalog in example.get("catalogs").and_then(Value::as_array).into_iter().flatten() {
        catalogs.push(Value::Bool(document.add_catalog(catalog.clone()).is_ok()));
    }
    // `rawMessages`: message text as the agent sent it (malformed or hostile input included).
    let texts: Vec<String> = match example.get("rawMessages").and_then(Value::as_array) {
        Some(raw) => raw.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        None => example.get("messages").and_then(Value::as_array).into_iter().flatten().map(|m| m.to_string()).collect(),
    };
    let mut messages = Vec::new();
    for text in &texts {
        let sent = match document.apply_json(text) {
            Ok(outcome) => outcome.outbound,
            Err(e) => vec![e.envelope],
        };
        messages.push(envelopes(&sent));
    }
    let mut interactions = Vec::new();
    for surface_id in document.surface_ids().to_vec() {
        let mut ids: Vec<String> = document.surface(&surface_id).unwrap().components.keys().cloned().collect();
        ids.sort();
        for id in ids {
            let component = document.surface(&surface_id).unwrap().component(&id).unwrap().clone();
            if component.prop("action").is_some() {
                let effect = match document.activate(&surface_id, &id, "", None) {
                    ActionEffect::Send(sent) => json!({ "send": envelopes(&sent) }),
                    ActionEffect::OpenUrl(url) => json!({ "openUrl": url }),
                    ActionEffect::None => json!("none"),
                };
                interactions.push(json!({ "activate": format!("{surface_id}/{id}"), "effect": effect }));
            }
            let bound = component.prop("value").and_then(|v| v.get("@path")).and_then(Value::as_str).map(|p| pointer::resolve("", p));
            if let (Some(path), Some(value)) = (bound, input_value(&component.kind)) {
                let outcome = document.write(&surface_id, &path, value);
                interactions.push(json!({ "write": format!("{surface_id}/{id}"), "sent": envelopes(&outcome.outbound), "changes": outcome.changes.len() }));
            }
        }
    }
    let mut data_models = Map::new();
    for id in document.surface_ids() {
        data_models.insert(id.clone(), document.data_model(id).cloned().unwrap_or(Value::Null));
    }
    json!({
        "catalogs": catalogs,
        "messages": messages,
        "interactions": interactions,
        "dataModels": data_models,
        "rendererDataModel": document.renderer_data_model(),
        "capabilities": document.capabilities(),
        "agentCalls": envelopes(&document.take_agent_calls()),
    })
}

/// The value the script writes into an input of this type.
fn input_value(kind: &str) -> Option<Value> {
    match kind {
        "TextField" => Some(json!("x")),
        "CheckBox" => Some(json!(true)),
        "Slider" => Some(json!(1)),
        "ChoicePicker" => Some(json!(["x"])),
        "DateTimeInput" => Some(json!("2026-01-02")),
        _ => None,
    }
}

/// Envelopes as JSON values, without action timestamps and error messages.
fn envelopes(sent: &[String]) -> Value {
    Value::Array(
        sent.iter()
            .map(|m| {
                let mut value: Value = serde_json::from_str(m).unwrap();
                if let Some(action) = value.get_mut("action").and_then(Value::as_object_mut) {
                    action.remove("timestamp");
                }
                if let Some(error) = value.get_mut("error").and_then(Value::as_object_mut) {
                    error.remove("message");
                }
                value
            })
            .collect(),
    )
}
