# A2ui.WinUI

Renders [A2UI](https://a2ui.org) v1.0 surfaces (agent-generated UI) with WinUI 3 controls. A
native WinRT component: `A2ui.WinUI.winmd` and `A2ui.WinUI.dll` (x64, ARM64), or a static library
for C++, no .NET inside.
It needs the Windows App SDK 2.7 or later (WinUI), which the package depends on.

The library's classes need no manifest entries: C++/WinRT and CsWinRT activate them from
`A2ui.WinUI.dll` beside the app.

## C++/WinRT

Reference the package; the C++/WinRT headers (`winrt/A2ui.WinUI.h`) are generated from its
metadata, and the DLL is copied to the output folder.

```cpp
A2ui::WinUI::Renderer renderer;
renderer.SurfaceCreated([&](auto&&, A2ui::WinUI::Surface const& surface) {
    panel.Children().Append(surface.Content());
});
renderer.ClientMessage([](auto&&, A2ui::WinUI::ClientMessageEventArgs const& args) {
    // send args.Json() to the agent
});
renderer.ProcessMessage(json); // each message from the agent
```

To link the library statically instead of using the DLL, set `A2uiWinUILinkage` to `static` in
the project, include `a2ui_winui.h`, and route the library's classes to it before the first one
is created (at the start of the `App` constructor, say):

```xml
<PropertyGroup><A2uiWinUILinkage>static</A2uiWinUILinkage></PropertyGroup>
```

```cpp
#include <a2ui_winui.h>
a2ui_winui::use_static_library();
```

In markup, `A2ui.WinUI.SurfaceView` shows one surface: `<a2ui:SurfaceView Renderer="{StaticResource
Agent}" SurfaceId="…"/>` with `xmlns:a2ui="using:A2ui.WinUI"`.

## C#

Reference the package and `Microsoft.Windows.CsWinRT` (2.2.0 or later), which generates the C#
projection at build time:

```xml
<PackageReference Include="A2ui.WinUI" Version="…" />
<PackageReference Include="Microsoft.Windows.CsWinRT" Version="2.2.0" />
```

```csharp
var renderer = new A2ui.WinUI.Renderer();
renderer.SurfaceCreated += (sender, surface) => panel.Children.Add(surface.Content);
renderer.ClientMessage += (sender, message) => SendToAgent(message.Json);
renderer.ProcessMessage(json);
```

Handlers may capture the renderer or the view they are added to: the renderer and `SurfaceView`
take part in XAML's reference tracking, so the .NET collector frees such cycles once nothing
else holds them, and a surface on screen keeps its renderer. The controls you draw for custom
components (`ComponentRequested`) are held the same way: their handlers may reach your page and
its renderer. `Dispose()` (`Close`) releases a renderer's state and handlers at once.
