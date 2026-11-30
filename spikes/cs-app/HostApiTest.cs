using System;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using System.Threading.Tasks;
using A2ui.WinUI;
using Microsoft.UI.Xaml.Controls;

namespace CsApp
{
    /// <summary>
    /// --host-api: how the renderer treats its host. A handler that throws does not stop the other
    /// handlers or later events, and does not leave ProcessMessage. (C# build only, a second line:
    /// SurfaceViews the app dropped leave no handlers on the renderer once collected.)
    /// </summary>
    internal static class HostApiTest
    {
        public static async Task Run(Action<string> report)
        {
            var renderer = new Renderer();
            var after = 0;
            var created = 0;
            renderer.ClientMessage += (s, m) => throw new InvalidOperationException("host handler fails");
            renderer.ClientMessage += (s, m) => after++;
            renderer.SurfaceCreated += (s, surface) => throw new InvalidOperationException("host handler fails");
            renderer.SurfaceCreated += (s, surface) => created++;
            var threw = false;
            try
            {
                renderer.ProcessMessage("not json");
                renderer.ProcessMessage("{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"a\",\"catalogId\":\"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json\"}}");
                renderer.ProcessMessage("{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"a\",\"catalogId\":\"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json\"}}");
            }
            catch (Exception)
            {
                threw = true;
            }
            await Task.Delay(500);
            // A custom component's args before the host set an element: Element is null (IDL).
            var custom = new Renderer();
            var before = "not requested";
            custom.AddCatalog("{\"catalogId\":\"acme\",\"components\":{\"Gauge\":{\"type\":\"object\",\"properties\":{\"value\":{\"type\":\"number\"}}}}}");
            custom.ComponentRequested += (s, args) =>
            {
                try { before = args.Element == null ? "null" : "an element"; }
                catch (Exception e) { before = e.GetType().Name; }
            };
            custom.ProcessMessage("{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"g\",\"catalogId\":\"acme\"}}");
            custom.ProcessMessage("{\"version\":\"1.0\",\"updateComponents\":{\"surfaceId\":\"g\",\"components\":[{\"id\":\"root\",\"component\":\"Gauge\",\"value\":3}]}}");
            await Task.Delay(300);
            report($"host-api: ProcessMessage threw {threw}; handlers after a failing one: messages {after}, surfaces created {created}; custom Element before set: {before}");
#if A2UI_MANAGED
            var viewed = new Renderer();
            DropViews(viewed, 20);
            for (var k = 0; k < 4; k++)
            {
                GC.Collect();
                GC.WaitForPendingFinalizers();
                await Task.Delay(200);
            }
            // An event the views' handlers see once more, finding their view gone.
            viewed.ProcessMessage("{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"b\",\"catalogId\":\"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json\"}}");
            viewed.ProcessMessage("not json");
            await Task.Delay(300);
            report($"managed-only: renderer handlers left by 20 dropped views: {Handlers(viewed, "ClientMessage") + Handlers(viewed, "SurfaceCreated") + Handlers(viewed, "SurfaceDeleted")}");
#endif
        }

        [MethodImpl(MethodImplOptions.NoInlining)]
        private static void DropViews(Renderer renderer, int count)
        {
            for (var i = 0; i < count; i++)
                _ = new SurfaceView { Renderer = renderer, SurfaceId = "v" + i };
        }

        // The number of handlers of a field-like event (C# implementation only).
        private static int Handlers(object target, string name) =>
            (target.GetType().GetField(name, System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance)?.GetValue(target) as Delegate)?.GetInvocationList().Length ?? 0;
    }
}
