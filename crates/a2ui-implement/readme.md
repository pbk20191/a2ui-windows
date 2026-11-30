# a2ui-implement

a2ui's `#[implement]` for the classes XAML composes.

- **Native targets:** `#[a2ui_implement::implement(...)]` expands to windows-core's own
  `#[implement]`; nothing here is used.
- **`target_env = "dotnet"`** (a2ui compiled to IL): it expands to `implement_dotnet`, which is
  windows-implement plus the changes that give a composed object a .NET COM identity. See
  `docs/superpowers/specs/2026-11-30-dotnet-il-identity-design.md`.

## What is ours

`src/lib.rs`, `src/gen.rs` and `src/tests.rs` are **generated**. They are windows-implement
([microsoft/windows-rs](https://github.com/microsoft/windows-rs), MIT OR Apache-2.0, see the licence
files), as resolved in `Cargo.lock`, with the edits in `dotnet.rules` applied (each marked
`// A2UI DOTNET`). `src/dotnet_tests.rs` is ours.

```text
cargo run -p implement-sync             # regenerate src/ (after updating windows-rs)
cargo run -p implement-sync -- --check  # verify src/ matches upstream + dotnet.rules
```

To change the generated code, edit `dotnet.rules` and regenerate. A rule whose text no longer
occurs exactly once in a new upstream version is reported by file and first line.
