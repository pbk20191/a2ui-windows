using System.Text.Json.Nodes;

namespace A2ui.WinUI.Core;

/// <summary>A write the data model refuses (reported to the agent as <c>DATA_ERROR</c>).</summary>
public sealed class DataException(string message) : Exception(message);

/// <summary>
/// JSON Pointer (RFC 6901) access to the data model, plus A2UI path resolution (port of
/// <c>pointer.rs</c>). Empty segments collapse; an array index is a decimal without leading zeros
/// and at most <see cref="MaxIndex"/>; <c>__proto__</c>, <c>constructor</c> and <c>prototype</c>
/// are forbidden; writing through a scalar fails; deleting an array element sets it to null.
/// </summary>
public static class Pointer
{
    /// <summary>The highest array index a path may name.</summary>
    public const int MaxIndex = 10_000;
    static readonly string[] Forbidden = ["__proto__", "constructor", "prototype"];

    /// <summary>Splits a pointer into unescaped reference tokens.</summary>
    public static List<string> Tokens(string pointer)
    {
        var tokens = new List<string>();
        foreach (var t in pointer.Split('/'))
        {
            if (t.Length > 0)
                tokens.Add(t.Replace("~1", "/").Replace("~0", "~"));
        }
        return tokens;
    }

    /// <summary>Joins a binding path with the current scope.</summary>
    public static string Resolve(string scope, string path)
    {
        if (path.StartsWith('/'))
            return path;
        var b = scope.TrimEnd('/');
        if (path.Length == 0 || path == ".")
            return b.Length == 0 ? "/" : b;
        return $"{b}/{path}";
    }

    static bool Numeric(string token) => token.Length > 0 && token.All(c => c is >= '0' and <= '9');

    static int ArrayIndex(string token)
    {
        if (!Numeric(token) || (token.Length > 1 && token[0] == '0'))
            throw new DataException($"non-numeric segment '{token}' for a list");
        if (!int.TryParse(token, out var i) || i > MaxIndex)
            throw new DataException($"list index {token} exceeds the maximum of {MaxIndex}");
        return i;
    }

    static int? TryArrayIndex(string token)
    {
        try { return ArrayIndex(token); }
        catch (DataException) { return null; }
    }

    /// <summary>The value at <paramref name="pointer"/>, or null when there is none. A present JSON
    /// null is returned as a C# null too; use <see cref="Exists"/> to tell them apart.</summary>
    public static JsonNode? Get(JsonNode? root, string pointer) => TryGet(root, pointer, out var v) ? v : null;

    /// <summary>Whether a value (possibly null) is at <paramref name="pointer"/>.</summary>
    public static bool Exists(JsonNode? root, string pointer) => TryGet(root, pointer, out _);

    public static bool TryGet(JsonNode? root, string pointer, out JsonNode? value)
    {
        var current = root;
        foreach (var token in Tokens(pointer))
        {
            if (Forbidden.Contains(token))
            {
                value = null;
                return false;
            }
            switch (current)
            {
                case JsonObject map:
                    if (!map.TryGetPropertyValue(token, out current))
                    {
                        value = null;
                        return false;
                    }
                    break;
                case JsonArray items:
                    if (TryArrayIndex(token) is not { } i || i >= items.Count)
                    {
                        value = null;
                        return false;
                    }
                    current = items[i];
                    break;
                default:
                    value = null;
                    return false;
            }
        }
        value = current;
        return true;
    }

    /// <summary>
    /// Writes <paramref name="value"/> at <paramref name="pointer"/> (A2UI <c>updateDataModel</c>
    /// semantics): missing containers are created, writing null deletes. Returns whether the model
    /// changed; on an error (<see cref="DataException"/>) it is left unchanged.
    /// </summary>
    public static bool Set(ref JsonNode? root, string pointer, JsonNode? value)
    {
        var tokens = Tokens(pointer);
        if (tokens.FirstOrDefault(t => Forbidden.Contains(t)) is { } bad)
            throw new DataException($"Forbidden path segment: {bad}");
        value = Json.Detached(value);
        if (Json.IsNull(value))
            return Remove(ref root, tokens);
        if (tokens.Count == 0)
        {
            var changed = !Json.Equal(root, value);
            root = value;
            return changed;
        }
        CheckWrite(root, tokens, pointer);
        if (Json.IsNull(root))
            root = Container(Numeric(tokens[0]));
        JsonNode current = root!;
        for (int i = 0; i < tokens.Count - 1; i++)
        {
            var token = tokens[i];
            var nextIsIndex = Numeric(tokens[i + 1]);
            switch (current)
            {
                case JsonObject map:
                {
                    map.TryGetPropertyValue(token, out var slot);
                    if (Json.IsNull(slot))
                    {
                        slot = Container(nextIsIndex);
                        map[token] = slot;
                    }
                    current = slot!;
                    break;
                }
                case JsonArray items:
                {
                    var index = ArrayIndex(token);
                    while (items.Count <= index)
                        items.Add(null);
                    if (Json.IsNull(items[index]))
                        items[index] = Container(nextIsIndex);
                    current = items[index]!;
                    break;
                }
                default:
                    throw CannotSet(pointer);
            }
        }
        var last = tokens[^1];
        switch (current)
        {
            case JsonObject map:
            {
                var had = map.TryGetPropertyValue(last, out var old);
                var changed = !had || !Json.Equal(old, value);
                map[last] = value;
                return changed;
            }
            case JsonArray items:
            {
                var index = ArrayIndex(last);
                while (items.Count <= index)
                    items.Add(null);
                var changed = !Json.Equal(items[index], value);
                items[index] = value;
                return changed;
            }
            default:
                throw CannotSet(pointer);
        }
    }

    static void CheckWrite(JsonNode? root, List<string> tokens, string pointer)
    {
        JsonNode? current = root;
        bool present = true;
        foreach (var token in tokens)
        {
            if (!present || Json.IsNull(current))
            {
                if (Numeric(token))
                    ArrayIndex(token);
                present = false;
                current = null;
                continue;
            }
            switch (current)
            {
                case JsonObject map:
                    present = map.TryGetPropertyValue(token, out current);
                    break;
                case JsonArray items:
                    var i = ArrayIndex(token);
                    present = i < items.Count;
                    current = present ? items[i] : null;
                    break;
                default:
                    throw CannotSet(pointer);
            }
        }
    }

    static bool Remove(ref JsonNode? root, List<string> tokens)
    {
        if (tokens.Count == 0)
        {
            var empty = new JsonObject();
            var changed = !Json.Equal(root, empty);
            root = empty;
            return changed;
        }
        var current = root;
        for (int i = 0; i < tokens.Count - 1; i++)
        {
            var token = tokens[i];
            switch (current)
            {
                case JsonObject map:
                    if (!map.TryGetPropertyValue(token, out current))
                        return false;
                    break;
                case JsonArray items:
                    if (TryArrayIndex(token) is not { } index || index >= items.Count)
                        return false;
                    current = items[index];
                    break;
                default:
                    return false;
            }
        }
        var last = tokens[^1];
        switch (current)
        {
            case JsonObject map:
                return map.Remove(last);
            case JsonArray items:
                if (TryArrayIndex(last) is { } index && index < items.Count && !Json.IsNull(items[index]))
                {
                    items[index] = null;
                    return true;
                }
                return false;
            default:
                return false;
        }
    }

    static JsonNode Container(bool array) => array ? new JsonArray() : new JsonObject();

    static DataException CannotSet(string pointer) =>
        new($"Cannot set path {pointer}: a value on the way is not an object or a list");

    /// <summary>True when a change at <paramref name="changed"/> can affect a binding that reads
    /// <paramref name="read"/>: one is a token-wise prefix of the other.</summary>
    public static bool Overlaps(string changed, string read)
    {
        var a = Tokens(changed);
        var b = Tokens(read);
        for (int i = 0; i < Math.Min(a.Count, b.Count); i++)
        {
            if (a[i] != b[i])
                return false;
        }
        return true;
    }
}
