using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.Json;
using A2ui.WinUI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;

/// <summary>A Win32 window showing an A2UI surface as a XAML island.</summary>
internal static unsafe class Program
{
    const uint WS_OVERLAPPEDWINDOW = 0x00CF0000, WS_VISIBLE = 0x10000000, WM_DESTROY = 0x0002, WM_SIZE = 0x0005, WM_TIMER = 0x0113;
    static Surface surface;
    static Renderer renderer;

    [STAThread]
    static int Main(string[] args)
    {
        var smoke = args.Contains("--smoke");
        var file = args.FirstOrDefault(a => !a.StartsWith("--", StringComparison.Ordinal));
        if (file == null)
        {
            Console.Error.WriteLine("usage: CsWin32Host <messages.json> [--smoke]");
            return 2;
        }
        WinRT.ComWrappersSupport.InitializeComWrappers();
        var instance = GetModuleHandleW(null);
        nint hwnd;
        fixed (char* name = "A2uiHost")
        fixed (char* title = "A2UI Win32 host")
        {
            var wc = new WNDCLASSW { lpfnWndProc = &WndProc, hInstance = instance, lpszClassName = name, hCursor = LoadCursorW(0, 32512) };
            RegisterClassW(&wc);
            hwnd = CreateWindowExW(0, name, title, WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 640, 560, 0, 0, instance, null);
        }
        if (args.Contains("--xaml"))
            return XamlCheck(hwnd, file);
        renderer = new Renderer();
        renderer.SurfaceCreated += (s, created) =>
        {
            if (surface != null)
                return;
            surface = created;
            surface.AttachToWindow((ulong)hwnd);
        };
        using (var doc = JsonDocument.Parse(File.ReadAllText(file)))
        {
            foreach (var message in doc.RootElement.GetProperty("messages").EnumerateArray())
                renderer.ProcessMessage(message.GetRawText());
        }
        if (smoke)
            SetTimer(hwnd, 1, 1500, 0);
        MSG msg;
        while (GetMessageW(&msg, 0, 0, 0) > 0)
        {
            if (Host.PreTranslateMessage((ulong)(nint)(&msg)))
                continue;
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        return 0;
    }

    /// <summary>--xaml: markup loaded at run time names a2ui:Renderer and a2ui:SurfaceView (the
    /// library's XAML type information); the view shows the surface the renderer creates.</summary>
    static int XamlCheck(nint hwnd, string file)
    {
        // The first renderer prepares the thread (Application, XAML) as for any Win32 host.
        var first = new Renderer();
        string line;
        try
        {
            using var doc = JsonDocument.Parse(File.ReadAllText(file));
            var root = (Microsoft.UI.Xaml.Controls.Grid)Microsoft.UI.Xaml.Markup.XamlReader.Load(
                "<Grid xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' xmlns:a2ui='using:A2ui.WinUI'>" +
                "<Grid.Resources><a2ui:Renderer x:Key='Agent'/></Grid.Resources>" +
                "<a2ui:SurfaceView x:Name='View' Renderer='{StaticResource Agent}' SurfaceId='" + FirstSurface(doc) + "'/></Grid>");
            var agent = (Renderer)root.Resources["Agent"];
            var view = (SurfaceView)root.FindName("View");
            foreach (var message in doc.RootElement.GetProperty("messages").EnumerateArray())
                agent.ProcessMessage(message.GetRawText());
            xamlView = view;
            line = null;
        }
        catch (Exception e)
        {
            line = "xaml: failed " + e.GetType().Name;
        }
        if (line != null)
        {
            Write(line);
            DestroyWindow(hwnd);
        }
        else
        {
            // Checked once the messages the renderer queued have run.
            SetTimer(hwnd, 2, 1000, 0);
        }
        MSG msg;
        while (GetMessageW(&msg, 0, 0, 0) > 0)
        {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        GC.KeepAlive(first);
        return 0;
    }

    static SurfaceView xamlView;

    static void Write(string line)
    {
        var trace = Environment.GetEnvironmentVariable("A2UI_WINUI_TRACE");
        if (trace != null)
            File.AppendAllText(trace, "[host] " + line + Environment.NewLine);
        Console.WriteLine(line);
    }

    static string FirstSurface(JsonDocument doc) =>
        doc.RootElement.GetProperty("messages")[0].GetProperty("createSurface").GetProperty("surfaceId").GetString();

    static void Report()
    {
        var elements = 0;
        if (surface != null)
        {
            var stack = new Stack<DependencyObject>();
            stack.Push(surface.Content);
            while (stack.Count > 0)
            {
                var item = stack.Pop();
                elements++;
                for (var i = 0; i < VisualTreeHelper.GetChildrenCount(item); i++)
                    stack.Push(VisualTreeHelper.GetChild(item, i));
            }
        }
        var line = $"attached: {surface != null}; elements: {elements}; loaded: {(surface?.Content as FrameworkElement)?.IsLoaded}";
        var trace = Environment.GetEnvironmentVariable("A2UI_WINUI_TRACE");
        if (trace != null)
            File.AppendAllText(trace, "[host] " + line + Environment.NewLine);
        Console.WriteLine(line);
    }

    [UnmanagedCallersOnly]
    static nint WndProc(nint hwnd, uint message, nint wParam, nint lParam)
    {
        switch (message)
        {
            case WM_SIZE:
                surface?.SetBounds(0, 0, (int)(lParam & 0xFFFF), (int)((lParam >> 16) & 0xFFFF));
                return 0;
            case WM_TIMER when wParam == 2:
                KillTimer(hwnd, 2);
                Write($"xaml: loaded True; view shows surface {xamlView.Content != null}");
                DestroyWindow(hwnd);
                return 0;
            case WM_TIMER:
                KillTimer(hwnd, 1);
                Report();
                surface?.Detach();
                renderer.Dispose();
                DestroyWindow(hwnd);
                return 0;
            case WM_DESTROY:
                PostQuitMessage(0);
                return 0;
        }
        return DefWindowProcW(hwnd, message, wParam, lParam);
    }

    [StructLayout(LayoutKind.Sequential)]
    struct WNDCLASSW
    {
        public uint style;
        public delegate* unmanaged<nint, uint, nint, nint, nint> lpfnWndProc;
        public int cbClsExtra, cbWndExtra;
        public nint hInstance, hIcon, hCursor, hbrBackground;
        public char* lpszMenuName, lpszClassName;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct MSG
    {
        public nint hwnd;
        public uint message;
        public nint wParam, lParam;
        public uint time;
        public int x, y;
    }

    [DllImport("kernel32.dll")] static extern nint GetModuleHandleW(char* name);
    [DllImport("user32.dll")] static extern ushort RegisterClassW(WNDCLASSW* wc);
    [DllImport("user32.dll")] static extern nint CreateWindowExW(uint ex, char* cls, char* title, uint style, int x, int y, int w, int h, nint parent, nint menu, nint instance, void* param);
    [DllImport("user32.dll")] static extern nint LoadCursorW(nint instance, nint name);
    [DllImport("user32.dll")] static extern int GetMessageW(MSG* msg, nint hwnd, uint min, uint max);
    [DllImport("user32.dll")] static extern int TranslateMessage(MSG* msg);
    [DllImport("user32.dll")] static extern nint DispatchMessageW(MSG* msg);
    [DllImport("user32.dll")] static extern nint DefWindowProcW(nint hwnd, uint message, nint wParam, nint lParam);
    [DllImport("user32.dll")] static extern void PostQuitMessage(int code);
    [DllImport("user32.dll")] static extern int DestroyWindow(nint hwnd);
    [DllImport("user32.dll")] static extern nuint SetTimer(nint hwnd, nuint id, uint ms, nint proc);
    [DllImport("user32.dll")] static extern int KillTimer(nint hwnd, nuint id);
}
