using Microsoft.UI.Content;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.XamlTypeInfo;

namespace A2ui.WinUI;

/// <summary>Makes a thread ready for WinUI 3 content (port of <c>backend.rs::ensure_thread</c>).</summary>
internal static partial class ThreadPreparation
{
    /// <summary>The queue controller this library created for the thread, kept until the thread exits.</summary>
    [ThreadStatic] static DispatcherQueueController? controller;

    public static DispatcherQueue EnsureThread()
    {
        var queue = DispatcherQueue.GetForCurrentThread();
        if (queue is not null && Application.Current is not null)
            return queue;
        // A UI thread is normally STA already; RPC_E_CHANGED_MODE just means it was initialized.
        _ = CoInitializeEx(0, 2 /* COINIT_APARTMENTTHREADED */);
        if (queue is null)
        {
            controller = DispatcherQueueController.CreateOnCurrentThread();
            queue = controller.DispatcherQueue;
        }
        if (Application.Current is null)
        {
            _ = new HostApplication();
            WindowsXamlManager.InitializeForCurrentThread();
            Application.Current!.Resources.MergedDictionaries.Add(new XamlControlsResources());
        }
        return queue;
    }

    [System.Runtime.InteropServices.DllImport("ole32.dll")]
    static extern int CoInitializeEx(nint reserved, uint coInit);

    /// <summary>A minimal application for hosts that have none: XAML type information for the built-in
    /// controls and this library's classes, so XamlReader.Load markup can name them.</summary>
    sealed partial class HostApplication : Application, IXamlMetadataProvider
    {
        readonly XamlControlsXamlMetaDataProvider provider = new();
        public IXamlType GetXamlType(Type type) => XamlTypes.Find(type.FullName ?? "") ?? provider.GetXamlType(type);
        public IXamlType GetXamlType(string fullName) => XamlTypes.Find(fullName) ?? provider.GetXamlType(fullName);
        public XmlnsDefinition[] GetXmlnsDefinitions() => provider.GetXmlnsDefinitions();
    }
}

/// <summary>A XAML island in a host window.</summary>
internal sealed class Island
{
    readonly DesktopWindowXamlSource source;
    readonly DesktopChildSiteBridge bridge;

    public Island(nint parent, UIElement content)
    {
        source = new DesktopWindowXamlSource();
        source.Initialize(Microsoft.UI.Win32Interop.GetWindowIdFromWindow(parent));
        bridge = source.SiteBridge;
        bridge.ResizePolicy = ContentSizePolicy.ResizeContentToParentWindow;
        source.Content = content;
        if (GetClientRect(parent, out var rect))
            SetBounds(0, 0, rect.Right - rect.Left, rect.Bottom - rect.Top);
        bridge.Show();
    }

    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    struct RECT { public int Left, Top, Right, Bottom; }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    [return: System.Runtime.InteropServices.MarshalAs(System.Runtime.InteropServices.UnmanagedType.Bool)]
    static extern bool GetClientRect(nint hwnd, out RECT rect);

    public void SetBounds(int x, int y, int width, int height) =>
        bridge.MoveAndResize(new Windows.Graphics.RectInt32(x, y, width, height));

    public void Close()
    {
        source.Content = null;
        source.Dispose();
    }
}
