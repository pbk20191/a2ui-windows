using System;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using A2ui.WinUI;

namespace CsApp
{
    /// <summary>
    /// --threads: ProcessMessage from four worker threads at once. Each thread's messages apply in
    /// its order (its last value wins), and the renderer's events arrive on the UI thread.
    /// </summary>
    internal static class ThreadsTest
    {
        public static async Task Run(Action<string> report)
        {
            var renderer = new Renderer();
            var ui = Environment.CurrentManagedThreadId;
            var messages = 0;
            var offThread = 0;
            renderer.ClientMessage += (s, m) =>
            {
                messages++;
                if (Environment.CurrentManagedThreadId != ui) offThread++;
            };
            renderer.ProcessMessage("{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"t\",\"catalogId\":\"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json\"}}");
            const int perThread = 200;
            await Task.WhenAll(Enumerable.Range(0, 4).Select(t => Task.Run(() =>
            {
                for (var i = 1; i <= perThread; i++)
                    renderer.ProcessMessage("{\"version\":\"1.0\",\"updateDataModel\":{\"surfaceId\":\"t\",\"path\":\"/t" + t + "\",\"value\":" + i + "}}");
                renderer.ProcessMessage("not json");
            })));
            await Task.Delay(1000);
            // Keys in name order: their insertion order depends on how the threads interleave.
            using var doc = System.Text.Json.JsonDocument.Parse(renderer.GetDataModel("t"));
            var model = string.Join(",", doc.RootElement.EnumerateObject().OrderBy(p => p.Name, StringComparer.Ordinal).Select(p => p.Name + "=" + p.Value.GetRawText()));
            report($"threads: model {model}; error messages {messages}, raised off the UI thread {offThread}");
        }
    }
}
