# Spike results — 2026-11-25

Spikes 1 (Win32 host island) and 3 (self-contained activation) from `design.md` §9, run with
`spikes/island` on Windows 11 Insider 26340 (x64), Rust 1.99, Windows App SDK 2.7.0,
`windows-core` / `windows-bindgen` 0.100.

## Result

| Check | Result |
|---|---|
| WinUI 3 content in a plain Win32 window via `DesktopWindowXamlSource` | works |
| Composed `Application` (metadata provider → `XamlControlsXamlMetaDataProvider`) + `WindowsXamlManager.InitializeForCurrentThread` + `XamlControlsResources` | works; Fluent styles applied |
| `TextBox` keyboard input, `Button.Click`, `ContentDialog` with `XamlRoot` from the sender | works |
| Tab navigation between island controls (`ContentPreTranslateMessage` in the host loop) | works |
| Self-contained: no bootstrap, runtime files beside the exe, reg-free WinRT manifest embedded | works; all `Microsoft.UI.*` DLLs load from the exe folder |
| `Microsoft.UI.Xaml.Window` (comparison) | works |
| Korean IME composition in `TextBox` | **not verified** — automated input bypasses the IME; needs a manual check |

## Findings to carry into the implementation

- **Blank island = white text on white.** The first runs showed an empty window while UI
  Automation saw every control. Cause: the system is in dark theme, so XAML text is white, and
  the island content had no background over the window's white client area. The renderer now
  paints `ApplicationPageBackgroundThemeBrush` on content it hosts in a window. (An earlier
  version of this note blamed the `ContentPreTranslateMessage` return type; that change happened
  at the same time as a background was added and is not the cause.)
- `ContentPreTranslateMessage` (`Microsoft.UI.Windowing.Core.dll`) is read as a one-byte `bool`,
  which is correct whether the export returns C++ `bool` or `BOOL`.
- `WindowId` for an `HWND`: `Microsoft.Internal.FrameworkUdk.dll!Windowing_GetWindowIdFromWindow
  (HWND, WindowId*) -> HRESULT`.
- Self-contained manifest: generated at build time from the three `package.appxfragment` files
  (Foundation, InteractiveExperiences, WinUI) → `asmv3:file` + `winrtv1:activatableClass`
  entries, plus `maxversiontested` and PerMonitorV2. Payload: contents of
  `Microsoft.WindowsAppRuntime.2.msix` (x64) minus MSIX metadata, ~120 MB.
- `windows-bindgen` 0.100 filters: select members (`IButtonBase::{add_Click,remove_Click}`), not
  just class names; filter files take one entry per line and groups without spaces. Selecting a
  class's factory/members emits accessors for its `*Statics`/`*Factory` interfaces without the
  interfaces themselves — add them as `IFooStatics::{}` (the regeneration loop does this).
- Full-mode event helpers (`Button::Click(closure)`) return an `EventRevoker` that unregisters on
  drop, and require `Send` closures: UI objects must not be captured; keep per-surface state in
  UI-thread storage keyed by id and look it up in the handler.
- Strings for `Object`-typed properties (`Content`, `Header`, `Title`) are boxed with
  `windows-reference` (`IReference<HSTRING>`).

## Spike 4 — WinRT API from RDL, consumed from C++/WinRT

(Superseded in part: the API source is now MIDL 3, see "Compiled XAML" below. The C++/WinRT
results hold for the MIDL-generated metadata too.)

`crates/a2ui-winui/rdl/A2ui.WinUI.rdl` → `A2ui.WinUI.winmd` (`windows-rdl` 0.100) → Rust
implementation traits (`windows-bindgen` 0.100) → `a2ui_winui.dll` / `a2ui_winui.lib`.
`spikes/cpp-client` generates C++/WinRT headers from the winmd with the SDK's `cppwinrt.exe` and
calls the library through `winrt_activation_handler` → `A2uiGetActivationFactory`.

| Check | Result |
|---|---|
| Activatable class, read-only property, method, events with `TypedEventHandler<Renderer, T>`, `IClosable` | works from C++/WinRT |
| Event `sender` is the same object the client holds; revoking a handler stops delivery | works |
| Static class (`Host`) via `Static` attribute + statics factory | compiles; not called from C++ yet |
| Dynamic: `a2ui_winui.dll` + import lib | works |
| Static: `a2ui_winui.lib` linked into the C++ exe, no DLL beside it | works; exe imports only OS DLLs |

Findings:

- `windows-rdl` 0.100 (crates.io) lags the repo docs: no `#[guid(auto)]` (use explicit
  `#[guid(0x…)]`), no `#[activatable]`/`#[statics]` shorthands (use
  `#[Windows::Foundation::Metadata::Activatable(1)]` / `Static(IFoo, 1)`), no `///` comments.
- Win32 metadata uses the flat namespace `Windows.Win32`: implement `Windows.Win32.IActivationFactory`.
- A namespace filter (`A2ui.WinUI`) made bindgen 0.100 drop member selections of unrelated
  classes (e.g. `IDesktopWindowXamlSource::get_SiteBridge`); list our types one by one instead.
- Events need `Windows.Foundation.TypedEventHandler` in the bindgen filter; otherwise the
  `add_*` slots are emitted as placeholders and no `_Impl` trait is generated.
- `cppwinrt` resolves every type in its inputs (`-exclude` does not help), so
  `Microsoft.UI.Xaml.winmd` needs the seven `Microsoft.Web.WebView2.Core` types it refers to.
  A names-only stub (`metadata/stubs`) is enough; the real WebView2 metadata is not needed.
- `windows-link` declarations become load-time imports; WinAppSDK functions must be resolved with
  `LoadLibraryW`/`GetProcAddress` so the library loads in hosts that do not use WinUI yet.
- `.cargo/config.toml` sets `+crt-static` so neither the DLL nor static-lib hosts need the VC++
  redistributable; C++ hosts of the static library build with `/MT`.

## Spike 2: WinUI 3 host (`spikes/winui-host`)

A C++/WinRT WinUI 3 application (own `Application` subclass with a metadata provider, own
`Window`, no XAML compiler, no .NET) built with `spikes/winui-host/build.cmd`. It embeds
`target/<profile>/a2ui-host.manifest`, which `selfcontained` now writes next to the executables:
the Windows App Runtime classes plus `A2ui.WinUI.Renderer` / `A2ui.WinUI.Host` in
`a2ui_winui.dll`. No activation handler is involved.

| Check | Result |
|---|---|
| `new Renderer()` in a foreign C++ exe through the reg-free manifest (`DllGetActivationFactory`) | works |
| Renderer reuses the app's `Application` and `DispatcherQueue` (no second `Application`) | works |
| `Surface.Content` placed in the app's `StackPanel` inside a `Window` | works |
| Typing, Tab navigation, button `action` sent (no `PreTranslateMessage` needed) | works |
| Modal: `ContentDialog` gets the `XamlRoot` of the hosted content; open, Esc, reopen, close | works |

Notes: the WebView2 stub winmd is passed as `-in`, since projecting `Microsoft.UI.Xaml.Controls`
generates code that names its types; `#undef GetCurrentTime` before the WinRT headers.

### XAML markup (`SurfaceView`, `XamlMetaDataProvider`)

The host's window is now XAML parsed at run time (`XamlReader.Load`): `<a2ui:Renderer
x:Key="Agent"/>` as a resource and `<a2ui:SurfaceView Renderer="{StaticResource Agent}"
SurfaceId="…"/>` per surface. The app's `IXamlMetadataProvider` tries
`XamlControlsXamlMetaDataProvider`, then `A2ui.WinUI.XamlMetaDataProvider`, which is the
chain a XAML compiler generates for a referenced component library.

| Check | Result |
|---|---|
| Parser creates `Renderer` (resource) and `SurfaceView` from `a2ui:` markup | works (DLL and static) |
| Views declared before the surface exists fill in on `SurfaceCreated` | works |
| `deleteSurface` empties the view | works |
| `{Binding SurfaceId, ElementName=view0}` on another element (dependency property) | works |
| Input and `action` from a surface inside the view | works |
| `SurfaceView.ClientMessage` gets the view's surface's `action` (as well as the renderer) | works |
| `RequestedTheme="Light"` on a view in a dark app: cards, dividers, text follow Light | works (fixed: brushes were app-theme objects) |
| `CardBackgroundFillColorDefaultBrush` overridden in an ancestor's `Resources` | applies |
| Renderer created on another thread set on a view | rejected, `RPC_E_WRONG_THREAD` |
| Implicit `<Style TargetType="Button">` in the host's resources | applies to the surface's default buttons |
| `SubtitleTextBlockStyle` redefined in the host's resources | applies to `##` headings |

An app built with the XAML compiler is the next section.

## Compiled XAML (`spikes/xaml-app`)

A C++/WinRT WinUI 3 app built by MSBuild with the XAML compiler, the way an application
developer would use the library: `spikes/xaml-app/build.cmd`, then
`target\xaml-app\XamlApp.exe spec\a2ui-1.0\examples\login-form.json tools\a2ui-player\samples\controls.json`.
Packages are restored from `.deps\nupkg` and the local NuGet cache only (Windows App SDK 2.7.0,
C++/WinRT 2.0.250303.1). The app is unpackaged and self-contained. It first added the library's
four classes to its manifest; it now needs none (see "Manifest-free activation" below). `MainWindow.xaml`
declares the renderer as a resource, two `SurfaceView`s with `ClientMessage="OnClientMessage"`,
`x:Bind` to `SurfaceId`, an implicit `Button` style and a `RequestedTheme="Light"` area.

| Check | Result |
|---|---|
| XAML compiler resolves `a2ui:SurfaceView`, its properties, `ClientMessage="…"` and `x:Bind` | works with the MIDL-generated winmd (see below) |
| The app's generated type info | covers `Renderer` and `SurfaceView` itself and lists `A2ui.WinUI.XamlMetaDataProvider` in its `OtherProviders` without being told |
| Surfaces render in the views declared in markup | works |
| `ClientMessage="OnClientMessage"`: the login view's `signup` and the controls view's `order` actions | each arrives at the handler with its view as sender |
| `x:Bind LoginView.SurfaceId` | shows `gallery-login-form` |
| Implicit `Button` style from the window's resources | applies to default buttons; `primary` keeps `AccentButtonStyle` |
| View inside a `RequestedTheme="Light"` area of the dark window | renders Light |

What it took:

| Step | Result |
|---|---|
| RDL-generated winmd | type found, members not (`WMC0011 Unknown member`): `windows-rdl` writes no members on runtime classes; MIDL does |
| `midl.exe` alone | `WMC0003`: midl leaves `TypedEventHandler` referring to an assembly `Windows.Foundation`; Visual Studio runs `mdmerge` afterwards, which resolves it to `Windows.Foundation.FoundationContract` |
| `midl.exe` (SDK contracts referenced) + `mdmerge` | accepted |
| C++/WinRT 2.0.201201.7 | too old for Windows App SDK 2.x (its `Microsoft.Windows.*` namespaces hide `winrt::Windows`); 2.0.250303.1 works |
| Framework-dependent build with our `a2ui-host.manifest` | `XamlControlsResources` fails: an unpackaged app reads one `.pri`, and the app's lacked the framework's resources. A self-contained build merges them into the app's `.pri` |

So the API source moved from RDL to MIDL 3 (`crates/*/idl`), compiled the way Visual Studio
does. Interface names and GUIDs did not change, nor did the Rust implementation.

## Static library

| Check | Result |
|---|---|
| WinUI 3 host linking `a2ui_winui.lib` (`build.cmd static`), `A2ui.*` routed to `A2uiGetActivationFactory` by a `winrt_activation_handler`, runtime classes through `a2ui-host-static.manifest` | works: typing, action |
| C++ DLL that defines its own `DllGetActivationFactory` and links `a2ui_winui.lib` | failed with LNK2005 while the static library also exported `DllGetActivationFactory`; links since the DLL entry point moved to `crates/a2ui-winui-dll` |
| Same with a `/MD` host | links (no CRT objects cross the API) |
| `spikes/cpp-client` (console, no XAML app) | had been failing with `REGDB_E_CLASSNOTREG` since the renderer started creating its `DispatcherQueue`/XAML on first use: the exe lacked the runtime manifest. It now embeds `a2ui-host-static.manifest` and runs from `target\debug`, in both modes |

Release sizes: `a2ui_winui.dll` 2.8 MB; `a2ui_winui.lib` 27.5 MB (the linker keeps only what is
used; the C++ static host exe is 5.8 MB in debug).

## System XAML island (`spikes/system-island`)

Whether the renderer could also target the XAML framework built into Windows
(`Windows.UI.Xaml`, Windows 10 1903+), which needs no Windows App Runtime. Bindings come from
the Windows SDK metadata only (`spikes/system-island/filter.txt`, generated by
`cargo run -p winui-bindgen`); the exe embeds a manifest with `maxversiontested` and no runtime
classes.

| Check | Result |
|---|---|
| `WindowsXamlManager.InitializeForCurrentThread` + `DesktopWindowXamlSource` attached through the COM interface `IDesktopWindowXamlSourceNative::AttachToWindow`, island child HWND sized on `WM_SIZE` | works |
| Loaded XAML modules | only `Windows.UI.Xaml.dll` and `Windows.UI.Xaml.Controls.dll`; no `Microsoft.UI.*` |
| Typing; Tab between text boxes with `IDesktopWindowXamlSourceNative2::PreTranslateMessage` in the loop | works; without it Tab does not move focus (same as WinUI 3) |
| `Panel` subclass in Rust (composition, measure/arrange overrides) wrapping `ToggleButton`s | works; toggling works |
| `ContentDialog` with the island's `XamlRoot`, closed with Esc | works |
| `DispatcherQueue.GetForCurrentThread` after island init; `TryEnqueue` from a worker thread | works (no controller needed) |

Differences found: the system `IFrameworkElementOverrides` has no `GoToElementStateCore` (the
system framework has it on a separate `IFrameworkElementOverrides2`); the controls are styled with the system's
older (Windows 10) templates, since `XamlControlsResources` is a WinUI 2 package. From the SDK
metadata, `NumberBox`, `RadioButtons` and `TabView` are not in the system framework (WinUI 2
only); `Pivot`, a `RadioButton` group and a `TextBox` with a number input scope replace them.

The backend split that followed (`crates/a2ui-uwp`, now archived in `archive/system-xaml`, see
`design.md` §8a) runs every sample on
the system framework: typing and actions, `@checks`, radio groups, the number field, slider,
`Pivot` tabs, chips, date and time pickers, Markdown, video playback and modals. `a2ui_uwp.dll`
activates through `a2ui-uwp-host.manifest` in a C++ console host, and `a2ui_uwp.lib` links with
an activation handler. (The static entry points were renamed to `A2uiWinUIGetActivationFactory`
and `A2uiUwpGetActivationFactory` at that point; older notes above say `A2uiGetActivationFactory`.)

## Manifest-free activation (`A2ui.WinUI.dll`) and a C# host (`spikes/cs-app`)

Both projections fall back, when `RoGetActivationFactory` finds a class unregistered, to the DLL
named after the class's namespace: C++/WinRT's `get_runtime_activation_factory_impl` tries
`A2ui.WinUI.dll`, then `A2ui.dll`, beside the exe (`LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`) and calls its
`DllGetActivationFactory`; CsWinRT does the same. So the library ships as `A2ui.WinUI.dll`
(Cargo builds `a2ui_winui.dll`, as a crate name cannot hold a dot; the file is renamed when
staged), and hosts add nothing to their manifest for it.

| Check | Result |
|---|---|
| `spikes/xaml-app` (C++/WinRT, compiled XAML) with `A2ui.WinUI.dll` beside the exe and no library entries in its manifest | renders both views; the DLL loads from the exe folder |
| `spikes/cs-app` (C#, .NET 8, WinUI 3, unpackaged, self-contained): CsWinRT 2.2.0 generates the projection of `A2ui.WinUI.winmd` at build time (`CsWinRTInputs`, `CsWinRTIncludes`); `A2ui.WinUI.dll` beside the exe, no manifest entries | `new Renderer()`, `ProcessMessage`, `SurfaceCreated` (its `Content` added to the page), `ClientMessage` (a `signup` action) all work |

The C# app restores from local folders only, like the C++ one: the Windows App SDK 2.7.0
component packages (`Microsoft.WindowsAppSDK.WinUI`, `.Runtime`), `Microsoft.Windows.CsWinRT`
2.2.0, which matches the WinRT.Runtime (2.2.0) of the Windows SDK reference pack for
`net8.0-windows10.0.26100.0`. Nothing of .NET is in the library or its build.

## The NuGet package, consumed (`A2ui.WinUI` from `target\nuget`)

Both spikes now use the library only through its package (`PackageReference A2ui.WinUI`,
restored from `target\nuget`, which `tools\pack.ps1` fills; their `build.cmd` packs first). The
package keeps its version while it changes, so `build.cmd` drops the extracted copy from the
NuGet cache and forces the restore.

| Check | Result |
|---|---|
| `spikes/xaml-app` (C++/WinRT, compiled XAML): C++/WinRT projects the package's winmd, the XAML compiler resolves `a2ui:SurfaceView` from it, the package's MSBuild file copies the x64 `A2ui.WinUI.dll` beside the exe | renders both views; `ClientMessage` (`signup`) reaches the page |
| `spikes/cs-app` (C#): CsWinRT 2.2.0 (referenced by the app) generates the projection from the package's winmd; NuGet copies `runtimes/win-x64/native/A2ui.WinUI.dll` | renders the surfaces; `ClientMessage` (`signup`) reaches the handler |
| `spikes/xaml-app` built with `build.cmd static` (`A2uiWinUILinkage=static`; `a2ui_winui::use_static_library()` in the `App` constructor) | links the package's release `a2ui_winui.lib` into a `/MDd` debug app (8.9 MB exe); no A2ui DLL loaded; renders and gets `ClientMessage` |
| A C# app without `Microsoft.Windows.CsWinRT` | the package warns (`reference the Microsoft.Windows.CsWinRT package`) before the compile errors on `A2ui.*` |

Findings: the warning runs before `PrepareForBuild`, since a XAML app's first compile pass fails
before `CoreCompile` without the projection. A build of the C# spike right after it changed from
copying the DLL itself to the package left the DLL out once (incremental state of the old
project); clean builds and later builds copy it.

## Handlers and the .NET collector (`CsApp.exe --gc`)

`spikes/cs-app` with `--gc` makes renderers and views whose handlers capture them, drops them,
collects four times (`GC.Collect`, `WaitForPendingFinalizers`, a pause for the UI thread), and
reports. The library was built with its `trace` feature (`A2UI_WINUI_TRACE` names the log), once
before and once after handlers moved to tracker handles of the objects' XAML bases.

| Check | Before | After |
|---|---|---|
| 5 renderers, each with `SurfaceCreated` and `ClientMessage` handlers capturing it, dropped | 0 of 5 collected | 5 of 5; each released on the finalizer thread, its state dropped on the UI thread |
| 3 `SurfaceView`s (not in the tree), each with a `ClientMessage` handler capturing it, dropped | 0 of 3 | 3 of 3 |
| A renderer held only by XAML (a view's `Renderer` in the tree), handler capturing it | alive, raises events after the collections | same |
| That view's `ClientMessage` handler (capturing the view) after the collections | called | called |
| A handler removed with `-=`; a renderer disposed (`Close`) with a handler | not called | not called |
| 2 views subscribed to a renderer (not in the tree), dropped; a renderer with custom components (`ComponentRequested`, 3 requests), dropped | — | the views' 6 handlers are removed on the finalizer thread, their 6 tracker handles deleted on the UI thread when the renderer next raises events; the 6 renderers' states are dropped on the UI thread (trace); the arguments' elements are released on the finalizer thread; nothing leaked |

`CsApp.exe --media` serves a 20 s tone from the app (`http://localhost:8765`), plays it in an
`AudioPlayer`, and reads the peak of the process's audio session (Core Audio meter):

| Check | Peak |
|---|---|
| Playing | 0.244 |
| Its surface removed from the tree, renderer kept | 0.244 (plays on) |
| After `Dispose()` (`Close`) | 0 |
| A second player, its surface removed and its renderer dropped: the collector releases the renderer, its state is dropped (on the UI thread) | 0 |

A renderer in a local variable whose surface the host shows (`ShowLocal` in `--gc`; a Button
with an action), then four collections, then the button invoked through its automation peer:

| Check | Before | After |
|---|---|---|
| Surface still in the page | no message (the renderer was collected) | 1 message |
| Surface removed from the page before the collections | no message, renderer collected | same |

Custom components drawn by the host (`MakeCustomControls`: a C# `Button` subclass per request,
whose liveness a `WeakReference` shows), its renderer dropped, collections until all are gone (20
at most), four runs each:

| Library | Controls whose `Click` handler keeps the argument | Controls without handlers |
|---|---|---|
| State dropped on the UI thread, argument holds elements strongly | 1 of 3 collected (the argument → presenter → control → handler → argument cycle) | 3 of 3 |
| State dropped on the finalizer thread | 1 or 3 of 3, varying by run | 1 or 3 of 3, varying by run: the tree released off its thread is not reliably destroyed |
| State dropped on the UI thread, argument holds elements weakly | 3 of 3 | 3 of 3 |
| Elements held in tracker handles of the renderer's base (current) | 3 of 3 | 3 of 3 |

A page object that owns a renderer and handles its custom controls' `Click` with an instance
method (renderer → its elements → control → page → renderer), three pages, dropped: 0 of 3
collected while the state held its elements strongly, 3 of 3 (three runs) with the elements in
tracker handles. Until the Row's `FlexPanel` implemented `IReferenceTrackerExtension`, the page
whose control sat under the Row stayed: XAML takes a composed object without it as held natively.

Benchmark (`CsApp.exe --bench`, release), medians, three alternating runs each:

| | Strong references | Tracker handles |
|---|---|---|
| Build a 500-row surface (~2,000 components) | 114 to 122 ms | 116 to 119 ms |
| Replace the data of its 500 Texts | 15.4 to 16.8 ms | 13.9 to 16.0 ms |
| Scroll a 1,000-item List to its end in 100 steps | 157 to 183 ms | 158 to 161 ms |

With the elements in tracker handles: the media test still falls silent when the renderer is
collected; `spikes/xaml-app` (as a DLL, and linked statically) and `tools/a2ui-player` render and
act; a 200-item List scrolls and its last item acts.

Also unchanged after: `spikes/xaml-app` (renderer in a XAML resource, C++ handlers) renders and
gets `ClientMessage`; `tools/a2ui-player` (Win32 host, Rust handlers) renders and prints the
action.

## Element trees in reference tracking (`CsApp.exe --tracker-experiment`)

Could a renderer's element tree take part in XAML's reference tracking, so that a cycle through
it (renderer → its surface's elements → a host control → its handler → a page object → the
renderer) is collected? The spike builds such a cycle with a real `Renderer` and a `Border` root
holding a C# `Button` subclass, then drops it and collects (20 rounds at most), three cycles per
case, three runs (same results each run):

| How the root is held | Collected |
|---|---|
| In a tracker handle of the renderer's XAML base (`ITrackerOwner`), nothing native holding an element | 6 of 6 (control and page), on the first collection |
| Same, plus one native strong reference to the root (`Marshal.AddRef`, as the Rust state holds elements today) | 0 of 6 |
| A native strong reference only (today) | 0 of 6 |
| In a tracker handle only, the app keeping the page (so the renderer) | 0 of 3, and the controls still respond to clicks |

So XAML reports a tracker handle's tree as the renderer's references, and one native strong
reference anywhere in the tree keeps it all alive.
