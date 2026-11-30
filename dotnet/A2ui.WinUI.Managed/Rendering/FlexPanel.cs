using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace A2ui.WinUI;

/// <summary>One child's layout parameters.</summary>
internal readonly record struct FlexItem(double? Weight, bool Shrink);

/// <summary>Layout parameters of a <see cref="FlexPanel"/>.</summary>
internal sealed record Flex
{
    public bool Horizontal { get; init; }
    public bool Wrap { get; init; }
    public string Justify { get; init; } = "";
    public float Spacing { get; init; }
    public IReadOnlyList<FlexItem> Items { get; init; } = [];

    public bool Same(Flex other) =>
        Horizontal == other.Horizontal && Wrap == other.Wrap && Justify == other.Justify && Spacing == other.Spacing && Items.SequenceEqual(other.Items);
}

/// <summary>
/// A small flexbox-like panel for Row, Column and wrapping chip lists (port of <c>flex.rs</c>).
/// Single line: children get their natural size; on overflow, shrinkable children shrink, widest
/// first, never below their longest word; weighted children share the free space; leftover space
/// is placed by <c>justify</c>. Wrap: children flow onto further lines.
/// </summary>
internal sealed partial class FlexPanel : Panel
{
    Flex flex = new();
    float[] natural = [];
    float[] min = [];

    /// <summary>Sets the parameters; true when they changed.</summary>
    public bool Set(Flex value)
    {
        if (flex.Same(value))
            return false;
        flex = value;
        return true;
    }

    static float MainOf(Size s, bool h) => (float)(h ? s.Width : s.Height);
    static float CrossOf(Size s, bool h) => (float)(h ? s.Height : s.Width);
    static Size SizeOf(float main, float cross, bool h) => h ? new Size(main, cross) : new Size(cross, main);

    /// <summary>Main-axis size of each child on a single line of length <paramref name="available"/>.</summary>
    internal static float[] Allocate(Flex flex, float[] natural, float[] min, float available)
    {
        int n = natural.Length;
        bool stretchAll = flex.Justify == "stretch" && !flex.Items.Any(i => i.Weight is not null);
        FlexItem Item(int i) => i < flex.Items.Count ? flex.Items[i] : new FlexItem(null, true);
        double? Weight(int i)
        {
            var w = Item(i).Weight ?? (stretchAll ? 1.0 : null);
            return w is > 0 ? w : null;
        }
        var sizes = (float[])natural.Clone();
        if (!float.IsFinite(available))
            return sizes;
        float gaps = flex.Spacing * Math.Max(n - 1, 0);
        float fixedSum = 0;
        for (int i = 0; i < n; i++)
        {
            if (Weight(i) is null)
                fixedSum += natural[i];
        }
        float overflow = fixedSum + gaps - available;
        if (overflow > 0 && flex.Horizontal)
        {
            var shrinking = Enumerable.Range(0, n).Where(i => Weight(i) is null && Item(i).Shrink).ToList();
            float shrinkable = shrinking.Sum(i => natural[i]);
            if (shrinkable > 0)
            {
                float target = shrinkable - overflow;
                float Floor(int i) => Math.Min(i < min.Length ? min[i] : 0f, natural[i]);
                float Fitted(float cap) => shrinking.Sum(i => Math.Max(Math.Min(natural[i], cap), Floor(i)));
                float low = 0, high = shrinking.Select(i => natural[i]).DefaultIfEmpty(0).Max();
                for (int k = 0; k < 24; k++)
                {
                    float mid = (low + high) / 2;
                    if (Fitted(mid) <= target)
                        low = mid;
                    else
                        high = mid;
                }
                foreach (var i in shrinking)
                    sizes[i] = Math.Max(Math.Min(natural[i], low), Floor(i));
            }
        }
        float used = 0;
        for (int i = 0; i < n; i++)
        {
            if (Weight(i) is null)
                used += sizes[i];
        }
        float free = Math.Max(available - gaps - used, 0);
        double total = Enumerable.Range(0, n).Select(Weight).Where(w => w is not null).Sum(w => w!.Value);
        for (int i = 0; i < n; i++)
        {
            if (Weight(i) is { } w)
                sizes[i] = (float)(free * w / total);
        }
        return sizes;
    }

    /// <summary>Splits children into lines of at most <paramref name="available"/>: (first, end) ranges.</summary>
    internal static List<(int First, int End)> Lines(float[] natural, float spacing, float available)
    {
        var lines = new List<(int, int)>();
        int start = 0;
        float length = 0;
        for (int i = 0; i < natural.Length; i++)
        {
            if (i > start && length + spacing + natural[i] > available)
            {
                lines.Add((start, i));
                start = i;
                length = 0;
            }
            length += i > start ? spacing + natural[i] : natural[i];
        }
        if (start < natural.Length)
            lines.Add((start, natural.Length));
        return lines;
    }

    /// <summary>The longest whitespace-separated word, in code points; the last of equal length, as
    /// Rust's <c>max_by_key</c> picks.</summary>
    internal static string? LongestWordOf(string text)
    {
        string? longest = null;
        int length = -1;
        foreach (var word in text.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries))
        {
            var n = word.EnumerateRunes().Count();
            if (n >= length)
                (longest, length) = (word, n);
        }
        return longest;
    }

    static float? LongestWord(UIElement child)
    {
        if (child is not TextBlock text)
            return null;
        var word = LongestWordOf(text.Text);
        if (word is null)
            return null;
        var probe = new TextBlock { Text = word };
        if (text.Style is { } style)
            probe.Style = style;
        probe.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        return (float)Math.Ceiling(probe.DesiredSize.Width);
    }

    protected override Size MeasureOverride(Size available)
    {
        var children = Children.ToList();
        bool h = flex.Horizontal;
        float availMain = MainOf(available, h), availCross = CrossOf(available, h);
        float naturalLimit = flex.Wrap ? availMain : float.PositiveInfinity;
        var nat = new float[children.Count];
        for (int i = 0; i < children.Count; i++)
        {
            children[i].Measure(SizeOf(naturalLimit, availCross, h));
            nat[i] = MainOf(children[i].DesiredSize, h);
        }
        Size desired;
        if (flex.Wrap)
        {
            float main = 0, cross = 0;
            int index = 0;
            foreach (var (first, end) in Lines(nat, flex.Spacing, availMain))
            {
                float length = nat[first..end].Sum() + flex.Spacing * (end - first - 1);
                float height = children.Skip(first).Take(end - first).Select(c => CrossOf(c.DesiredSize, h)).DefaultIfEmpty(0).Max();
                main = Math.Max(main, length);
                cross += height + (index > 0 ? flex.Spacing : 0);
                index++;
            }
            desired = SizeOf(main, cross, h);
        }
        else
        {
            bool overflows = float.IsFinite(availMain) && nat.Sum() + flex.Spacing * Math.Max(children.Count - 1, 0) > availMain;
            var mins = overflows && h ? children.Select(c => LongestWord(c) ?? 0f).ToArray() : [];
            var sizes = Allocate(flex, nat, mins, availMain);
            min = mins;
            float cross = 0;
            for (int i = 0; i < children.Count; i++)
            {
                if (sizes[i] != nat[i])
                    children[i].Measure(SizeOf(sizes[i], availCross, h));
                cross = Math.Max(cross, CrossOf(children[i].DesiredSize, h));
            }
            float main = sizes.Sum() + flex.Spacing * Math.Max(children.Count - 1, 0);
            desired = SizeOf(float.IsFinite(availMain) ? Math.Min(main, availMain) : main, cross, h);
        }
        natural = nat;
        return desired;
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        var children = Children.ToList();
        bool h = flex.Horizontal;
        float finalMain = MainOf(finalSize, h), finalCross = CrossOf(finalSize, h);
        var nat = new float[children.Count];
        Array.Copy(natural, nat, Math.Min(natural.Length, nat.Length));
        void Place(UIElement child, float main, float cross, float length, float thickness)
        {
            var (x, y) = h ? (main, cross) : (cross, main);
            var size = SizeOf(Math.Max(length, 0), Math.Max(thickness, 0), h);
            child.Arrange(new Rect(x, y, size.Width, size.Height));
        }
        if (flex.Wrap)
        {
            float cross = 0;
            foreach (var (first, end) in Lines(nat, flex.Spacing, finalMain))
            {
                float thickness = children.Skip(first).Take(end - first).Select(c => CrossOf(c.DesiredSize, h)).DefaultIfEmpty(0).Max();
                float main = 0;
                for (int i = first; i < end; i++)
                {
                    Place(children[i], main, cross, Math.Min(nat[i], finalMain), thickness);
                    main += nat[i] + flex.Spacing;
                }
                cross += thickness + flex.Spacing;
            }
            return finalSize;
        }
        var sizes = Allocate(flex, nat, min, finalMain);
        int n = children.Count;
        float used = sizes.Sum() + flex.Spacing * Math.Max(n - 1, 0);
        float free = Math.Max(finalMain - used, 0);
        var (lead, extra) = flex.Justify switch
        {
            "center" => (free / 2, 0f),
            "end" => (free, 0f),
            "spaceBetween" when n > 1 => (0f, free / (n - 1)),
            "spaceAround" when n > 0 => (free / n / 2, free / n),
            "spaceEvenly" => (free / (n + 1), free / (n + 1)),
            _ => (0f, 0f),
        };
        float pos = lead;
        for (int i = 0; i < n; i++)
        {
            Place(children[i], pos, 0, sizes[i], finalCross);
            pos += sizes[i] + flex.Spacing + extra;
        }
        return finalSize;
    }
}
