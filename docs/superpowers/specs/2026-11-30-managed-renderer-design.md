# A2ui.WinUI in C# (managed renderer) — design

Status: design, 2026-11-30.

## Intent

.NET apps should be able to use a2ui with nothing native of ours: one NuGet package that works
under JIT and NativeAOT, on any CPU, with no CRT, static-library, COM-identity or IL-backend
concerns. Those concerns all come from attaching native Rust code to a .NET app (see the research
summary at the end). A C# implementation removes them for .NET apps.

The Rust implementation stays. It serves native hosts (C++/WinRT, Rust, Win32) and .NET apps that
prefer it. The two implementations live side by side in this repository.

## Goals

- A C# implementation of the renderer with **the same public API** as the Rust one (the classes
  in `crates/a2ui-winui/idl/A2ui.WinUI.idl`): same namespace (`A2ui.WinUI`), class names, members,
  event signatures and documented behaviour. A C# app switches between the two by changing its
  package reference, with no code changes.
- **The same behaviour**: for the same messages, the same rendered result, the same
  renderer→agent messages (actions, errors with the same codes and paths), the same data models.
- Proven parity: the same fixtures run against both implementations in tests and CI.
- JIT and NativeAOT (trim-clean, `IsAotCompatible`), x64 and ARM64 (AnyCPU IL).
- Later (step C): C#-friendly convenience APIs layered on top (e.g. `JsonNode` overloads), added
  as extension methods or additional members, never changing the shared API.

## Non-goals

- No change to the Rust implementation's API or behaviour for this work (bugs found by the
  parity tests are fixed where they are, in either implementation).
- No NuGet publishing (on hold); the package is built and uploaded as a CI artifact like the Rust
  one.
- No CsWinRT 3.0 work, no IL (rustc_codegen_clr) path work; the IL path stays frozen as an
  experiment.
- Not a port of Shiny or any other A2UI library.

## Anti-goals

- **Silent divergence.** Two implementations whose behaviour drifts apart without a failing test
  would be worse than one implementation. Every behaviour the parity suite can observe must be
  covered by it.
- A C# API that is "almost" the Rust one: a member that exists in one and not the other, or that
  behaves differently, breaks the swap promise.

## Constraints

- Windows only. WinUI 3 / Windows App SDK 2.7.0 (the version the Rust implementation pins).
- .NET 10 (LTS). Target framework `net10.0-windows10.0.19041.0`, minimum platform 10.0.17763.0
  (same as the C# spike).
- CsWinRT 2.x (what Windows App SDK 2.7 uses).
- No native code of ours in the package. System.Text.Json for JSON. Third-party packages only if
  needed and AOT-clean; prefer none.
- English code comments and docs. Tests minimal but sufficient for parity.

## Approaches considered

1. **Port our Rust core (`a2ui-core`) to C#** — chosen. Same error codes, validation strictness and
   threading model from the start; the Rust conformance fixtures and spec examples are shared
   directly; no external dependency. Costs the most writing (~4k lines of C#).
2. Build on Shiny's engine (`Shiny.Controls.AgentUI.Shared`, MIT). Fastest, but different
   behaviour (UI-thread-only host, different validation/errors, different custom-component model,
   an AG-UI dependency, one maintainer); an adapter would have to close gaps of unknown size.
3. Vendor Shiny's engine and modify it to match: accumulates the drawbacks of both. Rejected.

The renderer is in every case a port of `crates/a2ui-winui` (view, flex layout, list
virtualization and recycling, media, dates), not Shiny's MAUI renderers, because the rendered
result must match the Rust one. Shiny's code may be read for C# idioms only.

API parity: the user chose "same API (A), then C#-friendly additions (C)".

## What is decided

### Layout

```text
dotnet/A2ui.WinUI.Managed/          the library (package id A2ui.WinUI.Managed, assembly
                                    A2ui.WinUI.Managed.dll, namespace A2ui.WinUI)
  Core/                             port of crates/a2ui-core (no WinUI dependency)
  Rendering/                        port of crates/a2ui-winui
dotnet/A2ui.WinUI.Managed.Tests/    tests: core conformance + parity fixtures
```

The Core folder has no WinUI references so its tests run without a UI thread. Whether Core is a
separate assembly is left to the builder (one package either way).

### Porting map

| Rust | C# | Notes |
|---|---|---|
| `a2ui-core/protocol.rs`, `document.rs`, `pointer.rs` | Core | messages, surface/document state, JSON Pointer |
| `eval.rs`, `functions.rs` | Core | bindings, `@call` functions, `formatString`, checks |
| `regex_subset.rs` | Core | port the subset and its safety check as is; do not substitute .NET `Regex` semantics |
| `schema.rs` | Core | catalog/strict validation |
| `markdown.rs` | Core | the catalog's Markdown subset |
| `agent.rs` | Core | renderer→agent messages |
| `conformance.rs`, `tests.rs` | Tests | same suites, same fixtures |
| `a2ui-winui/api.rs` | Rendering | public classes |
| `view.rs`, `markup.rs`, `state.rs` | Rendering | component → element mapping, updates |
| `flex.rs`, `index_vector.rs`, `recycling.rs` | Rendering | layout and list virtualization |
| `dates.rs` | Rendering | date formatting; must match Rust output (see risks) |
| `backend.rs` (thread preparation for non-WinUI hosts) | Rendering | Win32 island hosting |
| `tracker.rs`, `dotnet_identity.rs`, `on_thread.rs` | — | not needed in C# |

### Public API

Every type and member in `A2ui.WinUI.idl`: `Renderer` (incl. `IDisposable` for `IClosable`,
`Capabilities`, `Strict`, `AddCatalog`, `ProcessMessage`, `GetDataModel`, `GetSurface`, the four
events), `Surface` (incl. `AttachToWindow`, `SetBounds`, `Detach`), `ClientMessageEventArgs`,
`ComponentRequestedEventArgs`, `SurfaceView` (dependency properties), `XamlMetaDataProvider`,
`Host.PreTranslateMessage`. Events use the projected shapes C# apps see today
(`TypedEventHandler<TSender, TArgs>`), so app code compiles unchanged. Error behaviour mirrors the
Rust implementation as the projection surfaces it (e.g. `AddCatalog` with an invalid catalog
throws `ArgumentException`, the projection of `E_INVALIDARG`).

### Threading

Same model as `docs/design.md` §6: `Renderer` belongs to the UI thread that creates it;
`ProcessMessage` may be called from any thread (parse and validate on the caller, apply on the UI
thread through its `DispatcherQueue`); events are raised on the UI thread. Win32 hosts get the
same thread preparation (`DispatcherQueueController`, a minimal `Application`, `WindowsXamlManager`)
and `AttachToWindow` through `DesktopWindowXamlSource`.

### Parity verification

1. **Core**: the C# tests run the same suites as `a2ui-core/src/conformance.rs` over
   `spec/a2ui-1.0/conformance/*.json`, and replay every `spec/a2ui-1.0/examples` file as
   `a2ui-core/src/tests.rs` does, asserting the same outcomes.
2. **Cross-implementation**: a fixture runner feeds the same message files to both
   implementations' cores and compares the renderer→agent messages and final data models
   (golden files produced by the Rust side, or both run in the same test job).
3. **Element tree (later stage)**: once the C# renderer draws the whole basic catalog, both
   implementations get an element-tree dump (control types and the properties the renderer sets)
   and a CI job compares the dumps for every spec example. Until then, differences in the
   component-to-control mapping are an accepted, known gap (decided 2026-11-30).
4. **App level**: `spikes/cs-app` (the C# app that today uses the Rust package) builds against
   either package; its modes (`--gc`, `--tracker-experiment`, `--media`, `--bench`) must give the
   same result lines. CI runs it for both.

### Calls made while writing this (review them)

- **JSON equality, not text equality.** Outputs (`ClientMessage.Json`, `RendererDataModel`,
  `GetDataModel`, `Properties`, `Capabilities`) must be equal as JSON values; key order and
  whitespace may differ. Numbers compare by value, but an integer must stay an integer (no
  `1` → `1.0` or the reverse) and large integers must not lose precision. The C# writer does not
  escape non-ASCII (`JavaScriptEncoder.UnsafeRelaxedJsonEscaping` or equivalent). Golden and
  cross-implementation comparisons parse both sides and compare values. Reason: agents consume
  the JSON, not its bytes; byte equality would require re-implementing serde_json's writer.
- **`--tracker-experiment` is Rust-specific.** It probes the Rust renderer's own tracker
  interface (`ITrackerOwner`), which a C# object does not need: XAML tracks managed objects
  through CsWinRT. The C# `Renderer` is a plain class (not a `DependencyObject`). The cs-app run
  for the C# package skips that mode; `--gc`, `--media`, `--bench` and the default run must give
  the same result lines (`--bench` numbers excepted).
- **.NET 10 only.** .NET 8 and 9 both reached end of support in November 2026, so the package
  targets `net10.0-windows10.0.19041.0` only, and `spikes/cs-app` moves to .NET 10 so it builds
  against either package.
- **Regex: port the parser and safety check, match with .NET `Regex`.** As the Rust side rewrites
  the pattern for `fancy-regex`, the C# side rewrites it for `System.Text.RegularExpressions`
  (backtracking engine, which supports the lookaround the dialect needs). Code-point semantics are
  kept by translating `.`, classes and escapes to surrogate-pair-aware forms, and the size limits
  are counted in code points. Tests include astral-plane characters. A custom matcher is not
  written unless these tests show .NET `Regex` cannot match the Rust results.

### Packaging

`tools/pack.ps1`/CI builds `A2ui.WinUI.Managed.<version>.nupkg` beside the Rust package and
uploads it as an artifact. The two packages define the same types, so an app references exactly
one; the package documents this.

## Left to the builder

- Internal structure, file split, and whether Core is a separate assembly.
- Exact golden-file format and how the cross-implementation runner invokes the Rust side
  (a small Rust test binary that dumps outputs is fine).
- Order of work, as long as core conformance comes before rendering.
- Which C#-friendly additions (step C) come first; none are required for the first milestone.

## Risks

- **Date and number formatting.** Rust's `dates.rs` and `formatString` output must match
  .NET `CultureInfo`-based formatting; differences are likely. Parity tests pin the expected
  strings; where .NET's output differs, the C# side formats explicitly rather than relying on
  culture defaults.
- **Regex subset.** Must be a faithful port, including the safety check that rejects patterns.
- **Rendering details** not observable by message-level tests (spacing, flex results). Covered by
  the app-level spike modes and, where feasible, by unit tests of the flex arithmetic ported with
  `flex.rs`'s tests.
- **GC and reference tracking.** C# WinUI objects are managed by the normal CsWinRT/XAML tracker;
  the `--gc` and `--tracker-experiment` modes check the renderer is collected like the Rust one.

## Background (research, 2026-11-30)

- NativeAOT links the static CRT with dynamic UCRT ("hybrid CRT"); the Rust static library's `/MT`
  build already matches it.
- Single-file JIT apps must extract native DLLs (and WinUI 3 apps extract everything); no
  supported zero-extraction path exists for native code.
- CsWinRT recommends component authors ship prebuilt projections; CsWinRT 3.0 (preview) changes
  that model and is not binary compatible with 2.x.
- Rust→WASM→IL (WACS) can carry only the core, not the WinUI renderer.
