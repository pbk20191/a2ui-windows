using System.Globalization;
using System.Text.Json.Nodes;

namespace A2ui.WinUI.Core;

/// <summary>An evaluation error: the protocol error code and a message.</summary>
public sealed record EvalError(string Code, string Message);

/// <summary>
/// Where an expression is evaluated (port of <c>eval.rs::Scope</c>): the data model, the template
/// scope and item index, and the optional recorders and channels. The builder methods return a
/// changed copy.
/// </summary>
public sealed record Scope
{
    public const int MaxDepth = 32;

    public JsonNode? Data { get; init; }
    public string Base { get; init; } = "";
    public int? Index { get; init; }
    public List<string>? Reads { get; init; }
    public List<EvalError>? Errors { get; init; }
    public bool IsActivated { get; init; }
    public AgentCalls? Agent { get; init; }
    public string? Catalog { get; init; }
    public SortedDictionary<string, Catalog>? Catalogs { get; init; }
    public RegexCache? Regexes { get; init; }
    public BlockCell? BlockState { get; init; }
    public ulong? ActionId { get; init; }
    public bool IsFresh { get; init; }

    public Scope(JsonNode? data, string basePath, int? index)
    {
        Data = data;
        Base = basePath;
        Index = index;
    }

    public static Scope Root(JsonNode? data) => new(data, "", null);

    public Scope Recording(List<string> reads) => this with { Reads = reads };
    public Scope Reporting(List<EvalError> errors) => this with { Errors = errors };
    public Scope Activated() => this with { IsActivated = true };
    public Scope Routing(AgentCalls agent, SortedDictionary<string, Catalog> catalogs, string? catalog) =>
        this with { Agent = agent, Catalogs = catalogs, Catalog = catalog };
    public Scope Caching(RegexCache regexes) => this with { Regexes = regexes };

    /// <summary>Calls that name no catalog resolve to <paramref name="id"/> when the surface has it.</summary>
    public Scope InCatalog(string? id) =>
        this with { Catalog = id is not null && Catalogs is not null && Catalogs.ContainsKey(id) ? id : Catalog };

    public Scope Local() => this with { Agent = null };
    public Scope Blocking(BlockCell block) => this with { BlockState = block };
    public Scope Fresh(bool fresh) => this with { IsFresh = fresh };
    public Scope InAction(ulong action) => this with { ActionId = action };

    internal Block TakeBlock()
    {
        if (BlockState is null)
            return Block.None;
        var b = BlockState.Value;
        BlockState.Value = Block.None;
        return b;
    }

    internal void AddBlock(Block block)
    {
        if (BlockState is not null && block > BlockState.Value)
            BlockState.Value = block;
    }

    public void Fail(string code, string message) => Errors?.Add(new EvalError(code, message));

    /// <summary>Reads a (scope-relative) path; records it when recording.</summary>
    public JsonNode? Read(string path)
    {
        var resolved = Pointer.Resolve(Base, path);
        var value = Json.Clone(Pointer.Get(Data, resolved));
        Reads?.Add(resolved);
        return value;
    }
}

/// <summary>Evaluation of dynamic values (port of <c>eval.rs</c>).</summary>
public static class Eval
{
    /// <summary>Evaluates a dynamic value to a plain JSON value (a copy). Unknown functions and errors yield null.</summary>
    public static JsonNode? Evaluate(JsonNode? value, Scope scope) => EvalDepth(value, scope, 0);

    internal static JsonNode? EvalDepth(JsonNode? value, Scope scope, int depth)
    {
        if (depth > Scope.MaxDepth)
            return null;
        if (value is JsonObject map)
        {
            if (Json.AsString(map["@path"]) is { } path)
                return scope.Read(path);
            if (Json.AsString(map["@call"]) is { } name)
            {
                var outer = scope.TakeBlock();
                var args = new JsonObject();
                if (map["args"] is JsonObject a)
                {
                    foreach (var (k, v) in a)
                        args[k] = EvalArg(v, scope, depth + 1);
                }
                var inner = scope.TakeBlock();
                var catalog = Json.AsString(map["catalogId"]);
                var result = inner == Block.None ? Functions.Call(name, args, catalog, scope, depth + 1) : null;
                var after = scope.TakeBlock();
                scope.AddBlock((Block)Math.Max(Math.Max((int)outer, (int)inner), (int)after));
                return result;
            }
        }
        return Json.Clone(value);
    }

    static JsonNode? EvalArg(JsonNode? value, Scope scope, int depth)
    {
        if (value is JsonArray items)
        {
            var list = new JsonArray();
            foreach (var v in items)
                list.Add(EvalDepth(v, scope, depth));
            return list;
        }
        return EvalDepth(value, scope, depth);
    }

    /// <summary>Text shown for a value: null → empty, strings as-is, numbers and booleans as written, else JSON.</summary>
    public static string Display(JsonNode? value)
    {
        if (Json.IsNull(value))
            return "";
        if (Json.AsString(value) is { } s)
            return s;
        if (Json.IsNumber(value))
        {
            if (!Json.IsInteger(value) && Json.AsDouble(value) is { } f && f % 1 == 0 && Math.Abs(f) < 1e15)
                return ((long)f).ToString(CultureInfo.InvariantCulture);
            return Json.Write(value);
        }
        if (Json.AsBool(value) is { } b)
            return b ? "true" : "false";
        return Json.Write(value);
    }

    public static string EvalString(JsonNode? value, Scope scope) => Display(Evaluate(value, scope));
    public static bool EvalBool(JsonNode? value, Scope scope) => Truthy(Evaluate(value, scope));
    public static double? EvalNumber(JsonNode? value, Scope scope) => Number(Evaluate(value, scope));

    /// <summary>A value as a <c>DynamicBoolean</c>.</summary>
    public static bool Truthy(JsonNode? value)
    {
        if (Json.AsBool(value) is { } b)
            return b;
        if (value is JsonObject map)
            return Json.AsBool(map["valid"]) ?? false;
        if (Json.AsString(value) is { } s)
            return s.Equals("true", StringComparison.OrdinalIgnoreCase);
        if (Json.AsDouble(value) is { } d)
            return d != 0;
        return false;
    }

    public static double? Number(JsonNode? value)
    {
        if (Json.IsNumber(value))
            return Json.AsDouble(value);
        if (Json.AsString(value) is { } s)
            return RustF64.Parse(s.Trim());
        return null;
    }

    /// <summary>Resolves every value of an action <c>context</c> object.</summary>
    public static JsonObject EvalObject(JsonObject map, Scope scope)
    {
        var result = new JsonObject();
        foreach (var (k, v) in map)
            result[k] = Evaluate(v, scope);
        return result;
    }

    /// <summary>The message of the first failing <c>@checks</c> rule, or null.</summary>
    public static string? FirstFailedCheck(JsonNode? checks, Scope scope)
    {
        if (checks is not JsonArray rules)
            return null;
        foreach (var rule in rules)
        {
            if (rule is not JsonObject r || !r.TryGetPropertyValue("condition", out var condition))
                continue;
            var block = new BlockCell();
            var result = Evaluate(condition, scope.Blocking(block));
            switch (block.Value)
            {
                case Block.Pending:
                    continue;
                case Block.Failed:
                    return Json.AsString(r["message"]) ?? "Invalid value";
            }
            if (!Truthy(result))
                return Json.AsString(r["message"]) ?? Json.AsString((result as JsonObject)?["message"]) ?? "Invalid value";
        }
        return null;
    }
}

/// <summary>Rust's <c>str::parse::&lt;f64&gt;</c>.</summary>
public static class RustF64
{
    public static double? Parse(string s)
    {
        var t = s;
        var sign = 1.0;
        if (t.StartsWith('+') || t.StartsWith('-'))
        {
            if (t[0] == '-')
                sign = -1;
            t = t[1..];
        }
        if (t.Equals("inf", StringComparison.OrdinalIgnoreCase) || t.Equals("infinity", StringComparison.OrdinalIgnoreCase))
            return sign * double.PositiveInfinity;
        if (t.Equals("nan", StringComparison.OrdinalIgnoreCase))
            return double.NaN;
        // Digits with an optional fraction and exponent; at least one digit in the mantissa.
        int i = 0, digits = 0;
        while (i < t.Length && char.IsAsciiDigit(t[i])) { i++; digits++; }
        if (i < t.Length && t[i] == '.')
        {
            i++;
            while (i < t.Length && char.IsAsciiDigit(t[i])) { i++; digits++; }
        }
        if (digits == 0)
            return null;
        if (i < t.Length && (t[i] == 'e' || t[i] == 'E'))
        {
            i++;
            if (i < t.Length && (t[i] == '+' || t[i] == '-'))
                i++;
            int expDigits = 0;
            while (i < t.Length && char.IsAsciiDigit(t[i])) { i++; expDigits++; }
            if (expDigits == 0)
                return null;
        }
        if (i != t.Length)
            return null;
        return sign * double.Parse(t, NumberStyles.Float, CultureInfo.InvariantCulture);
    }
}
