//! Plays A2UI agent→renderer messages through the renderer's public WinRT API.
//!
//! ```text
//! a2ui-player <file> [--delay <ms>] [--strict]
//! ```
//! `<file>` is a spec example (`{"messages": [...]}`, optionally with `"catalogs": [...]` to
//! add before the messages), a JSON array of messages, or JSON Lines. Each surface opens in its
//! own window. Renderer→agent messages are printed to stdout. Components of added catalogs are
//! drawn as their type and properties, with their children below. With `--delay`, messages are
//! sent from a background thread, one every `<ms>` milliseconds; `--strict` turns on strict
//! validation.

mod winui {
    use a2ui_winui as backend;
    use winui_bindings as bindings;
    use winui_bindings::A2ui::WinUI as api;
    const NAMESPACE: &str = "A2ui.WinUI";
    include!("play.rs");
}

fn main() -> windows_core::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|a| !a.starts_with("--") && a.parse::<u64>().is_err()) else {
        eprintln!("usage: a2ui-player <file> [--delay <ms>] [--strict]");
        std::process::exit(2);
    };
    let delay = args.iter().position(|a| a == "--delay").and_then(|i| args.get(i + 1)).and_then(|ms| ms.parse().ok()).unwrap_or(0);
    let strict = args.iter().any(|a| a == "--strict");
    let (catalogs, messages) = load(path);
    winui::play(catalogs, messages, delay, strict)
}

/// The catalogs to add and the messages of a file.
fn load(path: &str) -> (Vec<String>, Vec<String>) {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let strings = |items: &serde_json::Value| -> Vec<String> {
        items.as_array().into_iter().flatten().map(|m| m.to_string()).collect()
    };
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(serde_json::Value::Object(map)) if map.contains_key("messages") => (strings(map.get("catalogs").unwrap_or(&serde_json::Value::Null)), strings(&map["messages"])),
        Ok(items @ serde_json::Value::Array(_)) => (Vec::new(), strings(&items)),
        Ok(single) => (Vec::new(), vec![single.to_string()]),
        Err(_) => (Vec::new(), text.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect()),
    }
}

