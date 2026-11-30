using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.Media.Core;

using Block = A2ui.WinUI.Core.Block;
using Pointer = A2ui.WinUI.Core.Pointer;

namespace A2ui.WinUI;

internal sealed partial class SurfaceViewState
{
    // ── element creation (once per node) ─────────────────────────────────────────

    Node Create(string kind, Visit visit)
    {
        var target = new TargetCell(TargetOf(visit));
        Panel? inner = null;
        ItemsRepeater? repeater = null;
        FlexPanel? flex = null;
        bool custom = false;
        LazyList? list = null;
        FrameworkElement element;
        switch (kind)
        {
            case "Text":
                element = new TextBlock { TextWrapping = TextWrapping.Wrap };
                break;
            case "Image:avatar":
                element = new Border();
                break;
            case var k when k.StartsWith("Image", StringComparison.Ordinal):
                element = new Image();
                break;
            case "Icon:svg":
                element = new Border();
                break;
            case "Icon":
                element = new FontIcon();
                break;
            case "Text:rich":
                element = new RichTextBlock { TextWrapping = TextWrapping.Wrap };
                break;
            case "Video":
            {
                var player = new MediaPlayerElement { AreTransportControlsEnabled = true, AutoPlay = false, Height = 200 };
                player.TransportControls.IsCompact = true;
                player.TransportControls.IsZoomButtonVisible = false;
                element = player;
                break;
            }
            case "AudioPlayer":
            {
                var panel = new StackPanel { Spacing = 4 };
                var description = new TextBlock { TextWrapping = TextWrapping.Wrap };
                var player = new MediaPlayerElement { AreTransportControlsEnabled = true, AutoPlay = false, Height = 72 };
                player.TransportControls.IsCompact = true;
                player.TransportControls.IsZoomButtonVisible = false;
                panel.Children.Add(description);
                panel.Children.Add(player);
                inner = panel;
                element = panel;
                break;
            }
            case "Row" or "Column":
                flex = new FlexPanel();
                element = flex;
                break;
            case "List" or "List:inline" or "List:horizontal":
            {
                repeater = new ItemsRepeater { Layout = new StackLayout { Spacing = Spacing }, TabFocusNavigation = KeyboardNavigationMode.Local };
                repeater.ElementPrepared += (_, args) => (args.Element as FrameworkElement)?.ClearValue(FrameworkElement.DataContextProperty);
                var link = new ListLink(renderer, surface, visit.Key);
                var source = new IndexList();
                repeater.ItemsSource = source;
                list = new LazyList { Link = link, Source = source, Base = visit.Base, Index = visit.Index, Horizontal = kind == "List:horizontal" };
                repeater.ItemTemplate = new TemplateFactory(link);
                element = kind == "List:inline" ? repeater : new ScrollViewer { Content = repeater };
                break;
            }
            case "Card":
            {
                var card = new Border
                {
                    CornerRadius = new CornerRadius(8),
                    Padding = new Thickness(16),
                    BorderThickness = new Thickness(1),
                };
                if (ThemeStyle(CardStyle) is { } style)
                    card.Style = style;
                element = card;
                break;
            }
            case "Tabs":
                element = new TabView { IsAddTabButtonVisible = false, CanReorderTabs = false };
                break;
            case "Modal":
                element = new Border();
                break;
            case "Divider:horizontal" or "Divider:vertical":
            {
                var line = new Rectangle();
                if (ThemeStyle(DividerStyle) is { } style)
                    line.Style = style;
                if (kind.EndsWith("horizontal", StringComparison.Ordinal))
                    line.Height = 1;
                else
                    line.Width = 1;
                element = line;
                break;
            }
            case "Button":
            {
                var button = new Button();
                button.Click += (_, _) =>
                {
                    var t = target.Get();
                    t.Dispatch(s => s.Activate(t));
                };
                element = button;
                break;
            }
            case "TextField:text" or "TextField:longText":
            {
                var text = new TextBox();
                if (kind.EndsWith("longText", StringComparison.Ordinal))
                {
                    text.AcceptsReturn = true;
                    text.TextWrapping = TextWrapping.Wrap;
                    text.MinHeight = 80;
                }
                text.TextChanged += (sender, _) => WriteValue(target, Json.String(((TextBox)sender).Text));
                element = text;
                break;
            }
            case "TextField:obscured":
            {
                var password = new PasswordBox();
                password.PasswordChanged += (sender, _) => WriteValue(target, Json.String(((PasswordBox)sender).Password));
                element = password;
                break;
            }
            case "TextField:number":
            {
                var number = new NumberBox();
                number.ValueChanged += (sender, _) => WriteValue(target, NumberValue(sender.Value));
                element = number;
                break;
            }
            case "CheckBox":
            {
                var check = new CheckBox();
                check.Checked += (_, _) => WriteValue(target, Json.Bool(true));
                check.Unchecked += (_, _) => WriteValue(target, Json.Bool(false));
                element = check;
                break;
            }
            case "ChoicePicker:radio":
            {
                var radios = new RadioButtons();
                radios.SelectionChanged += (sender, _) =>
                {
                    var index = ((RadioButtons)sender).SelectedIndex;
                    var t = target.Get();
                    t.Dispatch(s => s.Choose(t, index));
                };
                element = radios;
                break;
            }
            case "ChoicePicker:checkbox" or "ChoicePicker:chips" or "ChoicePicker:chipsSingle":
            {
                Panel panel;
                if (kind == "ChoicePicker:checkbox")
                {
                    panel = new StackPanel { Spacing = 4 };
                }
                else
                {
                    var chips = new FlexPanel();
                    chips.Set(new Flex { Horizontal = true, Wrap = true, Spacing = 4 });
                    panel = chips;
                }
                inner = panel;
                element = panel;
                break;
            }
            case "Slider":
            {
                var slider = new Slider { MinWidth = 160 };
                slider.ValueChanged += (sender, _) => WriteValue(target, NumberValue(((Slider)sender).Value));
                element = slider;
                break;
            }
            case "DateTimeInput:date":
            {
                var picker = new CalendarDatePicker();
                picker.DateChanged += (sender, _) => WriteDate(target, Optional<Dates.Date?>.Some(sender.Date is { } d ? Dates.FromDateTime(d) : null), Optional<Dates.Time?>.None);
                element = picker;
                break;
            }
            case "DateTimeInput:time":
            {
                var picker = new TimePicker();
                picker.SelectedTimeChanged += (sender, _) => WriteDate(target, Optional<Dates.Date?>.None, Optional<Dates.Time?>.Some(sender.SelectedTime is { } t ? Dates.FromTimeSpan(t) : null));
                element = picker;
                break;
            }
            case "DateTimeInput:both":
            {
                var panel = new FlexPanel();
                panel.Set(new Flex { Horizontal = true, Wrap = true, Spacing = (float)Spacing });
                var date = new CalendarDatePicker();
                var time = new TimePicker();
                date.DateChanged += (sender, _) => WriteDate(target, Optional<Dates.Date?>.Some(sender.Date is { } d ? Dates.FromDateTime(d) : null), Optional<Dates.Time?>.None);
                time.SelectedTimeChanged += (sender, _) => WriteDate(target, Optional<Dates.Date?>.None, Optional<Dates.Time?>.Some(sender.SelectedTime is { } t ? Dates.FromTimeSpan(t) : null));
                panel.Children.Add(date);
                panel.Children.Add(time);
                inner = panel;
                element = panel;
                break;
            }
            default:
                element = new ContentPresenter { Content = TypeLabel(kind) };
                custom = true;
                break;
        }
        return new Node { Kind = kind, Element = element, InnerPanel = inner, Repeater = repeater, Flex = flex, Custom = custom, Target = target, List = list };
    }

    static void WriteValue(TargetCell target, JsonNode? value)
    {
        var t = target.Get();
        t.Dispatch(s => s.Write(t, value));
    }

    static void WriteDate(TargetCell target, Optional<Dates.Date?> date, Optional<Dates.Time?> time)
    {
        var t = target.Get();
        t.Dispatch(s => s.WriteDate(t, date, time));
    }

    /// <summary>JSON for a control's number: whole values as integers, NaN as null.</summary>
    static JsonNode? NumberValue(double value) =>
        value % 1 == 0 && Math.Abs(value) < 1e15 ? Json.Int((long)value) : Json.Float(value);

    // ── traversal ────────────────────────────────────────────────────────────────

    internal static string KeyOf(string basePath, string id) => $"{basePath}|{id}";

    static (List<Visit>, List<string>) Traverse(SurfaceState s, (string Id, string Base, int? Index) start, Dictionary<string, Node> nodes)
    {
        var visitList = new List<Visit>();
        var listPaths = new List<string>();
        var seen = new HashSet<string>();
        var stack = new Stack<(string Id, string Base, int? Index)>();
        stack.Push(start);
        while (stack.Count > 0)
        {
            var (id, b, index) = stack.Pop();
            var key = KeyOf(b, id);
            if (s.Component(id) is not { } component || !seen.Add(key))
                continue;
            var scope = s.Scope(b, index);
            List<(string, string, int?)> refs, itemRefs;
            if (component.Kind == "List" && ListItemsOf(component, scope) is { } li)
            {
                var realized = nodes.GetValueOrDefault(key)?.List is { } l && l.Items.Fit(li.Items) ? l : null;
                itemRefs = realized is null ? new() : realized.Realized.Keys.Where(i => i < li.Count).Select(i => ItemOf(li.Items, i, b, index)).ToList();
                if (li.Items is ListItems.Template t)
                    listPaths.Add(t.Path);
                refs = new();
            }
            else
            {
                refs = ChildRefs(component, scope, listPaths);
                itemRefs = new();
            }
            List<string> Keys(List<(string, string, int?)> list) => list
                .Where(r => s.Component(r.Item1) is not null && !seen.Contains(KeyOf(r.Item2, r.Item1)))
                .Select(r => KeyOf(r.Item2, r.Item1)).ToList();
            var children = Keys(refs);
            var items = Keys(itemRefs);
            var all = refs.Concat(itemRefs).ToList();
            for (int i = all.Count - 1; i >= 0; i--)
                stack.Push(all[i]);
            visitList.Add(new Visit(key, id, b, index, children, items));
        }
        return (visitList, listPaths);
    }

    static (List<Visit>, List<string>) ItemTraversal(SurfaceState s, string component, string b, int? index) =>
        Traverse(s, (component, b, index), new());

    internal static (ListItems Items, int Count)? ListItemsOf(Component component, Scope scope)
    {
        var children = component.Prop("children");
        if (children is JsonArray ids)
        {
            var list = ids.Select(Json.AsString).Where(x => x is not null).Select(x => x!).ToList();
            return (new ListItems.Children(list), list.Count);
        }
        if (children is JsonObject && TemplateOf(component, scope) is { } t)
            return (new ListItems.Template(t.Id, t.Path), t.Count);
        return null;
    }

    internal static (string Id, string Base, int? Index) ItemOf(ListItems items, int i, string b, int? index) => items switch
    {
        ListItems.Children c => (i < c.Ids.Count ? c.Ids[i] : "", b, index),
        ListItems.Template t => (t.Component, ItemBase(t.Path, i), i),
        _ => ("", b, index),
    };

    static (string Id, string Path, int Count)? TemplateOf(Component component, Scope scope)
    {
        if (component.Prop("children") is not JsonObject template)
            return null;
        if (Json.AsString(template["componentId"]) is not { } id || Json.AsString(template["path"]) is not { } p)
            return null;
        var path = Pointer.Resolve(scope.Base, p);
        var count = Pointer.Get(scope.Data, path) is JsonArray a ? a.Count : 0;
        return (id, path, count);
    }

    static string ItemBase(string path, int index) => $"{path.TrimEnd('/')}/{index}";

    /// <summary>Whether a change at <paramref name="changed"/> can alter the length of the template list at <paramref name="list"/>.</summary>
    internal static bool Reshapes(string changed, string list) =>
        Pointer.Overlaps(changed, list) && Pointer.Tokens(changed).Count <= Pointer.Tokens(list).Count + 1;

    static List<(string, string, int?)> ChildRefs(Component component, Scope scope, List<string> listPaths)
    {
        (string, string, int?)? Same(JsonNode? id) => Json.AsString(id) is { } s ? (s, scope.Base, scope.Index) : null;
        var result = new List<(string, string, int?)>();
        switch (component.Kind)
        {
            case "Card" or "Button":
                if (Same(component.Prop("child")) is { } c)
                    result.Add(c);
                return result;
            case "Modal":
                foreach (var p in new[] { "trigger", "content" })
                {
                    if (Same(component.Prop(p)) is { } m)
                        result.Add(m);
                }
                return result;
            case "Tabs":
                if (component.Prop("tabs") is JsonArray tabs)
                {
                    foreach (var t in tabs)
                    {
                        if (Same((t as JsonObject)?["child"]) is { } tc)
                            result.Add(tc);
                    }
                }
                return result;
            case "Row" or "Column" or "List":
                switch (component.Prop("children"))
                {
                    case JsonArray ids:
                        foreach (var id in ids)
                        {
                            if (Same(id) is { } r)
                                result.Add(r);
                        }
                        return result;
                    case JsonObject:
                        if (TemplateOf(component, scope) is not { } t)
                            return result;
                        for (int i = 0; i < t.Count; i++)
                            result.Add((t.Id, ItemBase(t.Path, i), i));
                        listPaths.Add(t.Path);
                        return result;
                    default:
                        return result;
                }
            default:
                return CustomChildRefs(component, scope, listPaths);
        }
    }

    static List<(string, string, int?)> CustomChildRefs(Component component, Scope scope, List<string> listPaths)
    {
        var result = new List<(string, string, int?)>();
        if (scope.Catalogs is not { } catalogs)
            return result;
        var defaultId = scope.Catalog ?? Protocol.BasicCatalogId;
        foreach (var (id, path) in Schema.References(component, catalogs, defaultId))
        {
            string? dataPath = null;
            if (path.EndsWith("/componentId", StringComparison.Ordinal))
            {
                var holder = path[..^"/componentId".Length];
                if (Pointer.TryGet(component.Props, holder.Length == 0 ? "" : holder, out var t) && t is JsonObject to)
                    dataPath = Json.AsString(to["path"]);
            }
            if (dataPath is not null)
            {
                var listPath = Pointer.Resolve(scope.Base, dataPath);
                var count = Pointer.Get(scope.Data, listPath) is JsonArray a ? a.Count : 0;
                listPaths.Add(listPath);
                for (int i = 0; i < count; i++)
                    result.Add((id, ItemBase(listPath, i), i));
            }
            else
            {
                result.Add((id, scope.Base, scope.Index));
            }
        }
        return result;
    }

    static double? WeightOf(SurfaceState s, string key)
    {
        var bar = key.LastIndexOf('|');
        var id = bar >= 0 ? key[(bar + 1)..] : key;
        return Json.AsDouble(s.Component(id)?.Prop("weight"));
    }

    /// <summary>Control type for a component; a change here replaces the element.</summary>
    internal static string ElementKind(Component component, Scope scope, bool inList)
    {
        string Variant(string name) => component.Has(name) ? Eval.EvalString(component.Prop(name), scope) : "";
        var kind = component.Kind;
        switch (kind)
        {
            case "Text" when !Markdown.IsPlain(Markdown.Parse(Variant("text"))):
                return "Text:rich";
            case "Image" when Variant("variant") == "avatar":
                return "Image:avatar";
            case "List" when Variant("direction") == "horizontal":
                return "List:horizontal";
            case "List" when inList:
                return "List:inline";
            case "Icon" when component.Prop("name") is JsonObject n && n.ContainsKey("svgPath"):
                return "Icon:svg";
            case "Divider":
                return "Divider:" + (Variant("axis") == "vertical" ? "vertical" : "horizontal");
            case "TextField":
                return Variant("variant") switch
                {
                    "number" => "TextField:number",
                    "obscured" => "TextField:obscured",
                    "longText" => "TextField:longText",
                    _ => "TextField:text",
                };
            case "ChoicePicker":
            {
                var single = Variant("variant") != "multipleSelection";
                return (Variant("displayStyle") == "chips", single) switch
                {
                    (true, true) => "ChoicePicker:chipsSingle",
                    (true, false) => "ChoicePicker:chips",
                    (false, true) => "ChoicePicker:radio",
                    _ => "ChoicePicker:checkbox",
                };
            }
            case "DateTimeInput":
            {
                var date = component.Has("enableDate") && Eval.EvalBool(component.Prop("enableDate"), scope);
                var time = component.Has("enableTime") && Eval.EvalBool(component.Prop("enableTime"), scope);
                return (date, time) switch
                {
                    (true, true) => "DateTimeInput:both",
                    (false, true) => "DateTimeInput:time",
                    _ => "DateTimeInput:date",
                };
            }
            default:
                return kind;
        }
    }

    static string StringProp(Component component, string name, Scope scope) =>
        component.Has(name) ? Eval.EvalString(component.Prop(name), scope) : "";

    /// <summary>Records <paramref name="value"/> for <paramref name="key"/>; true when it differs from what was applied last.</summary>
    static bool Fresh(Node node, string key, string value)
    {
        if (node.Applied.TryGetValue(key, out var old) && old == value)
            return false;
        node.Applied[key] = value;
        return true;
    }

    // ── items, factory ───────────────────────────────────────────────────────────

    static void RealizeLater(WeakReference<Renderer> weak, string surfaceId, string list)
    {
        if (!weak.TryGetTarget(out var renderer))
            return;
        renderer.Queue.TryEnqueue(() => Dispatch(weak, s =>
        {
            var pending = new List<Pending>();
            s.OnView(surfaceId, pending, (view, su) => { view.RealizeDeferred(su, list); return 0; });
            return pending;
        }));
    }

    static void Dispatch(WeakReference<Renderer> weak, Func<RendererState, List<Pending>> f)
    {
        if (weak.TryGetTarget(out var renderer))
            renderer.Dispatch(f);
    }

    /// <summary>Builds item <paramref name="index"/> of a List in <paramref name="container"/>: null while the renderer is busy.</summary>
    static bool? RealizeItem(ListLink link, int index, FrameworkElement container)
    {
        if (!link.Renderer.TryGetTarget(out var renderer) || !renderer.Here)
            return null;
        var key = link.Key;
        bool later = false;
        var built = renderer.Produce<bool?>(s =>
        {
            var pending = new List<Pending>();
            var b = s.OnView(link.Surface, pending, (view, su) => view.Realize(su, key, index, link, container));
            later = s.Postponed.Count == 0 && pending.Count > 0;
            s.Postponed.AddRange(pending);
            return (b, new List<Pending>());
        });
        if (later)
            renderer.RaiseLater();
        return built;
    }

    static string? ItemShapeOf(ListLink link, int index)
    {
        if (!link.Renderer.TryGetTarget(out var renderer) || !renderer.Here)
            return null;
        var key = link.Key;
        return renderer.Produce(s =>
        {
            string? shape = null;
            if (s.Views.TryGetValue(link.Surface, out var view) && s.Document.Surface(link.Surface) is { } su)
                shape = view.ItemShape(su, key, index, link);
            return (shape, new List<Pending>());
        });
    }

    /// <summary>The template key of a List item: its shape, so containers are reused for items of the same shape.</summary>
    static string ItemShapeKey(ListLink link, object? data)
    {
        if (data is not int index || link.Key.Length == 0)
            return "";
        var shape = ItemShapeOf(link, index) ?? "";
        if (link.Shapes.Contains(shape) || (link.Shapes.Count < MaxShapes && link.Shapes.Add(shape)))
            return shape;
        return "";
    }

    /// <summary>The element factory of a List: hands out an <c>ItemContainer</c> per item shape and builds the item in it.</summary>
    sealed partial class TemplateFactory(ListLink link) : IElementFactory
    {
        /// <summary>Containers given back, by item shape.</summary>
        readonly Dictionary<string, Stack<FrameworkElement>> pool = new();
        readonly ConditionalWeakTable<UIElement, string> keys = new();

        public UIElement GetElement(ElementFactoryGetArgs args)
        {
            var index = args.Data is int i ? i : 0;
            var shape = ItemShapeKey(link, args.Data);
            var container = pool.TryGetValue(shape, out var free) && free.Count > 0 ? free.Pop() : new ItemContainer { IsTabStop = false };
            keys.AddOrUpdate(container, shape);
            var key = link.Key;
            var built = key.Length == 0 ? null : RealizeItem(link, index, container);
            if (built is null)
            {
                link.Deferred.Add((index, container));
                if (key.Length > 0)
                    RealizeLater(link.Renderer, link.Surface, key);
            }
            return container;
        }

        public void RecycleElement(ElementFactoryRecycleArgs args)
        {
            if (args.Element is not FrameworkElement element)
                return;
            link.Deferred.RemoveAll(d => ReferenceEquals(d.Container, element));
            link.Recycled.Add(element);
            var shape = keys.TryGetValue(element, out var k) ? k : "";
            if (!pool.TryGetValue(shape, out var free))
                pool[shape] = free = new();
            free.Push(element);
        }
    }
}
