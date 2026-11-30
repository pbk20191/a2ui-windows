# a2ui as IL in JIT .NET Hosts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a2ui compiled to IL (`x86_64-pc-windows-dotnet`) runs in a JIT C# WinUI host with results identical to the native library, including garbage collections with renderer objects alive.

**Architecture:** a2ui vendors windows-implement 0.100.0 as `crates/a2ui-implement` and uses it for its composed classes. Under `cfg(target_env = "dotnet")` the generated code gives each composed object a .NET ComWrappers identity (`dotnet_identity.rs` + C# `RustComIdentity`), so XAML's GC-time AddRef/Release on the outer run native runtime code. A dotnet-only cdylib (`crates/a2ui-winui-il`, outside the workspace) is the IL assembly; `dotnet/A2ui.WinUI.Interop` is the C# glue.

**Tech Stack:** Rust (windows-rs 0.100, proc-macro2/syn/quote), rustc_codegen_clr + cargo-dotnet (`--target windows`), mycorrhiza static-call intrinsic, C# (.NET 10, ComWrappers, CsWinRT 2.2), WinAppSDK 2.7.0.

**Spec:** `docs/superpowers/specs/2026-11-30-dotnet-il-identity-design.md`

## Global Constraints

- Native builds produce the same behaviour as before. All added generated code is `#[cfg(target_env = "dotnet")]`. `cargo test --workspace` and the native CsApp modes are unchanged.
- No .NET in the native library: C# lives only under `dotnet/` and `spikes/`.
- `crates/a2ui-winui-il` is excluded from the workspace (it depends on mycorrhiza, which native resolution must never see).
- Comments and docs are in English. Tests are minimal.
- Toolchain for IL builds: `CARGO_DOTNET_BACKEND=native RUSTUP_TOOLCHAIN=nightly-2026-06-17`, cargo-dotnet from a rustc_codegen_clr checkout (`CARGO_DOTNET`).
- The prototypes to port were in a local scratch directory (`clr-exp`): `spike-wrs\windows-core-0.100.0\src\imp\dotnet_identity.rs`, `spike-wrs\windows-implement-0.100.0\src\gen.rs`, `cs-app-il\RustIdentity.cs`, `cs-app-il\IlActivation.cs`, and `a2ui_il\src\lib.rs`.

## Review Focus

1. A composed object dropped by every holder while XAML still has it in the tree: it stays alive, and XAML's references keep the wrapper alive. Covered by `--gc` "shown surface's button after GC".
2. A renderer released by the host's finalizer thread: its state is dropped on its UI thread and not off-thread. Covered by `--gc` and `--media` ("after its renderer was collected").
3. Weak references (`Weak<Renderer>` / `downgrade()` in `api.rs`) on a wrapped object resolve through the XAML base, and `upgrade()` gives the same identity. Covered by `--gc` "held renderer alive" and events after GC.
4. Event `sender` identity: the host's `sender` equals its `renderer` object. Covered by adding `ReferenceEquals(sender, renderer)` to the IL harness's first check in Task 3.
5. `cast_object_ref::<RendererImpl>()` on a wrapped renderer (`api.rs:354`) still finds the implementation. Covered by the `SurfaceView.Renderer` path in `--gc` (B: "its events after GC").

---

### Task 1: Vendor windows-implement as `crates/a2ui-implement`, unchanged

**Files:**
- Create: `crates/a2ui-implement/` (copy of windows-implement-0.100.0: `src/{lib.rs,gen.rs}`, the license files, and a `Cargo.toml` named `a2ui-implement` with `proc-macro = true`, the same dependencies, and `publish = false`).
- Modify: `crates/a2ui-winui/Cargo.toml` (add `a2ui-implement = { path = "../a2ui-implement" }`).
- Modify: `api.rs`, `markup.rs`, `flex.rs`, `recycling.rs`, `backend.rs`. Import `implement` from `a2ui_implement` for the composed classes only:
  - `RendererImpl` and `SurfaceImpl` in `api.rs`;
  - `SurfaceViewImpl` in `markup.rs`;
  - `FlexPanel` in `flex.rs`;
  - `KeySelector` in `recycling.rs`;
  - `HostApplication` in `backend.rs`.
- Where a file also uses windows-core's `implement` for other types, refer to that one as `#[windows_core::implement(...)]`.

- [ ] **Step 1:** Copy the crate verbatim (only the package name changes) and switch the six types.
- [ ] **Step 2: Verify native behaviour.**
  - Run `cargo test --workspace` and `spikes\cs-app\build.cmd`.
  - Run `target\cs-app\CsApp.exe --gc` with `A2UI_WINUI_TRACE` set.
  - Expected: the tests pass, and the `--gc` result line is identical to the native build's `--gc` result line.
- [ ] **Step 3: Commit** with the message `Vendor windows-implement 0.100.0 as a2ui-implement for the composed classes`.

### Task 2: The IL assembly, the C# glue and the IL harness (RED)

**Files:**
- Create `crates/a2ui-winui-il/`:
  - `Cargo.toml`: cdylib named `a2ui_winui_il`; deps `renderer = { package = "a2ui-winui", path = "../a2ui-winui" }`, `windows-core`, `mycorrhiza = "0.0.0"`; `[workspace]`.
  - `src/lib.rs`: `a2ui_il_activation_factory(class_id: *const u16, len: usize) -> isize`, from `clr-exp\a2ui_il\src\lib.rs`.
- Modify: the root `Cargo.toml` `exclude` (add `crates/a2ui-winui-il`).
- Create `dotnet/A2ui.WinUI.Interop/`:
  - `A2ui.WinUI.Interop.csproj`: net10.0-windows10.0.26100.0, AllowUnsafeBlocks, a reference to CsWinRT's WinRT.Runtime and to the IL assembly at `crates\a2ui-winui-il\target\x86_64-pc-windows-dotnet\release\a2ui_winui_il.dll`.
  - `IlActivation.cs`: `public static void Install()`, from the spike.
- Create `spikes/cs-app-il/`:
  - CsApp copied from `spikes/cs-app` (net10, `IlActivation.Install()` in `App()`, a reference to `dotnet/A2ui.WinUI.Interop`);
  - `build.cmd`, which builds `a2ui-winui-il` with cargo-dotnet `--target windows`, then the app, and deletes the native `A2ui.WinUI.dll` from the output so nothing falls back to it.
- The trace prints `IL activations {n}` after the `--gc` result line.

- [ ] **Step 1: Build.** Run `spikes\cs-app-il\build.cmd`. Expected: it builds.
- [ ] **Step 2: Watch it fail.**
  - Run `target\cs-app-il\CsApp.exe --gc` with `A2UI_WINUI_TRACE`.
  - Expected: the process exits with "attempted to call a UnmanagedCallersOnly method from managed code" during `GC.Collect`.
  - Record this as the RED evidence in the commit message.
- [ ] **Step 3: Commit** with the message `IL build of a2ui for JIT .NET hosts: a2ui-winui-il, A2ui.WinUI.Interop, cs-app-il (GC crash reproduced)`.

### Task 3: ComWrappers identity for composed classes (GREEN)

**Files:**
- Modify `crates/a2ui-implement/src/gen.rs`. Mark every change `// A2UI DOTNET`; every added item is `#[cfg(target_env = "dotnet")]`.
  - `Foo_Impl` gains a trailing field `dotnet_identity: ::core::sync::atomic::AtomicPtr<::core::ffi::c_void>`, initialised to null.
  - In `IUnknownImpl`:
    - `AddRef` and `Release` call `crate::dotnet_identity::add_ref` / `release` when the field is non-null. `Release` returns at least 1 and never frees the object.
    - `QueryInterface` for IUnknown and IInspectable calls `crate::dotnet_identity::query` on the wrapper when it is set, and skips the weak tear-off when it is set.
  - `Compose::compose` calls `crate::dotnet_identity::attach::<Outer>(identity_ptr, &(*object).dotnet_identity)` and returns its `IInspectable`.
- Create `crates/a2ui-winui/src/dotnet_identity.rs` (`#[cfg(target_env = "dotnet")] mod dotnet_identity;` in `lib.rs`). Port it from the spike's `dotnet_identity.rs`, keeping the spike's IID exclusions in `identity_qi` and the `wrapper_query` / `wrapper_release` calls through the IUnknown vtable. The differences from the spike:
  - The wrapper lives in the field, not a table.
  - The extern is `a2ui_dotnet_identity_create(identity: *mut c_void, qi: usize, destroy: usize) -> *mut c_void`.
  - `destroy` takes the identity only.
- Modify `crates/a2ui-winui-il/src/lib.rs`: add `#[no_mangle] extern "C" fn a2ui_dotnet_identity_create`, calling `RustcCLRInteropManagedClass::<"A2ui.WinUI.Interop", "A2ui.WinUI.Interop.RustComIdentity">::static3::<"Create", isize, isize, isize, isize>`.
- Create `dotnet/A2ui.WinUI.Interop/RustComIdentity.cs`, ported from `clr-exp\cs-app-il\RustIdentity.cs`:
  - `public static IntPtr Create(IntPtr identity, IntPtr qi, IntPtr destroy)`;
  - public static `Created` and `Destroyed` counters;
  - `NotHandled` on a failed `qi`.
- Modify `spikes/cs-app-il/App.xaml.cs`:
  - trace `identities created {RustComIdentity.Created} destroyed {RustComIdentity.Destroyed}` after the `--gc` result line;
  - at the first `SurfaceCreated`, trace `sender is renderer: {ReferenceEquals(sender, renderer)}`.

- [ ] **Step 1: Implement** as above.
- [ ] **Step 2: Run the IL harness in all four modes.**
  - Run `build.cmd`, then the IL harness with `--gc`, `--tracker-experiment`, `--media` and `--bench`.
  - Expected:
    - the result lines equal the native runs (timings aside);
    - `identities created` is greater than 0 and `destroyed` is greater than 0;
    - `sender is renderer: True`;
    - no fatal error.
- [ ] **Step 3: Verify native is unchanged.** `cargo test --workspace`, and native `--gc` identical to Task 1. Expected: unchanged.
- [ ] **Step 4: Commit** with the message `ComWrappers identity for composed classes in IL builds`, including the four result lines.

### Task 4: Macro tests and documentation

**Files:**
- Add one test to the vendored `crates/a2ui-implement/src/tests.rs`, in the style of its existing tests: `composed_class_gets_identity_hooks_under_dotnet`. The expansion for a composed `#[implement(IFoo)]` contains `cfg(target_env = "dotnet")`, `dotnet_identity` and `dotnet_identity::attach`. Native equivalence is covered by the vendored tests plus the native CsApp comparison; no second upstream copy is kept (tests compressed at the user's request).
- Modify `docs/design.md`: a short section "Running in .NET hosts". It covers JIT hosts (IL build, this design, `spikes/cs-app-il`) and NativeAOT hosts (link `a2ui_winui.lib`, `A2uiWinUIGetActivationFactory`).
- Modify `README.md`: one line pointing at that section.

- [ ] **Step 1:** Write the tests and watch them pass. For the first, also watch it fail by temporarily removing the hook.
- [ ] **Step 2:** Run `cargo test --workspace`. Expected: pass.
- [ ] **Step 3: Commit** with the message `a2ui-implement tests; document .NET hosts`.
