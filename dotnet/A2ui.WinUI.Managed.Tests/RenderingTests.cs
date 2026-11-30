using Xunit;

namespace A2ui.WinUI.Tests;

/// <summary>Ports of the renderer's unit tests (<c>flex.rs</c>, <c>view.rs</c>, <c>dates.rs</c>).</summary>
public class RenderingTests
{
    static Flex Row(string justify, params (double? Weight, bool Shrink)[] items) => new()
    {
        Horizontal = true,
        Justify = justify,
        Spacing = 10,
        Items = items.Select(i => new FlexItem(i.Weight, i.Shrink)).ToList(),
    };

    [Fact]
    public void Overflow_shrinks_only_shrinkable_children() =>
        Assert.Equal([40f, 100f], FlexPanel.Allocate(Row("start", (null, false), (null, true)), [40, 200], [], 150));

    [Fact]
    public void Overflow_shrinks_the_widest_child_first() =>
        Assert.Equal(new[] { 100f, 190f }, FlexPanel.Allocate(Row("start", (null, true), (null, true)), [100, 300], [], 300).Select(v => MathF.Round(v)));

    [Fact]
    public void Shrinking_stops_at_the_longest_word() =>
        Assert.Equal(new[] { 90f, 90f }, FlexPanel.Allocate(Row("start", (null, true), (null, true)), [90, 110], [90, 50], 190).Select(v => MathF.Round(v)));

    [Fact]
    public void Weights_share_the_free_space() =>
        Assert.Equal([20f, 60f, 20f], FlexPanel.Allocate(Row("start", (1.0, true), (3.0, true), (null, true)), [5, 5, 20], [], 120));

    [Fact]
    public void Wrap_breaks_full_lines() =>
        Assert.Equal([(0, 2), (2, 3)], FlexPanel.Lines([50, 50, 50], 10, 120));

    [Fact]
    public void Attribute_text_cannot_become_markup()
    {
        Assert.Equal("{}{StaticResource X}", SurfaceViewState.XmlEscape("{StaticResource X}"));
        Assert.Equal("a {b} &quot;c&quot; &lt;d&gt; &amp; e", SurfaceViewState.XmlEscape("a {b} \"c\" <d> & e"));
        Assert.Equal("belltab\t", SurfaceViewState.XmlEscape("bell\u0007tab\t"));
    }

    [Fact]
    public void Only_list_or_item_replacement_reshapes_a_template()
    {
        Assert.True(SurfaceViewState.Reshapes("/", "/items"));
        Assert.True(SurfaceViewState.Reshapes("/items", "/items"));
        Assert.True(SurfaceViewState.Reshapes("/items/2", "/items"));
        Assert.False(SurfaceViewState.Reshapes("/items/1/name", "/items"));
        Assert.False(SurfaceViewState.Reshapes("/title", "/items"));
    }

    [Fact]
    public void Dates_split_and_format()
    {
        Assert.Equal((new Dates.Date(2026, 11, 30), new Dates.Time(9, 5, 0)), Dates.Split("2026-11-30T09:05"));
        Assert.Equal((new Dates.Date(2026, 1, 2), (Dates.Time?)null), Dates.Split("2026-01-02"));
        Assert.Equal(((Dates.Date?)null, new Dates.Time(23, 59, 59)), Dates.Split("23:59:59"));
        Assert.Equal(((Dates.Date?)null, (Dates.Time?)null), Dates.Split("2026-13-01"));
        Assert.Equal("2026-11-30T09:05:00", Dates.Format(new Dates.Date(2026, 11, 30), new Dates.Time(9, 5, 0)));
        // A picker's date is local midnight: rounded to the nearest UTC day, as dates.rs does.
        foreach (var offset in new[] { 9, 0, -5 })
            Assert.Equal(new Dates.Date(2026, 11, 30), Dates.FromDateTime(new DateTimeOffset(2026, 11, 30, 0, 0, 0, TimeSpan.FromHours(offset))));
        Assert.Equal(new DateTimeOffset(2026, 11, 30, 12, 0, 0, TimeSpan.Zero), Dates.ToDateTime(new Dates.Date(2026, 11, 30)));
        Assert.Equal(new Dates.Time(9, 5, 7), Dates.FromTimeSpan(Dates.ToTimeSpan(new Dates.Time(9, 5, 7))));
    }
}
