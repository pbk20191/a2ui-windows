using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Xunit;

namespace A2ui.WinUI.Tests;

/// <summary>
/// The C# core against the Rust core's golden files (<c>testdata/golden</c>, written by
/// <c>cargo run -p golden-dump</c>): the same script — catalogs, messages, one activation per
/// component with an action, one write per bound input — must send and keep the same JSON values.
/// </summary>
public class GoldenTests
{
    public static IEnumerable<object[]> Files() =>
        Directory.GetFiles(Fixtures.Path("testdata", "golden"), "*.json").Select(p => new object[] { System.IO.Path.GetFileName(p) });

    [Theory]
    [MemberData(nameof(Files))]
    public void Core_matches_rust_golden(string name)
    {
        var golden = (JsonObject)Json.Parse(File.ReadAllText(Fixtures.Path("testdata", "golden", name)), 1024)!;
        var input = new[] { Fixtures.Path("spec", "a2ui-1.0", "examples", name), Fixtures.Path("tools", "a2ui-player", "samples", name), Fixtures.Path("testdata", "hostile", name) }
            .First(File.Exists);
        var example = Json.Parse(File.ReadAllText(input), 1024)!;
        foreach (var mode in new[] { "normal", "strict" })
        {
            var actual = Run(example, mode == "strict");
            var expected = (JsonObject)golden[mode]!;
            foreach (var (key, value) in expected)
            {
                Assert.True(Fixtures.ValueEquals(value, actual[key]),
                    $"{name} {mode} {key}:\n  rust: {Json.Write(value)}\n  c#:   {Json.Write(actual[key])}");
            }
        }
    }

    /// <summary>The script of <c>tools/golden-dump/src/main.rs::run</c>.</summary>
    static JsonObject Run(JsonNode example, bool strict)
    {
        var document = new Document { Strict = strict };
        var catalogs = new JsonArray();
        if (example["catalogs"] is JsonArray list)
        {
            foreach (var catalog in list)
            {
                bool ok;
                try { document.AddCatalog(catalog!.DeepClone()); ok = true; }
                catch (ArgumentException) { ok = false; }
                catalogs.Add(Json.Bool(ok));
            }
        }
        // rawMessages: message text as the agent sent it (malformed or hostile input included).
        var texts = example["rawMessages"] is JsonArray raw
            ? raw.Select(r => Json.AsString(r)!).ToList()
            : (example["messages"] as JsonArray ?? new JsonArray()).Select(Json.Write).ToList();
        var messages = new JsonArray();
        foreach (var text in texts)
        {
            List<string> sent;
            try { sent = document.ApplyJson(text).Outbound; }
            catch (ProtocolException e) { sent = [e.Envelope]; }
            messages.Add(Envelopes(sent));
        }
        var interactions = new JsonArray();
        foreach (var surfaceId in document.SurfaceIds.ToList())
        {
            var ids = document.Surface(surfaceId)!.Components.Keys.OrderBy(k => k, CodePointOrder.Instance).ToList();
            foreach (var id in ids)
            {
                var component = document.Surface(surfaceId)!.Component(id)!;
                if (component.Has("action"))
                {
                    JsonNode effect = document.Activate(surfaceId, id, "", null) switch
                    {
                        ActionEffect.Send s => Json.Object(("send", Envelopes(s.Envelopes))),
                        ActionEffect.OpenUrl o => Json.Object(("openUrl", Json.String(o.Url))),
                        _ => Json.String("none"),
                    };
                    interactions.Add(Json.Object(("activate", Json.String($"{surfaceId}/{id}")), ("effect", effect)));
                }
                if (Json.AsString((component.Prop("value") as JsonObject)?["@path"]) is { } bound && InputValue(component.Kind) is { } value)
                {
                    var outcome = document.Write(surfaceId, Pointer.Resolve("", bound), value);
                    interactions.Add(Json.Object(("write", Json.String($"{surfaceId}/{id}")), ("sent", Envelopes(outcome.Outbound)), ("changes", Json.Int(outcome.Changes.Count))));
                }
            }
        }
        var dataModels = new JsonObject();
        foreach (var id in document.SurfaceIds)
            dataModels[id] = Json.Clone(document.DataModel(id));
        return Json.Object(
            ("catalogs", catalogs),
            ("messages", messages),
            ("interactions", interactions),
            ("dataModels", dataModels),
            ("rendererDataModel", document.RendererDataModel()),
            ("capabilities", document.Capabilities()),
            ("agentCalls", Envelopes(document.TakeAgentCalls())));
    }

    static JsonNode? InputValue(string kind) => kind switch
    {
        "TextField" => Json.String("x"),
        "CheckBox" => Json.Bool(true),
        "Slider" => Json.Int(1),
        "ChoicePicker" => new JsonArray(Json.String("x")),
        "DateTimeInput" => Json.String("2026-01-02"),
        _ => null,
    };

    /// <summary>Envelopes as JSON values, without action timestamps and error messages.</summary>
    static JsonArray Envelopes(IEnumerable<string> sent)
    {
        var array = new JsonArray();
        foreach (var m in sent)
        {
            var value = (JsonObject)Json.Parse(m)!;
            (value["action"] as JsonObject)?.Remove("timestamp");
            (value["error"] as JsonObject)?.Remove("message");
            array.Add(value);
        }
        return array;
    }
}
