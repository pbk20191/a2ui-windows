# a2ui-windows — Design (Milestone 1)

Status: draft for review · 2026-11-25

## 1. Goal

A native Windows renderer for [A2UI](https://a2ui.org) v1.0, shipped as a **Windows library**
(DLL and static library) with a **WinRT interface**, so any language that can consume WinRT
(C++/WinRT, C#/CsWinRT, Rust/windows-rs, raw COM from C, …) can render agent-generated UI with
**WinUI 3 XAML controls** (Windows App SDK) inside its own windows.

Constraints:

- No separately installed runtime: no .NET, and the Windows App Runtime is shipped beside the
  application (self-contained), not installed machine-wide.
- Written in Rust, calling WinUI 3 (`Microsoft.UI.Xaml`) directly through a projection generated
  with `windows-bindgen` from the Windows App SDK metadata. No XAML markup files; the control
  tree is built in code.
- Prefer WinRT and higher-level libraries over raw Win32.
- One message loop on the UI thread — the host's. No recursion where an explicit stack or queue
  works.
- Minimal tests: a few fast tests of normal behaviour.

## 2. What A2UI v1.0 requires of a renderer

Reference: `specification/v1_0` and `catalogs/basic/v1` in
<https://github.com/a2ui-project/a2ui>.

**Agent → renderer** (one JSON envelope per message, `"version": "1.0"`, exactly one key):

| Message | Fields | M1 |
|---|---|---|
| `createSurface` | `surfaceId`, `catalogId?`, `sendDataModel?`, `components?`, `dataModel?` | yes |
| `updateComponents` | `surfaceId`, `components[]` (flat adjacency list, one `id: "root"`) | yes |
| `updateDataModel` | `surfaceId`, `path?` (JSON Pointer, default `/`), `value` (`null` removes) | yes |
| `deleteSurface` | `surfaceId` | yes |
| `callRendererFunction` | `functionCallId`, `surfaceId?`, `callFunction` | reply with error `INVALID_FUNCTION_CALL` |
| `agentFunctionResponse` | `functionCallId`, `value` \| `error` | ignored (no agent calls in M1) |

**Renderer → agent**: `action` (`name`, `surfaceId`, `sourceComponentId`, `timestamp`,
resolved `context`), `error` (`code`, `message`, `surfaceId?`), `rendererFunctionResponse`.
`callAgentFunction` is not sent in M1.

**Data binding**: a property value is a literal, `{"@path": "/ptr"}` or
`{"@call": "fn", "args": {…}}`. Children are an explicit id list or a template
`{"componentId", "path"}` (one instance per array item; relative paths resolve inside the
item). Input components write to the local data model immediately; nothing is sent until an
action fires. With `sendDataModel: true` the host attaches the surface's data model to outbound
messages (exposed via `GetDataModel`, see §5).

## 3. Milestone 1 scope

In:

- Parsing and applying the four surface messages; ordering by arrival; buffering until `root`
  exists; skipping invalid child references; `INTEGRITY_ERROR` on duplicate `surfaceId`.
- Data model (JSON), JSON Pointer read/write, `@path` bindings, templates, two-way input binding.
- Basic catalog components (table in §4), `@accessibility`, `@checks` on `Button`.
- Functions: `formatString`, `and`, `or`, `not`, `required`, `regex`, `length`, `numeric`,
  `email`, system `@index`.
- Hosting a surface as a `UIElement` (WinUI 3 hosts) or inside a host `HWND` (any other host),
  see §6.
- WinRT API (§5), `cdylib` + `staticlib`, `.winmd`.
- A small player tool that feeds a JSONL file to the library, for manual testing.
- The catalog's simple Markdown in `Text` (headings, paragraphs, lists, quotes, fenced code;
  bold, italic, strikethrough, inline code). Links show their label only, as the catalog
  excludes links, images and HTML.
- `Video` and `AudioPlayer` playback with `MediaPlayerElement` (no autoplay).

Milestone 2 (protocol conformance, against `spec/a2ui-1.0/docs/a2ui_protocol.md` and the
upstream conformance suites in `spec/a2ui-1.0/conformance`, which run as `a2ui-core` tests):

- All basic-catalog functions (`formatNumber`, `formatCurrency`, `formatDate`, `pluralize`,
  `openUrl` with an http/https/mailto/tel allowlist and user activation), the A2UI regex dialect
  and its safety check, the protocol's boolean coercion.
- Data model rules: bounded array indices, stable indices on delete, forbidden segments,
  `DATA_ERROR`.
- Errors to the agent: malformed messages (`VALIDATION_FAILED` with a path,
  `INVALID_FUNCTION_CALL`), `INTEGRITY_ERROR`, `CATALOG_NOT_FOUND`, `EXPRESSION_ERROR` for
  bindings (once per message until the components change).
- `callRendererFunction`: basic-catalog functions are `rendererOnly` (the default), so agent
  calls are refused with `INVALID_FUNCTION_CALL`.
- `callAgentFunction` (`a2ui-core/src/agent.rs`): a function the renderer does not implement is
  sent to the agent; the binding is `null` until the answer, identical reactive calls share one
  request and keep the answer for the surface, a failed call is retried only by a new binding
  or new arguments, a pending check is not failing, action calls are always sent anew, and an
  event action resolves its context in order before it is dispatched. Errors are
  `EXPRESSION_ERROR` with the `functionCallId`.
- `sendDataModel`: `ClientMessageEventArgs.RendererDataModel`.
- Live regions announce content changes (`LiveRegionChanged`).
- Component validation against the basic catalog schema (`a2ui-core/src/schema.rs`): property
  types, required properties, enum values and UAX #31 ids are always checked; unknown component
  types, functions and properties only in strict mode (`Document::set_strict`, off by default).
  A message with an invalid component is refused whole with `VALIDATION_FAILED` and its path.
  Strict mode also checks the tree the message would leave: a `root` exists, every child
  reference names a component (`INTEGRITY_ERROR`), nothing contains itself
  (`RECURSION_LIMIT_EXCEEDED`), and the components it sends are reachable from `root` (ones sent
  earlier may be left behind, since no message deletes components).
- Custom catalogs: `Renderer.AddCatalog` (`Document::add_catalog`) loads a catalog document for
  surfaces created afterwards; a surface keeps the catalogs it was created with. Loading refuses
  names that are not UAX #31 identifiers, `$ref`s outside the catalog and `common_types.json`,
  and `requiresUserActivation` on a function the agent may call; `anyComponent`/`anyFunction`
  unions limit what the catalog offers. Components resolve to their `@catalogId`, else the
  surface's catalog (the basic catalog when it names none); an unknown one is
  `CATALOG_NOT_FOUND`. `allowedParents`/`allowedChildren` are checked for every link a message
  makes (`UNALLOWED_PARENT`, `UNALLOWED_CHILD`, `Surface` above `root`), in any mode.
  `Capabilities` lists every catalog id and the added catalogs as `inlineCatalogs`.
- Functions run locally only in the basic catalog or a catalog that declares them (the basic
  implementations, by name); others go to the agent. A declared function is refused with
  `EXPRESSION_ERROR` when `agentOnly`, when it needs user activation outside an action, or when
  its resolved arguments do not fit its schema; the arguments are sent with the schema's
  defaults. `${...}` calls resolve to the enclosing `formatString`'s catalog.
- Components whose type the renderer does not draw raise `ComponentRequested`: the host sets
  the element (the content of a renderer-owned `ContentPresenter`, which shows the type name
  until then and again when the element is cleared), gets child
  elements with `GetChild`, and writes values and runs actions through the args. Explicit child
  references and `ChildList` templates are expanded as for the basic containers.
- `Renderer.Strict` turns strict mode on.

Out (later):

- Checking the resolved arguments of local functions against the catalog before they run;
  `callRendererFunction` for catalog functions the agent may call; locale-aware formatting.
- Any transport. The library is transport-agnostic: the host moves JSON strings.

## 4. Component mapping

| A2UI | WinUI 3 (`Microsoft.UI.Xaml.Controls`) | Notes |
|---|---|---|
| `Text` | `TextBlock`; `RichTextBlock` for formatted Markdown | `variant`: `caption` → `CaptionTextBlockStyle`, `body` → `BodyTextBlockStyle` |
| `Image` | `Image` + `BitmapImage` | `fit` → `Stretch`; `variant` → size presets; `avatar` clipped round |
| `Icon` | `FontIcon` (Segoe Fluent Icons) / `PathIcon` | name → glyph table; `{svgPath}` → `PathIcon` |
| `Video`, `AudioPlayer` | `MediaPlayerElement` (compact controls) | `posterUrl`; audio shows `description` above the controls; playback stops when the component goes away |
| `Row` | `FlexPanel` (horizontal) | `justify`, `align`, child `weight`; text shrinks and wraps on overflow |
| `Column` | `FlexPanel` (vertical) | `justify`, `align`, child `weight` |
| `List` | `ItemsRepeater` (`StackLayout`) in `ScrollViewer`; a vertical List inside another List's item without one | `direction`; only items in view are in the visual tree, and an item is built only when the repeater asks for it, whether the List names child ids or repeats a template over a data list (see *Lists* below). Each item sits in an `ItemContainer`, which is the list item assistive technology sees, whatever the child (a `Row`, `Column` or `Card` has no automation peer of its own): it gets `AutomationProperties.PositionInSet`/`SizeOfSet`, is labelled by the first text or control inside it (`LabeledBy`, so the name follows data changes), and is not a tab stop. Tab visits every control in the List (`TabFocusNavigation = Local`; the repeater's default stops at one). The container shows a hover highlight; it has no selection here |
| `Card` | `Border` | card brush, corner radius, padding from theme resources |
| `Tabs` | `TabView` | non-closable tabs |
| `Modal` | trigger inline + `ContentDialog` | `XamlRoot` taken from the hosted content |
| `Divider` | `Rectangle` 1 px | `axis` |
| `Button` | `Button` | `primary` → `AccentButtonStyle`; `borderless` → subtle style; disabled when `@checks` fail |
| `TextField` | `TextBox` / `PasswordBox` / `NumberBox` | `shortText`, `longText` (multi-line), `obscured`, `number` |
| `CheckBox` | `CheckBox` | two-way `value` |
| `ChoicePicker` | `RadioButtons` / `CheckBox` group / `ToggleButton` chips (wrapping) | `variant` × `displayStyle`; `filterable` deferred |
| `Slider` | `Slider` | `min`, `max`, `steps` → `StepFrequency` |
| `DateTimeInput` | `CalendarDatePicker` + `TimePicker` | ISO 8601 string in the data model |

`FlexPanel` is the renderer's own `Panel` subclass (COM composition, measure/arrange overrides),
because WinUI has no panel whose children shrink to fit or wrap. On a full line, shrinkable
children (text, containers, inputs) are capped widest first, but not below their longest word;
weighted children share the free space. Chips and a date+time pair wrap onto further lines.
In a Win32 island the surface sits in a vertical `ScrollViewer`.

`@accessibility` → `AutomationProperties.Name` (`label`), `.HelpText` (`description`),
`.LiveSetting` (`live`), `.AccessibilityView = Raw` (`hidden`: out of the accessibility tree,
still visible). When the content inside a live region changes (the evaluated properties of the
region or a component under it), the region raises `LiveRegionChanged` on its automation peer
so Narrator reads it; a region without a peer (a Card is a `Border`) has the changed elements
raise it instead, with the region's setting. Creating the region announces nothing.

**Update strategy.** A2UI already identifies every component by `id` and sends incremental
updates, so no virtual tree is needed. The renderer keeps a map
`(surfaceId, componentId, templateScope) → UIElement`. `updateComponents` patches properties of
the existing element when the component type is unchanged and replaces it otherwise;
a data change (`updateDataModel` or an input writing its bound value) updates only the elements
whose last update read an overlapping path: evaluation records every path read through the
`Scope`. A change that can alter a template list's length (the list, an ancestor, or a whole
item) or a data-dependent control type falls back to a full reconcile. Tree walks use an
explicit stack.

**Lists.** A `List` builds an item only when its repeater shows it, and reuses the elements of
items scrolled away; child ids and a template over a data list go the same way (an item is a
child, in the List's scope, or the template, in its data list item's). The containers come from
the framework; what goes in them (A2UI components, built by the renderer) the List keeps track of:

- The repeater's `ItemTemplate` is the List's own `IElementFactory`. It gets each item's
  container (an `ItemContainer`, not a tab stop) from a `RecyclingElementFactory` with a
  `RecyclePool`, and gives containers back to it. Windows App SDK documents both types as
  experimental, so they are not in the stable metadata; `recycling.rs` has stand-ins with the
  same operations and names, so that moving to the real types changes only what is constructed.
  Underneath is a `DataTemplateSelector` (stable, itself an element factory) over a
  `DataTemplate` of the container per key: the selector picks an item's template by its key
  and gives a container back to the template that made it, and each template keeps the
  containers given back to it as hidden children of their repeater, so showing one again
  raises no `Loaded`/`Unloaded`.
- The template key of an item (`SelectTemplateKey`) is its shape: the control type of each of
  its components (data can change it, as with Markdown text or an input's variant). A container
  given back is handed out again for an item of the same shape, whose elements fit it without
  any being replaced. While the renderer is busy the shape is unknown and the key is empty.
  Computing the shape traverses the item and evaluates each component's control type (as a
  binding's first evaluation, recording the data paths read, errors and agent-call state); the
  item's building, which follows at once, takes all of it over instead of doing it again. Only
  the realized items of Lists inside reused elements, which are not part of the shape, are
  traversed then.
- The traversal does not expand a List: it visits only the items the List realized. The
  repeater's items are the indices `0..n`, which a small observable vector computes on demand
  (`index_vector.rs`) instead of boxing every index of a long data list; items are added or
  removed at the end when `n` changes, and other items altogether (other child ids, another
  template) reset them.
- A vertical List inside another List's item has no `ScrollViewer` of its own: it scrolls with
  that List, which realizes its items through the effective viewport. A horizontal List and a
  vertical one elsewhere keep theirs (a host may give the surface a fixed height).
- `GetElement` builds item `i` in its container in the renderer state: its subtree is traversed
  with the item's scope and its nodes created or updated, like any other node. The container
  gets the item's position (`PositionInSet`/`SizeOfSet`) and label.
- `RecycleElement` queues the container. The next time the view looks at the List, the item's
  nodes move out of the view and are parked with their container, keyed relative to the item's
  scope (its data list item's, or the List's for a child); the elements stay in it. When the
  item's template hands that container out for another item, the parked nodes get the new
  item's keys and are updated in place (elements
  whose control type differs, and nodes the new item lacks, are replaced or dropped). A node's
  event handlers read its target (data path, index) when they fire, so a reused input writes to
  its new item, and a custom component is asked for again. (`DataContext` could carry the item's
  data path down to the handlers instead, but it is inherited through the visual tree: a modal's
  content, shown in a dialog, would lose it.)
- A List inside a parked item has no key while parked: its repeater's requests are left
  unbuilt until the item is shown again. The factory's requests are checked against the List
  they belong to, so a parked List never takes the items of the List that now has its old key.
- `GetElement` runs inside XAML's layout. When the renderer is busy (layout run from inside its
  own work), the container is handed out empty and the item is built once the work is done.
  The events of building an item (`ComponentRequested`, messages to the agent) are raised after
  the layout, from the dispatcher queue: a handler calling back into the renderer would change
  the tree, or wait on what the layout holds, from inside it. One component that fails does not
  keep the rest of the item from being built.
- Parking an item resets what belongs to the item shown, not to the elements: media stops, a
  `Tabs` goes back to its first tab, and an open modal of the item closes. A value the
  renderer sets on a reused input echoes back as an edit (a `TextBox` reports it later); a
  write that changes nothing (the same value, or text equal to what the value shows) is
  dropped and does not mark the input touched. Controls also clear values the new item does
  not have (an `Image`'s source and size, a date picker's limits).
- A host-drawn component's `Write` and `Activate` follow its node when the element is reused
  for another item. When the host sets its element, the List item is labelled again by it.
- The repeater makes each container's `DataContext` its item's data (an index); it is cleared
  when the element is prepared, so elements inside (a host's) inherit the page's.
- Two Lists that repeat the same template over the same data (or name the same child) have the
  same keys for an item: the List that builds it first shows it. A List that repeats itself
  through its template is expanded once.
- Item shapes are capped per List (`MAX_SHAPES`): each has its own containers, given back ones
  included, so very varied data would otherwise keep many items it scrolled past.
- The cost of a List is that of the items in view (and the repeater's cache), not of
  its data list. Per-item UI state that is not in the data model (focus, an input's `touched`
  state) does not survive the item leaving the view.

## 5. WinRT interface

Defined in MIDL 3 (`crates/a2ui-winui/idl/A2ui.WinUI.idl`) as the reviewed source, compiled to
`A2ui.WinUI.winmd` by the generator tool with the Windows SDK's `midl.exe` and `mdmerge.exe`
(referencing the SDK's API contracts and the Windows App SDK metadata), implemented in Rust with
`windows-core` `#[implement]`. MIDL, unlike `windows-rdl`, writes each runtime class's members
into the metadata, which XAML compilers need to resolve `SurfaceView`'s properties and event in
markup; mdmerge resolves type references to the contract assemblies those compilers load. The namespace is `A2ui.WinUI` rather than
`A2ui.Windows`, so that `Windows.*` paths inside it stay unambiguous.

```text
namespace A2ui.WinUI
{
    runtimeclass Renderer : IClosable
    {
        Renderer();                                    // call on the host's UI thread
        String Capabilities { get; }                   // a2uiRendererCapabilities JSON
        Boolean Strict;                                // strict validation; off by default
        void AddCatalog(String json);                  // a custom catalog for later surfaces
        void ProcessMessage(String json);              // one agent→renderer envelope; any thread
        String GetDataModel(String surfaceId);         // for sendDataModel
        Surface GetSurface(String surfaceId);          // null if absent
        event TypedEventHandler<Renderer, Surface> SurfaceCreated;
        event TypedEventHandler<Renderer, Surface> SurfaceDeleted;
        event TypedEventHandler<Renderer, ClientMessageEventArgs> ClientMessage;
        event TypedEventHandler<Renderer, ComponentRequestedEventArgs> ComponentRequested;
    }

    runtimeclass ComponentRequestedEventArgs           // a component the host draws
    {
        String SurfaceId { get; }
        String ComponentId { get; }
        String Component { get; }                      // its type
        String CatalogId { get; }
        String Properties { get; }                     // evaluated, as a JSON object
        Microsoft.UI.Xaml.UIElement Element;           // set the element to show
        Microsoft.UI.Xaml.UIElement GetChild(String componentId);
        void Write(String property, String json);      // to the path the property binds
        void Activate(String property);                // run the action in the property
    }

    runtimeclass Surface
    {
        String SurfaceId { get; }
        Microsoft.UI.Xaml.UIElement Content { get; }   // WinUI 3 hosts: put it in your tree
        void AttachToWindow(UInt64 parentHwnd);        // other hosts: child island in this HWND
        void SetBounds(Int32 x, Int32 y, Int32 width, Int32 height);  // physical pixels
        void Detach();
    }

    runtimeclass ClientMessageEventArgs
    {
        String Json { get; }                           // one renderer→agent envelope
    }

    static class Host                                  // Win32 hosts' message loop
    {
        Boolean PreTranslateMessage(UInt64 message);   // MSG*; keyboard/focus for islands
    }

    runtimeclass SurfaceView : Microsoft.UI.Xaml.Controls.ContentControl
    {
        SurfaceView();
        Renderer Renderer;                             // dependency property
        String SurfaceId;                              // dependency property
        event TypedEventHandler<SurfaceView, ClientMessageEventArgs> ClientMessage;  // this surface's
        static DependencyProperty RendererProperty { get; };
        static DependencyProperty SurfaceIdProperty { get; };
    }

    runtimeclass XamlMetaDataProvider : Microsoft.UI.Xaml.Markup.IXamlMetadataProvider
    {
        XamlMetaDataProvider();
    }
}
```

(Summary of the IDL source. Interface names and GUIDs are fixed with `interface_name` and
`static_name`.)

- **JSON strings at the boundary.** Small, stable ABI while the A2UI spec evolves; every
  language has a JSON library; transports carry JSON anyway.
- `ProcessMessage` parses on the calling thread (throws `E_INVALIDARG` for malformed JSON) and
  enqueues the result on the renderer's `DispatcherQueue`. Protocol errors that A2UI reports as
  messages (unknown surface, duplicate id, …) are raised as `ClientMessage` `error` envelopes.
- All events are raised on the renderer's UI thread; handlers must return quickly.
- Events are raised after the renderer has finished the change, so handlers may call back into
  it. A host call that arrives while the renderer is busy (from a XAML event raised synchronously
  during the renderer's own work) is not dropped. `ProcessMessage` and a custom component's
  `Write` and `Activate` wait and run in arrival order once the work is done. `Strict` and
  `AddCatalog` return a result, so they fail with `E_ILLEGAL_METHOD_CALL` instead. Value echoes
  from built-in controls the renderer is updating are ignored.
- A host typically handles `SurfaceCreated` by placing `Content` in its XAML tree or calling
  `AttachToWindow` on a pane of its window.

**XAML markup.** XAML apps can declare the renderer instead of writing that handler:

```xml
<Page xmlns:a2ui="using:A2ui.WinUI">
  <Page.Resources><a2ui:Renderer x:Key="Agent"/></Page.Resources>
  <a2ui:SurfaceView Renderer="{StaticResource Agent}" SurfaceId="booking"/>
</Page>
```

- `SurfaceView` (a `ContentControl`, by COM composition) shows `GetSurface(SurfaceId).Content`
  and follows `SurfaceCreated`/`SurfaceDeleted` for that id, so it may be declared before the
  agent creates the surface. Both properties are dependency properties (bindable, stylable).
- The XAML parser resolves `a2ui:` types through the application's `IXamlMetadataProvider`.
  `XamlMetaDataProvider` describes `SurfaceView` and `Renderer` the way generated `XamlTypeInfo`
  does (framework base types are name-only stubs). A XAML-compiled app needs nothing for it: its
  compiler generates type info for our classes from the winmd and adds `XamlMetaDataProvider` to
  its `OtherProviders` by itself (verified, `spikes/xaml-app`). The renderer's own `Application`
  for non-XAML hosts includes it, so `XamlReader.Load` markup works there too.
- An app that uses the library: references `A2ui.WinUI.winmd`, ships `a2ui_winui.dll` beside its
  executable and adds the library's classes to its manifest (four `activatableClass` entries;
  unpackaged apps) or package manifest. Unpackaged apps are best built self-contained, which
  merges the Windows App SDK's resources into the app's `.pri`.
- `SurfaceView.ClientMessage` repeats the renderer's `ClientMessage` envelopes whose payload
  names the view's surface, so a page can handle its own surface's actions in code-behind
  (`ClientMessage="OnBookingAction"`). The renderer's event still carries every message.
- Setting a `Renderer` that is closed or belongs to another thread (renderer state is per
  thread; WinUI 3 may run windows on separate threads) fails with `RPC_E_WRONG_THREAD`.
- Theme: the renderer sets theme brushes through styles whose setters are `{ThemeResource}`
  references, never as brush objects, so `RequestedTheme` on a `SurfaceView` (or an ancestor)
  and theme changes apply, and an ancestor's `Resources` may override the brush keys
  (`CardBackgroundFillColorDefaultBrush`, `CardStrokeColorDefaultBrush`,
  `DividerStrokeColorDefaultBrush`).
- Styles follow XAML's own rules. Default variants (body text, the default button) set no
  `Style`, so implicit styles (`<Style TargetType="Button">` in a page's resources) apply.
  Named styles (`TitleTextBlockStyle`, `SubtitleTextBlockStyle`, `CaptionTextBlockStyle`,
  `BodyStrongTextBlockStyle`, `AccentButtonStyle`, `SubtleButtonStyle`) resolve like
  `{StaticResource}`: the nearest ancestor's `Resources` entry, else the application's. The
  lookup runs when the element is loaded. A resource dictionary answers for keys it does not
  define as well (with the framework's value), so only an entry that differs from the
  application's counts as an override.
- Inherited properties (`FlowDirection`, `Language`, `IsEnabled`, and font properties of
  unstyled text) reach the surface like any content.

**Activation, dynamic and static**

- `a2ui_winui.dll` exports `DllGetActivationFactory` (registration-free WinRT manifest, or
  `LoadLibrary` + direct call). Its only load-time imports are OS DLLs: Windows App Runtime
  functions are resolved on first use, and the CRT is linked statically.
- Both the DLL and the static library export
  `HRESULT A2uiWinUIGetActivationFactory(HSTRING classId, IActivationFactory** factory)` so a host can
  activate without registration. A one-function C header ships with it.
- Projections from `A2ui.WinUI.winmd`: C++/WinRT via `cppwinrt` (verified, see
  `spike-results.md`), C# via CsWinRT, Rust via `windows-bindgen`. C++/WinRT hosts route
  activation through `winrt_activation_handler`.
- Static linking (`a2ui_winui.lib`) also needs `kernel32 ntdll userenv ws2_32 dbghelp ole32
  oleaut32 synchronization` and a static-CRT (`/MT`) host.

## 6. Hosting and threading

The library creates **no threads and no message loop**. A `Renderer` belongs to the thread that
constructs it, which must be the host's UI thread and is driven by the host's message loop.

```
any host thread                 host UI thread (host's message loop)
───────────────                 ─────────────────────────────────────
                                Renderer()  ─ ensure DispatcherQueue, XAML, resources
ProcessMessage(json)
  parse + validate
  DispatcherQueue.TryEnqueue ─▶ apply to SurfaceState (a2ui-core)
                                patch WinUI elements
                                user input → two-way binding / action
                                ClientMessage(json) ─▶ host sends it to the agent
```

On construction the renderer prepares the thread, depending on the host:

| Host | Already present | Renderer adds | Surface shown via |
|---|---|---|---|
| WinUI 3 app | `Application`, `DispatcherQueue` | nothing | `Content` |
| Win32 / WPF / WinForms / console | nothing | `DispatcherQueueController.CreateOnCurrentThread`, a minimal composed `Application` (metadata provider delegating to `XamlControlsXamlMetaDataProvider`, `XamlControlsResources` merged), `WindowsXamlManager.InitializeForCurrentThread` | `AttachToWindow` (`DesktopWindowXamlSource` child of the host HWND) |

The composed-`Application` technique is the one `windows-reactor` uses
(`crates/libs/reactor/src/native/app_shim.rs` in windows-rs) and is our reference. Win32 hosts
must call `Host.PreTranslateMessage` in their loop so Tab, arrow keys and accelerators reach the
island.

Each step is skipped when the thread already has it, so preparing a thread again is cheap. In
the Windows App SDK a thread's XAML runtime lives until the thread's `DispatcherQueue` shuts
down. Holding the `WindowsXamlManager` does not keep it alive (`InitializeForCurrentThread`
returns the same manager until then), and the runtime holds the `Application` it was given. So
the library keeps one object per thread: the `DispatcherQueueController` it created, if it
created one. Releasing that controller shuts the queue down, so it is kept until the thread
exits. A host that creates its own queue owns it, and the library keeps nothing.

Renderer state has no global registry. Each `Renderer` object owns its state, which is used only
on its UI thread. Event handlers, which WinRT requires to be agile, hold the renderer and views
weakly. Caches belong to their users: compiled `regex` patterns to the surface, theme styles to
the view. Each `Document` compiles the basic catalog, unless one compiled catalog is shared
through `Document::with_basic_catalog`. The process-wide state that remains is the registration
of the `SurfaceView` dependency properties (XAML registers each once per process) and the two
lazily resolved Windows App Runtime exports.

Hosts may release the library's objects on any thread: .NET releases them on its finalizer
thread. Single XAML objects released there are destroyed (the XAML bases of `Renderer`,
`SurfaceView` and `Surface`), but a renderer's state is not released there: it holds its surfaces'
element trees, and a tree whose last references went on the finalizer thread was not reliably
destroyed (in the C# spike, host controls in such a tree stayed alive in some runs through twenty
collections; never when the UI thread released it), and its `Drop`s call XAML (stopping media,
revoking element handlers). Released elsewhere, the state is posted to its thread's
`DispatcherQueue`, taken from the renderer's XAML base when it is created (the base is released
before the state), and dropped there (`on_thread.rs`); only when that queue no longer runs work
(the thread is shutting down) is it leaked. What the state shares with objects XAML holds (a
List's element factory and template selector hold its `ListLink`) is behind `Arc` and `Mutex`.

Removing a handler works on any thread too (see below). A `ComponentRequested` argument holds the
component's presenter and children weakly (the state owns them): a host control whose handler
keeps the argument (to `Write` or `Activate` from its events) and the argument then do not keep
each other alive through the presenter once the renderer is gone.

**Elements held for the renderer.** The state keeps no XAML object of its surfaces strongly: each
element, panel, List container, item template and template selector it keeps is in a tracker
handle of the renderer's XAML base (`tracker::Tracked`), which keeps it as long as a strong
reference would, but as a reference of the renderer in XAML's eyes. So a host's page that owns a
renderer and handles the events of the controls it draws for custom components (renderer → its
elements → the control → its handler → the page → the renderer) is collected once nothing else
holds the page. Anything native holding an element strongly would keep it and all it references
alive, so:

- element event handlers are registered for as long as their element lives, without a revoker
  (a windows-rs `EventRevoker` holds its source): they hold only the node's `TargetCell`, and a
  named style's `Loaded` handler reads the current style from a shared cell instead of being
  registered again;
- the composed XAML objects (`Renderer`, `Surface`, `SurfaceView`, the Row/Column `FlexPanel`, a
  List's template selector) implement `IReferenceTrackerExtension`: without it XAML takes a
  composed object as held natively, and keeps what it holds (in the spike, a custom control under
  a Row stayed alive until `FlexPanel` had it);
- what stays strong is held while the surface is on screen anyway: an open modal's dialog, the
  Win32 island, a shown surface's hold on its renderer.

The state reaches the base through a pointer it does not reference (a reference would keep the
renderer alive), marked gone when the renderer is released; elements the state still lists then
are not touched (XAML released them with the base). Getting an element from its handle costs one
call; the benchmark (`CsApp.exe --bench`) shows no difference within its noise.

**Handlers and the .NET garbage collector.** A .NET handler that captures what raised it
(`renderer.ClientMessage += (s, e) => …renderer…`) makes a cycle across the COM boundary: the
renderer holds the delegate's COM wrapper, which roots the delegate, which holds the renderer's
wrapper; the collector cannot see the native half, so neither is ever freed. XAML has the same
problem with its own objects and solves it with reference tracking, which it lends to types
derived from `DependencyObject`. So `Renderer` and `Surface` compose a `DependencyObject` (as
`SurfaceView` composes a `ContentControl`), and all three (`Surface` holds no handlers yet):

- keep their handlers in tracker handles of their XAML base (`ITrackerOwner`): XAML reports them
  to the collector as references of the object, so a cycle through them is garbage when nothing
  else holds the object, and is kept when something native does (a XAML property, a resource
  dictionary, a C++ host);
- implement `IReferenceTrackerExtension`, which tells XAML that the outer object is the
  controlling unknown and that its `Release` returns the real reference count.

A handler added off the UI thread (no XAML base at hand) is held strongly, as before. Tracker
handles are XAML API, usable on the UI thread only: a handler removed elsewhere (a `SurfaceView`
released by a finalizer revokes its subscription) leaves the event at once, and its handle is
deleted when the renderer next raises an event, or with the XAML base. The renderer implements no tracker interface of its own: the
protocol's `Peg` flag is one bit shared with XAML, and the collector calls `FindTrackerTargets`
with other threads suspended, so a second implementation beside XAML's would have to get both
right (`crates/a2ui-winui/src/tracker.rs`).

All WinUI objects stay on the UI thread. Cross-thread input goes through the single
`DispatcherQueue`, preserving A2UI ordering. Image downloads use WinRT async
(`BitmapImage.UriSource`), completing on the UI thread.

## 7. Deployment (self-contained)

The Windows App Runtime is loaded from the application folder; nothing is installed.

- **WinUI 3 hosts** already ship the runtime. Our library requires a minimum Windows App SDK
  version (the one our projection is generated from) and uses whatever the host loads.
- **Other hosts** ship our runtime payload beside their exe and add our manifest fragment
  (reg-free WinRT entries for the Windows App Runtime classes) to their exe manifest. We provide
  the payload, the fragment, and helpers: a `build.rs` helper for Rust hosts and documented
  steps for C++ (`.manifest` in the project) and C# (`app.manifest`). Staging reuses
  `windows-reactor-setup` or the same approach (download the runtime package once, cache it).
- The deployed payload leaves out runtime parts WinUI 3 does not use: Windows AI/ML
  (`onnxruntime`, `DirectML`, `Microsoft.Windows.AI.*`), search, widgets and deployment agents,
  and their manifest entries: about 63 MB instead of 126 MB. WebView2 is not deployed either:
  the runtime does not contain `Microsoft.Web.WebView2.Core.dll`, so its manifest entries are
  dropped. No WebView2 metadata is kept either: `cppwinrt` only needs the names of the seven
  WebView2 types `Microsoft.UI.Xaml.winmd` refers to, which `metadata/stubs` provides.
- The library's own classes need no manifest entries: the DLL ships as `A2ui.WinUI.dll`, and
  C++/WinRT and CsWinRT both activate a class `RoGetActivationFactory` finds unregistered from
  the DLL named after its namespace, beside the exe (see `spike-results.md`, "Manifest-free
  activation"). Cargo builds `a2ui_winui.dll` (a crate name cannot hold a dot); the file is
  renamed when staged or packaged. Hosts that use another projection, or raw COM, still list
  the classes in their manifest (`a2ui-host.manifest`).
- Later: try activating the runtime's fragment from inside our DLL (activation context) so
  hosts need no manifest change at all; not reliable for lazy activations on the host thread,
  so not in M1.

Deliverable layout:

```
A2ui.WinUI.dll | a2ui_winui.lib     A2ui.WinUI.winmd     a2ui_winui.h
a2ui-host.manifest (DLL hosts)      a2ui-host-static.manifest (static hosts)
runtime\ (Windows App Runtime files)
```

**NuGet package** (`tools/pack.ps1` → `target\nuget\A2ui.WinUI.<version>.nupkg`), for C++/WinRT
and C# apps on the Windows App SDK. It depends on `Microsoft.WindowsAppSDK.WinUI` 2.7.0, so the
app's own Windows App SDK deployment (framework-dependent or self-contained) brings the runtime;
the package ships no runtime files. The script builds the DLL and the static library for x64 and
ARM64 and zips the package itself (no NuGet or .NET tooling).

```
A2ui.WinUI.nuspec, README.md
metadata/A2ui.WinUI.winmd
runtimes/win-x64/native/A2ui.WinUI.dll, runtimes/win-arm64/native/A2ui.WinUI.dll
lib/native/x64/a2ui_winui.lib, lib/native/arm64/a2ui_winui.lib     static library (C++ only)
build/native/A2ui.WinUI.targets              C++: references the winmd (C++/WinRT projects it);
                                             A2uiWinUILinkage=dynamic (default) copies the DLL for
                                             the platform to the output folder, =static links the
                                             library and the system libraries Rust's std needs
                                             and defines A2UI_WINUI_STATIC
build/native/include/a2ui_winui.h            a2ui_winui::use_static_library(): routes the
                                             A2ui.WinUI classes' activation to the linked library
buildTransitive/net6.0-windows10.0.17763.0/A2ui.WinUI.targets
                                             C#: adds the winmd to CsWinRT's inputs; warns when the
                                             app does not reference Microsoft.Windows.CsWinRT
lib/net6.0-windows10.0.17763.0/_._           marks the package as usable from .NET (no assembly)
```

Both spikes (`spikes/xaml-app` in C++/WinRT, `spikes/cs-app` in C#) build from the package
alone (see `spike-results.md`). C# apps reference `Microsoft.Windows.CsWinRT` themselves: its build
files do not flow through a package dependency, and the package warns when it is missing. NuGet copies the DLL from `runtimes/` for an app with a runtime identifier
(WinUI apps have one). A statically linked app has no DLL for C++/WinRT to fall back to, so it
installs the activation handler from `a2ui_winui.h` (other classes go to the handler installed
before, or to `RoGetActivationFactory`). Not covered yet: MSIX-packaged apps (the C++ copy step
puts the DLL in the output folder, not in a package layout).

### .NET hosts

- **The C# implementation** (`dotnet/A2ui.WinUI.Managed`, package `A2ui.WinUI.Managed`) has the
  same API and behaviour with no native code of a2ui's; it is the simplest choice for a .NET app.
  See `docs/superpowers/specs/2026-11-30-managed-renderer-design.md`. The points below are about
  the Rust library in .NET apps.
- **NativeAOT apps** link the native static library (`a2ui_winui.lib`) into the executable and route
  `A2ui.WinUI.*` activation to `A2uiWinUIGetActivationFactory` (see the README). There is no a2ui
  file to ship.
- **JIT apps** can contain a2ui as IL instead of a native DLL: `crates/a2ui-winui-il` is a2ui
  compiled by rustc_codegen_clr (`cargo dotnet build --target windows`). Single-file publishing
  bundles it without extracting anything. The app references `dotnet/A2ui.WinUI.Interop` and
  calls `IlActivation.Install()` before the first renderer; `spikes/cs-app-il` is CsApp built that
  way.
- In IL builds, the classes XAML composes give XAML a .NET ComWrappers identity
  (`RustComIdentity`). XAML reads the outer's reference count during a garbage collection, which
  managed code may not answer. `crates/a2ui-implement` (windows-implement 0.100.0, vendored) adds
  this under `cfg(target_env = "dotnet")`; native builds are unchanged. See
  `docs/superpowers/specs/2026-11-30-dotnet-il-identity-design.md`.
- **The IL build is a frozen experiment**, not a shipped package: .NET apps use
  `A2ui.WinUI.Managed` or the native library. What it showed (`.github/workflows/il.yml`):
  - one `a2ui_winui_il.dll` (any CPU, reproducible) runs in x64 and in ARM64 processes with the
    same results (`spikes/cs-app-il/run-modes.ps1`: `--gc` and an example);
  - it is 15 MB (the C# implementation is 0.4 MB): it carries Rust's std and every dependency, and
    4 MB of it is names;
  - trimming (`PublishTrimmed`, `TrimMode=full`) removes 6% of it and the trimmed app ends with a
    fatal runtime error, so an app that trims has to leave this assembly out of trimming (not
    verified to be enough). NativeAOT was not tried.
  Size and trimming are for the backend (`rustc_codegen_clr`) to improve; `il.yml` pins its commit.

## 8. Repository layout

```
Cargo.toml                    workspace
crates/a2ui-core/             protocol types, surface state, data model, bindings, functions
                              (pure Rust, serde_json; no Windows dependency; unit tests here)
crates/winui-bindings/        windows-bindgen output for the WinUI, Win32 and A2ui.WinUI types we
                              use, generated from pinned .winmd files (see below); committed
crates/a2ui-winui/            the renderer and its WinRT classes; crate-type = ["staticlib", "rlib"]
  src/backend.rs              XAML alias, thread setup, Win32 island, key pre-translation
  src/tracker.rs              handlers in XAML tracker handles (.NET collects cycles through them)
  src/on_thread.rs            a renderer's state released elsewhere is dropped on its UI thread
  src/view.rs, flex.rs, …     element tree, flex panel, state, XAML markup support
  idl/A2ui.WinUI.idl          reviewed API source (MIDL 3)
  winmd/A2ui.WinUI.winmd      generated from the IDL; committed, shipped
crates/a2ui-winui-dll/        a2ui_winui.dll (cdylib); the only one exporting DllGetActivationFactory
tools/winui-bindgen/          regenerates the winmds and bindings (`cargo run -p winui-bindgen`)
tools/a2ui-player/            Win32 host: one window, plays a JSONL file, prints client messages
samples/                      JSONL scenarios (contact form, list template, tabs)
docs/design.md
archive/system-xaml/          the archived system XAML backend (own workspace, see §8a)
```

**WinUI projection.** We generate our own `winui-bindings` with the published `windows-bindgen`
0.100 (same `windows-core` 0.100 as the rest of the workspace and as `#[implement]` in
`a2ui-winui`), filtered to the types we use, from the Windows App SDK 2.x NuGet metadata
(2.7.0 at the time of writing). The generated code is committed; regeneration is a manual step
(`cargo run -p winui-bindgen`). References, not dependencies:

- [`compio-rs/winui3-rs`](https://github.com/compio-rs/winui3-rs) (`winio-winui3` on crates.io,
  MIT): its filter list `bindgen/etc/winui3.txt` is our starting point. Not used directly: it is a
  subset for `winio` that lacks the island types (`DesktopWindowXamlSource`,
  `WindowsXamlManager`, `XamlControlsXamlMetaDataProvider`) and several controls we need, targets
  Windows App SDK 1.8, depends on a forked bindgen, and only supports an installed framework
  runtime.
- [`Alovchin91/winui3-rs`](https://github.com/Alovchin91/winui3-rs) (its upstream): the `bindgen/`
  tool for fetching NuGet metadata and the composed `XamlApp`. Pins `windows-core` 0.62.
- `windows-reactor` in windows-rs: the filtered-bindings approach
  (`crates/tools/reactor/src/bindings.txt`) and the `Application` shim.

Tests (a2ui-core only, fast): message parsing, `updateDataModel` set/remove, binding and
template resolution, a `formatString` case, an `action` context resolution.

## 8a. System XAML backend (archived)

WinUI 3 is the only maintained backend. The system XAML backend (`Windows.UI.Xaml`, Windows 10
1903+, no Windows App Runtime; `A2ui.Uwp.*`) is archived in `archive/system-xaml`: a workspace
of its own with a snapshot of the renderer source (`xaml-renderer/`, still branching on
`cfg(xaml = ...)`), its crates, a player (`a2ui-uwp-player`) and the island spike. It builds
against the current `crates/a2ui-core` and gets no new features; the git tag
`system-xaml-final` holds the last commit where both backends shared one source, including the
bindgen step for its bindings (derived filter, `uwp-extra.txt`) and the C++ client's `uwp` mode.

What it needed, should it come back: `Pivot` for `TabView`, grouped `RadioButton`s for
`RadioButtons`, a parsing `TextBox` for `NumberBox`; `GoToElementStateCore` on
`IFrameworkElementOverrides2`; islands through `IDesktopWindowXamlSourceNative(2)` with
per-island pre-translation; theme resources found through `Lookup` only.

## 9. Risks and spikes before implementation

1. **Win32 host island** — done, works (see `spike-results.md`); Korean IME composition still
   needs a manual check.
2. **WinUI 3 host** — done with a C++/WinRT WinUI 3 app (`spikes/winui-host`); `Content` in the
   app's tree, no second `Application`. A C# host is deferred with the language projections.
3. **Self-contained activation** — works with the manifest embedded in our own Rust exe (see
   `spike-results.md`); also works in a foreign C++ exe
   (`spikes/winui-host`) with the generated `a2ui-host.manifest`; C# is deferred.
4. **API metadata** — done: first RDL, now MIDL 3, which XAML compilers need (see
   `spike-results.md`).
5. Pinning: the Windows App SDK version for `.winmd`, runtime payload and minimum host version
   must match; one place in the build defines it.
