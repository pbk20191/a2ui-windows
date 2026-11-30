using System.Globalization;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace A2ui.WinUI.Core;

/// <summary>
/// JSON helpers that give <see cref="JsonNode"/> the value semantics of the Rust implementation's
/// serde_json: integers and floats are distinct numbers (<c>1</c> is not <c>1.0</c>), objects
/// compare as maps, floats are written the way serde_json (ryu) writes them, and non-ASCII text is
/// not escaped. <c>null</c> (a JSON null or a missing value) is represented by a C# null.
/// </summary>
public static class Json
{
    static readonly JsonWriterOptions WriterOptions = new() { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /// <summary>Parses JSON text; throws <see cref="JsonException"/> when it is not valid JSON.
    /// Numbers are normalized the way serde_json reads them: integers within 64 bits stay
    /// integers, everything else becomes a float written as serde_json writes it.</summary>
    /// <remarks>Total, like serde_json: any malformed input is a <see cref="JsonException"/> (numbers out
    /// of range, lone surrogate escapes in strings or keys, nesting beyond 127 levels). Raw lone
    /// surrogates in <paramref name="text"/> read as U+FFFD, as the Rust renderer reads an HSTRING.</remarks>
    public static JsonNode? Parse(string text) => Parse(text, 127);

    /// <summary><see cref="Parse(string)"/> with another nesting limit (test fixtures that embed messages).</summary>
    public static JsonNode? Parse(string text, int maxDepth)
    {
        try
        {
            using var document = JsonDocument.Parse(ReplaceLoneSurrogates(text), new JsonDocumentOptions { MaxDepth = maxDepth });
            return Normalize(Build(document.RootElement));
        }
        catch (Exception e) when (e is ArgumentException or InvalidOperationException or FormatException)
        {
            throw new JsonException(e.Message, e);
        }
    }

    /// <summary>A node tree from a parsed document. A key that appears twice keeps its first
    /// position and its last value, as serde_json's map does.</summary>
    static JsonNode? Build(JsonElement element)
    {
        switch (element.ValueKind)
        {
            case JsonValueKind.Object:
                var o = new JsonObject();
                foreach (var p in element.EnumerateObject())
                    o[p.Name] = Build(p.Value);
                return o;
            case JsonValueKind.Array:
                var a = new JsonArray();
                foreach (var item in element.EnumerateArray())
                    a.Add(Build(item));
                return a;
            case JsonValueKind.String:
                return JsonValue.Create(element.GetString()!);
            case JsonValueKind.Number:
                return JsonNode.Parse(element.GetRawText());
            case JsonValueKind.True:
                return JsonValue.Create(true);
            case JsonValueKind.False:
                return JsonValue.Create(false);
            default:
                return null;
        }
    }

    static string ReplaceLoneSurrogates(string text)
    {
        StringBuilder? sb = null;
        for (int i = 0; i < text.Length; i++)
        {
            var c = text[i];
            bool lone = char.IsHighSurrogate(c) ? !(i + 1 < text.Length && char.IsLowSurrogate(text[i + 1]))
                : char.IsLowSurrogate(c) && !(i > 0 && char.IsHighSurrogate(text[i - 1]));
            if (lone)
            {
                sb ??= new StringBuilder(text, 0, i, text.Length);
                sb.Append('�');
            }
            else
            {
                sb?.Append(c);
            }
        }
        return sb?.ToString() ?? text;
    }

    static JsonNode? Normalize(JsonNode? node)
    {
        switch (node)
        {
            case JsonObject o:
                foreach (var key in o.Select(p => p.Key).ToList())
                {
                    var child = o[key];
                    var n = Normalize(child);
                    if (!ReferenceEquals(n, child))
                        o[key] = n;
                }
                return o;
            case JsonArray a:
                for (int i = 0; i < a.Count; i++)
                {
                    var child = a[i];
                    var n = Normalize(child);
                    if (!ReferenceEquals(n, child))
                        a[i] = n;
                }
                return a;
            case JsonValue v when v.GetValueKind() == JsonValueKind.Number:
            {
                var text = v.ToJsonString();
                if (text.AsSpan().IndexOfAny('.', 'e', 'E') < 0)
                {
                    // serde_json reads "-0" as the float -0.0.
                    if (text.StartsWith('-') && text.AsSpan(1).IndexOfAnyExcept('0') < 0)
                        return JsonNode.Parse("-0.0");
                    if (long.TryParse(text, NumberStyles.Integer, CultureInfo.InvariantCulture, out var l))
                        return text == l.ToString(CultureInfo.InvariantCulture) ? v : JsonValue.Create(l);
                    if (ulong.TryParse(text, NumberStyles.Integer, CultureInfo.InvariantCulture, out var u))
                        return text == u.ToString(CultureInfo.InvariantCulture) ? v : JsonValue.Create(u);
                }
                var d = double.Parse(text, NumberStyles.Float, CultureInfo.InvariantCulture);
                if (!double.IsFinite(d))
                    throw new JsonException($"number out of range: {text}");
                var canonical = FormatFloat(d);
                return canonical == text ? v : JsonNode.Parse(canonical);
            }
            case JsonValue v when v.GetValueKind() == JsonValueKind.String:
                // Unescaped now, so a lone surrogate escape fails here and not on first use.
                _ = v.GetValue<string>();
                return v;
            default:
                return node;
        }
    }

    /// <summary>Parses JSON text, or returns false.</summary>
    public static bool TryParse(string text, out JsonNode? node)
    {
        try
        {
            node = Parse(text);
            return true;
        }
        catch (JsonException)
        {
            node = null;
            return false;
        }
    }

    /// <summary>Compact JSON text, as serde_json's <c>to_string</c> writes it.</summary>
    public static string Write(JsonNode? node)
    {
        if (node is null)
            return "null";
        var buffer = new MemoryStream();
        using (var writer = new Utf8JsonWriter(buffer, WriterOptions))
            node.WriteTo(writer);
        return Encoding.UTF8.GetString(buffer.GetBuffer(), 0, (int)buffer.Length);
    }

    /// <summary>A copy that can be put into another container.</summary>
    public static JsonNode? Clone(JsonNode? node) => node?.DeepClone();

    /// <summary><paramref name="node"/> itself when it has no parent, otherwise a copy.</summary>
    public static JsonNode? Detached(JsonNode? node) => node is null || node.Parent is null ? node : node.DeepClone();

    // ── kinds ────────────────────────────────────────────────────────────────────

    public static bool IsNull(JsonNode? node) => node is null || (node is JsonValue v && v.GetValueKind() == JsonValueKind.Null);
    public static bool IsString(JsonNode? node) => node is JsonValue v && v.GetValueKind() == JsonValueKind.String;
    public static bool IsBool(JsonNode? node) => node is JsonValue v && v.GetValueKind() is JsonValueKind.True or JsonValueKind.False;
    public static bool IsNumber(JsonNode? node) => node is JsonValue v && v.GetValueKind() == JsonValueKind.Number;

    /// <summary>The string, or null when the node is not a string.</summary>
    public static string? AsString(JsonNode? node) => IsString(node) ? node!.GetValue<string>() : null;

    /// <summary>The boolean, or null when the node is not a boolean.</summary>
    public static bool? AsBool(JsonNode? node) => node is JsonValue v ? v.GetValueKind() switch
    {
        JsonValueKind.True => true,
        JsonValueKind.False => false,
        _ => null,
    } : null;

    /// <summary>The number as a double (serde_json's <c>as_f64</c>), or null.</summary>
    public static double? AsDouble(JsonNode? node) =>
        IsNumber(node) && double.TryParse(NumberText(node!), NumberStyles.Float, CultureInfo.InvariantCulture, out var d) ? d : null;

    /// <summary>The number as an unsigned integer (serde_json's <c>as_u64</c>), or null for floats and negatives.</summary>
    public static ulong? AsUInt(JsonNode? node) =>
        IsInteger(node) && ulong.TryParse(NumberText(node!), NumberStyles.Integer, CultureInfo.InvariantCulture, out var u) ? u : null;

    /// <summary>The number as a signed integer (serde_json's <c>as_i64</c>), or null.</summary>
    public static long? AsLong(JsonNode? node) =>
        IsInteger(node) && long.TryParse(NumberText(node!), NumberStyles.Integer, CultureInfo.InvariantCulture, out var l) ? l : null;

    /// <summary>A number serde_json would hold as an integer (no fraction or exponent, within 64 bits).</summary>
    public static bool IsInteger(JsonNode? node)
    {
        if (!IsNumber(node))
            return false;
        var text = NumberText(node!);
        if (text.AsSpan().IndexOfAny('.', 'e', 'E') >= 0)
            return false;
        return long.TryParse(text, NumberStyles.Integer, CultureInfo.InvariantCulture, out _)
            || ulong.TryParse(text, NumberStyles.Integer, CultureInfo.InvariantCulture, out _);
    }

    static string NumberText(JsonNode node) => node.ToJsonString();

    // ── construction ─────────────────────────────────────────────────────────────

    public static JsonNode String(string value) => JsonValue.Create(value);
    public static JsonNode Bool(bool value) => JsonValue.Create(value);
    public static JsonNode Int(long value) => JsonValue.Create(value);
    public static JsonNode UInt(ulong value) => JsonValue.Create(value);

    /// <summary>A float as serde_json holds <c>Value::from(f64)</c>: null when not finite, otherwise a
    /// float written like ryu (<c>1.0</c>, <c>1e21</c>, <c>1.5e-7</c>).</summary>
    public static JsonNode? Float(double value) =>
        double.IsFinite(value) ? JsonNode.Parse(FormatFloat(value)) : null;

    /// <summary>serde_json's (ryu's) text for a finite f64.</summary>
    public static string FormatFloat(double value)
    {
        if (value == 0)
            return double.IsNegative(value) ? "-0.0" : "0.0";
        // Shortest round-trip digits: try increasing precision.
        string digits = "";
        int exponent = 0;
        for (int precision = 1; precision <= 17; precision++)
        {
            var s = Math.Abs(value).ToString("E" + (precision - 1), CultureInfo.InvariantCulture);
            if (double.Parse(s, CultureInfo.InvariantCulture) == Math.Abs(value))
            {
                var mantissa = s[..s.IndexOf('E')].Replace(".", "");
                digits = mantissa.TrimEnd('0');
                if (digits.Length == 0)
                    digits = "0";
                exponent = int.Parse(s[(s.IndexOf('E') + 1)..], CultureInfo.InvariantCulture);
                break;
            }
        }
        var sb = new StringBuilder();
        if (value < 0)
            sb.Append('-');
        // ryu: kk is the position of the decimal point relative to the digits.
        int length = digits.Length;
        int kk = exponent + 1;
        if (0 < kk && kk <= 16)
        {
            if (length <= kk)
            {
                sb.Append(digits).Append('0', kk - length).Append(".0");
            }
            else
            {
                sb.Append(digits, 0, kk).Append('.').Append(digits, kk, length - kk);
            }
        }
        else if (-5 < kk && kk <= 0)
        {
            sb.Append("0.").Append('0', -kk).Append(digits);
        }
        else
        {
            sb.Append(digits[0]);
            if (length > 1)
                sb.Append('.').Append(digits, 1, length - 1);
            sb.Append('e').Append((kk - 1).ToString(CultureInfo.InvariantCulture));
        }
        return sb.ToString();
    }

    /// <summary>serde_json's <c>Value::from(f64)</c> when the number is integral and small enough
    /// to have been computed as an integer is not relevant here: callers pick Int or Float the way
    /// the Rust code does.</summary>
    public static JsonObject Object(params (string Key, JsonNode? Value)[] fields)
    {
        var o = new JsonObject();
        foreach (var (key, value) in fields)
            o[key] = Detached(value);
        return o;
    }

    // ── equality ─────────────────────────────────────────────────────────────────

    /// <summary>serde_json's <c>PartialEq</c>: integers and floats differ, objects compare as maps.</summary>
    public static bool Equal(JsonNode? a, JsonNode? b)
    {
        if (IsNull(a) || IsNull(b))
            return IsNull(a) && IsNull(b);
        switch (a)
        {
            case JsonObject oa:
                if (b is not JsonObject ob || oa.Count != ob.Count)
                    return false;
                foreach (var (key, value) in oa)
                {
                    if (!ob.TryGetPropertyValue(key, out var other) || !Equal(value, other))
                        return false;
                }
                return true;
            case JsonArray aa:
                if (b is not JsonArray ab || aa.Count != ab.Count)
                    return false;
                for (int i = 0; i < aa.Count; i++)
                {
                    if (!Equal(aa[i], ab[i]))
                        return false;
                }
                return true;
        }
        if (b is JsonObject or JsonArray)
            return false;
        var va = (JsonValue)a!;
        var vb = (JsonValue)b!;
        var ka = va.GetValueKind();
        if (ka != vb.GetValueKind())
            return false;
        switch (ka)
        {
            case JsonValueKind.String:
                return va.GetValue<string>() == vb.GetValue<string>();
            case JsonValueKind.True:
            case JsonValueKind.False:
                return true;
            case JsonValueKind.Number:
                bool ia = IsInteger(a), ib = IsInteger(b);
                if (ia != ib)
                    return false;
                if (ia)
                {
                    if (AsLong(a) is { } la && AsLong(b) is { } lb)
                        return la == lb;
                    return AsUInt(a) == AsUInt(b) && AsUInt(a) is not null;
                }
                return AsDouble(a) == AsDouble(b);
        }
        return false;
    }
}
