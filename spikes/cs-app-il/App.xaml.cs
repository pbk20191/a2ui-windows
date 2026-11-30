using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using A2ui.WinUI;
using Microsoft.UI.Xaml;
using System.Runtime.CompilerServices;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace CsApp
{
    // A window that shows each surface the messages create, and the last client message.
    public partial class App : Application
    {
        private Window window;
        private Renderer renderer;

        public App()
        {
            A2ui.WinUI.Interop.IlActivation.Install();
            InitializeComponent();
        }

        protected override void OnLaunched(LaunchActivatedEventArgs args)
        {
            var status = new TextBlock { Text = "No action yet.", TextWrapping = TextWrapping.Wrap };
            var surfaces = new StackPanel { Spacing = 16 };
            var page = new StackPanel { Spacing = 16, Padding = new Thickness(16) };
            page.Children.Add(status);
            page.Children.Add(surfaces);

            renderer = new Renderer();
            var senderChecked = false;
            renderer.SurfaceCreated += (sender, surface) =>
            {
                if (!senderChecked)
                {
                    senderChecked = true;
                    Trace($"sender is renderer: {ReferenceEquals(sender, renderer)}");
                    // windows-rs's private dynamic-cast IID must not be answered through the .NET
                    // identity (it writes a fat pointer, which would overrun the caller's slot).
                    var identity = WinRT.MarshalInspectable<object>.FromManaged(renderer);
                    var dynamicCast = new Guid("ae49d5cb-143f-431c-874c-2729336e4eca");
                    var hr = System.Runtime.InteropServices.Marshal.QueryInterface(identity, in dynamicCast, out var cast);
                    Trace($"dynamic cast through the identity: 0x{hr:X8}");
                    System.Runtime.InteropServices.Marshal.Release(identity);
                }
                surfaces.Children.Add(surface.Content);
            };
            renderer.ClientMessage += (sender, message) => status.Text = message.Json;

            window = new Window { Title = "A2UI C#", Content = new ScrollViewer { Content = page } };
            window.Activate();
            if (Environment.GetCommandLineArgs().Contains("--bench"))
            {
                _ = BenchTest.Run(page, line => { status.Text = line; Trace(line); })
                    .ContinueWith(t => Trace("failed: " + t.Exception), TaskContinuationOptions.OnlyOnFaulted);
                return;
            }
            if (Environment.GetCommandLineArgs().Contains("--tracker-experiment"))
            {
                _ = TrackerExperiment.Run(line => { status.Text = line; Trace(line); })
                    .ContinueWith(t => Trace("failed: " + t.Exception), TaskContinuationOptions.OnlyOnFaulted);
                return;
            }
            if (Environment.GetCommandLineArgs().Contains("--media"))
            {
                _ = MediaTest.Run(page, line => { status.Text = line; Trace(line); })
                    .ContinueWith(t => Trace("failed: " + t.Exception), TaskContinuationOptions.OnlyOnFaulted);
                return;
            }
            if (Environment.GetCommandLineArgs().Contains("--gc"))
            {
                _ = CollectionTest(page, status).ContinueWith(t => Trace("failed: " + t.Exception), TaskContinuationOptions.OnlyOnFaulted);
                return;
            }
            foreach (var message in LoadMessages()) renderer.ProcessMessage(message);
            // The default run's result line, once the messages applied: what the window shows.
            _ = Task.Delay(1500).ContinueWith(_ => window.DispatcherQueue.TryEnqueue(() =>
                Trace($"default: surfaces shown {surfaces.Children.Count}; last message {(status.Text.Length > 60 ? status.Text[..60] : status.Text)}")));
        }

        private static string Surface(string id) =>
            "{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"" + id + "\",\"catalogId\":\"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json\"}}";

        private static string Text(string id, string text) =>
            "{\"version\":\"1.0\",\"updateComponents\":{\"surfaceId\":\"" + id + "\",\"components\":[{\"id\":\"root\",\"component\":\"Text\",\"text\":\"" + text + "\"}]}}";

        // --gc: renderers whose handlers capture them, dropped, are collected (the cycle runs
        // through the renderer's tracker handles); a renderer only XAML holds (a SurfaceView's
        // Renderer, in the tree) is not, and still raises its events. The library's trace (built
        // with the `trace` feature, A2UI_WINUI_TRACE set) shows where the renderers were released.
        private async Task CollectionTest(StackPanel page, TextBlock status)
        {
            // A: cycles, dropped.
            var weak = new List<WeakReference>();
            for (var i = 0; i < 5; i++) MakeCycle(weak, i);

            // B: held by XAML only (a property of a view in the tree), handler captures it.
            var view = new SurfaceView { SurfaceId = "b" };
            page.Children.Add(view);
            var events = 0;
            MakeHeld(view, () => events++);
            // C: views whose handler captures them, not in the tree, dropped.
            var views = new List<WeakReference>();
            for (var i = 0; i < 3; i++) MakeViewCycle(views);
            // F: views showing a renderer's surface (they subscribe to it), not in the tree, dropped.
            for (var i = 0; i < 2; i++) MakeViewCycle(views, view.Renderer);
            // G: custom components: the host gets their elements in event arguments, then drops them.
            var requests = MakeCustom();
            // J: custom components drawn by the host with controls whose handlers keep the event
            // arguments (to Activate), the renderer dropped: the controls go with it.
            var controls = new List<WeakReference>();
            MakeCustomControls(controls, true);
            var plain = new List<WeakReference>();
            MakeCustomControls(plain, false);
            // K: a page object owns the renderer; its custom components' controls have handlers on
            // the page (an instance method): renderer → its elements → control → page → renderer.
            var pages = new List<WeakReference>();
            for (var i = 0; i < 3; i++) MakeAgentPage(pages);
            // H: a renderer in a local variable whose surface the host shows: kept alive by it.
            // I: the same, its surface removed from the tree before the collections: collected.
            var shownHost = new StackPanel();
            var goneHost = new StackPanel();
            page.Children.Add(shownHost);
            page.Children.Add(goneHost);
            var shownMessages = 0;
            var goneMessages = 0;
            ShowLocal(shownHost, "shown", () => shownMessages++);
            ShowLocal(goneHost, "gone", () => goneMessages++);
            await Task.Delay(500);
            page.Children.Remove(goneHost);
            await Task.Delay(500);
            // D: the view in the tree, its handler capturing it, still gets the renderer's messages.
            var messages = 0;
            view.ClientMessage += (s, m) => { messages++; _ = view.SurfaceId; };

            for (var k = 0; k < 4; k++)
            {
                GC.Collect();
                GC.WaitForPendingFinalizers();
                await Task.Delay(250);
            }
            var held = view.Renderer;
            held.ProcessMessage(Surface("b2"));
            // Surface "b" again: the renderer reports an error about it to the agent.
            held.ProcessMessage(Surface("b"));
            // E: a removed handler is not called; after Close, none is.
            var removedCalls = 0;
            TypedEventHandler<Renderer, Surface> removed = (s, e) => removedCalls++;
            held.SurfaceCreated += removed;
            held.SurfaceCreated -= removed;
            held.ProcessMessage(Surface("b3"));
            var closed = new Renderer();
            var closedCalls = 0;
            closed.SurfaceCreated += (s, e) => closedCalls++;
            closed.Dispose(); // IClosable.Close
            try { closed.ProcessMessage(Surface("e")); } catch (Exception) { }
            Press(shownHost);
            Press(goneHost);
            var controlsEarly = controls.Count(w => !w.IsAlive);
            var rounds = 0;
            while (rounds < 20 && (controls.Any(w => w.IsAlive) || plain.Any(w => w.IsAlive) || pages.Any(w => w.IsAlive)))
            {
                GC.Collect();
                GC.WaitForPendingFinalizers();
                await Task.Delay(250);
                rounds++;
            }
            var collected = weak.Count(w => !w.IsAlive);
            var viewsCollected = views.Count(w => !w.IsAlive);
            status.Text = $"cycles collected: {collected}/{weak.Count}; held renderer alive: {held != null}; its events after GC: {events}; " +
                $"view cycles collected: {viewsCollected}/{views.Count}; view messages after GC: {messages}; " +
                $"removed handler calls: {removedCalls}; calls after Close: {closedCalls}; custom component requests: {requests}; " +
                $"shown surface's button after GC: {shownMessages} message(s); removed surface's button: {goneMessages}; " +
                $"host controls collected: {controlsEarly}/{controls.Count}, after up to 20 more collections ({rounds}): {controls.Count(w => !w.IsAlive)}/{controls.Count} " +
                $"(alive: {string.Join(",", controls.Select((w, i) => w.IsAlive ? i.ToString() : null).Where(x => x != null))}); without handlers: {plain.Count(w => !w.IsAlive)}/{plain.Count}; " +
                $"pages owning a renderer, controls handled by the page: {pages.Count(w => !w.IsAlive)}/{pages.Count}";
            Trace(status.Text);
            Trace($"IL activations {A2ui.WinUI.Interop.IlActivation.Activations}; identities created {A2ui.WinUI.Interop.RustComIdentity.Created} destroyed {A2ui.WinUI.Interop.RustComIdentity.Destroyed}");
            // Identities still alive here belong to objects the test keeps: the app's own renderer,
            // the views and hosts left in the tree, and the renderer held in `held`.
            for (var k = 0; k < 10; k++)
            {
                GC.Collect();
                GC.WaitForPendingFinalizers();
                await Task.Delay(100);
            }
            held.ProcessMessage(Surface("b4"));
            Trace($"after 10 more collections: identities destroyed {A2ui.WinUI.Interop.RustComIdentity.Destroyed} of {A2ui.WinUI.Interop.RustComIdentity.Created}; the held renderer still processes messages");
        }

        private static void MakeCycle(List<WeakReference> weak, int i)
        {
            var r = new Renderer();
            r.SurfaceCreated += (s, surface) => _ = r.Capabilities;
            r.ClientMessage += (s, m) => _ = r.Capabilities;
            r.ProcessMessage(Surface("a" + i));
            r.ProcessMessage(Text("a" + i, "cycle " + i));
            weak.Add(new WeakReference(r));
        }

        private static void MakeViewCycle(List<WeakReference> views, Renderer renderer = null)
        {
            var v = new SurfaceView { SurfaceId = "elsewhere", Renderer = renderer };
            v.ClientMessage += (s, m) => _ = v.SurfaceId;
            views.Add(new WeakReference(v));
        }

        [MethodImpl(MethodImplOptions.NoInlining)]
        private static void ShowLocal(Panel host, string id, Action counted)
        {
            var r = new Renderer();
            r.SurfaceCreated += (s, surface) => host.Children.Add(surface.Content);
            r.ClientMessage += (s, m) => counted();
            r.ProcessMessage(Surface(id));
            r.ProcessMessage("{\"version\":\"1.0\",\"updateComponents\":{\"surfaceId\":\"" + id + "\",\"components\":[" +
                "{\"id\":\"root\",\"component\":\"Button\",\"child\":\"t\",\"action\":{\"event\":{\"name\":\"press\"}}}," +
                "{\"id\":\"t\",\"component\":\"Text\",\"text\":\"Press\"}]}}");
        }

        // Clicks the first button under `root`, as UI Automation would.
        private static void Press(DependencyObject root)
        {
            var stack = new Stack<DependencyObject>();
            stack.Push(root);
            while (stack.Count > 0)
            {
                var item = stack.Pop();
                if (item is Button button)
                {
                    ((Microsoft.UI.Xaml.Automation.Provider.IInvokeProvider)new Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer(button)).Invoke();
                    return;
                }
                for (var i = 0; i < VisualTreeHelper.GetChildrenCount(item); i++) stack.Push(VisualTreeHelper.GetChild(item, i));
            }
        }

        private sealed partial class Probe : Button { }

        [MethodImpl(MethodImplOptions.NoInlining)]
        private static void MakeCustomControls(List<WeakReference> controls, bool handler)
        {
            var path = Path.Combine(AppContext.BaseDirectory, "..", "..", "tools", "a2ui-player", "samples", "custom-catalog.json");
            using var document = JsonDocument.Parse(File.ReadAllText(path));
            var r = new Renderer();
            r.ComponentRequested += (s, e) =>
            {
                var probe = new Probe { Content = e.Component };
                if (handler) probe.Click += (_, _) => e.Activate("action");
                App.Trace($"request {e.Component} {e.ComponentId}");
                e.Element = probe;
                controls.Add(new WeakReference(probe));
            };
            foreach (var catalog in document.RootElement.GetProperty("catalogs").EnumerateArray()) r.AddCatalog(catalog.GetRawText());
            foreach (var message in document.RootElement.GetProperty("messages").EnumerateArray()) r.ProcessMessage(message.GetRawText());
        }

        private sealed class AgentPage
        {
            private readonly Renderer renderer = new();
            private int taps;

            public AgentPage(string catalogs, string[] messages, List<WeakReference> weak)
            {
                renderer.ComponentRequested += OnComponentRequested;
                foreach (var catalog in JsonDocument.Parse(catalogs).RootElement.EnumerateArray()) renderer.AddCatalog(catalog.GetRawText());
                foreach (var message in messages) renderer.ProcessMessage(message);
                weak.Add(new WeakReference(this));
            }

            private void OnComponentRequested(Renderer sender, ComponentRequestedEventArgs e)
            {
                var probe = new Probe { Content = e.Component };
                probe.Click += OnProbeClick;   // an instance method: the handler holds the page
                e.Element = probe;
            }

            private void OnProbeClick(object sender, RoutedEventArgs e) => taps++;
        }

        [MethodImpl(MethodImplOptions.NoInlining)]
        private static void MakeAgentPage(List<WeakReference> pages)
        {
            var path = Path.Combine(AppContext.BaseDirectory, "..", "..", "tools", "a2ui-player", "samples", "custom-catalog.json");
            using var document = JsonDocument.Parse(File.ReadAllText(path));
            var catalogs = document.RootElement.GetProperty("catalogs").GetRawText();
            var messages = document.RootElement.GetProperty("messages").EnumerateArray().Select(m => m.GetRawText()).ToArray();
            _ = new AgentPage(catalogs, messages, pages);
        }

        private static int MakeCustom()
        {
            var path = Path.Combine(AppContext.BaseDirectory, "..", "..", "tools", "a2ui-player", "samples", "custom-catalog.json");
            using var document = JsonDocument.Parse(File.ReadAllText(path));
            var r = new Renderer();
            var requests = 0;
            r.ComponentRequested += (s, e) => { requests++; _ = e.Element; };
            foreach (var catalog in document.RootElement.GetProperty("catalogs").EnumerateArray()) r.AddCatalog(catalog.GetRawText());
            foreach (var message in document.RootElement.GetProperty("messages").EnumerateArray()) r.ProcessMessage(message.GetRawText());
            return requests;
        }

        private static void MakeHeld(SurfaceView view, Action counted)
        {
            var r = new Renderer();
            r.SurfaceCreated += (s, surface) => { counted(); _ = r.Capabilities; };
            view.Renderer = r;
            r.ProcessMessage(Surface("b"));
            r.ProcessMessage(Text("b", "held by XAML"));
        }

        private static readonly object TraceLock = new();

        internal static void Trace(string line)
        {
            var path = Environment.GetEnvironmentVariable("A2UI_WINUI_TRACE");
            if (path != null) lock (TraceLock) File.AppendAllText(path, "[app] " + line + Environment.NewLine);
        }

        // Messages from each file named on the command line: {"messages": [...]} or a JSON array.
        private static IEnumerable<string> LoadMessages()
        {
            var files = Environment.GetCommandLineArgs();
            for (var i = 1; i < files.Length; i++)
            {
                using var document = JsonDocument.Parse(File.ReadAllText(files[i]));
                var root = document.RootElement;
                var list = root.ValueKind == JsonValueKind.Array ? root : root.GetProperty("messages");
                foreach (var item in list.EnumerateArray()) yield return item.GetRawText();
            }
        }
    }
}
