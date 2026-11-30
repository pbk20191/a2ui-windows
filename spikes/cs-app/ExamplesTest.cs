using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using A2ui.WinUI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace CsApp
{
    /// <summary>
    /// --examples &lt;dir&gt;: renders every example file of a directory and reports, per file, how
    /// many elements of each type its surfaces' visual trees hold once laid out, and the messages
    /// the renderer sent. The same build against the Rust package and the C# implementation must
    /// print the same lines.
    /// </summary>
    internal static class ExamplesTest
    {
        public static async Task Run(StackPanel page, string dir, Action<string> report)
        {
            foreach (var path in Directory.GetFiles(dir, "*.json").OrderBy(p => p, StringComparer.Ordinal))
            {
                var host = new StackPanel { Width = 600 };
                page.Children.Add(host);
                var renderer = new Renderer();
                var sent = new List<string>();
                renderer.SurfaceCreated += (s, surface) => host.Children.Add(surface.Content);
                renderer.ClientMessage += (s, m) => sent.Add(Code(m.Json));
                using (var doc = JsonDocument.Parse(File.ReadAllText(path)))
                {
                    foreach (var message in doc.RootElement.GetProperty("messages").EnumerateArray())
                        renderer.ProcessMessage(message.GetRawText());
                }
                await Task.Delay(400);
                var counts = new SortedDictionary<string, int>(StringComparer.Ordinal);
                var stack = new Stack<DependencyObject>();
                stack.Push(host);
                while (stack.Count > 0)
                {
                    var item = stack.Pop();
                    // The renderer's own panel: a composed Panel the projection does not know (Rust) or
                    // a Panel subclass (C#).
                    var type = item.GetType();
                    var name = type.Name is "DependencyObject" or "FlexPanel" ? "FlexPanel" : type.Name;
                    counts[name] = counts.GetValueOrDefault(name) + 1;
                    for (var i = 0; i < VisualTreeHelper.GetChildrenCount(item); i++)
                        stack.Push(VisualTreeHelper.GetChild(item, i));
                }
                report($"{Path.GetFileName(path)}: {string.Join(",", counts.Select(c => $"{c.Key}={c.Value}"))}; sent: {string.Join(",", sent)}");
                page.Children.Remove(host);
                renderer.Dispose();
            }
            report("examples done");
        }

        // The message kind and, for errors, the code: what an agent would act on.
        private static string Code(string json)
        {
            using var doc = JsonDocument.Parse(json);
            foreach (var p in doc.RootElement.EnumerateObject())
            {
                if (p.Name == "version")
                    continue;
                return p.Name == "error" && p.Value.TryGetProperty("code", out var code) ? $"error:{code.GetString()}" : p.Name;
            }
            return "?";
        }
    }
}
