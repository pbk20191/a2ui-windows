# Third-party Windows metadata

Pinned `.winmd` files that the generator (`tools/winui-bindgen`) and language-projection tests
read. They are committed so that regenerating bindings needs no download. Each folder keeps the
license that ships with its NuGet package.

| Folder | NuGet package(s) | Files |
|---|---|---|
| `WindowsAppSDK-2.7.0` | `Microsoft.WindowsAppSDK.WinUI` 2.7.0 (`metadata/`) | `Microsoft.UI.Xaml.winmd`, `Microsoft.UI.Text.winmd` |
| | `Microsoft.WindowsAppSDK.InteractiveExperiences` 2.7.0 (`metadata/10.0.18362.0/`) | `Microsoft.UI.winmd`, `Microsoft.Foundation.winmd`, `Microsoft.Graphics.winmd` |
| | `Microsoft.WindowsAppSDK.Foundation` 2.7.0 (`metadata/`) | `Microsoft.Windows.ApplicationModel.Resources.winmd` |

`stubs/` is ours, not third-party: `Microsoft.Web.WebView2.Core.rdl` names the seven WebView2 types
that `Microsoft.UI.Xaml.winmd` refers to, without members, and `cargo run -p winui-bindgen` compiles
it to `Microsoft.Web.WebView2.Core.winmd`. `cppwinrt` needs those names to load the WinUI metadata;
nothing here uses WebView2, so the real `Microsoft.Web.WebView2` package is not needed.

To upgrade: download the new packages from nuget.org, replace the files, rename the folder, update
`tools/winui-bindgen/src/main.rs`, and regenerate. The Windows App Runtime payload for
self-contained builds is not stored here; it is downloaded at build time.
