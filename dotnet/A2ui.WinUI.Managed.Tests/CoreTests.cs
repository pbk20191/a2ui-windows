using System.Globalization;
using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Xunit;

namespace A2ui.WinUI.Tests;

/// <summary>Port of <c>crates/a2ui-core/src/tests.rs</c>, the unit tests of the core modules, and
/// the plan's review-focus cases (numbers, code points, culture).</summary>
public class CoreTests
{
    [Fact]
    public void Spec_examples_apply_cleanly()
    {
        int count = 0;
        foreach (var path in Directory.GetFiles(Fixtures.Path("spec", "a2ui-1.0", "examples"), "*.json"))
        {
            var example = Json.Parse(File.ReadAllText(path))!;
            var document = new Document();
            var strict = new Document { Strict = true };
            foreach (var message in (JsonArray)example["messages"]!)
            {
                var text = Json.Write(message);
                var outcome = document.ApplyJson(text);
                Assert.True(outcome.Outbound.Count == 0, $"{path}: {string.Join(" ", outcome.Outbound)}");
                var strictOutcome = strict.ApplyJson(text);
                Assert.DoesNotContain(strictOutcome.Outbound, m => m.Contains("VALIDATION_FAILED"));
            }
            foreach (var id in document.SurfaceIds)
                Assert.NotNull(document.Surface(id)!.Root);
            count++;
        }
        Assert.True(count > 40);
    }

    [Fact]
    public void Data_model_set_and_remove()
    {
        JsonNode? data = new JsonObject();
        Pointer.Set(ref data, "/user/name", Json.String("Kim"));
        Pointer.Set(ref data, "/items/1", Json.String("b"));
        Assert.True(Json.Equal(data, Json.Parse("""{"user":{"name":"Kim"},"items":[null,"b"]}""")), Json.Write(data));
        Pointer.Set(ref data, "/user/name", null);
        Assert.True(Json.Equal(data!["user"], new JsonObject()));
        Pointer.Set(ref data, "/", Json.Parse("""{"a":1}"""));
        Assert.True(Json.Equal(data, Json.Parse("""{"a":1}""")));
    }

    [Fact]
    public void Bindings_and_format_string() => CheckBindings();

    static void CheckBindings()
    {
        var data = Json.Parse("""{"items":[{"name":"Tea","price":1234.5}],"count":2}""");
        var scope = new Scope(data, "/items/0", 0);
        Assert.True(Json.Equal(Eval.Evaluate(Json.Parse("""{"@path":"name"}"""), scope), Json.String("Tea")));
        Assert.True(Json.Equal(Eval.Evaluate(Json.Parse("""{"@path":"/count"}"""), scope), Json.Int(2)));
        var text = Json.Parse("""{"@call":"formatString","args":{"value":"${name}: ${formatCurrency(value: ${price}, currency: 'USD')} (#${@index(offset: 1)}) \\${x}"}}""");
        Assert.Equal("Tea: $1,234.50 (#1) ${x}", Eval.EvalString(text, scope));
        var reads = new List<string>();
        Eval.EvalString(text, scope.Recording(reads));
        Assert.Equal(["/items/0/name", "/items/0/price"], reads);
        var date = Json.Parse("""{"@call":"formatDate","args":{"value":"2026-11-25T09:05:00Z","format":"EEEE, MMM d, h:mm a"}}""");
        Assert.Equal("Wednesday, Nov 25, 9:05 AM", Eval.EvalString(date, Scope.Root(data)));
    }

    [Fact]
    public void Formatting_ignores_machine_culture()
    {
        var (culture, ui) = (CultureInfo.CurrentCulture, CultureInfo.CurrentUICulture);
        try
        {
            foreach (var name in new[] { "ko-KR", "de-DE" })
            {
                CultureInfo.CurrentCulture = CultureInfo.CurrentUICulture = new CultureInfo(name);
                CheckBindings();
                var number = Json.Parse("""{"@call":"formatNumber","args":{"value":1234567.891,"decimals":2}}""");
                Assert.Equal("1,234,567.89", Eval.EvalString(number, Scope.Root(new JsonObject())));
            }
        }
        finally
        {
            (CultureInfo.CurrentCulture, CultureInfo.CurrentUICulture) = (culture, ui);
        }
    }

    [Fact]
    public void Action_resolves_context_and_respects_checks()
    {
        var document = new Document();
        document.ApplyJson("""{"version":"1.0","createSurface":{"surfaceId":"s","dataModel":{"email":""}}}""");
        document.ApplyJson("""
            {"version":"1.0","updateComponents":{"surfaceId":"s","components":[
              {"id":"root","component":"Button","child":"label",
               "@checks":[{"condition":{"@call":"email","args":{"value":{"@path":"/email"}}}}],
               "action":{"event":{"name":"submit","context":{"email":{"@path":"/email"},"kind":"x"}}}},
              {"id":"label","component":"Text","text":"Send"}]}}
            """);
        Assert.Same(ActionEffect.None, document.Activate("s", "root", "", null));
        var outcome = document.Write("s", "/email", Json.String("a@b.co"));
        Assert.Equal([new Change.DataUpdated("s", "/email")], outcome.Changes);
        var send = Assert.IsType<ActionEffect.Send>(document.Activate("s", "root", "", null));
        var sent = Assert.Single(send.Envelopes);
        var action = (JsonObject)Json.Parse(sent)!["action"]!;
        Assert.Equal("submit", Json.AsString(action["name"]));
        Assert.True(Json.Equal(action["context"], Json.Parse("""{"email":"a@b.co","kind":"x"}""")));
        Assert.Equal("root", Json.AsString(action["sourceComponentId"]));
    }

    [Fact]
    public void Protocol_errors_become_error_messages()
    {
        var document = new Document();
        var create = """{"version":"1.0","createSurface":{"surfaceId":"s"}}""";
        document.ApplyJson(create);
        Assert.Contains("INTEGRITY_ERROR", document.ApplyJson(create).Outbound[0]);
        Assert.Throws<ProtocolException>(() => document.ApplyJson("""{"version":"0.9","deleteSurface":{"surfaceId":"s"}}"""));
    }

    [Fact]
    public void Added_catalogs_serve_later_surfaces()
    {
        var document = new Document();
        var gauge = """{"catalogId":"acme","components":{"Gauge":{"type":"object","properties":{"value":{"type":"number"}}}}}""";
        string Create(string id, string catalog) => "{\"version\":\"1.0\",\"createSurface\":{\"surfaceId\":\"" + id + "\",\"catalogId\":\"" + catalog + "\"}}";
        string Update(string id, string value) => "{\"version\":\"1.0\",\"updateComponents\":{\"surfaceId\":\"" + id + "\",\"components\":[{\"id\":\"root\",\"component\":\"Gauge\",\"@catalogId\":\"acme\",\"value\":" + value + "}]}}";
        document.ApplyJson(Create("early", Protocol.BasicCatalogId));
        Assert.Contains("CATALOG_NOT_FOUND", document.ApplyJson(Create("late", "acme")).Outbound[0]);
        Assert.Equal("acme", document.AddCatalog(Json.Parse(gauge)!));
        Assert.Throws<ArgumentException>(() => document.AddCatalog(Json.Parse(gauge)!));
        Assert.Empty(document.ApplyJson(Create("late", "acme")).Outbound);
        Assert.Empty(document.ApplyJson(Update("late", "42")).Outbound);
        Assert.Contains("/components/0/value", document.ApplyJson(Update("late", "\"x\"")).Outbound[0]);
        Assert.Contains("CATALOG_NOT_FOUND", document.ApplyJson(Update("early", "42")).Outbound[0]);
    }

    [Fact]
    public void Data_model_numbers_round_trip_like_rust()
    {
        // serde_json reads integers within 64 bits as integers and everything else as floats,
        // and writes floats with ryu.
        foreach (var (input, written) in new[]
        {
            ("1", "1"), ("1.0", "1.0"), ("1.50", "1.5"), ("-0.0", "-0.0"), ("-0", "-0.0"), ("1e21", "1e21"), ("1E5", "100000.0"),
            ("9007199254740993", "9007199254740993"), ("18446744073709551615", "18446744073709551615"),
            ("18446744073709551616", "1.8446744073709552e19"), ("0.000001", "1e-6"), ("0.0001", "0.0001"),
            ("123456789012345680000", "1.2345678901234568e20"),
        })
        {
            Assert.Equal(written, Json.Write(Json.Parse(input)));
        }
        // Values a host writes (ComponentRequestedEventArgs.Write, AddCatalog) are read the same way.
        Assert.True(Json.TryParse("100000000000000000000000", out var huge));
        Assert.Equal("1e23", Json.Write(huge));
        Assert.True(Json.IsInteger(Json.Parse("1")));
        Assert.False(Json.IsInteger(Json.Parse("1.0")));
        Assert.False(Json.Equal(Json.Parse("1"), Json.Parse("1.0")));
        Assert.Equal("1", Eval.Display(Json.Parse("1.0")));
    }

    [Fact]
    public void Hostile_text_is_answered_not_thrown()
    {
        // A raw lone surrogate (a .NET string can hold one): read as U+FFFD, as Rust reads the HSTRING.
        var lone = "{\"version\":\"1.0\",\"updateDataModel\":{\"surfaceId\":\"s\",\"path\":\"/t\",\"value\":\"a" + (char)0xD800 + "b\"}}";
        var message = Assert.IsType<UpdateDataModel>(Protocol.Parse(lone));
        Assert.Equal("a\uFFFDb", Json.AsString(message.Value));
        // Malformed JSON of any kind is a ProtocolException with a VALIDATION_FAILED envelope.
        foreach (var text in new[]
        {
            "{\"version\":\"1.0\",\"updateDataModel\":{\"surfaceId\":\"s\",\"value\":1e400}}",
            "{\"version\":\"1.0\",\"updateDataModel\":{\"surfaceId\":\"s\",\"value\":\"\\ud800\"}}",
            "{\"version\":\"1.0\",\"updateDataModel\":{\"surfaceId\":\"s\",\"value\":{\"\\udc00\":1}}}",
            "",
        })
        {
            var e = Assert.Throws<ProtocolException>(() => Protocol.Parse(text));
            Assert.Contains("VALIDATION_FAILED", e.Envelope);
        }
    }

    [Fact]
    public void Regex_and_length_count_code_points()
    {
        var scope = Scope.Root(new JsonObject());
        JsonNode? Call(string name, string args) => Eval.Evaluate(Json.Parse($$"""{"@call":"{{name}}","args":{{args}}}"""), scope);
        Assert.True(Eval.Truthy(Call("length", """{"value":"a😀","min":2,"max":2}""")));
        Assert.True(RegexSubset.Test("^.$", "😀", null));
        Assert.True(RegexSubset.Test("^[😀-😂]+$", "😁😀", null));
        Assert.False(RegexSubset.Test("^[😀-😂]$", "a", null));
        Assert.True(RegexSubset.Test("^\\u{1F600}$", "😀", null));
        Assert.True(RegexSubset.Test("^[^a]$", "😀", null));
        var astral = string.Concat(Enumerable.Repeat("😀", RegexSubset.MaxPattern));
        RegexSubset.Translate(astral);
        Assert.Equal(RegexSubset.PatternTooLong, Assert.Throws<RegexRejectedException>(() => RegexSubset.Translate(astral + "😀")).Reason);
    }

    [Fact]
    public void Regex_spec_examples()
    {
        foreach (var accepted in new[] { "^[a-z]+@[a-z]+\\.com$", "^(?=.*\\d).{8,}$", "\\w+\\s+\\w+" })
            RegexSubset.Translate(accepted);
        string Reason(string p) => Assert.Throws<RegexRejectedException>(() => RegexSubset.Translate(p)).Reason;
        Assert.Equal(RegexSubset.NestedQuantifier, Reason("(a+)+$"));
        Assert.Equal(RegexSubset.OverlappingAlternation, Reason("(a|ab)*c"));
        Assert.Equal(RegexSubset.AdjacentOverlap, Reason("\\d+\\s*\\d+"));
        Assert.Equal(RegexSubset.UnsupportedSyntax, Reason("(\\w)\\1"));
        Assert.True(RegexSubset.Test("^(?=.*\\d).{8,}$", "password1", null));
        Assert.False(RegexSubset.Test("^\\d+$", "12\n", null));
        Assert.True(RegexSubset.Test("\\bcat\\b", "a cat.", null));
    }

    [Fact]
    public void Canonical_sorts_keys_at_every_level()
    {
        var a = Json.Parse("""{"b":[1,{"y":2,"x":1}],"a":"s"}""");
        var b = Json.Parse("""{"a":"s","b":[1,{"x":1,"y":2}]}""");
        Assert.Equal(AgentCalls.Canonical(a), AgentCalls.Canonical(b));
        Assert.Equal("""{"a":"s","b":[1,{"x":1,"y":2}]}""", AgentCalls.Canonical(a));
    }

    [Fact]
    public void Markdown_blocks_of_the_spec_example()
    {
        var blocks = Markdown.Parse("# Heading 1\n\nThis is **bold** text and *italic* text.\n\n- List item 1\n- List item 2\n\n[Link to Google](https://google.com)");
        Assert.Equal(new[] { MdBlockKind.Heading, MdBlockKind.Paragraph, MdBlockKind.Bullet, MdBlockKind.Bullet, MdBlockKind.Paragraph }, blocks.Select(b => b.Kind));
        Assert.Equal(1, blocks[0].Level);
        Assert.Equal(new[] { ("This is ", false, false), ("bold", true, false), (" text and ", false, false), ("italic", false, true), (" text.", false, false) },
            blocks[1].Spans.Select(s => (s.Text, s.Bold, s.Italic)));
        Assert.Equal("Link to Google", Markdown.TextOf(blocks[4]));
        Assert.False(Markdown.IsPlain(blocks));
        var plain = Markdown.Parse("2 * 3 = 6 and snake_case_name, a ** b");
        Assert.True(Markdown.IsPlain(plain));
        Assert.Equal("2 * 3 = 6 and snake_case_name, a ** b", Markdown.TextOf(plain[0]));
        var code = Markdown.Parse("1. first\n   wrapped\n2) second\n\n```\nlet x = 1;\n```\nUse `cargo build`.");
        Assert.Equal((MdBlockKind.Numbered, 1), (code[0].Kind, code[0].Level));
        Assert.Equal("first wrapped", Markdown.TextOf(code[0]));
        Assert.Equal((MdBlockKind.Numbered, 2), (code[1].Kind, code[1].Level));
        Assert.Equal(MdBlockKind.Code, code[2].Kind);
        Assert.Equal("let x = 1;", code[2].Spans[0].Text);
        Assert.True(code[3].Spans[1].Code);
    }

    [Fact]
    public void Schema_checks_types_and_leaves_unknown_elements_to_strict_mode()
    {
        var catalogs = new SortedDictionary<string, Catalog>(StringComparer.Ordinal) { [Protocol.BasicCatalogId] = Catalog.Basic() };
        List<Component> Components(string json) => ((JsonArray)Json.Parse(json)!).Select(Protocol.ParseComponent).ToList();
        Invalid? Check(List<Component> list, bool strict) => Schema.CheckComponents(list, catalogs, Protocol.BasicCatalogId, strict);
        var ok = Components("""
            [{"id":"root","component":"Column","children":["b"]},
             {"id":"b","component":"Button","child":"t","action":{"event":{"name":"go","context":{"n":{"@path":"/n"}}}}},
             {"id":"t","component":"Text","text":{"@call":"formatString","args":{"value":"${/n}"}}}]
            """);
        Assert.Null(Check(ok, true));
        var wrong = Components("""[{"id":"root","component":"Text","text":{"@call":"formatNumber","args":{"value":"x"}}}]""");
        Assert.Equal("/components/0/text/args/value", Check(wrong, false)!.Path);
        var unknown = Components("""[{"id":"root","component":"Gauge","extra":1},{"id":"t","component":"Text","text":"","x":1}]""");
        Assert.Null(Check(unknown, false));
        Assert.Equal("/components/0/component", Check(unknown, true)!.Path);
        var elsewhere = Components("""[{"id":"root","component":"Gauge","@catalogId":"other"}]""");
        Assert.Equal("CATALOG_NOT_FOUND", Check(elsewhere, false)!.Code);
    }
}
