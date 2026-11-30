using System.Text.Json.Nodes;

namespace A2ui.WinUI.Core;

/// <summary>One component of the flat adjacency list; catalog properties stay as JSON.</summary>
public sealed class Component(string id, string kind, JsonObject props)
{
    public string Id { get; } = id;
    /// <summary>The component's type (<c>component</c>).</summary>
    public string Kind { get; } = kind;
    public JsonObject Props { get; } = props;
    public JsonNode? Prop(string name) => Props.TryGetPropertyValue(name, out var v) ? v : null;
    public bool Has(string name) => Props.ContainsKey(name);

    /// <summary>Equality as serde_json's derived <c>PartialEq</c>.</summary>
    public bool SameAs(Component other) => Id == other.Id && Kind == other.Kind && Json.Equal(Props, other.Props);
}

/// <summary>An A2UI v1.0 agent→renderer message.</summary>
public abstract record ServerMessage;
public sealed record CreateSurface(string SurfaceId, string? CatalogId, bool SendDataModel, List<Component> Components, JsonNode? DataModel) : ServerMessage;
public sealed record UpdateComponents(string SurfaceId, List<Component> Components) : ServerMessage;
public sealed record UpdateDataModel(string SurfaceId, string? Path, JsonNode? Value) : ServerMessage;
public sealed record DeleteSurface(string SurfaceId) : ServerMessage;
public sealed record CallRendererFunction(string FunctionCallId, string? SurfaceId, JsonObject CallFunction) : ServerMessage;
/// <summary>Response to a <c>callAgentFunction</c>.</summary>
public sealed record AgentFunctionResponse(JsonNode? Body) : ServerMessage;

/// <summary>A message the renderer cannot accept, with the <c>error</c> envelope that reports it.</summary>
public sealed class ProtocolException(string message, string envelope) : Exception(message)
{
    public string Envelope { get; } = envelope;

    internal static ProtocolException Validation(string message, string surfaceId, string path) =>
        new(message, Protocol.ValidationError(message, surfaceId, path));

    internal static ProtocolException FunctionCall(string message, string functionCallId) =>
        new(message, Json.Write(Json.Object(
            ("version", Json.String(Protocol.Version)),
            ("error", Json.Object(
                ("code", Json.String("INVALID_FUNCTION_CALL")),
                ("functionCallId", Json.String(functionCallId)),
                ("message", Json.String(message)))))));
}

/// <summary>Port of <c>protocol.rs</c>.</summary>
public static class Protocol
{
    public const string Version = "1.0";
    public const string BasicCatalogId = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

    /// <summary>The surface a renderer→agent message concerns.</summary>
    public static string? OutboundSurfaceId(string json)
    {
        if (!Json.TryParse(json, out var value) || value is not JsonObject o)
            return null;
        foreach (var (_, v) in o)
        {
            if (v is JsonObject body && Json.AsString(body["surfaceId"]) is { } id)
                return id;
        }
        return null;
    }

    public static string ValidationError(string message, string surfaceId, string path) =>
        PathError("VALIDATION_FAILED", message, surfaceId, path);

    public static string PathError(string code, string message, string surfaceId, string path) =>
        Json.Write(Json.Object(
            ("version", Json.String(Version)),
            ("error", Json.Object(
                ("code", Json.String(code)),
                ("surfaceId", Json.String(surfaceId)),
                ("path", Json.String(path)),
                ("message", Json.String(message))))));

    /// <summary>Parses one envelope: a JSON object with <c>version</c> and exactly one message key.</summary>
    public static ServerMessage Parse(string json)
    {
        JsonNode? value;
        try
        {
            value = Json.Parse(json);
        }
        catch (Exception e) when (e is not ProtocolException)
        {
            // Json.Parse reports any malformed input as JsonException; anything else is answered too.
            throw ProtocolException.Validation($"invalid JSON: {e.Message}", "", "/");
        }
        return FromValue(value);
    }

    public static ServerMessage FromValue(JsonNode? value)
    {
        if (value is not JsonObject map)
            throw ProtocolException.Validation("message must be a JSON object", "", "/");
        map.TryGetPropertyValue("version", out var version);
        var hasVersion = map.ContainsKey("version");
        var keys = map.Select(p => p.Key).Where(k => k != "version").ToList();
        if (keys.Count != 1)
            throw ProtocolException.Validation("message must contain exactly one message key", "", "/");
        var key = keys[0];
        var body = map[key];
        var surfaceId = (body as JsonObject) is { } bo ? Json.AsString(bo["surfaceId"]) ?? "" : "";
        if (!hasVersion)
            throw ProtocolException.Validation("missing version", surfaceId, "/version");
        if (Json.AsString(version) != Version)
            throw ProtocolException.Validation($"unsupported version {Json.Write(version)}", surfaceId, "/version");

        switch (key)
        {
            case "createSurface":
                return Typed(key, surfaceId, body, b => new CreateSurface(
                    ReqString(b, "surfaceId"),
                    OptString(b, "catalogId"),
                    OptBool(b, "sendDataModel"),
                    OptComponents(b),
                    Json.IsNull(b["dataModel"]) ? null : Json.Detached(b["dataModel"])));
            case "updateComponents":
                return Typed(key, surfaceId, body, b => new UpdateComponents(ReqString(b, "surfaceId"), ReqComponents(b)));
            case "updateDataModel":
            {
                if (body is not JsonObject fields)
                    throw ProtocolException.Validation("updateDataModel must be an object", surfaceId, "/");
                if (!fields.ContainsKey("value"))
                    throw ProtocolException.Validation("updateDataModel requires value", surfaceId, "/value");
                if (fields.ContainsKey("path") && !(Json.AsString(fields["path"]) is { } p && IsJsonPointer(p)))
                    throw ProtocolException.Validation("path is not a JSON pointer", surfaceId, "/path");
                return Typed(key, surfaceId, body, b => new UpdateDataModel(
                    ReqString(b, "surfaceId"), OptString(b, "path"), Json.Detached(b["value"])));
            }
            case "deleteSurface":
                return Typed(key, surfaceId, body, b => new DeleteSurface(ReqString(b, "surfaceId")));
            case "callRendererFunction":
                return CallRendererFunction(body);
            case "agentFunctionResponse":
                return new AgentFunctionResponse(Json.Detached(body));
            default:
                throw ProtocolException.Validation($"unknown message {key}", surfaceId, "/" + key);
        }
    }

    /// <summary>A body field that is missing or has the wrong type (serde's errors: "missing field"
    /// names the field, a type error reports at the body root).</summary>
    sealed class FieldError(string message, string? missingField) : Exception(message)
    {
        public string? MissingField { get; } = missingField;
    }

    static T Typed<T>(string key, string surfaceId, JsonNode? body, Func<JsonObject, T> parse)
    {
        try
        {
            if (body is not JsonObject b)
                throw new FieldError($"invalid type: expected struct", null);
            return parse(b);
        }
        catch (FieldError e)
        {
            var path = e.MissingField is { } f ? "/" + f : "/";
            throw ProtocolException.Validation($"invalid {key}: {e.Message}", surfaceId, path);
        }
    }

    static string ReqString(JsonObject b, string name)
    {
        if (!b.TryGetPropertyValue(name, out var v))
            throw new FieldError($"missing field `{name}`", name);
        return Json.AsString(v) ?? throw new FieldError($"invalid type for `{name}`: expected a string", null);
    }

    static string? OptString(JsonObject b, string name)
    {
        if (!b.TryGetPropertyValue(name, out var v) || Json.IsNull(v))
            return null;
        return Json.AsString(v) ?? throw new FieldError($"invalid type for `{name}`: expected a string", null);
    }

    static bool OptBool(JsonObject b, string name)
    {
        if (!b.TryGetPropertyValue(name, out var v))
            return false;
        return Json.AsBool(v) ?? throw new FieldError($"invalid type for `{name}`: expected a boolean", null);
    }

    static List<Component> OptComponents(JsonObject b) =>
        b.ContainsKey("components") ? ParseComponents(b["components"]) : [];

    static List<Component> ReqComponents(JsonObject b)
    {
        if (!b.ContainsKey("components"))
            throw new FieldError("missing field `components`", "components");
        return ParseComponents(b["components"]);
    }

    static List<Component> ParseComponents(JsonNode? node)
    {
        if (node is not JsonArray items)
            throw new FieldError("invalid type for `components`: expected a sequence", null);
        var list = new List<Component>(items.Count);
        foreach (var item in items)
            list.Add(ParseComponent(item));
        return list;
    }

    /// <summary>A component object: <c>id</c> and <c>component</c> strings, the rest its properties.</summary>
    public static Component ParseComponent(JsonNode? item)
    {
        if (item is not JsonObject o)
            throw new FieldError("invalid type: expected struct Component", null);
        var id = ReqString(o, "id");
        var kind = ReqString(o, "component");
        var props = new JsonObject();
        foreach (var (k, v) in o)
        {
            if (k != "id" && k != "component")
                props[k] = Json.Clone(v);
        }
        return new Component(id, kind, props);
    }

    /// <summary>Like <see cref="ParseComponent"/>, or null when the object is not a component.</summary>
    public static Component? TryParseComponent(JsonNode? item)
    {
        try { return ParseComponent(item); }
        catch (FieldError) { return null; }
    }

    static bool IsJsonPointer(string path)
    {
        if (!(path.Length == 0 || path[0] == '/'))
            return false;
        var parts = path.Split('~');
        for (int i = 1; i < parts.Length; i++)
        {
            if (!(parts[i].StartsWith('0') || parts[i].StartsWith('1')))
                return false;
        }
        return true;
    }

    static ServerMessage CallRendererFunction(JsonNode? body)
    {
        var o = body as JsonObject;
        var surfaceId = Json.AsString(o?["surfaceId"]) ?? "";
        if (Json.AsString(o?["functionCallId"]) is not { } id)
            throw ProtocolException.Validation("callRendererFunction requires functionCallId", surfaceId, "/functionCallId");
        if (o!["callFunction"] is not JsonObject call)
            throw ProtocolException.FunctionCall("callRendererFunction requires a callFunction object", id);
        if (!Json.IsString(call["@call"]))
            throw ProtocolException.FunctionCall("callFunction requires @call", id);
        if (!Json.IsString(call["catalogId"]))
            throw ProtocolException.FunctionCall("callFunction requires catalogId", id);
        if (call.ContainsKey("args") && call["args"] is not JsonObject)
            throw ProtocolException.FunctionCall("callFunction args must be an object", id);
        return new CallRendererFunction(id, Json.AsString(o["surfaceId"]), (JsonObject)call.DeepClone());
    }
}
