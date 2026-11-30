using System.Reflection;
using System.Text.Json.Nodes;
using A2ui.WinUI.Core;

namespace A2ui.WinUI.Tests;

/// <summary>The repository's shared fixtures (spec examples, conformance suites, golden files).</summary>
internal static class Fixtures
{
    public static string Root { get; } = typeof(Fixtures).Assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
        .First(a => a.Key == "RepositoryRoot").Value!;

    public static string Path(params string[] parts) => System.IO.Path.GetFullPath(System.IO.Path.Combine([Root, .. parts]));

    /// <summary>A conformance suite (as <c>conformance.rs::suite</c> reads it: NaN and infinities as strings).</summary>
    public static List<JsonObject> Suite(string name)
    {
        var text = File.ReadAllText(Path("spec", "a2ui-1.0", "conformance", name + ".json"))
            .Replace(": NaN", ": \"NaN\"").Replace(": Infinity", ": \"Infinity\"");
        return ((JsonArray)Json.Parse(text)!).Select(c => (JsonObject)c!).ToList();
    }

    /// <summary><paramref name="expect"/> matches <paramref name="actual"/>: objects by the keys expect names,
    /// a boolean against a validation result's <c>valid</c>.</summary>
    public static bool Matches(JsonNode? expect, JsonNode? actual)
    {
        if (Json.AsBool(expect) is { } b && actual is JsonObject map)
            return Json.AsBool(map["valid"]) == b;
        if (expect is JsonObject e && actual is JsonObject a)
            return e.All(p => a.TryGetPropertyValue(p.Key, out var v) && Matches(p.Value, v));
        return Json.Equal(expect, actual);
    }

    /// <summary>Value equality for parity checks: objects as maps, numbers by value, integer-ness
    /// and sign (1 is not 1.0, -0.0 is not 0.0), as serde_json values compare.</summary>
    public static bool ValueEquals(JsonNode? a, JsonNode? b)
    {
        if (Json.IsNumber(a) && Json.IsNumber(b))
        {
            if (Json.IsInteger(a) != Json.IsInteger(b))
                return false;
            var (x, y) = (Json.AsDouble(a)!.Value, Json.AsDouble(b)!.Value);
            return x == y && double.IsNegative(x) == double.IsNegative(y);
        }
        if (a is JsonObject oa && b is JsonObject ob)
            return oa.Count == ob.Count && oa.All(p => ob.TryGetPropertyValue(p.Key, out var v) && ValueEquals(p.Value, v));
        if (a is JsonArray aa && b is JsonArray ab)
            return aa.Count == ab.Count && aa.Zip(ab).All(p => ValueEquals(p.First, p.Second));
        return Json.Equal(a, b);
    }
}
