using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Xunit;

namespace A2ui.WinUI.Tests;

/// <summary>Small behaviours that must match the Rust implementation (review minors).</summary>
public class MinorParityTests
{
    // U+E000 sorts before U+1F600 by code point (Rust's UTF-8 byte order), after it in UTF-16 order.
    const string Private = "x", Emoji = "\U0001F600x";

    [Fact]
    public void Catalog_ids_sort_by_code_point()
    {
        var document = new Document();
        document.AddCatalog(Json.Object(("catalogId", Json.String(Emoji))));
        document.AddCatalog(Json.Object(("catalogId", Json.String(Private))));
        var ids = ((JsonArray)document.Capabilities()["1.0"]!["supportedCatalogIds"]!).Select(n => Json.AsString(n)).ToList();
        Assert.Equal([Protocol.BasicCatalogId, Private, Emoji], ids);
    }

    [Fact]
    public void Canonical_keys_sort_by_code_point()
    {
        var canonical = AgentCalls.Canonical(Json.Object((Emoji, Json.Int(1)), (Private, Json.Int(2))));
        Assert.Equal(new[] { Private, Emoji }, ((JsonObject)Json.Parse(canonical)!).Select(p => p.Key));
    }

    [Fact]
    public void Dates_roll_over_like_rust()
    {
        // dates.rs computes days arithmetically: February 31st is March 3rd.
        Assert.Equal(new DateTimeOffset(2026, 3, 3, 12, 0, 0, TimeSpan.Zero), Dates.ToDateTime(new Dates.Date(2026, 2, 31)));
    }

    [Fact]
    public void Longest_word_takes_the_last_of_equal_length() =>
        // max_by_key returns the last maximum.
        Assert.Equal("cd", FlexPanel.LongestWordOf("ab cd e"));
}
