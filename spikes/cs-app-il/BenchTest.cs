using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using A2ui.WinUI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace CsApp
{
    // --bench: renderer timings on the UI thread, to compare library versions.
    //  build:  a surface of 500 rows (a bound Text and a Button each, ~2,000 components), from the
    //          first message to the end of its layout
    //  update: the data model of those 500 Texts replaced, through layout
    //  scroll: a List of 1,000 items (Text and Button) scrolled to its end in 100 steps, each
    //          step laid out (items are built and recycled as they come into view)
    internal static class BenchTest
    {
        private const string Catalog = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

        public static async Task Run(StackPanel page, Action<string> report)
        {
            var build = new List<double>();
            var update = new List<double>();
            var scroll = new List<double>();
            double scrollable = 0;
            var containers = 0;
            for (var run = 0; run < 5; run++)
            {
                var host = new StackPanel();
                page.Children.Add(host);
                var renderer = new Renderer();
                renderer.SurfaceCreated += (s, surface) => host.Children.Add(surface.Content);

                var clock = Stopwatch.StartNew();
                renderer.ProcessMessage(Create("rows"));
                renderer.ProcessMessage(Rows());
                renderer.ProcessMessage(Data("rows", 500, "a"));
                page.UpdateLayout();
                build.Add(clock.Elapsed.TotalMilliseconds);
                await Task.Delay(100);

                for (var i = 0; i < 4; i++)
                {
                    clock.Restart();
                    renderer.ProcessMessage(Data("rows", 500, "u" + i));
                    page.UpdateLayout();
                    update.Add(clock.Elapsed.TotalMilliseconds);
                    await Task.Delay(50);
                }
                renderer.Dispose();
                page.Children.Remove(host);

                // A fixed height, so the List scrolls (a StackPanel would give it all it wants).
                var frame = new Grid { Height = 400 };
                page.Children.Add(frame);
                renderer = new Renderer();
                renderer.SurfaceCreated += (s, surface) => frame.Children.Add(surface.Content);
                renderer.ProcessMessage(Create("list"));
                renderer.ProcessMessage(ListComponents());
                renderer.ProcessMessage(Data("list", 1000, "item"));
                page.UpdateLayout();
                await Task.Delay(200);
                var viewer = Find<ScrollViewer>(frame);
                var realized = 0;
                clock.Restart();
                for (var step = 1; step <= 100; step++)
                {
                    viewer.ChangeView(null, viewer.ScrollableHeight * step / 100, null, true);
                    viewer.UpdateLayout();
                }
                scroll.Add(clock.Elapsed.TotalMilliseconds);
                realized = Count<ItemContainer>(frame);
                scrollable = viewer.ScrollableHeight;
                containers = realized;
                renderer.Dispose();
                page.Children.Remove(frame);
                await Task.Delay(100);
            }
            report($"build {Median(build):F1} ms; update {Median(update):F1} ms; scroll {Median(scroll):F1} ms " +
                $"(medians of {build.Count}, {update.Count}, {scroll.Count}; " +
                $"all build [{string.Join(", ", build.Select(x => x.ToString("F0")))}], scroll [{string.Join(", ", scroll.Select(x => x.ToString("F0")))}]; " +
                $"list scrollable {scrollable:F0} px, item containers at the end {containers})");
        }

        private static int Count<T>(DependencyObject root)
        {
            var count = 0;
            var stack = new Stack<DependencyObject>();
            stack.Push(root);
            while (stack.Count > 0)
            {
                var item = stack.Pop();
                if (item is T) count++;
                for (var i = 0; i < VisualTreeHelper.GetChildrenCount(item); i++) stack.Push(VisualTreeHelper.GetChild(item, i));
            }
            return count;
        }

        private static double Median(List<double> values)
        {
            var sorted = values.OrderBy(x => x).ToList();
            return sorted[sorted.Count / 2];
        }

        private static T Find<T>(DependencyObject root) where T : class
        {
            var stack = new Stack<DependencyObject>();
            stack.Push(root);
            while (stack.Count > 0)
            {
                var item = stack.Pop();
                if (item is T found) return found;
                for (var i = 0; i < VisualTreeHelper.GetChildrenCount(item); i++) stack.Push(VisualTreeHelper.GetChild(item, i));
            }
            throw new InvalidOperationException("not found: " + typeof(T).Name);
        }

        private static string Create(string id) =>
            "{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"" + id + "\",\"catalogId\":\"" + Catalog + "\"}}";

        private static string Rows()
        {
            var components = new StringBuilder();
            components.Append("{\"id\":\"root\",\"component\":\"Column\",\"children\":[");
            components.Append(string.Join(",", Enumerable.Range(0, 500).Select(i => "\"r" + i + "\"")));
            components.Append("]}");
            for (var i = 0; i < 500; i++)
            {
                components.Append($",{{\"id\":\"r{i}\",\"component\":\"Row\",\"children\":[\"t{i}\",\"b{i}\"]}}");
                components.Append($",{{\"id\":\"t{i}\",\"component\":\"Text\",\"text\":{{\"@path\":\"/items/{i}/name\"}}}}");
                components.Append($",{{\"id\":\"b{i}\",\"component\":\"Button\",\"child\":\"l{i}\",\"action\":{{\"event\":{{\"name\":\"press\"}}}}}}");
                components.Append($",{{\"id\":\"l{i}\",\"component\":\"Text\",\"text\":\"Go\"}}");
            }
            return "{\"version\":\"1.0\",\"updateComponents\":{\"surfaceId\":\"rows\",\"components\":[" + components + "]}}";
        }

        private static string ListComponents() =>
            "{\"version\":\"1.0\",\"updateComponents\":{\"surfaceId\":\"list\",\"components\":[" +
            "{\"id\":\"root\",\"component\":\"List\",\"children\":{\"componentId\":\"item\",\"path\":\"/items\"}}," +
            "{\"id\":\"item\",\"component\":\"Row\",\"children\":[\"name\",\"go\"]}," +
            "{\"id\":\"name\",\"component\":\"Text\",\"text\":{\"@path\":\"name\"}}," +
            "{\"id\":\"go\",\"component\":\"Button\",\"child\":\"label\",\"action\":{\"event\":{\"name\":\"press\"}}}," +
            "{\"id\":\"label\",\"component\":\"Text\",\"text\":\"Go\"}]}}";

        private static string Data(string surface, int count, string prefix) =>
            "{\"version\":\"1.0\",\"updateDataModel\":{\"surfaceId\":\"" + surface + "\",\"path\":\"/items\",\"value\":[" +
            string.Join(",", Enumerable.Range(0, count).Select(i => "{\"name\":\"" + prefix + " " + i + "\"}")) + "]}}";
    }
}
