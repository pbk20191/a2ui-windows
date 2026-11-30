# a2ui-windows

A native Windows renderer for [A2UI](https://a2ui.org) v1.0 (agent-generated UI) on WinUI 3
(Windows App SDK), shipped as a WinRT library (DLL or static library, `A2ui.WinUI.*`) that any
language with a WinRT projection can use. Nothing needs to be installed: hosts ship the Windows
App Runtime files (about 63 MB) beside their executable, or are WinUI 3 apps already.

A system XAML backend (`Windows.UI.Xaml`, no Windows App Runtime) is archived in
[`archive/system-xaml`](archive/system-xaml/README.md).

Status: milestone 1 in progress. Design: [`docs/design.md`](docs/design.md); spike notes:
[`docs/spike-results.md`](docs/spike-results.md).

## Layout

| Path | Contents |
|---|---|
| `crates/a2ui-core` | Protocol, surface state, data binding, basic-catalog functions (no Windows dependency) |
| `crates/a2ui-winui` | The renderer and its WinRT classes (`A2ui.WinUI.*`); builds `a2ui_winui.lib` |
| `crates/a2ui-winui-dll` | `a2ui_winui.dll`: the WinUI 3 backend as a WinRT component DLL |
| `crates/a2ui-winui/idl` | API definition (MIDL 3) → `winmd/A2ui.WinUI.winmd` |
| `crates/winui-bindings` | Generated Rust bindings for the types the renderer uses (committed) |
| `crates/selfcontained` | Build-script helper: embeds the reg-free WinRT manifest, stages the runtime |
| `tools/winui-bindgen` | Regenerates the winmds and bindings: `cargo run -p winui-bindgen` (needs Visual Studio's C++ tools and the Windows SDK for midl) |
| `tools/a2ui-player` | Plays A2UI message files in Win32 windows; prints renderer→agent messages |
| `dotnet/A2ui.WinUI.Managed` | The same renderer and API in C# (package `A2ui.WinUI.Managed`); its tests in `dotnet/A2ui.WinUI.Managed.Tests` |
| `tools/golden-dump`, `testdata/golden` | The Rust core's outputs for every example, which the C# tests compare against |
| `tools/pack.ps1` | Builds the `A2ui.WinUI` NuGet package (x64, ARM64) into `target\nuget` |
| `packaging/nuget` | The package's nuspec, MSBuild files (C++, C#) and readme |
| `tools/fetch-winappsdk.ps1` | Downloads the Windows App Runtime package into `.deps\` (about 63 MB of it is deployed) |
| `metadata/` | Pinned Windows App SDK 2.7.0 metadata with its license; `stubs/` for `cppwinrt` |
| `spec/a2ui-1.0/` | A2UI v1.0 schemas, basic catalog and examples (Apache-2.0) |
| `spikes/` | Feasibility spikes (Win32 island, C++/WinRT client, C++/WinRT WinUI 3 host, compiled-XAML app, C# WinUI 3 app) |
| `archive/system-xaml` | The archived system XAML backend: its own workspace with a renderer snapshot |

## Build and try

Requirements: Windows 10 1903+ (x64), Rust 1.95+, Visual Studio 2022 C++ build tools.

```powershell
.\tools\fetch-winappsdk.ps1
cargo build
.\target\debug\a2ui-player.exe spec\a2ui-1.0\examples\login-form.json
```

`tools/a2ui-player/samples/controls.json` exercises the inputs the spec examples do not cover
(radio and checkbox pickers, number field, stepped slider); `samples/media.json` shows Markdown
and the media players (playback needs network access).

`a2ui-player <file> [--delay <ms>]` accepts a spec example (`{"messages": [...]}`), a JSON
array or JSON Lines. `--delay` sends the messages from a background thread to show incremental
updates.

## Using the library

.NET apps have two packages with the same API (namespace, classes, members); reference one:

- `A2ui.WinUI.Managed` (`dotnet/A2ui.WinUI.Managed`): the renderer in C#, no native code, JIT and
  NativeAOT, any CPU. `dotnet/A2ui.WinUI.Managed.Tests` checks it against the conformance suites,
  the spec examples and the Rust core's outputs (`testdata/golden`, `cargo run -p golden-dump`);
  `spikes\cs-app\compare.ps1` runs the same C# app on both packages and compares the results.
- `A2ui.WinUI` (this library): NativeAOT apps link the static library; JIT apps use the DLL, or
  a2ui compiled to IL (`crates/a2ui-winui-il`, `dotnet/A2ui.WinUI.Interop`: a frozen experiment,
  not a package). See
  "Deployment › .NET hosts" in `docs/design.md`.

```text
A2ui.WinUI.Renderer        create on the host's UI thread
  ProcessMessage(json)     one agent→renderer message; any thread (a malformed one is answered
                           with an `error` through ClientMessage, not a failed call)
  ClientMessage            event: one renderer→agent message (action, error, …) to send:
                           Json, SurfaceId, and RendererDataModel (the a2uiRendererDataModel
                           metadata of surfaces created with sendDataModel, or "")
  SurfaceCreated/Deleted   events: a Surface to show / remove
  Capabilities, GetDataModel(surfaceId), GetSurface(surfaceId), Close()
A2ui.WinUI.Surface
  Content                  UIElement for WinUI 3 hosts
  AttachToWindow(hwnd)     XAML island in any HWND; SetBounds(x, y, w, h); Detach()
A2ui.WinUI.Host
  PreTranslateMessage(msg) call from a Win32 host's message loop (keyboard and focus)
A2ui.WinUI.SurfaceView     XAML control (ContentControl) showing one surface
  Renderer, SurfaceId      dependency properties
  ClientMessage            event: the renderer's messages about this surface
A2ui.WinUI.XamlMetaDataProvider  XAML type information, so markup can name these classes
```

In XAML (the app's metadata provider forwards to `XamlMetaDataProvider`):

```xml
<Page.Resources><a2ui:Renderer x:Key="Agent"/></Page.Resources>
<a2ui:SurfaceView Renderer="{StaticResource Agent}" SurfaceId="booking"/>
```

### Linking and activation

`cargo build` writes, next to the executables in `target\<profile>\`:

| File | For |
|---|---|
| `a2ui_winui.dll` (+ `a2ui_winui.dll.lib`) | DLL hosts; exports `DllGetActivationFactory` and `A2uiWinUIGetActivationFactory` |
| `a2ui_winui.lib` | static hosts; exports only `A2uiWinUIGetActivationFactory` |
| `a2ui-host.manifest` | DLL hosts: Windows App Runtime classes plus the `A2ui.WinUI.*` classes in `a2ui_winui.dll` |
| `a2ui-host-static.manifest` | static hosts: Windows App Runtime classes only |

Hosts embed the matching manifest and ship the runtime files beside their executable.

- **DLL**: plain `new Renderer()` works through the manifest.
- **Static library**: route class ids that start with `A2ui.WinUI.` to `A2uiWinUIGetActivationFactory` and
  everything else to `RoGetActivationFactory` (in C++/WinRT, a `winrt_activation_handler`).
  Link `a2ui_winui.lib kernel32.lib ntdll.lib userenv.lib ws2_32.lib dbghelp.lib ole32.lib
  oleaut32.lib synchronization.lib windowsapp.lib`. The library is built with the static CRT;
  `/MT` hosts match it, and `/MD` hosts also link because no CRT objects cross the API. A
  host DLL may define its own `DllGetActivationFactory`. Only one Rust static library can be
  linked into a binary (each carries the Rust standard library); Rust hosts depend on the
  `a2ui-winui` crate instead.

`spikes\winui-host` shows both: a C++/WinRT WinUI 3 app whose window is XAML markup with the
renderer as a resource and a `SurfaceView` per surface. Build it with `spikes\winui-host\build.cmd dynamic` or `static`, then run
`target\debug\winui-host.exe spec\a2ui-1.0\examples\modal.json` (or `winui-host-static.exe`).

`spikes\xaml-app` is the same in an app built by MSBuild with the XAML compiler (compiled markup,
`ClientMessage="…"` handlers, `x:Bind`), unpackaged and self-contained:
`spikes\xaml-app\build.cmd`, then
`target\xaml-app\XamlApp.exe spec\a2ui-1.0\examples\login-form.json` (full paths).

Tests: `cargo test -p a2ui-core` (replays every vendored spec example) and
`cargo test -p a2ui-winui --lib` (flex layout arithmetic).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for
inclusion in this work, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.

Third-party files keep their own licenses: `spec/a2ui-1.0` (Apache-2.0, see its `LICENSE`),
`metadata/WindowsAppSDK-2.7.0` (see its `license.txt` and `NOTICE.txt`) and the windows-implement
code in `crates/a2ui-implement` (MIT OR Apache-2.0, see its licence files).
