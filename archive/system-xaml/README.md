# System XAML backend (archived)

The A2UI renderer on the system XAML framework (`Windows.UI.Xaml`, Windows 10 1903+), which
needs no Windows App Runtime: `A2ui.Uwp.*` from `a2ui_uwp.lib` or `a2ui_uwp.dll`. It renders
with the system's own (Windows 10 style) control templates and replaces the WinUI-only
controls: `Pivot` for `TabView`, grouped `RadioButton`s for `RadioButtons`, and a parsing
`TextBox` for `NumberBox`.

WinUI 3 (`crates/a2ui-winui`) is the maintained backend. This one is frozen: no new features,
fixes only when needed. See `docs/design.md` §8a for what differs between the frameworks.

| Path | Contents |
|---|---|
| `xaml-renderer/` | Snapshot of the renderer source as both backends shared it (`cfg(xaml = ...)`) |
| `a2ui-uwp/` | Backend (`backend.rs`) and API (`idl/A2ui.Uwp.idl`, committed `winmd/`); `a2ui_uwp.lib` |
| `a2ui-uwp-dll/` | `a2ui_uwp.dll` (exports `DllGetActivationFactory` and `A2uiUwpGetActivationFactory`) |
| `uwp-bindings/` | Generated bindings (committed) |
| `player/` | `a2ui-uwp-player <file> [--delay <ms>]`; also writes `a2ui-uwp-host.manifest` and `a2ui-uwp-host-static.manifest` for hosts built outside Cargo |
| `system-island/` | The original island spike |

It is a workspace of its own (the main workspace excludes it) and depends on the main
repository's `crates/a2ui-core` by path:

```powershell
cd archive\system-xaml
cargo build
.\target\debug\a2ui-uwp-player.exe ..\..\spec\a2ui-1.0\examples\login-form.json
```

The git tag `system-xaml-final` is the last commit where both backends shared one renderer
source; it also has the bindgen step for `uwp-bindings` (`tools/winui-bindgen`, the derived
filter and `uwp-extra.txt`) and the C++ client's `uwp` mode (`spikes/cpp-client`).
