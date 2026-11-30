using System.Globalization;
using System.Reflection;
using System.Text;
using System.Text.Json.Nodes;

namespace A2ui.WinUI.Core;

/// <summary>A component that failed validation: code, JSON pointer within the message body, reason.</summary>
public sealed record Invalid(string Code, string Path, string Message)
{
    internal static Invalid New(string path, string message) => new("VALIDATION_FAILED", path, message);
}

/// <summary>A problem with the shape of a surface's component tree.</summary>
public sealed record TreeError(string Code, string Message);

/// <summary>Who may call a catalog function (<c>allowedCallers</c>).</summary>
public enum Callers { RendererOnly, AgentOnly, RendererOrAgent }

/// <summary>A catalog function.</summary>
public sealed class FunctionDef
{
    internal int Args;
    public Callers Callers { get; init; }
    public bool RequiresActivation { get; init; }
}

/// <summary>One component of a surface's tree, for the tree and composition checks.</summary>
public sealed class TreeNode(string kind, Catalog? catalog, List<(string Id, string Path)> refs, int? sent)
{
    public string Kind { get; } = kind;
    public Catalog? Catalog { get; } = catalog;
    public List<(string Id, string Path)> Refs { get; } = refs;
    public int? Sent { get; } = sent;
}

/// <summary>
/// One compiled catalog (port of <c>schema.rs</c>): the catalog's JSON Schema compiled into a
/// small type table, used to validate components and function arguments.
/// </summary>
public sealed class Catalog
{
    // ── types ────────────────────────────────────────────────────────────────────
    internal abstract record Ty;
    internal sealed record AnyTy : Ty;
    internal sealed record StringTy(List<string> Values) : Ty;
    internal sealed record NumberTy(bool Integer, double? Minimum) : Ty;
    internal sealed record BooleanTy : Ty;
    internal sealed record ArrayTy(int Items, int MinItems) : Ty;
    internal sealed record ObjectTy(ObjectDef Object) : Ty;
    internal sealed record BindingTy : Ty;
    internal sealed record CallTy : Ty;
    internal sealed record ComponentIdTy : Ty;
    internal sealed record OneOfTy(List<int> Branches) : Ty;

    internal sealed class ObjectDef
    {
        public List<(string Name, int Ty)> Properties = new();
        public List<string> Required = new();
        public int? Additional;
        public bool Closed;
        public List<(string Name, JsonNode? Default)> Defaults = new();

        public int? Property(string name)
        {
            foreach (var (n, t) in Properties)
            {
                if (n == name)
                    return t;
            }
            return Additional;
        }
    }

    sealed class ComponentDef
    {
        public int Ty;
        public List<string>? Parents;
        public List<string>? Children;
    }

    const int AnyId = 0, BindingId = 1, CallId = 2, ComponentIdId = 3;
    const int CatalogDoc = 0, CommonDoc = 1;

    public string Id { get; }
    /// <summary>The catalog document as given.</summary>
    public JsonNode Json { get; }
    internal readonly List<Ty> Types;
    readonly Dictionary<string, ComponentDef> components;
    readonly Dictionary<string, FunctionDef> functions;
    internal readonly int Common;
    internal readonly int IndexArgs;
    internal readonly int DynamicValue;
    /// <summary>Some component has <c>allowedParents</c> or <c>allowedChildren</c>.</summary>
    public bool Constrained { get; }

    Catalog(string id, JsonNode json, List<Ty> types, Dictionary<string, ComponentDef> components, Dictionary<string, FunctionDef> functions,
        int common, int indexArgs, int dynamicValue)
    {
        Id = id;
        Json = json;
        Types = types;
        this.components = components;
        this.functions = functions;
        Common = common;
        IndexArgs = indexArgs;
        DynamicValue = dynamicValue;
        Constrained = components.Values.Any(d => d.Parents is not null || d.Children is not null);
    }

    static string Resource(string name)
    {
        using var stream = typeof(Catalog).Assembly.GetManifestResourceStream(name)!;
        using var reader = new StreamReader(stream, Encoding.UTF8);
        return reader.ReadToEnd();
    }

    static readonly Lazy<string> BasicText = new(() => Resource("A2ui.basic_catalog.json"));
    static readonly Lazy<JsonNode> CommonDocument = new(() => Core.Json.Parse(Resource("A2ui.common_types.json"))!);
    static readonly Lazy<Catalog> BasicCatalog = new(() => FromJson(Core.Json.Parse(BasicText.Value)!, null));

    /// <summary>The basic catalog, compiled once and shared.</summary>
    public static Catalog Basic() => BasicCatalog.Value;

    /// <summary>Loads a catalog document; <paramref name="id"/> overrides its <c>catalogId</c>.
    /// Throws <see cref="ArgumentException"/> with the reason when refused.</summary>
    public static Catalog FromJson(JsonNode json, string? id)
    {
        id ??= Core.Json.AsString((json as JsonObject)?["catalogId"]);
        if (id is null)
            throw new ArgumentException("catalog_id must be provided or exist in catalog schema");
        Lint(json);
        var common = CommonDocument.Value;
        var c = new Compiler([json, common]);
        var componentEntries = json["components"] as JsonObject ?? new JsonObject();
        var functionEntries = json["functions"] as JsonObject ?? new JsonObject();
        List<string> Listed(string union, string prefix, JsonObject entries)
        {
            if (Pointer.Get(json, $"/$defs/{union}/oneOf") is JsonArray branches)
            {
                var list = new List<string>();
                foreach (var b in branches)
                {
                    if (Core.Json.AsString(b?["$ref"]) is { } r && r.StartsWith(prefix, StringComparison.Ordinal))
                        list.Add(r[prefix.Length..]);
                }
                return list;
            }
            return entries.Select(p => p.Key).ToList();
        }
        static List<string>? Strings(JsonNode? value) =>
            value is JsonArray a ? a.Select(Core.Json.AsString).Where(s => s is not null).Select(s => s!).ToList() : null;

        var componentDefs = new Dictionary<string, ComponentDef>();
        foreach (var name in Listed("anyComponent", "#/components/", componentEntries))
        {
            if (!componentEntries.TryGetPropertyValue(name, out var schema) || schema is null)
                continue;
            componentDefs[name] = new ComponentDef
            {
                Ty = c.TyOf(CatalogDoc, schema),
                Parents = Strings(schema["allowedParents"]),
                Children = Strings(schema["allowedChildren"]),
            };
        }
        var functionDefs = new Dictionary<string, FunctionDef>();
        foreach (var name in Listed("anyFunction", "#/functions/", functionEntries))
        {
            if (!functionEntries.TryGetPropertyValue(name, out var schema) || schema is null)
                continue;
            var argsSchema = Pointer.Get(schema, "/properties/args");
            var args = argsSchema is null ? AnyId : c.TyOf(CatalogDoc, argsSchema);
            var callers = Core.Json.AsString(schema["allowedCallers"]) switch
            {
                "agentOnly" => Callers.AgentOnly,
                "rendererOrAgent" => Callers.RendererOrAgent,
                _ => Callers.RendererOnly,
            };
            functionDefs[name] = new FunctionDef { Args = args, Callers = callers, RequiresActivation = Core.Json.AsBool(schema["requiresUserActivation"]) == true };
        }
        var defs = common["$defs"]!;
        var commonTy = c.TyOf(CommonDoc, defs["ComponentCommon"]!);
        var indexArgs = c.TyOf(CommonDoc, defs["IndexSystemFunction"]!["properties"]!["args"]!);
        var dynamicValue = c.TyOf(CommonDoc, defs["DynamicValue"]!);
        while (c.Queue.Count > 0)
        {
            var (ty, doc, schema) = c.Queue[^1];
            c.Queue.RemoveAt(c.Queue.Count - 1);
            c.Compile(ty, doc, schema);
        }
        return new Catalog(id, json, c.Types, componentDefs, functionDefs, commonTy, indexArgs, dynamicValue);
    }

    public FunctionDef? Function(string name) => functions.GetValueOrDefault(name);

    public bool HasComponent(string kind) => components.ContainsKey(kind);

    public (List<string>? Parents, List<string>? Children) Constraints(string kind) =>
        components.TryGetValue(kind, out var def) ? (def.Parents, def.Children) : (null, null);

    internal ObjectDef? ComponentSchema(string kind) =>
        components.TryGetValue(kind, out var def) && Types[def.Ty] is ObjectTy o ? o.Object : null;

    /// <summary>Checks the resolved arguments of <paramref name="function"/> against its schema and
    /// fills in its defaults. Returns the error, or null.</summary>
    public string? CheckArgs(FunctionDef function, JsonNode args)
    {
        var ctx = new Ctx(new SortedDictionary<string, Catalog>(CodePointOrder.Instance), Id, true);
        var stack = new List<Item> { new(this, function.Args, args, "") };
        var refs = new List<(string, string)>();
        while (stack.Count > 0)
        {
            var item = Pop(stack);
            if (Schema.Check(ctx, item, stack, refs) is { } e)
                return $"{e.Message} ({e.Path})";
        }
        var fill = new List<(int Ty, JsonNode? Value)> { (function.Args, args) };
        while (fill.Count > 0)
        {
            var (ty, value) = fill[^1];
            fill.RemoveAt(fill.Count - 1);
            if (Types[ty] is OneOfTy one)
            {
                if (Schema.Select(this, one.Branches, value) is not { } branch)
                    continue;
                ty = branch;
            }
            if (Types[ty] is not ObjectTy obj || value is not JsonObject map)
                continue;
            foreach (var (name, def) in obj.Object.Defaults)
            {
                if (!map.ContainsKey(name))
                    map[name] = Core.Json.Clone(def);
            }
            foreach (var (key, item) in map)
            {
                if (obj.Object.Property(key) is { } t)
                    fill.Add((t, item));
            }
        }
        return null;
    }

    internal static Item Pop(List<Item> stack)
    {
        var item = stack[^1];
        stack.RemoveAt(stack.Count - 1);
        return item;
    }

    static int? RefDoc(string file) => file switch
    {
        "" => CatalogDoc,
        "common_types.json" => CommonDoc,
        _ when file.Contains("://") && file.EndsWith("/common_types.json", StringComparison.Ordinal) => CommonDoc,
        _ => null,
    };

    static void Lint(JsonNode json)
    {
        JsonObject Entries(string key) => json[key] as JsonObject ?? new JsonObject();
        void PropertyNames(JsonNode schema)
        {
            var stack = new Stack<JsonNode?>();
            stack.Push(schema);
            while (stack.Count > 0)
            {
                switch (stack.Pop())
                {
                    case JsonObject map:
                        if (map["properties"] is JsonObject props)
                        {
                            foreach (var (key, _) in props)
                            {
                                if (!Schema.IsIdentifier(key.StartsWith('@') ? key[1..] : key))
                                    throw new ArgumentException($"Invalid UAX #31 property identifier '{key}'");
                            }
                        }
                        foreach (var (_, v) in map)
                            stack.Push(v);
                        break;
                    case JsonArray items:
                        foreach (var v in items)
                            stack.Push(v);
                        break;
                }
            }
        }
        foreach (var (name, schema) in Entries("components"))
        {
            if (!Schema.IsIdentifier(name))
                throw new ArgumentException($"Invalid UAX #31 component identifier '{name}'");
            if (schema is not null)
                PropertyNames(schema);
        }
        foreach (var (name, schema) in Entries("functions"))
        {
            if (!Schema.IsIdentifier(name))
                throw new ArgumentException($"Invalid UAX #31 function identifier '{name}'");
            if (schema is null)
                continue;
            PropertyNames(schema);
            if (schema["parameters"] is JsonObject parameters)
            {
                foreach (var (arg, _) in parameters)
                {
                    if (!Schema.IsIdentifier(arg))
                        throw new ArgumentException($"Invalid UAX #31 argument identifier '{arg}' of function '{name}'");
                }
            }
            var callers = Core.Json.AsString(schema["allowedCallers"]) ?? "rendererOnly";
            if (Core.Json.AsBool(schema["requiresUserActivation"]) == true && callers != "rendererOnly")
                throw new ArgumentException($"Function '{name}': requiresUserActivation needs allowedCallers rendererOnly, not {callers}");
        }
        var all = new Stack<JsonNode?>();
        all.Push(json);
        while (all.Count > 0)
        {
            switch (all.Pop())
            {
                case JsonObject map:
                    if (Core.Json.AsString(map["$ref"]) is { } reference)
                    {
                        var hash = reference.IndexOf('#');
                        var file = hash >= 0 ? reference[..hash] : reference;
                        if (RefDoc(file) is null)
                            throw new ArgumentException($"Unsupported external $ref: {reference}");
                    }
                    foreach (var (_, v) in map)
                        all.Push(v);
                    break;
                case JsonArray items:
                    foreach (var v in items)
                        all.Push(v);
                    break;
            }
        }
    }

    sealed class Compiler(JsonNode[] docs)
    {
        public readonly List<Ty> Types = [new AnyTy(), new BindingTy(), new CallTy(), new ComponentIdTy()];
        readonly Dictionary<string, int> refs = new();
        public readonly List<(int Ty, int Doc, JsonNode Schema)> Queue = new();

        static string? OnlyRef(JsonNode schema)
        {
            if (schema is not JsonObject map || Core.Json.AsString(map["$ref"]) is not { } reference)
                return null;
            return map.All(p => p.Key is "$ref" or "description" or "default" or "title") ? reference : null;
        }

        (int Doc, JsonNode Target, string Key)? Resolve(int doc, string reference)
        {
            var hash = reference.IndexOf('#');
            var file = hash >= 0 ? reference[..hash] : reference;
            var pointer = hash >= 0 ? reference[(hash + 1)..] : "";
            if (file.Length > 0)
            {
                if (RefDoc(file) is not { } d)
                    return null;
                doc = d;
            }
            if (!RustPointerGet(docs[doc], pointer, out var target))
            {
                if (doc == CatalogDoc && pointer.StartsWith("/$defs/", StringComparison.Ordinal))
                {
                    doc = CommonDoc;
                    if (!RustPointerGet(docs[doc], pointer, out target))
                        return null;
                }
                else
                {
                    return null;
                }
            }
            if (target is null)
                return null;
            var name = doc == CatalogDoc ? "catalog.json" : "common_types.json";
            return (doc, target, $"{name}#{pointer}");
        }

        public int TyOf(int doc, JsonNode schema)
        {
            if (OnlyRef(schema) is { } reference)
            {
                if (Resolve(doc, reference) is not { } r)
                    return AnyId;
                if (Special(r.Key) is { } special)
                    return special;
                if (refs.TryGetValue(r.Key, out var id))
                    return id;
                id = Push(r.Doc, r.Target);
                refs[r.Key] = id;
                return id;
            }
            return Push(doc, schema);
        }

        int Push(int doc, JsonNode schema)
        {
            Types.Add(new AnyTy());
            Queue.Add((Types.Count - 1, doc, schema));
            return Types.Count - 1;
        }

        public void Compile(int id, int doc0, JsonNode schema0)
        {
            string? kind = null;
            var values = new List<string>();
            var properties = new List<(string Name, int Doc, JsonNode? Schema)>();
            var required = new List<string>();
            (int Doc, JsonNode Schema)? additional = null;
            bool closed = false, open = false;
            (int Doc, JsonNode Schema)? items = null;
            int minItems = 0;
            double? minimum = null;
            var choices = new List<int>();
            var parts = new List<(int Doc, JsonNode Schema)> { (doc0, schema0) };
            while (parts.Count > 0)
            {
                var (doc, schema) = parts[^1];
                parts.RemoveAt(parts.Count - 1);
                if (schema is not JsonObject map)
                    continue;
                if (Core.Json.AsString(map["$ref"]) is { } reference && Resolve(doc, reference) is { } r)
                {
                    if (Special(r.Key) is { } special)
                        choices.Add(special);
                    else
                        parts.Add((r.Doc, r.Target));
                }
                if (map["allOf"] is JsonArray allOf)
                {
                    foreach (var member in allOf)
                    {
                        if (member is not null)
                            parts.Add((doc, member));
                    }
                }
                foreach (var key in new[] { "oneOf", "anyOf" })
                {
                    if (map[key] is not JsonArray branches)
                        continue;
                    var constraints = branches.All(b => b is JsonObject bo && bo.All(p => p.Key == "required"));
                    if (!constraints && choices.Count == 0)
                        choices = branches.Select(b => TyOf(doc, b!)).ToList();
                }
                if (Core.Json.AsString(map["type"]) is { } t)
                    kind = t;
                if (Core.Json.AsString(map["const"]) is { } c)
                    values = [c];
                if (map["enum"] is JsonArray list)
                    values = list.Select(Core.Json.AsString).Where(s => s is not null).Select(s => s!).ToList();
                if (map["properties"] is JsonObject props)
                {
                    foreach (var (name, sub) in props)
                    {
                        if (!properties.Any(p => p.Name == name))
                            properties.Add((name, doc, sub));
                    }
                }
                if (map["required"] is JsonArray req)
                {
                    foreach (var name in req.Select(Core.Json.AsString))
                    {
                        if (name is not null && !required.Contains(name))
                            required.Add(name);
                    }
                }
                if (map.TryGetPropertyValue("additionalProperties", out var ap))
                {
                    if (Core.Json.AsBool(ap) == false)
                        closed = true;
                    else if (ap is JsonObject)
                        additional = (doc, ap);
                }
                if (Core.Json.AsBool(map["unevaluatedProperties"]) == false)
                    closed = true;
                if (map.ContainsKey("patternProperties"))
                    open = true;
                if (map.TryGetPropertyValue("items", out var it) && it is not null)
                    items = (doc, it);
                if (Core.Json.AsUInt(map["minItems"]) is { } mi)
                    minItems = (int)mi;
                if (Core.Json.AsDouble(map["minimum"]) is { } mn)
                    minimum = mn;
            }
            Ty ty;
            if (choices.Count > 0)
                ty = new OneOfTy(choices);
            else if (values.Count > 0)
                ty = new StringTy(values);
            else
            {
                ty = kind switch
                {
                    "string" => new StringTy([]),
                    "number" => new NumberTy(false, minimum),
                    "integer" => new NumberTy(true, minimum),
                    "boolean" => new BooleanTy(),
                    "array" => new ArrayTy(items is { } i ? TyOf(i.Doc, i.Schema) : AnyId, minItems),
                    "object" or null when properties.Count > 0 || kind is not null => new ObjectTy(new ObjectDef
                    {
                        Defaults = properties.Where(p => p.Schema is JsonObject so && so.ContainsKey("default"))
                            .Select(p => (p.Name, Core.Json.Clone(p.Schema!["default"]))).ToList(),
                        Properties = properties.Select(p => (p.Name, p.Schema is null ? AnyId : TyOf(p.Doc, p.Schema))).ToList(),
                        Required = required,
                        Additional = additional is { } a ? TyOf(a.Doc, a.Schema) : null,
                        Closed = closed && !open,
                    }),
                    _ => new AnyTy(),
                };
            }
            Types[id] = ty;
        }
    }

    /// <summary>serde_json's <c>Value::pointer</c>: "" is the whole value; other pointers must start with '/'.</summary>
    static bool RustPointerGet(JsonNode? root, string pointer, out JsonNode? value)
    {
        value = root;
        if (pointer.Length == 0)
            return true;
        if (pointer[0] != '/')
        {
            value = null;
            return false;
        }
        foreach (var raw in pointer[1..].Split('/'))
        {
            var token = raw.Replace("~1", "/").Replace("~0", "~");
            switch (value)
            {
                case JsonObject o:
                    if (!o.TryGetPropertyValue(token, out value))
                        return false;
                    break;
                case JsonArray a:
                    if (!int.TryParse(token, NumberStyles.None, CultureInfo.InvariantCulture, out var i) || i >= a.Count || (token.Length > 1 && token[0] == '0'))
                        return false;
                    value = a[i];
                    break;
                default:
                    return false;
            }
        }
        return true;
    }

    static int? Special(string key) => key switch
    {
        "common_types.json#/$defs/DataBinding" => BindingId,
        "common_types.json#/$defs/FunctionCall" => CallId,
        "common_types.json#/$defs/ComponentId" => ComponentIdId,
        _ => null,
    };

    internal static int BindingTyId => BindingId;
    internal static int CallTyId => CallId;
}

internal sealed record Item(Catalog Catalog, int Ty, JsonNode? Value, string Path);

internal sealed record Ctx(SortedDictionary<string, Catalog> Catalogs, string Default, bool Strict);

/// <summary>Component validation against catalogs (port of the validating half of <c>schema.rs</c>).</summary>
public static class Schema
{
    /// <summary>Whether <paramref name="id"/> is a UAX #31 identifier (<c>_</c> may start it).</summary>
    public static bool IsIdentifier(string id)
    {
        bool first = true;
        foreach (var rune in id.EnumerateRunes())
        {
            var cat = Rune.GetUnicodeCategory(rune);
            bool start = cat is UnicodeCategory.UppercaseLetter or UnicodeCategory.LowercaseLetter or UnicodeCategory.TitlecaseLetter
                or UnicodeCategory.ModifierLetter or UnicodeCategory.OtherLetter or UnicodeCategory.LetterNumber;
            bool cont = start || cat is UnicodeCategory.NonSpacingMark or UnicodeCategory.SpacingCombiningMark
                or UnicodeCategory.DecimalDigitNumber or UnicodeCategory.ConnectorPunctuation;
            if (first)
            {
                if (!(rune.Value == '_' || start))
                    return false;
                first = false;
            }
            else if (!cont)
            {
                return false;
            }
        }
        return !first;
    }

    /// <summary>The catalog a component resolves to: its <c>@catalogId</c>, else <paramref name="defaultId"/>.</summary>
    public static Catalog CatalogOf(Component component, SortedDictionary<string, Catalog> catalogs, string defaultId, out string? error)
    {
        var id = Json.AsString(component.Prop("@catalogId")) ?? defaultId;
        if (catalogs.TryGetValue(id, out var c))
        {
            error = null;
            return c;
        }
        error = $"Catalog '{id}' is not available on this surface";
        return null!;
    }

    /// <summary>Checks one message's components (in message order); the error names the first failing field.</summary>
    public static Invalid? CheckComponents(IReadOnlyList<Component> components, SortedDictionary<string, Catalog> catalogs, string defaultId, bool strict)
    {
        var ctx = new Ctx(catalogs, defaultId, strict);
        for (int i = 0; i < components.Count; i++)
        {
            if (CheckComponent(ctx, components[i], $"/components/{i}", new List<(string, string)>()) is { } e)
                return e;
        }
        return null;
    }

    /// <summary>The components <paramref name="component"/> refers to, with the pointer of each reference.</summary>
    public static List<(string Id, string Path)> References(Component component, SortedDictionary<string, Catalog> catalogs, string defaultId)
    {
        var refs = new List<(string, string)>();
        CheckComponent(new Ctx(catalogs, defaultId, false), component, "", refs);
        return refs;
    }

    static Invalid? CheckComponent(Ctx ctx, Component component, string basePath, List<(string, string)> refs)
    {
        var catalog = CatalogOf(component, ctx.Catalogs, ctx.Default, out var error);
        if (error is not null)
            return new Invalid("CATALOG_NOT_FOUND", $"{basePath}/@catalogId", error);
        if (!IsIdentifier(component.Id))
            return Invalid.New($"{basePath}/id", $"Component id '{component.Id}' is not a Unicode identifier (UAX #31)");
        Catalog.ObjectDef? schema = null;
        if (catalog.HasComponent(component.Kind))
            schema = catalog.ComponentSchema(component.Kind);
        else if (ctx.Strict)
            return Invalid.New($"{basePath}/component", $"Unknown component type '{component.Kind}' in catalog {catalog.Id}");
        var common = ((Catalog.ObjectTy)catalog.Types[catalog.Common]).Object;
        var stack = new List<Item>();
        foreach (var (name, value) in component.Props)
        {
            var path = $"{basePath}/{Escape(name)}";
            var ty = schema?.Property(name) ?? common.Property(name);
            if (ty is { } t)
                stack.Add(new Item(catalog, t, value, path));
            else if (ctx.Strict)
                return Invalid.New(path, $"Unknown property '{name}' on {component.Kind}");
        }
        foreach (var name in schema?.Required ?? [])
        {
            if (name != "component" && name != "id" && !component.Props.ContainsKey(name))
                return Invalid.New($"{basePath}/{Escape(name)}", $"'{name}' is required on {component.Kind}");
        }
        while (stack.Count > 0)
        {
            if (Check(ctx, Catalog.Pop(stack), stack, refs) is { } e)
                return e;
        }
        return null;
    }

    /// <summary>The components the message sends, in message order.</summary>
    static List<(string Id, TreeNode Node, int Index)> Sent(SortedDictionary<string, TreeNode> tree) =>
        tree.Where(p => p.Value.Sent is not null).Select(p => (p.Key, p.Value, p.Value.Sent!.Value)).OrderBy(t => t.Item3).ToList();

    /// <summary>Parent/child constraints of every link the message makes or changes.</summary>
    public static Invalid? CheckComposition(SortedDictionary<string, TreeNode> tree)
    {
        var parents = new Dictionary<string, List<(string Parent, string Path)>>();
        foreach (var (id, node) in tree)
        {
            foreach (var (child, path) in node.Refs)
            {
                if (!parents.TryGetValue(child, out var list))
                    parents[child] = list = new();
                list.Add((id, path));
            }
        }
        string At(TreeNode node, string path) => $"/components/{node.Sent ?? 0}{path}";
        static string ListOf(List<string> names) => "[" + string.Join(", ", names.Select(n => $"'{n}'")) + "]";
        Invalid? Link((string Id, TreeNode Node)? parent, string path, (string Id, TreeNode Node) child)
        {
            var parentId = parent?.Id ?? "Surface";
            var parentKind = parent?.Node.Kind ?? "Surface";
            var (childId, childNode) = child;
            var allowedParents = childNode.Catalog?.Constraints(childNode.Kind).Parents;
            string? inParent = parent is { } p && p.Node.Sent is not null ? At(p.Node, path) : null;
            if (allowedParents is not null && !allowedParents.Contains(parentKind))
            {
                var message = $"Component '{childId}' ({childNode.Kind}) cannot be placed under parent '{parentId}' ({parentKind}). Allowed parents: {ListOf(allowedParents)}.";
                var at = childNode.Sent is not null ? At(childNode, "") : inParent ?? "";
                return new Invalid("UNALLOWED_PARENT", at, message);
            }
            if (parent is not { } pp)
                return null;
            var allowedChildren = pp.Node.Catalog?.Constraints(pp.Node.Kind).Children;
            if (allowedChildren is not null && !allowedChildren.Contains(childNode.Kind))
            {
                var message = $"Container '{parentId}' ({parentKind}) cannot contain child '{childId}' ({childNode.Kind}). Allowed children: {ListOf(allowedChildren)}.";
                return new Invalid("UNALLOWED_CHILD", inParent ?? At(childNode, ""), message);
            }
            return null;
        }
        foreach (var (id, node, _) in Sent(tree))
        {
            if (id == "root" && Link(null, "", (id, node)) is { } e0)
                return e0;
            if (parents.TryGetValue(id, out var ps))
            {
                foreach (var (parent, path) in ps)
                {
                    if (Link((parent, tree[parent]), path, (id, node)) is { } e1)
                        return e1;
                }
            }
            foreach (var (child, path) in node.Refs)
            {
                if (tree.TryGetValue(child, out var childNode) && childNode.Sent is null
                    && Link((id, node), path, (child, childNode)) is { } e2)
                    return e2;
            }
        }
        return null;
    }

    /// <summary>Strict-mode tree checks: a root, no missing children, no cycles, sent components reachable.</summary>
    public static TreeError? CheckTree(SortedDictionary<string, TreeNode> tree)
    {
        TreeError Integrity(string m) => new("INTEGRITY_ERROR", m);
        if (!tree.ContainsKey("root"))
            return Integrity("Missing root component");
        foreach (var (id, node) in tree)
        {
            foreach (var (r, _) in node.Refs)
            {
                if (!tree.ContainsKey(r))
                    return Integrity($"Component '{id}' references non-existent component '{r}'");
            }
        }
        var state = new Dictionary<string, int>();
        foreach (var start in new[] { "root" }.Concat(tree.Keys))
        {
            if (state.ContainsKey(start))
                continue;
            state[start] = 1;
            var path = new List<(string Id, int Next)> { (start, 0) };
            while (path.Count > 0)
            {
                var (node, next) = path[^1];
                var refs = tree[node].Refs;
                if (next >= refs.Count)
                {
                    state[node] = 2;
                    path.RemoveAt(path.Count - 1);
                    continue;
                }
                var child = refs[next].Id;
                path[^1] = (node, next + 1);
                if (state.TryGetValue(child, out var s))
                {
                    if (s == 1 && child == node)
                        return new TreeError("RECURSION_LIMIT_EXCEEDED", $"Self-reference detected: component '{node}' contains itself");
                    if (s == 1)
                    {
                        var from = path.FindIndex(p => p.Id == child);
                        var cycle = path.Skip(from).Select(p => p.Id).Append(child);
                        return new TreeError("RECURSION_LIMIT_EXCEEDED", $"Circular reference detected: {string.Join(" -> ", cycle)}");
                    }
                }
                else
                {
                    state[child] = 1;
                    path.Add((child, 0));
                }
            }
        }
        var fromRoot = new HashSet<string>();
        var pending = new Stack<string>();
        pending.Push("root");
        while (pending.Count > 0)
        {
            var id = pending.Pop();
            if (fromRoot.Add(id))
            {
                foreach (var (r, _) in tree[id].Refs)
                    pending.Push(r);
            }
        }
        foreach (var (id, _, _) in Sent(tree))
        {
            if (!fromRoot.Contains(id))
                return Integrity($"Component '{id}' is not reachable from 'root'");
        }
        return null;
    }

    internal static Invalid? Check(Ctx ctx, Item item, List<Item> stack, List<(string, string)> refs)
    {
        var (catalog, ty, value, path) = item;
        var strict = ctx.Strict;
        Invalid Mismatch(string p) => Invalid.New(p, $"'{Last(p)}' must be {Describe(catalog, ty)}, not {KindOf(value)}");
        switch (catalog.Types[ty])
        {
            case Catalog.AnyTy:
                break;
            case Catalog.StringTy s:
                if (Json.AsString(value) is not { } str)
                    return Mismatch(path);
                if (s.Values.Count > 0 && !s.Values.Contains(str))
                    return Invalid.New(path, $"'{Last(path)}' must be {Describe(catalog, ty)}, not '{str}'");
                break;
            case Catalog.NumberTy n:
                if (Json.AsDouble(value) is not { } d)
                    return Mismatch(path);
                if (n.Integer && d % 1 != 0)
                    return Mismatch(path);
                if (n.Minimum is { } min && d < min)
                    return Invalid.New(path, $"'{Last(path)}' must be at least {Display(min)}");
                break;
            case Catalog.BooleanTy:
                if (!Json.IsBool(value))
                    return Mismatch(path);
                break;
            case Catalog.ArrayTy a:
                if (value is not JsonArray list)
                    return Mismatch(path);
                if (list.Count < a.MinItems)
                    return Invalid.New(path, $"'{Last(path)}' needs at least {a.MinItems} item(s)");
                for (int i = list.Count - 1; i >= 0; i--)
                    stack.Add(new Item(catalog, a.Items, list[i], $"{path}/{i}"));
                break;
            case Catalog.ObjectTy o:
                if (value is not JsonObject map)
                    return Mismatch(path);
                if (CheckObject(catalog, o.Object, map, path, strict, stack) is { } e)
                    return e;
                break;
            case Catalog.BindingTy:
                if (!(value is JsonObject bm && Json.IsString(bm["@path"])))
                    return Mismatch(path);
                if (strict && bm.Select(p => p.Key).FirstOrDefault(k => k != "@path") is { } key)
                    return Invalid.New($"{path}/{Escape(key)}", $"Unknown property '{key}' in a data binding");
                break;
            case Catalog.CallTy:
            {
                if (value is not JsonObject cm)
                    return Mismatch(path);
                if (Json.AsString(cm["@call"]) is not { } name)
                    return Invalid.New($"{path}/@call", "'@call' must be a function name");
                Catalog? callCatalog;
                if (!cm.TryGetPropertyValue("catalogId", out var cid))
                {
                    callCatalog = ctx.Catalogs.GetValueOrDefault(ctx.Default);
                }
                else if (Json.AsString(cid) is { } id)
                {
                    if (!ctx.Catalogs.TryGetValue(id, out callCatalog))
                        return new Invalid("CATALOG_NOT_FOUND", $"{path}/catalogId", $"Catalog '{id}' of a call to {name} is not available on this surface");
                }
                else
                {
                    return Invalid.New($"{path}/catalogId", "'catalogId' must be a string");
                }
                callCatalog ??= catalog;
                if (strict && cm.Select(p => p.Key).FirstOrDefault(k => k is not ("@call" or "args" or "catalogId")) is { } extra)
                    return Invalid.New($"{path}/{Escape(extra)}", $"Unknown property '{extra}' in a call to {name}");
                var args = cm.TryGetPropertyValue("args", out var av) ? av : new JsonObject();
                var argsPath = $"{path}/args";
                int? argsTy = name == "@index" ? callCatalog.IndexArgs : callCatalog.Function(name)?.Args;
                if (argsTy is { } at)
                {
                    stack.Add(new Item(callCatalog, at, args, argsPath));
                }
                else if (strict)
                {
                    return Invalid.New($"{path}/@call", $"Unknown function '{name}' in catalog {callCatalog.Id}");
                }
                else
                {
                    if (args is not JsonObject ao)
                        return Invalid.New(argsPath, "'args' must be an object");
                    foreach (var (argKey, arg) in ao)
                        stack.Add(new Item(callCatalog, callCatalog.DynamicValue, arg, $"{argsPath}/{Escape(argKey)}"));
                }
                break;
            }
            case Catalog.ComponentIdTy:
                if (Json.AsString(value) is not { } cidv)
                    return Mismatch(path);
                if (!IsIdentifier(cidv))
                    return Invalid.New(path, $"'{cidv}' is not a component id (a Unicode identifier, UAX #31)");
                refs.Add((cidv, path));
                break;
            case Catalog.OneOfTy one:
                if (Select(catalog, one.Branches, value) is not { } branch)
                    return Mismatch(path);
                stack.Add(new Item(catalog, branch, value, path));
                break;
        }
        return null;
    }

    static Invalid? CheckObject(Catalog catalog, Catalog.ObjectDef obj, JsonObject map, string path, bool strict, List<Item> stack)
    {
        if (obj.Required.FirstOrDefault(r => !map.ContainsKey(r)) is { } name)
            return Invalid.New($"{path}/{Escape(name)}", $"'{name}' is required");
        foreach (var (key, item) in map)
        {
            var itemPath = $"{path}/{Escape(key)}";
            if (obj.Property(key) is { } ty)
                stack.Add(new Item(catalog, ty, item, itemPath));
            else if (strict && obj.Closed)
                return Invalid.New(itemPath, $"Unknown property '{key}'");
        }
        return null;
    }

    internal static int? Select(Catalog catalog, List<int> branches, JsonNode? value)
    {
        var flat = new List<int>();
        var pending = new Stack<int>();
        for (int i = branches.Count - 1; i >= 0; i--)
            pending.Push(branches[i]);
        while (pending.Count > 0)
        {
            var b = pending.Pop();
            if (catalog.Types[b] is Catalog.OneOfTy inner)
            {
                for (int i = inner.Branches.Count - 1; i >= 0; i--)
                    pending.Push(inner.Branches[i]);
            }
            else
            {
                flat.Add(b);
            }
        }
        // Rust pushes inner branches reversed onto a Vec and pops from the end: first inner first.
        var obj = value as JsonObject;
        int? wanted = obj is not null && obj.ContainsKey("@path") ? Catalog.BindingTyId
            : obj is not null && obj.ContainsKey("@call") ? Catalog.CallTyId : null;
        if (wanted is { } w && flat.Contains(w))
            return w;
        foreach (var b in flat)
        {
            var ok = catalog.Types[b] switch
            {
                Catalog.AnyTy => true,
                Catalog.StringTy or Catalog.ComponentIdTy => Json.IsString(value),
                Catalog.NumberTy => Json.IsNumber(value),
                Catalog.BooleanTy => Json.IsBool(value),
                Catalog.ArrayTy => value is JsonArray,
                Catalog.ObjectTy o => obj is not null && o.Object.Required.All(r => obj.ContainsKey(r)),
                _ => false,
            };
            if (ok)
                return b;
        }
        return null;
    }

    static string Describe(Catalog catalog, int ty)
    {
        string One(int t) => catalog.Types[t] switch
        {
            Catalog.AnyTy => "any value",
            Catalog.StringTy s => s.Values.Count switch
            {
                0 => "a string",
                1 => $"'{s.Values[0]}'",
                _ => "one of " + string.Join(", ", s.Values),
            },
            Catalog.NumberTy { Integer: true } => "an integer",
            Catalog.NumberTy => "a number",
            Catalog.BooleanTy => "a boolean",
            Catalog.ArrayTy => "a list",
            Catalog.ObjectTy o => o.Object.Required.Count > 0 ? $"an object with '{o.Object.Required[0]}'" : "an object",
            Catalog.BindingTy => "a data binding",
            Catalog.CallTy => "a function call",
            Catalog.ComponentIdTy => "a component id",
            _ => "a value",
        };
        if (catalog.Types[ty] is Catalog.OneOfTy one)
        {
            var parts = new List<string>();
            foreach (var b in one.Branches)
            {
                var d = One(b);
                if (parts.Count == 0 || parts[^1] != d)
                    parts.Add(d);
            }
            return parts.Count > 1 ? string.Join(", ", parts.Take(parts.Count - 1)) + " or " + parts[^1] : string.Concat(parts);
        }
        return One(ty);
    }

    static string KindOf(JsonNode? value) => value switch
    {
        null => "null",
        JsonObject => "an object",
        JsonArray => "a list",
        _ when Json.IsNull(value) => "null",
        _ when Json.IsBool(value) => "a boolean",
        _ when Json.IsNumber(value) => "a number",
        _ => "a string",
    };

    static string Display(double d) => d % 1 == 0 && Math.Abs(d) < 1e16 ? ((long)d).ToString(CultureInfo.InvariantCulture) : d.ToString("R", CultureInfo.InvariantCulture);

    static string Last(string path)
    {
        var i = path.LastIndexOf('/');
        return (i >= 0 ? path[(i + 1)..] : path).Replace("~1", "/").Replace("~0", "~");
    }

    internal static string Escape(string key) => key.Replace("~", "~0").Replace("/", "~1");
}
