using System.Text.Json.Nodes;

namespace A2ui.WinUI.Core;

/// <summary>One surface's state (the Rust <c>Surface</c>; named so because <c>A2ui.WinUI.Surface</c> is the API class).</summary>
public sealed class SurfaceState
{
    public string Id { get; }
    public string? CatalogId { get; }
    /// <summary>The catalogs the renderer held when the surface was created.</summary>
    public SortedDictionary<string, Catalog> Catalogs { get; }
    public bool SendDataModel { get; }
    public Dictionary<string, Component> Components { get; } = new();
    public JsonNode? Data;
    public AgentCalls Calls { get; }
    internal readonly RegexCache Regexes = new();

    internal SurfaceState(string id, string? catalogId, SortedDictionary<string, Catalog> catalogs, bool sendDataModel)
    {
        Id = id;
        CatalogId = catalogId;
        Catalogs = catalogs;
        SendDataModel = sendDataModel;
        Data = new JsonObject();
        Calls = new AgentCalls(id);
    }

    public string DefaultCatalog => CatalogId ?? Protocol.BasicCatalogId;

    /// <summary>The scope to evaluate this surface's bindings in, with agent routing.</summary>
    public Scope Scope(string basePath, int? index) =>
        new Scope(Data, basePath, index).Routing(Calls, Catalogs, CatalogId).Caching(Regexes);

    public Component? Component(string id) => Components.GetValueOrDefault(id);

    public Component? Root => Components.GetValueOrDefault("root");
}

/// <summary>What changed, for the UI layer.</summary>
public abstract record Change(string SurfaceId)
{
    public sealed record SurfaceCreated(string Id) : Change(Id);
    public sealed record SurfaceDeleted(string Id) : Change(Id);
    public sealed record SurfaceUpdated(string Id) : Change(Id);
    public sealed record DataUpdated(string Id, string Path) : Change(Id);
    public sealed record Reevaluate(string Id) : Change(Id);
}

/// <summary>UI changes plus renderer→agent envelopes to send.</summary>
public sealed class Outcome
{
    public List<Change> Changes { get; } = new();
    public List<string> Outbound { get; } = new();
}

/// <summary>What a user activation of an <c>action</c> asks the host to do.</summary>
public abstract record ActionEffect
{
    public sealed record Send(List<string> Envelopes) : ActionEffect;
    public sealed record OpenUrl(string Url) : ActionEffect;
    public sealed record Nothing : ActionEffect;
    public static readonly ActionEffect None = new Nothing();
}

/// <summary>Renderer-side state of all surfaces (port of <c>document.rs</c>).</summary>
public sealed class Document
{
    readonly Dictionary<string, SurfaceState> surfaces = new();
    readonly List<string> order = new();
    readonly SortedDictionary<string, Catalog> catalogs;

    /// <summary>Unknown component types, functions and properties are validation errors.</summary>
    public bool Strict { get; set; }

    public Document() : this(Catalog.Basic()) { }

    public Document(Catalog basic)
    {
        catalogs = new SortedDictionary<string, Catalog>(CodePointOrder.Instance) { [basic.Id] = basic };
    }

    /// <summary>Adds a catalog for surfaces created from now on; throws <see cref="ArgumentException"/> when refused.</summary>
    public string AddCatalog(JsonNode json)
    {
        var catalog = Catalog.FromJson(json, null);
        if (catalogs.ContainsKey(catalog.Id))
            throw new ArgumentException($"Catalog '{catalog.Id}' is already registered");
        catalogs[catalog.Id] = catalog;
        return catalog.Id;
    }

    public SortedDictionary<string, Catalog> Catalogs => catalogs;

    /// <summary>The <c>a2uiRendererCapabilities</c> object.</summary>
    public JsonObject Capabilities()
    {
        var inline = catalogs.Values.Where(c => c.Id != Protocol.BasicCatalogId).Select(c => Json.Clone(c.Json)).ToArray();
        var capabilities = new JsonObject { ["supportedCatalogIds"] = new JsonArray(catalogs.Keys.Select(k => (JsonNode?)Json.String(k)).ToArray()) };
        if (inline.Length > 0)
            capabilities["inlineCatalogs"] = new JsonArray(inline);
        return new JsonObject { [Protocol.Version] = capabilities };
    }

    public SurfaceState? Surface(string id) => surfaces.GetValueOrDefault(id);

    public IReadOnlyList<string> SurfaceIds => order;

    /// <summary>Parses and applies one envelope; throws <see cref="ProtocolException"/> for an invalid one.</summary>
    public Outcome ApplyJson(string json) => Apply(Protocol.Parse(json));

    public Outcome Apply(ServerMessage message)
    {
        var output = new Outcome();
        switch (message)
        {
            case CreateSurface m:
            {
                if (surfaces.ContainsKey(m.SurfaceId))
                {
                    output.Outbound.Add(Error("INTEGRITY_ERROR", "surface already exists", m.SurfaceId));
                    return output;
                }
                if (m.CatalogId is { } cat && !catalogs.ContainsKey(cat))
                {
                    output.Outbound.Add(Error("CATALOG_NOT_FOUND", $"unknown catalog {cat}", m.SurfaceId));
                    return output;
                }
                if (DuplicateId(m.Components) is { } dup)
                {
                    output.Outbound.Add(Error("INTEGRITY_ERROR", $"duplicate component id {dup}", m.SurfaceId));
                    return output;
                }
                var surface = new SurfaceState(m.SurfaceId, m.CatalogId, new SortedDictionary<string, Catalog>(catalogs, CodePointOrder.Instance), m.SendDataModel);
                if (m.Components.Count > 0 && Check(surface, m.Components, Strict) is { } e)
                {
                    output.Outbound.Add(e);
                    return output;
                }
                if (m.DataModel is not null)
                    surface.Data = Json.Detached(m.DataModel);
                foreach (var component in m.Components)
                    surface.Components[component.Id] = component;
                order.Add(m.SurfaceId);
                surfaces[m.SurfaceId] = surface;
                output.Changes.Add(new Change.SurfaceCreated(m.SurfaceId));
                break;
            }
            case UpdateComponents m:
                if (surfaces.TryGetValue(m.SurfaceId, out var s1))
                {
                    if (DuplicateId(m.Components) is { } dup)
                        output.Outbound.Add(Error("INTEGRITY_ERROR", $"duplicate component id {dup}", m.SurfaceId));
                    else if (Check(s1, m.Components, Strict) is { } e)
                        output.Outbound.Add(e);
                    else
                    {
                        foreach (var component in m.Components)
                            s1.Components[component.Id] = component;
                        output.Changes.Add(new Change.SurfaceUpdated(m.SurfaceId));
                    }
                }
                else
                {
                    output.Outbound.Add(UnknownSurface(m.SurfaceId));
                }
                break;
            case UpdateDataModel m:
                if (surfaces.TryGetValue(m.SurfaceId, out var s2))
                {
                    var path = m.Path ?? "/";
                    try
                    {
                        if (Pointer.Set(ref s2.Data, path, m.Value))
                            output.Changes.Add(new Change.DataUpdated(m.SurfaceId, path));
                    }
                    catch (DataException e)
                    {
                        output.Outbound.Add(Error("DATA_ERROR", e.Message, m.SurfaceId));
                    }
                }
                else
                {
                    output.Outbound.Add(UnknownSurface(m.SurfaceId));
                }
                break;
            case DeleteSurface m:
                if (surfaces.Remove(m.SurfaceId))
                {
                    order.Remove(m.SurfaceId);
                    output.Changes.Add(new Change.SurfaceDeleted(m.SurfaceId));
                }
                break;
            case CallRendererFunction m:
                output.Outbound.Add(Json.Write(Json.Object(
                    ("version", Json.String(Protocol.Version)),
                    ("rendererFunctionResponse", Json.Object(
                        ("functionCallId", Json.String(m.FunctionCallId)),
                        ("error", Json.Object(
                            ("code", Json.String("INVALID_FUNCTION_CALL")),
                            ("message", Json.String("function is not callable by agents")))))))));
                break;
            case AgentFunctionResponse m:
                AgentResponse(m.Body, output);
                break;
        }
        output.Outbound.AddRange(TakeAgentCalls());
        return output;
    }

    void AgentResponse(JsonNode? body, Outcome output)
    {
        if (Json.AsString((body as JsonObject)?["functionCallId"]) is not { } id)
            return;
        var o = (JsonObject)body!;
        var hasError = o.TryGetPropertyValue("error", out var error);
        var value = hasError ? null : Json.Clone(o["value"]);
        foreach (var surfaceId in order)
        {
            if (!surfaces.TryGetValue(surfaceId, out var surface))
                continue;
            if (surface.Calls.Settle(id, !hasError, value) is not { } settled)
                continue;
            if (hasError)
            {
                var message = Json.AsString((error as JsonObject)?["message"]) ?? "agent function failed";
                output.Outbound.Add(FunctionError("EXPRESSION_ERROR", message, id));
            }
            switch (settled.Kind)
            {
                case AgentCalls.SettledKind.Reactive:
                    output.Changes.Add(new Change.Reevaluate(surfaceId));
                    break;
                case AgentCalls.SettledKind.Action:
                    output.Outbound.AddRange(ContinueAction(surfaceId, settled.Action));
                    break;
            }
            return;
        }
    }

    /// <summary><c>callAgentFunction</c> envelopes queued since the last call, all surfaces.</summary>
    public List<string> TakeAgentCalls()
    {
        var list = new List<string>();
        foreach (var id in order)
        {
            if (surfaces.TryGetValue(id, out var s))
                list.AddRange(s.Calls.TakeOutbound());
        }
        return list;
    }

    public void CancelAgentCalls(string surfaceId)
    {
        if (surfaces.TryGetValue(surfaceId, out var s))
            s.Calls.Cancel();
    }

    /// <summary>Two-way binding: an input wrote <paramref name="value"/> at <paramref name="path"/>.</summary>
    public Outcome Write(string surfaceId, string path, JsonNode? value)
    {
        var output = new Outcome();
        if (surfaces.TryGetValue(surfaceId, out var surface))
        {
            try
            {
                if (Pointer.Set(ref surface.Data, path, value))
                    output.Changes.Add(new Change.DataUpdated(surfaceId, path));
            }
            catch (DataException e)
            {
                output.Outbound.Add(Error("DATA_ERROR", e.Message, surfaceId));
            }
        }
        return output;
    }

    /// <summary>The user activated <paramref name="componentId"/>.</summary>
    public ActionEffect Activate(string surfaceId, string componentId, string basePath, int? index)
    {
        if (!surfaces.TryGetValue(surfaceId, out var surface) || surface.Component(componentId) is not { } component)
            return ActionEffect.None;
        if (component.Has("@checks") && Eval.FirstFailedCheck(component.Prop("@checks"), surface.Scope(basePath, index)) is not null)
            return ActionEffect.None;
        if (!component.Has("action"))
            return ActionEffect.None;
        return RunAction(surfaceId, componentId, basePath, index, component.Prop("action"));
    }

    /// <summary>Runs an <c>action</c> (an <c>event</c> or a <c>functionCall</c>) for a user gesture.</summary>
    public ActionEffect RunAction(string surfaceId, string componentId, string basePath, int? index, JsonNode? action)
    {
        if (!surfaces.TryGetValue(surfaceId, out var surface))
            return ActionEffect.None;
        var output = new List<string>();
        var a = action as JsonObject;
        if (a is not null && a.TryGetPropertyValue("event", out var evt))
        {
            var id = surface.Calls.StartAction(componentId, basePath, index, Json.Clone(evt));
            output = ContinueAction(surfaceId, id);
        }
        else if (a is not null && a.TryGetPropertyValue("functionCall", out var call))
        {
            var errors = new List<EvalError>();
            var scope = surface.Scope(basePath, index).Activated().Reporting(errors);
            if (Json.AsString((call as JsonObject)?["@call"]) == "openUrl")
            {
                var urlNode = ((call as JsonObject)?["args"] as JsonObject)?["url"];
                var url = urlNode is null && !(((call as JsonObject)?["args"] as JsonObject)?.ContainsKey("url") ?? false) ? "" : Eval.EvalString(urlNode, scope);
                if (url.Trim().Length > 0)
                {
                    if (!Functions.UrlAllowed(url))
                        output.Add(Error("EXPRESSION_ERROR", $"Unsupported URL scheme: {url}", surfaceId));
                    else
                        return new ActionEffect.OpenUrl(url);
                }
            }
            else
            {
                _ = Eval.Evaluate(call, scope);
            }
            output.AddRange(ErrorEnvelopes(surfaceId, errors));
        }
        output.AddRange(surface.Calls.TakeOutbound());
        return output.Count == 0 ? ActionEffect.None : new ActionEffect.Send(output);
    }

    List<string> ContinueAction(string surfaceId, ulong action)
    {
        if (!surfaces.TryGetValue(surfaceId, out var surface) || surface.Calls.Action(action) is not { } pending)
            return new();
        var errors = new List<EvalError>();
        var block = new BlockCell();
        var scope = surface.Scope(pending.Base, pending.Index).Activated().InAction(action).Reporting(errors).Blocking(block);
        List<string> Finish(List<string> output, List<EvalError> errs)
        {
            surface.Calls.FinishAction(action);
            output.AddRange(ErrorEnvelopes(surfaceId, errs));
            return output;
        }
        var evt = pending.Event as JsonObject;
        var context = new JsonObject();
        if (evt?["context"] is JsonObject ctx)
        {
            foreach (var (key, raw) in ctx)
            {
                if (IsMalformed(raw))
                    return Finish(new(), [new EvalError("EXPRESSION_ERROR", $"Action event context entry '{key}' is invalid")]);
                var value = Eval.Evaluate(raw, scope);
                switch (block.Value)
                {
                    case Block.Pending: return ErrorEnvelopes(surfaceId, errors);
                    case Block.Failed: return Finish(new(), errors);
                }
                context[key] = value;
            }
        }
        var body = Json.Object(
            ("name", Json.String(Json.AsString(evt?["name"]) ?? "")),
            ("surfaceId", Json.String(surfaceId)),
            ("sourceComponentId", Json.String(pending.ComponentId)),
            ("timestamp", Json.String(NowIso8601())),
            ("context", context));
        if (evt is not null && evt.TryGetPropertyValue("userMessage", out var message))
        {
            var value = Eval.Evaluate(message, scope);
            switch (block.Value)
            {
                case Block.Pending: return ErrorEnvelopes(surfaceId, errors);
                case Block.Failed: return Finish(new(), errors);
            }
            if (Json.AsString(value) is { } text)
                body["userMessage"] = text;
            else if (!Json.IsNull(value))
                return Finish(new(), [new EvalError("INVALID_ACTION", "userMessage must be a string")]);
        }
        if (errors.Count > 0)
            return Finish(new(), errors);
        return Finish([Json.Write(Json.Object(("version", Json.String(Protocol.Version)), ("action", body)))], new());
    }

    public JsonNode? DataModel(string surfaceId) => surfaces.TryGetValue(surfaceId, out var s) ? s.Data : null;

    public bool HasSurface(string surfaceId) => surfaces.ContainsKey(surfaceId);

    /// <summary>The <c>a2uiRendererDataModel</c> object, or null when no surface asked for it.</summary>
    public JsonObject? RendererDataModel()
    {
        var models = new JsonObject();
        foreach (var id in order)
        {
            if (surfaces.TryGetValue(id, out var s) && s.SendDataModel)
                models[s.Id] = Json.Clone(s.Data);
        }
        return models.Count == 0 ? null : Json.Object(("version", Json.String(Protocol.Version)), ("surfaces", models));
    }

    static List<string> ErrorEnvelopes(string surfaceId, List<EvalError> errors) =>
        errors.Select(e => Error(e.Code, e.Message, surfaceId)).ToList();

    static string FunctionError(string code, string message, string functionCallId) =>
        Json.Write(Json.Object(("version", Json.String(Protocol.Version)),
            ("error", Json.Object(("code", Json.String(code)), ("message", Json.String(message)), ("functionCallId", Json.String(functionCallId))))));

    static bool IsMalformed(JsonNode? value) =>
        value is JsonObject map && map.Any(p => p.Key.StartsWith('@') && !p.Key.StartsWith("@@") && p.Key != "@path" && p.Key != "@call");

    static string UnknownSurface(string surfaceId) =>
        Error("INTEGRITY_ERROR", $"Surface not found for message: {surfaceId}", surfaceId);

    static string? Check(SurfaceState surface, List<Component> batch, bool strict)
    {
        var cats = surface.Catalogs;
        var def = surface.DefaultCatalog;
        if (Schema.CheckComponents(batch, cats, def, strict) is { } e)
            return Protocol.PathError(e.Code, e.Message, surface.Id, e.Path);
        var constrained = cats.Values.Any(c => c.Constrained);
        if (!constrained && !strict)
            return null;
        TreeNode Node(Component c, int? sent)
        {
            var cat = Schema.CatalogOf(c, cats, def, out var err);
            return new TreeNode(c.Kind, err is null ? cat : null, Schema.References(c, cats, def), sent);
        }
        var tree = new SortedDictionary<string, TreeNode>(CodePointOrder.Instance);
        foreach (var component in surface.Components.Values)
            tree[component.Id] = Node(component, null);
        for (int i = 0; i < batch.Count; i++)
            tree[batch[i].Id] = Node(batch[i], i);
        if (constrained && Schema.CheckComposition(tree) is { } ce)
            return Protocol.PathError(ce.Code, ce.Message, surface.Id, ce.Path);
        if (strict && Schema.CheckTree(tree) is { } te)
            return Error(te.Code, te.Message, surface.Id);
        return null;
    }

    static string? DuplicateId(List<Component> components)
    {
        var seen = new HashSet<string>();
        foreach (var c in components)
        {
            if (!seen.Add(c.Id))
                return c.Id;
        }
        return null;
    }

    /// <summary>A generic renderer→agent <c>error</c> envelope.</summary>
    public static string Error(string code, string message, string? surfaceId)
    {
        var body = Json.Object(("code", Json.String(code)), ("message", Json.String(message)));
        if (surfaceId is not null)
            body["surfaceId"] = surfaceId;
        return Json.Write(Json.Object(("version", Json.String(Protocol.Version)), ("error", body)));
    }

    /// <summary>Current UTC time as ISO 8601 with milliseconds.</summary>
    public static string NowIso8601() =>
        DateTime.UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss.fff'Z'", System.Globalization.CultureInfo.InvariantCulture);
}
