using System.Runtime.InteropServices;
using A2ui.WinUI.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;

namespace A2ui.WinUI;

/// <summary>One A2UI surface: a handle; all calls go to the renderer's UI-thread state.</summary>
public sealed class Surface
{
    /// <summary>Held weakly, as the Rust package does: a host that keeps a Surface handle does not
    /// keep the renderer alive; calls after it is gone fail as on a deleted surface.</summary>
    readonly WeakReference<Renderer> renderer;

    internal Surface(Renderer renderer, string surfaceId)
    {
        this.renderer = new WeakReference<Renderer>(renderer);
        SurfaceId = surfaceId;
    }

    public string SurfaceId { get; }

    /// <summary>The surface's element, for WinUI 3 hosts.</summary>
    public UIElement Content => WithView(v => (UIElement)v.Host);

    /// <summary>Shows the surface in a Win32 window (a XAML island child of <paramref name="parentHwnd"/>).</summary>
    public void AttachToWindow(ulong parentHwnd) => WithView(v => { v.AttachToWindow((nint)parentHwnd); return 0; });

    public void SetBounds(int x, int y, int width, int height) => WithView(v => { v.SetBounds(x, y, width, height); return 0; });

    public void Detach() => WithView(v => { v.DetachIsland(); return 0; });

    T WithView<T>(Func<SurfaceViewState, T> f)
    {
        var view = renderer.TryGetTarget(out var r) && r.Here ? r.State?.Views.GetValueOrDefault(SurfaceId) : null;
        if (view is null)
            throw new ObjectDisposedException(nameof(Surface), "surface was deleted");
        return f(view);
    }
}

/// <summary>One renderer→agent message for the host to send.</summary>
public sealed class ClientMessageEventArgs
{
    internal ClientMessageEventArgs(string json, string surfaceId, string rendererDataModel)
    {
        Json = json;
        SurfaceId = surfaceId;
        RendererDataModel = rendererDataModel;
    }

    /// <summary>The A2UI message (action, error, ...).</summary>
    public string Json { get; }
    /// <summary>The surface it concerns, or "".</summary>
    public string SurfaceId { get; }
    /// <summary>The <c>a2uiRendererDataModel</c> object for the transport metadata, or "".</summary>
    public string RendererDataModel { get; }
}

/// <summary>A component for the host to draw: what <c>ComponentRequested</c> tells it.</summary>
internal sealed class ComponentRequest(TargetCell target, string kind, string catalog, string properties, ContentPresenter container, List<(string Id, UIElement Element)> children)
{
    public TargetCell Target { get; } = target;
    public string Kind { get; } = kind;
    public string Catalog { get; } = catalog;
    public string Properties { get; } = properties;
    public ContentPresenter Container { get; } = container;
    public List<(string Id, UIElement Element)> Children { get; } = children;
}

/// <summary>A component the host draws. The args may be kept to write values and run actions later.</summary>
public sealed class ComponentRequestedEventArgs
{
    readonly TargetCell target;
    readonly WeakReference<ContentPresenter> container;
    readonly List<(string Id, WeakReference<UIElement> Element)> children;

    internal ComponentRequestedEventArgs(ComponentRequest request)
    {
        target = request.Target;
        Component = request.Kind;
        CatalogId = request.Catalog;
        Properties = request.Properties;
        container = new WeakReference<ContentPresenter>(request.Container);
        children = request.Children.Select(c => (c.Id, new WeakReference<UIElement>(c.Element))).ToList();
    }

    public string SurfaceId => target.Get().Surface;
    public string ComponentId => target.Get().Component;
    /// <summary>The component's type.</summary>
    public string Component { get; }
    public string CatalogId { get; }
    /// <summary>The component's properties as a JSON object, bindings and calls evaluated.</summary>
    public string Properties { get; }

    ContentPresenter Container =>
        container.TryGetTarget(out var c) ? c : throw new ObjectDisposedException(nameof(Renderer), "the renderer is gone");

    /// <summary>The element shown for this component, or null; set it to the element to show.</summary>
    public UIElement? Element
    {
        get => Container.Content as UIElement;
        set
        {
            var c = Container;
            c.Content = value is not null ? value : SurfaceViewState.TypeLabel(Component);
            SurfaceViewState.RelabelItem(c);
        }
    }

    /// <summary>The element the renderer made for a child component this component names, or null.</summary>
    public UIElement? GetChild(string componentId)
    {
        foreach (var (id, element) in children)
        {
            if (id == componentId)
                return element.TryGetTarget(out var e) ? e : throw new ObjectDisposedException(nameof(Renderer), "the renderer is gone");
        }
        return null;
    }

    /// <summary>Writes a value (JSON) to the data path that the property is bound to.</summary>
    public void Write(string property, string json)
    {
        if (!Core.Json.TryParse(json, out var value))
            throw new ArgumentException("value is not JSON");
        var t = target.Get();
        t.DispatchHost(s => s.WriteProperty(t, property, value));
    }

    /// <summary>Runs the action in the property, as a button press would.</summary>
    public void Activate(string property)
    {
        var t = target.Get();
        t.DispatchHost(s => s.ActivateProperty(t, property));
    }
}

/// <summary>XAML type information for this library's classes (<c>SurfaceView</c>, <c>Renderer</c>), so
/// markup can name them (<c>xmlns:a2ui="using:A2ui.WinUI"</c>). A XAML app's generated provider
/// forwards to it; hosts without one add it to their own provider.</summary>
public sealed partial class XamlMetaDataProvider : IXamlMetadataProvider
{
    public IXamlType GetXamlType(Type type) => XamlTypes.Find(type.FullName ?? "")!;
    public IXamlType GetXamlType(string fullName) => XamlTypes.Find(fullName)!;
    public XmlnsDefinition[] GetXmlnsDefinitions() => [];
}

/// <summary>Helpers for Win32 hosts.</summary>
public static partial class Host
{
    [LibraryImport("Microsoft.UI.Windowing.Core.dll", EntryPoint = "ContentPreTranslateMessage")]
    [UnmanagedCallConv(CallConvs = [typeof(System.Runtime.CompilerServices.CallConvStdcall)])]
    private static partial byte ContentPreTranslateMessage(nint message);

    /// <summary>Call for every message in the host's loop (<paramref name="message"/> points to a MSG).
    /// True when the message was handled and must not be dispatched.</summary>
    public static bool PreTranslateMessage(ulong message)
    {
        if (message == 0)
            return false;
        try
        {
            return ContentPreTranslateMessage((nint)message) != 0;
        }
        catch (DllNotFoundException)
        {
            return false;
        }
        catch (EntryPointNotFoundException)
        {
            return false;
        }
    }
}
