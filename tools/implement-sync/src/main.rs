//! Regenerates `crates/a2ui-implement/src` (`lib.rs`, `gen.rs`, `tests.rs`) from the windows-implement
//! crate in the dependency graph plus the a2ui changes in `crates/a2ui-implement/dotnet.rules`.
//!
//! ```text
//! cargo run -p implement-sync            # write the files
//! cargo run -p implement-sync -- --check # fail if they differ from what the rules produce
//! ```
//!
//! Run it after updating windows-rs. A rule whose text no longer occurs exactly once in the new
//! upstream source fails with its file and first line; fix the rule, not the generated file.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const RULES: &str = "crates/a2ui-implement/dotnet.rules";
const TARGET: &str = "crates/a2ui-implement/src";

fn main() -> ExitCode {
    let check = std::env::args().any(|a| a == "--check");
    match run(check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("implement-sync: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(check: bool) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let upstream = upstream_dir(&root)?;
    let rules = parse_rules(&read(&root.join(RULES))?)?;
    let mut stale = Vec::new();
    for file in ["lib.rs", "gen.rs", "tests.rs"] {
        let mut text = read(&upstream.join("src").join(file))?;
        for rule in rules.iter().filter(|r| r.file == file) {
            match text.matches(&rule.find).count() {
                1 => text = text.replacen(&rule.find, &rule.replace, 1),
                n => {
                    let first = rule.find.lines().next().unwrap_or_default();
                    return Err(format!("rule in {file} starting `{first}` matches {n} times (needs exactly 1) in {}", upstream.display()));
                }
            }
        }
        let path = root.join(TARGET).join(file);
        if check {
            if read(&path).ok().as_deref() != Some(text.as_str()) {
                stale.push(file);
            }
        } else {
            std::fs::write(&path, text).map_err(|e| format!("write {}: {e}", path.display()))?;
        }
    }
    if !stale.is_empty() {
        return Err(format!("out of date: {} (run `cargo run -p implement-sync`)", stale.join(", ")));
    }
    println!("implement-sync: {} from {}", if check { "up to date" } else { "regenerated" }, upstream.display());
    Ok(())
}

/// The source directory of the windows-implement package the workspace resolves.
fn upstream_dir(root: &Path) -> Result<PathBuf, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata output: {e}"))?;
    let found: Vec<&serde_json::Value> = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["name"] == "windows-implement")
        .collect();
    match found.as_slice() {
        [package] => {
            let manifest = package["manifest_path"].as_str().ok_or("windows-implement has no manifest path")?;
            Ok(Path::new(manifest).parent().ok_or("bad manifest path")?.to_path_buf())
        }
        [] => Err("windows-implement is not in the dependency graph".into()),
        many => Err(format!(
            "several windows-implement versions in the graph: {}",
            many.iter().map(|p| p["version"].to_string()).collect::<Vec<_>>().join(", ")
        )),
    }
}

struct Rule {
    file: String,
    find: String,
    replace: String,
}

/// `@@ <file>` then `<<<<` find `====` replace `>>>>`; `#` lines outside blocks are comments.
fn parse_rules(text: &str) -> Result<Vec<Rule>, String> {
    let mut rules = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some(file) = line.strip_prefix("@@ ") else { continue };
        if lines.next() != Some("<<<<") {
            return Err(format!("rule for {file}: expected `<<<<`"));
        }
        let mut find = Vec::new();
        let mut replace = Vec::new();
        let mut in_replace = false;
        loop {
            match lines.next() {
                Some("====") if !in_replace => in_replace = true,
                Some(">>>>") if in_replace => break,
                Some(l) if in_replace => replace.push(l),
                Some(l) => find.push(l),
                None => return Err(format!("rule for {file}: unterminated")),
            }
        }
        rules.push(Rule { file: file.to_string(), find: find.join("\n"), replace: replace.join("\n") });
    }
    Ok(rules)
}

/// Reads a text file with `\n` line endings (the registry copy may have `\r\n`).
fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map(|t| t.replace("\r\n", "\n")).map_err(|e| format!("read {}: {e}", path.display()))
}
