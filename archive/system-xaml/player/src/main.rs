//! Plays A2UI agent→renderer messages through the system XAML backend's public WinRT API.
//!
//! ```text
//! a2ui-uwp-player <file> [--delay <ms>]
//! ```
//! `<file>` is a spec example (`{"messages": [...]}`), a JSON array of messages, or JSON Lines.
//! Each surface opens in its own window. Renderer→agent messages are printed to stdout.
//! With `--delay`, messages are sent from a background thread, one every `<ms>` milliseconds.

mod uwp {
    use a2ui_uwp as backend;
    use uwp_bindings as bindings;
    use uwp_bindings::A2ui::Uwp as api;
    const NAMESPACE: &str = "A2ui.Uwp";
    include!("play.rs");
}

fn main() -> windows_core::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|a| !a.starts_with("--") && a.parse::<u64>().is_err()) else {
        eprintln!("usage: a2ui-uwp-player <file> [--delay <ms>]");
        std::process::exit(2);
    };
    let delay = args.iter().position(|a| a == "--delay").and_then(|i| args.get(i + 1)).and_then(|ms| ms.parse().ok()).unwrap_or(0);
    uwp::play(load_messages(path), delay)
}

fn load_messages(path: &str) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(serde_json::Value::Object(map)) if map.contains_key("messages") => {
            map["messages"].as_array().unwrap().iter().map(|m| m.to_string()).collect()
        }
        Ok(serde_json::Value::Array(items)) => items.iter().map(|m| m.to_string()).collect(),
        Ok(single) => vec![single.to_string()],
        Err(_) => text.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect(),
    }
}
