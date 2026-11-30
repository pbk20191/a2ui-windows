# A2ui.WinUI in C# (managed renderer) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A pure C# implementation of the `A2ui.WinUI` renderer, API- and behaviour-compatible with the Rust one, packaged as `A2ui.WinUI.Managed`.

**Architecture:** `dotnet/A2ui.WinUI.Managed` holds a `Core/` port of `crates/a2ui-core` (no WinUI references) and a `Rendering/` port of `crates/a2ui-winui`, exposing exactly the types of `crates/a2ui-winui/idl/A2ui.WinUI.idl`. Parity is proven by sharing the Rust conformance fixtures, by golden files the Rust side generates, and by running `spikes/cs-app` against both packages.

**Tech Stack:** C# / .NET 10, WinUI 3 (Windows App SDK 2.7.0), CsWinRT 2.x, System.Text.Json, xUnit (v2, from the local NuGet cache); Rust (existing) for golden generation.

**Spec:** `docs/superpowers/specs/2026-11-30-managed-renderer-design.md`

## Global Constraints

- Windows only; Windows App SDK `2.7.0`; TFM `net10.0-windows10.0.19041.0`, `TargetPlatformMinVersion` `10.0.17763.0`.
- Namespace `A2ui.WinUI`; package id `A2ui.WinUI.Managed`; assembly `A2ui.WinUI.Managed.dll`.
- Public API = every type and member of `crates/a2ui-winui/idl/A2ui.WinUI.idl`, nothing missing, nothing extra in that namespace (C# conveniences come later, as extension methods in `A2ui.WinUI.Extensions`).
- `IsAotCompatible=true`, `IsTrimmable=true`, trim/AOT warnings are errors. No native code of ours; no third-party runtime packages.
- JSON outputs must equal the Rust outputs **as JSON values** (key order and whitespace free; integers stay integers; no precision loss on large integers; non-ASCII not escaped).
- Threading as `docs/design.md` §6: `Renderer` belongs to the UI thread that creates it; `ProcessMessage` from any thread; events raised on the UI thread.
- Regex: port the dialect parser and safety check from `regex_subset.rs`; match with `System.Text.RegularExpressions`; limits counted in code points.
- No change to the Rust implementation's behaviour (bug fixes found by parity tests excepted, each with a test on both sides).
- Package restores use only local sources (`$(NUGET_PACKAGES)`, `.deps\nupkg`, `target\nuget`); any package not already cached needs the user's approval (name, source, size) before download.
- English comments and docs; tests minimal but covering parity.

## Review Focus

1. **`ProcessMessage` from a background thread** while the UI thread is applying an earlier message: messages must apply in arrival order, and errors must still be raised as `ClientMessage` on the UI thread. Test: Task 6 `ProcessMessage_from_worker_threads_applies_in_order`.
2. **Numbers in the data model**: `1` vs `1.0`, integers above 2^53, negative zero, NaN text — must round-trip as the Rust side writes them. Test: Task 2 `Data_model_numbers_round_trip_like_rust`.
3. **Astral-plane text** (emoji, CJK extension) in `length`, `regex`, `formatString` and `TextField` input: counts and matches in code points. Test: Task 3 `Regex_and_length_count_code_points`.
4. **Culture-dependent formatting** (`formatDate`, `formatCurrency`, `formatNumber`, plurals) on a non-English machine culture: output must match Rust's, which does not follow the machine culture. Test: Task 3 `Formatting_ignores_machine_culture`.
5. **Surface deleted or renderer disposed while a `SurfaceView` shows it**, then the renderer collected: view empties, no exception, renderer collectable. Test: Task 11 `--gc` mode result line equals the Rust package's.

---

### Task 1: Projects and build

**Files:**
- Create: `dotnet/A2ui.WinUI.Managed/A2ui.WinUI.Managed.csproj`, `dotnet/A2ui.WinUI.Managed.Tests/A2ui.WinUI.Managed.Tests.csproj`, `dotnet/A2ui.WinUI.Managed.slnx`, `dotnet/Directory.Build.props` (shared TFM, nullable, warnings-as-errors, `RestoreSources`).
- Test: `dotnet/A2ui.WinUI.Managed.Tests/SmokeTests.cs`

**Interfaces:**
- Produces: the two projects; the library compiles with `UseWinUI=true`, WinAppSDK 2.7.0 package references, `IsAotCompatible=true`; tests reference the library and xUnit v2 from the cache.

- [ ] **Step 1: Write the failing test** `SmokeTests.Library_assembly_loads`: `Assert.Equal("A2ui.WinUI.Managed", typeof(A2ui.WinUI.Core.Protocol).Assembly.GetName().Name);` (declare an empty `internal static class Protocol` only in Step 3).
- [ ] **Step 2: Run** `dotnet test dotnet/A2ui.WinUI.Managed.slnx` — Expected: build error, `Protocol` not found.
- [ ] **Step 3:** Create the projects and `Core/Protocol.cs` with `public static class Protocol { public const string Version = "1.0"; public const string BasicCatalogId = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"; }` (the Core API is `public` but in namespace `A2ui.WinUI.Core`, which the API-parity test in Task 6 excludes).
- [ ] **Step 4: Run** the same command — Expected: 1 passed; build has no warnings.
- [ ] **Step 5: Commit** `git add dotnet && git commit -m "Managed renderer: projects"`

### Task 2: JSON Pointer, protocol messages, number fidelity

**Files:**
- Create: `Core/Json.cs` (parse/serialize helpers), `Core/Pointer.cs` (port of `pointer.rs`), `Core/Protocol.cs` (port of `protocol.rs`)
- Test: `Tests/PointerTests.cs`, `Tests/ConformanceTests.cs` (fixture loader shared by later tasks)

**Interfaces:**
- Produces:
  - `static class Json { JsonNode? Parse(string); string Write(JsonNode?); bool ValueEquals(JsonNode?, JsonNode?); }` — `Parse` keeps integer vs float distinction (read numbers as `JsonValue` of the raw token; integers fitting `long`/`ulong` stay integral); `Write` uses relaxed escaping; `ValueEquals` compares numbers by value and integral-ness, objects by key set.
  - `static class Pointer { const int MaxIndex = 10_000; IReadOnlyList<string> Tokens(string); string Resolve(string scope, string path); JsonNode? Get(JsonNode root, string pointer); bool Set(ref JsonNode root, string pointer, JsonNode? value) /* throws DataException */; bool Overlaps(string changed, string read); }`
  - `abstract record ServerMessage` with `CreateSurface`, `UpdateComponents`, `UpdateDataModel`, `DeleteSurface`, `CallRendererFunction`; `sealed record Component(string Id, string Kind, JsonObject Properties) { JsonNode? Prop(string name); }`; `static ServerMessage Protocol.Parse(string json)` throwing `ProtocolException(Code, Message, SurfaceId, Path)`; `static string Protocol.ValidationError(...)`, `PathError(...)`, `OutboundSurfaceId(string)`.
  - `static IEnumerable<JsonObject> Conformance.Suite(string name)` reading `spec/a2ui-1.0/conformance/<name>.json` with the NaN/Infinity substitution of `conformance.rs::suite`, and `bool Conformance.Matches(JsonNode expect, JsonNode actual)` (port of `matches`).

- [ ] **Step 1: Write failing tests** porting `tests.rs::data_model_set_and_remove` (`Data_model_set_and_remove`), `conformance.rs::resolve_path` and `data_model` (`Resolve_path`, `Data_model`), and `Data_model_numbers_round_trip_like_rust`: for inputs `{"a":1}`, `{"a":1.0}`, `{"a":9007199254740993}`, `{"a":-0.0}`, `{"a":1e21}` assert `Json.ValueEquals(Json.Parse(Json.Write(Json.Parse(x))), Json.Parse(x))` and that `1` stays integral and `1.0` stays non-integral.
- [ ] **Step 2: Run** `dotnet test dotnet/A2ui.WinUI.Managed.slnx --filter "FullyQualifiedName~Pointer|FullyQualifiedName~Conformance"` — Expected: FAIL (types missing).
- [ ] **Step 3: Implement** `Json`, `Pointer`, `Protocol` as ported from the Rust files named above, message by message, error codes and paths verbatim.
- [ ] **Step 4: Run** the same command — Expected: all pass, with the same case counts the Rust tests iterate (assert counts > 0 in each loop).
- [ ] **Step 5: Commit** `git commit -m "Managed core: JSON, pointers, protocol"`

### Task 3: Evaluation, functions, regex subset, Markdown

**Files:**
- Create: `Core/Scope.cs`, `Core/Eval.cs` (port of `eval.rs`), `Core/Functions.cs` (port of `functions.rs`), `Core/RegexSubset.cs` (port of `regex_subset.rs`), `Core/Markdown.cs` (port of `markdown.rs`)
- Test: `Tests/EvalTests.cs`, `Tests/RegexTests.cs`, `Tests/ConformanceTests.cs` (add)

**Interfaces:**
- Consumes: Task 2 `Json`, `Pointer`.
- Produces:
  - `sealed class Scope` with the builder methods of `eval.rs::Scope` as C# methods returning a new `Scope`: `Scope(JsonNode data, string basePath, int? index)`, `static Root(JsonNode)`, `Recording(List<string>)`, `Reporting(List<EvalError>)`, `Activated()`, `Routing(AgentCalls, Catalogs, string? catalog)`, `Caching(RegexCache)`, `InCatalog(string?)`, `Local()`, `Blocking(BlockCell)`, `Fresh(bool)`, `InAction(ulong)`, `Fail(string code, string message)`, `JsonNode? Read(string path)`; `const int MaxDepth = 32`.
  - `static class Eval { JsonNode? Evaluate(JsonNode? value, Scope); string Display(JsonNode?); string EvalString(...); bool EvalBool(...); double? EvalNumber(...); bool Truthy(JsonNode?); double? Number(JsonNode?); JsonObject EvalObject(JsonObject, Scope); string? FirstFailedCheck(JsonNode checks, Scope); }`
  - `static class Functions { JsonNode? Call(string name, JsonObject args, string? catalog, Scope, int depth); bool UrlAllowed(string); }`
  - `static class RegexSubset { const int MaxPattern = 256, MaxValue = 4096; Rejection codes as const strings; bool Test(string pattern, string value, RegexCache?) /* throws RegexRejected(code) */; string Translate(string pattern); }` — `Translate` emits .NET regex syntax with surrogate-pair-aware `.`, classes and escapes; matching uses `RegexOptions.CultureInvariant` and a match timeout.
  - `static class Markdown { IReadOnlyList<MdBlock> Parse(string); bool IsPlain(...); string TextOf(MdBlock); }` with `MdBlock`, `MdSpan`, `MdBlockKind` mirroring `markdown.rs`.
  - All formatting uses `CultureInfo.InvariantCulture` plus the explicit patterns the Rust code implements (dates through the ported `civil_from_days` arithmetic, not `DateTime.ToString` culture defaults).

- [ ] **Step 1: Write failing tests:** port `conformance.rs::evaluate_function` (`Evaluate_function`), `tests.rs::bindings_and_format_string` (`Bindings_and_format_string`, same expected strings incl. `"Tea: $1,234.50 (#1) ${x}"` and `"Wednesday, Nov 25, 9:05 AM"` and the recorded reads `["/items/0/name", "/items/0/price"]`); `Regex_and_length_count_code_points` (`length` of `"a😀"` is 2; regex `^.$` matches `"😀"`; a 256-code-point pattern of astral chars is accepted, 257 rejected with `PATTERN_TOO_LONG`); `Formatting_ignores_machine_culture` (set `CultureInfo.CurrentCulture`/`CurrentUICulture` to `ko-KR` and `de-DE`, re-run the `Bindings_and_format_string` assertions, same output); every rejection constant exercised once with the pattern the Rust tests use for it (port the `#[test]`s in `regex_subset.rs` if present, else one pattern per code from its doc comments).
- [ ] **Step 2: Run** `dotnet test ... --filter "FullyQualifiedName~Eval|FullyQualifiedName~Regex|FullyQualifiedName~Evaluate_function"` — Expected: FAIL.
- [ ] **Step 3: Implement** by porting the four Rust files.
- [ ] **Step 4: Run** — Expected: all pass.
- [ ] **Step 5: Commit** `git commit -m "Managed core: evaluation, functions, regex, markdown"`

### Task 4: Catalogs, document, agent calls

**Files:**
- Create: `Core/Schema.cs` (port of `schema.rs`), `Core/Document.cs` (port of `document.rs`), `Core/AgentCalls.cs` (port of `agent.rs`); embed `spec/a2ui-1.0/basic_catalog.json` (and the schema files `schema.rs` loads) as resources.
- Test: `Tests/DocumentTests.cs`, `Tests/ConformanceTests.cs` (add)

**Interfaces:**
- Consumes: Tasks 2–3.
- Produces: `sealed class Document` with `Document()`, `static Document WithBasicCatalog(Catalog)`, `string AddCatalog(JsonNode)` (throws `ArgumentException` with the Rust message on failure), `IReadOnlyDictionary<string, Catalog> Catalogs`, `bool Strict { get; set; }`, `JsonObject Capabilities()`, `SurfaceState? Surface(string id)`, `IReadOnlyList<string> SurfaceIds`, `Outcome ApplyJson(string)` (throws `ProtocolException`), `Outcome Apply(ServerMessage)`, `IReadOnlyList<string> TakeAgentCalls()`, `void CancelAgentCalls(string surfaceId)`, `Outcome Write(string surfaceId, string path, JsonNode? value)`, `ActionEffect Activate(string surfaceId, string componentId, string basePath, int? index)`, `ActionEffect RunAction(..., JsonNode action)`, `JsonNode? DataModel(string surfaceId)`, `JsonObject? RendererDataModel()`; records `Outcome(IReadOnlyList<Change> Changes, IReadOnlyList<string> Outbound)`, `Change` (mirroring the Rust enum's cases), `ActionEffect`; `SurfaceState` (the Rust `Surface`: `DefaultCatalog`, `Scope(...)`, `Component(id)`, `Root`). Named `SurfaceState` because `A2ui.WinUI.Surface` is the public API class.

- [ ] **Step 1: Write failing tests** porting `tests.rs::spec_examples_apply_cleanly`, `action_resolves_context_and_respects_checks`, `protocol_errors_become_error_messages`, `added_catalogs_serve_later_surfaces`, and `conformance.rs::data_deletion_and_pointers`, `error_responses`, `renderer_data_model`, `agent_function_routing`, `composition_constraints`, `catalog_loading` (same names in PascalCase, same assertions and case counts).
- [ ] **Step 2: Run** `dotnet test ... --filter "FullyQualifiedName~Document|FullyQualifiedName~Conformance"` — Expected: FAIL.
- [ ] **Step 3: Implement** by porting the three Rust files.
- [ ] **Step 4: Run** the whole test project — Expected: all pass; also `cargo test -p a2ui-core` still passes (unchanged).
- [ ] **Step 5: Commit** `git commit -m "Managed core: catalogs, document, agent calls"`

### Task 5: Golden files from the Rust core

**Files:**
- Create: `tools/golden-dump/` (Rust binary crate in the workspace), `testdata/golden/*.json` (generated, committed), `Tests/GoldenTests.cs`
- Modify: `.github/workflows/build.yml` (run `cargo run -p golden-dump -- --check` and `dotnet test`)

**Interfaces:**
- Consumes: Rust `a2ui_core::Document`; C# `Document` (Task 4).
- Produces: one golden file per `spec/a2ui-1.0/examples/*.json` and per `tools/a2ui-player/samples/*.json`: `{ "outbound": [ ...every outbound message after each input, parsed... ], "dataModels": { surfaceId: model }, "rendererDataModel": ..., "capabilities": ... }`, in both normal and strict mode. Script steps after the messages: for every `Button` with an `action`, `activate` it once; for every input bound with `@path`, `write` a fixed value per input type (string `"x"`, number `1`, boolean `true`), so actions, checks and writes are covered. `golden-dump --check` regenerates in memory and fails if any committed file differs (as JSON values).

- [ ] **Step 1: Write the failing C# test** `GoldenTests.Core_matches_rust_golden` (Theory over the golden files): run the same script on the C# `Document` and assert `Json.ValueEquals` for each field, reporting the first differing path.
- [ ] **Step 2: Run** — Expected: FAIL (no golden files).
- [ ] **Step 3: Implement** `golden-dump`, generate the files, wire CI.
- [ ] **Step 4: Run** `cargo run -p golden-dump -- --check` (Expected: "golden files up to date") and `dotnet test` (Expected: all golden cases pass). Fix any divergence in whichever implementation is wrong, with a test on that side.
- [ ] **Step 5: Commit** `git commit -m "Golden files: Rust core outputs checked against the managed core"`

### Task 6: Public API skeleton and threading

**Files:**
- Create: `Rendering/Renderer.cs`, `Rendering/Surface.cs`, `Rendering/ClientMessageEventArgs.cs`, `Rendering/ComponentRequestedEventArgs.cs`, `Rendering/SurfaceView.cs`, `Rendering/XamlMetaDataProvider.cs`, `Rendering/Host.cs`
- Test: `Tests/ApiParityTests.cs`, `Tests/RendererThreadingTests.cs`

**Interfaces:**
- Consumes: Task 4 `Document`.
- Produces: the IDL types with C# signatures matching what CsWinRT projects for `A2ui.WinUI.winmd` (properties, `TypedEventHandler<TSender,TArgs>` events, `IDisposable` for `IClosable`, `DependencyProperty` statics). `Renderer.ProcessMessage` parses/validates on the caller and enqueues the apply on the creating thread's `DispatcherQueue`; ordering kept by a per-renderer FIFO.

- [ ] **Step 1: Write failing tests:** `Api_matches_winmd` — read `crates/a2ui-winui/winmd/A2ui.WinUI.winmd` with `System.Reflection.Metadata`, list every type, method, property and event (names, parameter types mapped to their .NET projections), and assert the managed assembly's public types in namespace `A2ui.WinUI` expose exactly that set. `ProcessMessage_from_worker_threads_applies_in_order` — on a test UI thread (`DispatcherQueueController.CreateOnDedicatedThread`, renderer created there), call `ProcessMessage` from 4 threads with numbered `updateDataModel` messages per thread, then assert `GetDataModel` shows each thread's last value and `ClientMessage` errors (send one invalid message) arrive on the UI thread.
- [ ] **Step 2: Run** `dotnet test ... --filter "FullyQualifiedName~ApiParity|FullyQualifiedName~Threading"` — Expected: FAIL.
- [ ] **Step 3: Implement** the classes; rendering members may return empty content for now.
- [ ] **Step 4: Run** — Expected: pass.
- [ ] **Step 5: Commit** `git commit -m "Managed renderer: public API and threading"`

### Task 7: Static components and layout

**Files:**
- Create: `Rendering/View.cs` (port of `view.rs`: node tree, traversal, `element_kind`, `update`), `Rendering/Flex.cs` (port of `flex.rs`), `Rendering/Markup.cs` (port of `markup.rs`), `Rendering/ThemeStyles.cs`
- Modify: `spikes/cs-app` (Task 11 adds the package switch; here add the `--examples` mode only)
- Test: `Tests/FlexTests.cs`

**Interfaces:**
- Produces: rendering for `Text` (plain and Markdown), `Image`, `Icon` (glyph and SVG path), `Divider`, `Card`, `Row`, `Column`, `Button`, `Modal`, `Tabs`, `@accessibility`; element kinds named as in `view.rs::element_kind`. New cs-app mode `--examples <dir>`: renders every example in a `SurfaceView`, prints one line per example `"<file>: <kind>=<count>,..."` (counts of element kinds in the realized tree), and exits.

- [ ] **Step 1: Write failing tests:** port the five `flex.rs` tests (`Overflow_shrinks_only_shrinkable_children`, `Overflow_shrinks_the_widest_child_first`, `Shrinking_stops_at_the_longest_word`, `Weights_share_the_free_space`, `Wrap_breaks_full_lines`) and `view.rs::attribute_text_cannot_become_markup`.
- [ ] **Step 2: Run** — Expected: FAIL.
- [ ] **Step 3: Implement** by porting; add the `--examples` mode to the Rust-package build of cs-app first and record its output in `testdata/examples-kinds.txt`.
- [ ] **Step 4: Run** the unit tests (Expected: pass) and the managed cs-app `--examples spec\a2ui-1.0\examples` (Expected: lines for the components done so far equal `testdata/examples-kinds.txt`; differing lines only for examples using components of Tasks 8–9).
- [ ] **Step 5: Commit** `git commit -m "Managed renderer: static components and flex layout"`

### Task 8: Inputs, checks, dates

**Files:**
- Modify: `Rendering/View.cs`; Create: `Rendering/Dates.cs` (port of `dates.rs`)
- Test: `Tests/DatesTests.cs`

**Interfaces:**
- Produces: `TextField` (all variants), `CheckBox`, `ChoicePicker`, `Slider`, `DateTimeInput` with two-way binding through `Document.Write`, check messages as `view.rs::check_message`, focus-safe updates.

- [ ] **Step 1: Write failing tests:** `DatesTests` porting the round-trips `dates.rs` performs (parse/format of the ISO forms it accepts), plus `Input_write_updates_bound_path` driving a `TextField` on the test UI thread and asserting `GetDataModel` changes and the golden write value for `login-form.json`.
- [ ] **Step 2: Run** — Expected: FAIL.
- [ ] **Step 3: Implement** by porting.
- [ ] **Step 4: Run** tests and cs-app `--examples` — Expected: pass; input examples now match `testdata/examples-kinds.txt`.
- [ ] **Step 5: Commit** `git commit -m "Managed renderer: inputs, checks, dates"`

### Task 9: Lists, media, custom components

**Files:**
- Modify: `Rendering/View.cs`; Create: `Rendering/IndexVector.cs`, `Rendering/Recycling.cs` (ports)
- Test: `Tests/ListTests.cs`

**Interfaces:**
- Produces: `List` (static, template, horizontal, inline) virtualized with `ItemsRepeater` and recycling as in `view.rs`/`recycling.rs`; `Video`/`AudioPlayer` with `MediaPlayerElement` (no autoplay); `ComponentRequested` raised for custom-catalog components with `ComponentRequestedEventArgs` semantics of the IDL (`Element`, `GetChild`, `Write`, `Activate`).

- [ ] **Step 1: Write failing tests:** port `view.rs::only_list_or_item_replacement_reshapes_a_template`, the `index_vector.rs` tests if any, and `Custom_component_is_requested_once_and_updated` (load `tools/a2ui-player/samples/custom-catalog.json`, assert one `ComponentRequested` per custom component, a second one after an `updateComponents` that changes it).
- [ ] **Step 2: Run** — Expected: FAIL.
- [ ] **Step 3: Implement** by porting.
- [ ] **Step 4: Run** tests and cs-app `--examples` — Expected: pass; every line equals `testdata/examples-kinds.txt`.
- [ ] **Step 5: Commit** `git commit -m "Managed renderer: lists, media, custom components"`

### Task 10: Win32 hosting

**Files:**
- Create: `Rendering/ThreadPreparation.cs` (port of `backend.rs`), modify `Surface.cs`, `Host.cs`
- Create: `spikes/cs-win32-host/` (a C# console app that creates a Win32 window and a renderer and calls `AttachToWindow`)

**Interfaces:**
- Produces: `Renderer()` on a thread without XAML prepares it (DispatcherQueueController, minimal `Application` with the metadata provider, `WindowsXamlManager`); `Surface.AttachToWindow/SetBounds/Detach` via `DesktopWindowXamlSource`; `Host.PreTranslateMessage` forwarding to the island.

- [ ] **Step 1: Write the failing check:** `cs-win32-host spec\a2ui-1.0\examples\login-form.json --smoke` prints `"attached: True; elements: <n>"` where `<n>` equals the managed `--examples` count for that file; currently fails (not implemented).
- [ ] **Step 2: Run** it — Expected: exception or `attached: False`.
- [ ] **Step 3: Implement** by porting `backend.rs` and the island part of `api.rs`.
- [ ] **Step 4: Run** — Expected: the line above; Tab moves focus between the two fields (manual check, noted in the commit message).
- [ ] **Step 5: Commit** `git commit -m "Managed renderer: Win32 hosting"`

### Task 11: cs-app against either package, packaging, CI

**Files:**
- Modify: `spikes/cs-app/CsApp.csproj` (→ `net10.0-windows10.0.26100.0`; property `A2uiImpl=native|managed` selects `A2ui.WinUI` or the `A2ui.WinUI.Managed` project/package), `spikes/cs-app/build.cmd`, `tools/pack.ps1` (also packs `A2ui.WinUI.Managed`), `tools/dist.ps1`, `.github/workflows/build.yml`, `README.md` (".NET apps" section: two packages, reference exactly one), `docs/design.md` (pointer to the spec).

**Interfaces:**
- Consumes: everything above.
- Produces: `target\nuget\A2ui.WinUI.Managed.<version>.nupkg` uploaded as a CI artifact; a CI job that builds cs-app both ways and compares result lines.

- [ ] **Step 1: Write the failing check:** script `spikes/cs-app/compare.ps1` builds cs-app with each `A2uiImpl`, runs `--gc`, `--media`, `--examples spec\a2ui-1.0\examples` and the default run, and diffs the result lines (ignoring `--bench` timings; `--tracker-experiment` only for `native`).
- [ ] **Step 2: Run** it — Expected: FAIL until the project switch exists.
- [ ] **Step 3: Implement** the switch, packaging and CI job.
- [ ] **Step 4: Run** `compare.ps1` — Expected: "identical". Run `--bench` both ways and record the numbers in the commit message. Publish the managed cs-app with `-p:PublishAot=true` — Expected: no trim/AOT warnings, and the AOT exe's `--gc` and `--examples` lines equal the JIT ones.
- [ ] **Step 5: Commit** `git commit -m "Managed renderer: cs-app parity, packaging, CI"`

### Later (separate plan)

Element-tree dump parity (spec, Parity verification item 3) and the C#-friendly API additions (step C) are not part of this plan.
