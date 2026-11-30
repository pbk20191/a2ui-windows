using System.Text;
using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Media.Core;
using Windows.Media.Playback;

using Block = A2ui.WinUI.Core.Block;
using Pointer = A2ui.WinUI.Core.Pointer;

namespace A2ui.WinUI;

internal sealed partial class SurfaceViewState
{
    // ── updates: everything that can change ──────────────────────────────────────

    void Update(Node node, Component component, Scope scope, List<(FrameworkElement Element, double? Weight, bool Shrink)> children)
    {
        var element = node.Element;
        string Text(string name) => StringProp(component, name, scope);
        object? Header(string name)
        {
            var label = Text(name);
            return label.Length > 0 ? label : null;
        }
        switch (node.Kind)
        {
            case "Text":
            {
                var block = (TextBlock)element;
                var (content, style) = MarkdownLite(Text("text"), Text("variant"));
                SetIfChangedText(block, content);
                if (Fresh(node, "style", style))
                    SetNamedStyle(node, style != "BodyTextBlockStyle" ? style : null);
                break;
            }
            case "Image:avatar":
            {
                if (!Fresh(node, "image", Text("url")))
                    return;
                var border = (Border)element;
                border.Width = 40;
                border.Height = 40;
                border.CornerRadius = new CornerRadius(20);
                var brush = new ImageBrush { Stretch = Stretch.UniformToFill };
                if (Bitmap(Text("url")) is { } source)
                    brush.ImageSource = source;
                border.Background = brush;
                break;
            }
            case var k when k.StartsWith("Image", StringComparison.Ordinal):
            {
                if (!Fresh(node, "image", $"{Text("url")}|{Text("fit")}|{Text("variant")}"))
                    return;
                var image = (Image)element;
                image.Source = Bitmap(Text("url"));
                image.Stretch = Text("fit") switch
                {
                    "contain" or "scaleDown" => Stretch.Uniform,
                    "cover" => Stretch.UniformToFill,
                    "none" => Stretch.None,
                    _ => Stretch.Fill,
                };
                switch (Text("variant"))
                {
                    case "icon":
                        image.Width = 24;
                        image.Height = 24;
                        break;
                    case var variant:
                        image.Width = double.NaN;
                        image.Height = variant switch
                        {
                            "smallFeature" => 64,
                            "largeFeature" => 200,
                            "header" => 180,
                            _ => 120,
                        };
                        break;
                }
                break;
            }
            case "Icon":
            {
                var icon = (FontIcon)element;
                var name = Text("name");
                if (Fresh(node, "glyph", name))
                {
                    icon.Glyph = Glyph(name);
                    icon.FontSize = 20;
                }
                break;
            }
            case "Icon:svg":
            {
                var border = (Border)element;
                var nameProp = component.Prop("name") as JsonObject;
                var path = nameProp is not null && nameProp.ContainsKey("svgPath") ? Eval.EvalString(nameProp["svgPath"], scope) : "";
                if (!Fresh(node, "svg", path))
                    return;
                var xaml = $"<PathIcon xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" Data=\"{XmlEscape(path)}\"/>";
                try
                {
                    if (XamlReader.Load(xaml) is UIElement icon)
                        border.Child = icon;
                }
                catch (Exception) { }
                border.Width = 20;
                border.Height = 20;
                break;
            }
            case "Text:rich":
            {
                var content = Text("text");
                var variant = Text("variant");
                if (Fresh(node, "text", $"{variant}|{content}"))
                {
                    var rich = (RichTextBlock)element;
                    rich.FontSize = variant == "caption" ? 12 : 14;
                    rich.Blocks.Clear();
                    foreach (var xaml in MarkdownXaml(content))
                        rich.Blocks.Add((Microsoft.UI.Xaml.Documents.Block)XamlReader.Load(xaml));
                }
                break;
            }
            case "Video":
            {
                var url = Text("url");
                var poster = Text("posterUrl");
                if (Fresh(node, "media", $"{url}|{poster}"))
                {
                    var player = (MediaPlayerElement)element;
                    SetMediaSource(player, url);
                    player.PosterSource = Bitmap(poster);
                }
                break;
            }
            case "AudioPlayer":
            {
                var items = node.Inner.Children;
                var description = (TextBlock)items[0];
                var label = Text("description");
                SetIfChangedText(description, label);
                description.Visibility = label.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
                if (Fresh(node, "media", Text("url")))
                    SetMediaSource((MediaPlayerElement)items[1], Text("url"));
                break;
            }
            case "Row" or "Column":
                LayoutLinear(node, (Panel)element, node.Kind == "Row", children, Text("justify"), Text("align"));
                break;
            case "List" or "List:inline" or "List:horizontal":
            {
                var repeater = node.Repeater!;
                var horizontal = node.Kind == "List:horizontal";
                ((StackLayout)repeater.Layout).Orientation = horizontal ? Orientation.Horizontal : Orientation.Vertical;
                if (horizontal && element is ScrollViewer scroll)
                {
                    scroll.HorizontalScrollBarVisibility = ScrollBarVisibility.Auto;
                    scroll.HorizontalScrollMode = ScrollMode.Enabled;
                    scroll.VerticalScrollBarVisibility = ScrollBarVisibility.Disabled;
                }
                break;
            }
            case "Card":
                SetBorderChild((Border)element, children.Count > 0 ? children[0].Element : null);
                break;
            case "Tabs":
            {
                var tabs = (TabView)element;
                var items = tabs.TabItems;
                var titles = TabTitles(component, scope);
                while (items.Count > titles.Count)
                    items.RemoveAt(items.Count - 1);
                while (items.Count < titles.Count)
                    items.Add(new TabViewItem { IsClosable = false });
                for (int i = 0; i < titles.Count; i++)
                {
                    var item = (TabViewItem)items[i];
                    if (Fresh(node, $"tab{i}", titles[i]))
                        item.Header = titles[i];
                    if (i < children.Count && !ReferenceEquals(item.Content, children[i].Element))
                    {
                        Detach(children[i].Element);
                        item.Content = children[i].Element;
                    }
                }
                break;
            }
            case "Modal":
                SetBorderChild((Border)element, children.Count > 0 ? children[0].Element : null);
                break;
            case "Divider:horizontal" or "Divider:vertical":
                break;
            case "Button":
            {
                var button = (Button)element;
                if (children.Count > 0 && !ReferenceEquals(button.Content, children[0].Element))
                {
                    Detach(children[0].Element);
                    button.Content = children[0].Element;
                }
                var variant = Text("variant");
                if (Fresh(node, "variant", variant))
                {
                    SetNamedStyle(node, variant switch
                    {
                        "primary" => "AccentButtonStyle",
                        "borderless" => "SubtleButtonStyle",
                        _ => null,
                    });
                }
                var ok = !component.Has("@checks") || Eval.FirstFailedCheck(component.Prop("@checks"), scope) is null;
                if (Fresh(node, "enabled", ok ? "1" : "0"))
                    button.IsEnabled = ok;
                break;
            }
            case "TextField:text" or "TextField:longText":
            {
                var field = (TextBox)element;
                if (Fresh(node, "label", Text("label")))
                    field.Header = Header("label");
                if (Fresh(node, "placeholder", Text("placeholder")))
                    field.PlaceholderText = Text("placeholder");
                var value = Text("value");
                if (field.Text != value)
                    field.Text = value;
                var message = CheckMessage(node, component, scope);
                if (Fresh(node, "description", message ?? ""))
                    field.Description = message;
                break;
            }
            case "TextField:obscured":
            {
                var field = (PasswordBox)element;
                if (Fresh(node, "label", Text("label")))
                    field.Header = Header("label");
                if (Fresh(node, "placeholder", Text("placeholder")))
                    field.PlaceholderText = Text("placeholder");
                var value = Text("value");
                if (field.Password != value)
                    field.Password = value;
                var message = CheckMessage(node, component, scope);
                if (Fresh(node, "description", message ?? ""))
                    field.Description = message;
                break;
            }
            case "TextField:number":
            {
                var field = (NumberBox)element;
                if (Fresh(node, "label", Text("label")))
                    field.Header = Header("label");
                if (Fresh(node, "placeholder", Text("placeholder")))
                    field.PlaceholderText = Text("placeholder");
                var value = component.Has("value") ? Eval.EvalNumber(component.Prop("value"), scope) ?? double.NaN : double.NaN;
                var current = field.Value;
                if (!(current == value || (double.IsNaN(current) && double.IsNaN(value))))
                    field.Value = value;
                var message = CheckMessage(node, component, scope);
                if (Fresh(node, "description", message ?? ""))
                    field.Description = message;
                break;
            }
            case "CheckBox":
            {
                var check = (CheckBox)element;
                if (Fresh(node, "label", Text("label")))
                    check.Content = Text("label");
                var value = component.Has("value") && Eval.EvalBool(component.Prop("value"), scope);
                if (check.IsChecked != value)
                    check.IsChecked = value;
                break;
            }
            case "ChoicePicker:radio":
            {
                var radios = (RadioButtons)element;
                if (Fresh(node, "label", Text("label")))
                    radios.Header = Header("label");
                var (labels, values) = Options(component, scope);
                var items = radios.Items;
                var same = items.Count == labels.Count && labels.Select((l, i) => items[i] as string == l).All(b => b);
                if (!same)
                {
                    items.Clear();
                    foreach (var label in labels)
                        items.Add(label);
                }
                var selected = SelectedValues(component, scope);
                var index = values.FindIndex(v => selected.Contains(v));
                if (radios.SelectedIndex != index)
                    radios.SelectedIndex = index;
                break;
            }
            case "ChoicePicker:checkbox" or "ChoicePicker:chips" or "ChoicePicker:chipsSingle":
            {
                var panel = node.Inner;
                var (labels, values) = Options(component, scope);
                var label = Text("label");
                var signature = Json.Write(new JsonArray(Json.String(label), new JsonArray(labels.Select(l => (JsonNode?)Json.String(l)).ToArray()), new JsonArray(values.Select(v => (JsonNode?)Json.String(v)).ToArray())));
                if (node.Layout != signature)
                {
                    node.Layout = signature;
                    var items = panel.Children;
                    items.Clear();
                    var listed = node.Kind == "ChoicePicker:checkbox";
                    if (label.Length > 0 && listed)
                        items.Add(new TextBlock { Text = label });
                    var single = node.Kind == "ChoicePicker:chipsSingle";
                    for (int i = 0; i < labels.Count; i++)
                    {
                        ToggleButton toggle = listed ? new CheckBox() : new ToggleButton();
                        toggle.Content = labels[i];
                        var optionValue = values[i];
                        var target = node.Target;
                        toggle.Checked += (_, _) => { var t = target.Get(); t.Dispatch(s => s.ToggleChoice(t, optionValue, true, single)); };
                        toggle.Unchecked += (_, _) => { var t = target.Get(); t.Dispatch(s => s.ToggleChoice(t, optionValue, false, single)); };
                        items.Add(toggle);
                    }
                }
                var sel = SelectedValues(component, scope);
                var children2 = panel.Children;
                var offset = children2.Count - values.Count;
                for (int i = 0; i < values.Count; i++)
                {
                    var toggle = (ToggleButton)children2[i + offset];
                    var want = sel.Contains(values[i]);
                    if (toggle.IsChecked != want)
                        toggle.IsChecked = want;
                }
                break;
            }
            case "Slider":
            {
                var slider = (Slider)element;
                if (Fresh(node, "label", Text("label")))
                    slider.Header = Header("label");
                var min = component.Has("min") ? Eval.EvalNumber(component.Prop("min"), scope) ?? 0 : 0;
                var max = component.Has("max") ? Eval.EvalNumber(component.Prop("max"), scope) ?? 100 : 100;
                slider.Minimum = min;
                slider.Maximum = max;
                var steps = component.Has("steps") && Eval.EvalNumber(component.Prop("steps"), scope) is { } st && st >= 1 ? st : 100;
                if (Fresh(node, "range", $"{Num(min)}|{Num(max)}|{Num(steps)}"))
                    slider.StepFrequency = (max - min) / steps;
                var value = component.Has("value") ? Eval.EvalNumber(component.Prop("value"), scope) ?? min : min;
                if (slider.Value != value)
                    slider.Value = value;
                break;
            }
            case "DateTimeInput:date" or "DateTimeInput:time" or "DateTimeInput:both":
            {
                var (date, time) = Dates.Split(Text("value"));
                var label = Header("label");
                CalendarDatePicker? datePicker = null;
                TimePicker? timePicker = null;
                switch (node.Kind)
                {
                    case "DateTimeInput:date": datePicker = (CalendarDatePicker)element; break;
                    case "DateTimeInput:time": timePicker = (TimePicker)element; break;
                    default:
                        datePicker = (CalendarDatePicker)node.Inner.Children[0];
                        timePicker = (TimePicker)node.Inner.Children[1];
                        break;
                }
                if (datePicker is not null)
                {
                    if (Fresh(node, "label", Text("label")))
                        datePicker.Header = label;
                    Dates.Date? shown = datePicker.Date is { } d ? Dates.FromDateTime(d) : null;
                    if (shown != date)
                        datePicker.Date = date is { } dd ? Dates.ToDateTime(dd) : null;
                    if (Dates.Split(Text("min")).Date is { } min)
                        datePicker.MinDate = Dates.ToDateTime(min);
                    else
                        datePicker.ClearValue(CalendarDatePicker.MinDateProperty);
                    if (Dates.Split(Text("max")).Date is { } max)
                        datePicker.MaxDate = Dates.ToDateTime(max);
                    else
                        datePicker.ClearValue(CalendarDatePicker.MaxDateProperty);
                }
                if (timePicker is not null)
                {
                    if (node.Kind == "DateTimeInput:time")
                        timePicker.Header = label;
                    Dates.Time? shown = timePicker.SelectedTime is { } t ? Dates.FromTimeSpan(t) : null;
                    if (shown != time)
                        timePicker.SelectedTime = time is { } tt ? Dates.ToTimeSpan(tt) : null;
                }
                break;
            }
        }
    }

    static string Num(double d) => d.ToString("R", System.Globalization.CultureInfo.InvariantCulture);

    void LayoutLinear(Node node, Panel panel, bool row, List<(FrameworkElement Element, double? Weight, bool Shrink)> children, string justify, string align)
    {
        var flex = new Flex
        {
            Horizontal = row,
            Wrap = false,
            Justify = justify,
            Spacing = (float)Spacing,
            Items = children.Select(c => new FlexItem(c.Weight, c.Shrink)).ToList(),
        };
        var changed = node.Flex?.Set(flex) ?? false;
        foreach (var (element, _, _) in children)
            AlignCross(element, row, align);
        SetPanelChildren(panel, children.Select(c => c.Element).ToList());
        if (changed)
            panel.InvalidateMeasure();
    }

    static bool Shrinkable(string kind) =>
        !new[] { "Image", "Icon", "Button", "CheckBox", "Divider", "Video", "AudioPlayer", "DateTimeInput" }.Any(k => kind.StartsWith(k, StringComparison.Ordinal));

    static void AlignCross(FrameworkElement element, bool horizontalContainer, string align)
    {
        if (horizontalContainer)
        {
            element.VerticalAlignment = align switch
            {
                "start" => VerticalAlignment.Top,
                "center" => VerticalAlignment.Center,
                "end" => VerticalAlignment.Bottom,
                _ => VerticalAlignment.Stretch,
            };
        }
        else
        {
            element.HorizontalAlignment = align switch
            {
                "start" => HorizontalAlignment.Left,
                "center" => HorizontalAlignment.Center,
                "end" => HorizontalAlignment.Right,
                _ => HorizontalAlignment.Stretch,
            };
        }
    }

    static void Accessibility(FrameworkElement element, Component component, Scope scope)
    {
        if (component.Prop("@accessibility") is not JsonObject attrs)
            return;
        if (attrs.ContainsKey("label"))
            AutomationProperties.SetName(element, Eval.EvalString(attrs["label"], scope));
        if (attrs.ContainsKey("description"))
            AutomationProperties.SetHelpText(element, Eval.EvalString(attrs["description"], scope));
        if (Json.AsString(attrs["live"]) is { } live)
        {
            AutomationProperties.SetLiveSetting(element, live switch
            {
                "polite" => AutomationLiveSetting.Polite,
                "assertive" => AutomationLiveSetting.Assertive,
                _ => AutomationLiveSetting.Off,
            });
        }
        if (attrs.ContainsKey("hidden"))
            AutomationProperties.SetAccessibilityView(element, Eval.EvalBool(attrs["hidden"], scope) ? AccessibilityView.Raw : AccessibilityView.Content);
    }

    /// <summary>Hash of a component's evaluated properties, for live region announcements.</summary>
    static ulong ContentSignature(Component component, Scope scope)
    {
        ulong hash = 14695981039346656037;
        foreach (var (name, value) in component.Props)
        {
            foreach (var c in name + "\u0000" + Json.Write(Eval.Evaluate(value, scope)) + "\u0001")
            {
                hash ^= c;
                hash *= 1099511628211;
            }
        }
        return hash;
    }

    static string? CheckMessage(Node node, Component component, Scope scope)
    {
        if (!component.Has("@checks"))
            return null;
        bool hasValue = false;
        if (component.Has("value"))
        {
            var v = Eval.Evaluate(component.Prop("value"), scope);
            hasValue = !(Json.IsNull(v) || Json.IsString(v)) || StringProp(component, "value", scope).Length > 0;
        }
        if (!node.Touched && !hasValue)
            return null;
        return Eval.FirstFailedCheck(component.Prop("@checks"), scope);
    }

    static (List<string> Labels, List<string> Values) Options(Component component, Scope scope)
    {
        var list = component.Has("options") ? Eval.Evaluate(component.Prop("options"), scope) : null;
        var items = list as JsonArray ?? new JsonArray();
        var labels = items.Select(o => o is JsonObject oo && oo.ContainsKey("label") ? Eval.EvalString(oo["label"], scope) : "").ToList();
        var values = items.Select(o => o is JsonObject oo && oo.ContainsKey("value") ? Eval.Display(oo["value"]) : "").ToList();
        return (labels, values);
    }

    internal static List<string> SelectedValues(Component component, Scope scope)
    {
        if (!component.Has("value"))
            return new();
        var v = Eval.Evaluate(component.Prop("value"), scope);
        if (v is JsonArray items)
            return items.Select(Eval.Display).ToList();
        if (Json.AsString(v) is { Length: > 0 } s)
            return [s];
        return new();
    }

    // ── element helpers ──────────────────────────────────────────────────────────

    /// <summary>What a custom component's presenter shows while the host has set no element.</summary>
    internal static object TypeLabel(string kind) => $"[{kind}]";

    /// <summary>Removes <paramref name="element"/> from its logical parent.</summary>
    internal static void Detach(FrameworkElement element)
    {
        if (ItemContainerOf(element) is { } container)
        {
            container.Child = null;
            return;
        }
        switch (element.Parent)
        {
            case Panel panel:
                var index = panel.Children.IndexOf(element);
                if (index >= 0)
                    panel.Children.RemoveAt(index);
                break;
            case Border border:
                border.Child = null;
                break;
            case ContentControl content:
                content.Content = null;
                break;
            case ContentPresenter presenter:
                presenter.Content = null;
                break;
        }
    }

    static ItemContainer? ItemContainerOf(FrameworkElement element)
    {
        if (element.Parent is not DependencyObject panel)
            return null;
        return VisualTreeHelper.GetParent(panel) is ItemContainer container && ReferenceEquals(container.Child, element) ? container : null;
    }

    /// <summary>Labels the List item that holds <paramref name="element"/> again, by the first text or control in it.</summary>
    internal static void RelabelItem(FrameworkElement element)
    {
        FrameworkElement? current = element;
        while (current is not null)
        {
            if (ItemContainerOf(current) is { } container)
            {
                AutomationProperties.SetLabeledBy(container, container.Child is FrameworkElement c ? ItemLabel(c) : null);
                return;
            }
            current = (current.Parent ?? VisualTreeHelper.GetParent(current)) as FrameworkElement;
        }
    }

    static UIElement? ItemLabel(FrameworkElement item)
    {
        var stack = new Stack<FrameworkElement>();
        stack.Push(item);
        while (stack.Count > 0)
        {
            var element = stack.Pop();
            if (element is TextBlock or RichTextBlock or Control)
                return element;
            var children = new List<FrameworkElement>();
            switch (element)
            {
                case Panel panel:
                    children.AddRange(panel.Children.OfType<FrameworkElement>());
                    break;
                case Border border when border.Child is FrameworkElement c:
                    children.Add(c);
                    break;
                case ContentPresenter presenter when presenter.Content is FrameworkElement c:
                    children.Add(c);
                    break;
            }
            for (int i = children.Count - 1; i >= 0; i--)
                stack.Push(children[i]);
        }
        return null;
    }

    static void SetPanelChildren(Panel panel, List<FrameworkElement> desired)
    {
        var children = panel.Children;
        if (children.Count == desired.Count && desired.Select((d, i) => ReferenceEquals(children[i], d)).All(b => b))
            return;
        children.Clear();
        foreach (var child in desired)
        {
            Detach(child);
            children.Add(child);
        }
    }

    static void SetBorderChild(Border border, FrameworkElement? child)
    {
        if (ReferenceEquals(border.Child, child))
            return;
        if (child is not null)
            Detach(child);
        border.Child = child;
    }

    static void SetIfChangedText(TextBlock block, string text)
    {
        if (block.Text != text)
            block.Text = text;
    }

    static T? Resource<T>(string name) where T : class
    {
        var resources = Application.Current?.Resources;
        if (resources is null || !resources.ContainsKey(name))
            return null;
        return resources[name] as T;
    }

    /// <summary>Applies a named style the way <c>{StaticResource}</c> resolves it; null clears the local style.</summary>
    static void SetNamedStyle(Node node, string? key)
    {
        var element = node.Element;
        if (node.Style is { } holder)
            holder.Key = key;
        if (key is null)
        {
            element.ClearValue(FrameworkElement.StyleProperty);
            return;
        }
        ApplyNamedStyle(element, key);
        if (node.Style is null)
        {
            var cell = new StyleKey { Key = key };
            element.Loaded += (sender, _) =>
            {
                if (cell.Key is { } k && sender is FrameworkElement fe)
                    ApplyNamedStyle(fe, k);
            };
            node.Style = cell;
        }
    }

    static void ApplyNamedStyle(FrameworkElement element, string key)
    {
        var style = NearestResource<Style>(element, key) ?? Resource<Style>(key);
        if (style is not null && !ReferenceEquals(element.Style, style))
            element.Style = style;
    }

    static T? NearestResource<T>(FrameworkElement element, string name) where T : class
    {
        var global = Resource<object>(name);
        var current = VisualTreeHelper.GetParent(element);
        while (current is not null)
        {
            if (current is FrameworkElement fe && fe.Resources.TryGetValue(name, out var found) && !ReferenceEquals(found, global))
                return found as T;
            current = VisualTreeHelper.GetParent(current);
        }
        return null;
    }

    static string ThemeStylesXaml() =>
        $$"""
        <ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
          xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
          <Style x:Key="{{PageStyle}}" TargetType="Border">
            <Setter Property="Background" Value="{ThemeResource ApplicationPageBackgroundThemeBrush}"/>
          </Style>
          <Style x:Key="{{CardStyle}}" TargetType="Border">
            <Setter Property="Background" Value="{ThemeResource CardBackgroundFillColorDefaultBrush}"/>
            <Setter Property="BorderBrush" Value="{ThemeResource CardStrokeColorDefaultBrush}"/>
          </Style>
          <Style x:Key="{{DividerStyle}}" TargetType="Rectangle">
            <Setter Property="Fill" Value="{ThemeResource DividerStrokeColorDefaultBrush}"/>
          </Style>
        </ResourceDictionary>
        """;

    Style? ThemeStyle(string key)
    {
        if (!stylesLoaded)
        {
            stylesLoaded = true;
            try { styles = XamlReader.Load(ThemeStylesXaml()) as ResourceDictionary; }
            catch (Exception) { styles = null; }
        }
        return styles is not null && styles.TryGetValue(key, out var s) ? s as Style : null;
    }

    static BitmapImage? Bitmap(string url)
    {
        if (url.Length == 0 || !Uri.TryCreate(url, UriKind.Absolute, out var uri))
            return null;
        try { return new BitmapImage(uri); }
        catch (Exception) { return null; }
    }

    static (string Content, string Style) MarkdownLite(string text, string variant)
    {
        var blocks = Markdown.Parse(text);
        if (blocks.Count == 0)
            return ("", "BodyTextBlockStyle");
        var block = blocks[0];
        var style = block.Kind switch
        {
            MdBlockKind.Heading when block.Level == 1 => "TitleTextBlockStyle",
            MdBlockKind.Heading when block.Level == 2 => "SubtitleTextBlockStyle",
            MdBlockKind.Heading => "BodyStrongTextBlockStyle",
            _ when variant == "caption" => "CaptionTextBlockStyle",
            _ => "BodyTextBlockStyle",
        };
        return (Markdown.TextOf(block), style);
    }

    static List<string> MarkdownXaml(string text)
    {
        const string ns = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
        const string mono = "Cascadia Mono, Consolas";
        var blocks = Markdown.Parse(text);
        static bool IsList(MdBlockKind k) => k is MdBlockKind.Bullet or MdBlockKind.Numbered;
        var output = new List<string>(blocks.Count);
        for (int i = 0; i < blocks.Count; i++)
        {
            var block = blocks[i];
            var gap = i + 1 >= blocks.Count ? 0 : IsList(block.Kind) && IsList(blocks[i + 1].Kind) ? 2 : 8;
            var (left, attrs, prefix) = block.Kind switch
            {
                MdBlockKind.Heading => (0, $" FontSize=\"{(block.Level switch { 1 => 28, 2 => 20, 3 => 18, _ => 14 })}\"", ""),
                MdBlockKind.Bullet => (20, " TextIndent=\"-14\"", "•  "),
                MdBlockKind.Numbered => (24, " TextIndent=\"-18\"", $"{block.Level}. "),
                MdBlockKind.Quote => (16, " Foreground=\"{ThemeResource TextFillColorSecondaryBrush}\"", ""),
                MdBlockKind.Code => (0, $" FontFamily=\"{mono}\"", ""),
                _ => (0, "", ""),
            };
            var runs = new StringBuilder();
            if (prefix.Length > 0)
                runs.Append($"<Run Text=\"{XmlEscape(prefix)}\"/>");
            for (int j = 0; j < block.Spans.Count; j++)
            {
                var span = block.Spans[j];
                if (block.Kind == MdBlockKind.Code && j > 0)
                    runs.Append("<LineBreak/>");
                if (span.Bold)
                    runs.Append("<Bold>");
                runs.Append($"<Run Text=\"{XmlEscape(span.Text)}\"");
                if (span.Italic)
                    runs.Append(" FontStyle=\"Italic\"");
                if (span.Strike)
                    runs.Append(" TextDecorations=\"Strikethrough\"");
                if (span.Code && block.Kind != MdBlockKind.Code)
                    runs.Append($" FontFamily=\"{mono}\"");
                runs.Append("/>");
                if (span.Bold)
                    runs.Append("</Bold>");
            }
            var content = block.Kind == MdBlockKind.Heading ? $"<Bold>{runs}</Bold>" : runs.ToString();
            output.Add($"<Paragraph xmlns=\"{ns}\" Margin=\"{left},0,0,{gap}\"{attrs}>{content}</Paragraph>");
        }
        return output;
    }

    static void SetMediaSource(MediaPlayerElement player, string url)
    {
        if (Uri.TryCreate(url, UriKind.Absolute, out var uri))
        {
            try
            {
                player.Source = MediaSource.CreateFromUri(uri);
                return;
            }
            catch (Exception) { }
        }
        player.Source = null;
    }

    /// <summary>Stops a media node that leaves the tree; a detached player would keep playing.</summary>
    static void StopMedia(Node node)
    {
        MediaPlayerElement? player = node.Kind switch
        {
            "Video" => node.Element as MediaPlayerElement,
            "AudioPlayer" => node.InnerPanel?.Children.Count > 1 ? node.InnerPanel.Children[1] as MediaPlayerElement : null,
            _ => null,
        };
        if (player is null)
            return;
        // Paused only, Source left as it is. Clearing the Source of a MediaPlayerElement that is out
        // of the tree schedules teardown work on the UI thread; when the element's last reference
        // goes before that work runs (here: the collector releasing a discarded node), the work
        // faults and the process fails fast (0xC000027B in CoreMessagingXP). Reproduced without
        // a2ui: clear the Source of an unloaded player and release it at once; waiting a few
        // seconds before the release avoids it. A reused element gets its new source from Update
        // (its "media" entry is forgotten when it is pooled).
        try { player.MediaPlayer?.Pause(); } catch (Exception) { }
    }

    /// <summary>Escapes text for a XAML attribute value (a leading <c>{</c> gets the <c>{}</c> prefix; invalid XML characters are dropped).</summary>
    internal static string XmlEscape(string text)
    {
        var escaped = new StringBuilder(text.Length + 2);
        if (text.StartsWith('{'))
            escaped.Append("{}");
        foreach (var rune in text.EnumerateRunes())
        {
            switch (rune.Value)
            {
                case '&': escaped.Append("&amp;"); break;
                case '"': escaped.Append("&quot;"); break;
                case '<': escaped.Append("&lt;"); break;
                case '>': escaped.Append("&gt;"); break;
                case '\t' or '\n' or '\r': escaped.Append((char)rune.Value); break;
                case < ' ' or 0xFFFE or 0xFFFF: break;
                default: escaped.Append(rune.ToString()); break;
            }
        }
        return escaped.ToString();
    }

    static string Glyph(string name) => name switch
    {
        "accountCircle" or "person" => "",
        "add" => "",
        "arrowBack" => "",
        "arrowForward" => "",
        "attachFile" => "",
        "calendarToday" or "event" => "",
        "call" or "phone" => "",
        "camera" => "",
        "check" => "",
        "close" => "",
        "delete" => "",
        "download" => "",
        "edit" => "",
        "error" => "",
        "fastForward" => "",
        "favorite" => "",
        "favoriteOff" => "",
        "folder" => "",
        "help" => "",
        "home" => "",
        "info" => "",
        "locationOn" => "",
        "lock" => "",
        "lockOpen" => "",
        "mail" => "",
        "menu" => "",
        "moreVert" or "moreHoriz" => "",
        "notifications" => "",
        "notificationsOff" => "",
        "pause" => "",
        "payment" => "",
        "photo" => "",
        "play" => "",
        "print" => "",
        "refresh" => "",
        "rewind" => "",
        "search" => "",
        "send" => "",
        "settings" => "",
        "share" => "",
        "shoppingCart" => "",
        "skipNext" => "",
        "skipPrevious" => "",
        "star" => "",
        "starHalf" => "",
        "starOff" => "",
        "stop" => "",
        "upload" => "",
        "visibility" => "",
        "visibilityOff" => "",
        "volumeDown" => "",
        "volumeMute" or "volumeOff" => "",
        "volumeUp" => "",
        "warning" => "",
        _ => "",
    };

    static List<string> TabTitles(Component component, Scope scope) =>
        component.Prop("tabs") is JsonArray tabs
            ? tabs.Select(t => t is JsonObject to && to.ContainsKey("title") ? Eval.EvalString(to["title"], scope) : "").ToList()
            : new();
}
