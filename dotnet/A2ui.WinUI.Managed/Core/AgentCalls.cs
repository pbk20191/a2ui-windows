using System.Text;
using System.Text.Json.Nodes;

namespace A2ui.WinUI.Core;

/// <summary>What stops an evaluation from producing its value (ordered: None &lt; Pending &lt; Failed).</summary>
public enum Block { None, Pending, Failed }

/// <summary>Where the block state of one evaluation is kept.</summary>
public sealed class BlockCell
{
    public Block Value { get; set; }
}

/// <summary>An event action waiting for agent calls in its context.</summary>
public sealed class PendingAction(string componentId, string basePath, int? index, JsonNode? evt)
{
    public string ComponentId { get; } = componentId;
    public string Base { get; } = basePath;
    public int? Index { get; } = index;
    public JsonNode? Event { get; } = evt;
    internal readonly Dictionary<string, JsonNode?> Answers = new();
    internal readonly HashSet<string> Asked = new();
}

/// <summary>The agent calls of one surface (port of <c>agent.rs</c>).</summary>
public sealed class AgentCalls(string surfaceId)
{
    const int MaxCache = 512;

    enum EntryKind { Pending, Settled, Failed }
    sealed record Entry(EntryKind Kind, JsonNode? Value = null);

    abstract record Owner;
    sealed record ReactiveOwner(string Key) : Owner;
    sealed record FireOwner : Owner;
    sealed record ActionOwner(ulong Action, string Key) : Owner;

    readonly string surfaceId = surfaceId;
    ulong nextCall;
    ulong nextAction;
    readonly Dictionary<string, Entry> cache = new();
    readonly Dictionary<string, Owner> owners = new();
    readonly Dictionary<ulong, PendingAction> actions = new();
    List<string> outbound = new();

    /// <summary>The <c>callAgentFunction</c> envelopes queued since the last call.</summary>
    public List<string> TakeOutbound()
    {
        var taken = outbound;
        outbound = new();
        return taken;
    }

    void Send(JsonNode callFunction, Owner owner)
    {
        nextCall++;
        var id = $"{surfaceId}:call-{nextCall}";
        outbound.Add(Json.Write(Json.Object(
            ("version", Json.String(Protocol.Version)),
            ("callAgentFunction", Json.Object(
                ("surfaceId", Json.String(surfaceId)),
                ("functionCallId", Json.String(id)),
                ("callFunction", callFunction))))));
        owners[id] = owner;
    }

    internal JsonNode? Reactive(JsonNode callFunction, bool fresh, ref Block block)
    {
        var key = Canonical(callFunction);
        cache.TryGetValue(key, out var entry);
        switch (entry?.Kind)
        {
            case EntryKind.Settled:
                return Json.Clone(entry.Value);
            case EntryKind.Pending:
                block = Block.Pending;
                break;
            case EntryKind.Failed when !fresh:
                block = Block.Failed;
                break;
            default:
                if (cache.Count >= MaxCache)
                {
                    foreach (var k in cache.Where(e => e.Value.Kind != EntryKind.Pending).Select(e => e.Key).ToList())
                        cache.Remove(k);
                }
                cache[key] = new Entry(EntryKind.Pending);
                Send(callFunction, new ReactiveOwner(key));
                block = Block.Pending;
                break;
        }
        return null;
    }

    internal void Fire(JsonNode callFunction) => Send(callFunction, new FireOwner());

    internal JsonNode? ForAction(ulong action, JsonNode callFunction, ref Block block)
    {
        var key = Canonical(callFunction);
        if (!actions.TryGetValue(action, out var pending))
            return null;
        if (pending.Answers.TryGetValue(key, out var answer))
            return Json.Clone(answer);
        if (pending.Asked.Contains(key))
        {
            block = Block.Pending;
        }
        else
        {
            pending.Asked.Add(key);
            Send(callFunction, new ActionOwner(action, key));
            block = Block.Pending;
        }
        return null;
    }

    public ulong StartAction(string componentId, string basePath, int? index, JsonNode? evt)
    {
        nextAction++;
        actions[nextAction] = new PendingAction(componentId, basePath, index, evt);
        return nextAction;
    }

    public PendingAction? Action(ulong id) => actions.GetValueOrDefault(id);

    public void FinishAction(ulong id) => actions.Remove(id);

    internal enum SettledKind { Reactive, Fire, Action }

    /// <summary>Applies an <c>agentFunctionResponse</c> if <paramref name="callId"/> is one of this surface's calls;
    /// <paramref name="ok"/> false means the agent reported an error.</summary>
    internal (SettledKind Kind, ulong Action)? Settle(string callId, bool ok, JsonNode? value)
    {
        if (!owners.Remove(callId, out var owner))
            return null;
        switch (owner)
        {
            case ReactiveOwner r:
                if (cache.ContainsKey(r.Key))
                    cache[r.Key] = ok ? new Entry(EntryKind.Settled, Json.Detached(value)) : new Entry(EntryKind.Failed);
                return (SettledKind.Reactive, 0);
            case ActionOwner a:
                if (ok)
                {
                    if (actions.TryGetValue(a.Action, out var pending))
                        pending.Answers[a.Key] = Json.Detached(value);
                    return (SettledKind.Action, a.Action);
                }
                actions.Remove(a.Action);
                return (SettledKind.Fire, 0);
            default:
                return (SettledKind.Fire, 0);
        }
    }

    /// <summary>Drops the pending calls (no error is reported). Settled answers stay.</summary>
    public void Cancel()
    {
        foreach (var k in cache.Where(e => e.Value.Kind == EntryKind.Pending).Select(e => e.Key).ToList())
            cache.Remove(k);
        owners.Clear();
        actions.Clear();
    }

    /// <summary>The <c>callFunction</c> object sent to the agent.</summary>
    internal static JsonObject CallFunction(string name, string catalog, JsonObject args) =>
        Json.Object(("@call", Json.String(name)), ("catalogId", Json.String(catalog)), ("args", args));

    /// <summary>JSON with object keys sorted at every level.</summary>
    public static string Canonical(JsonNode? value)
    {
        var sb = new StringBuilder();
        var stack = new Stack<object?>();
        stack.Push(new NodeItem(value));
        while (stack.Count > 0)
        {
            switch (stack.Pop())
            {
                case string text:
                    sb.Append(text);
                    break;
                case NodeItem { Node: JsonObject map }:
                {
                    var keys = map.Select(p => p.Key).OrderBy(k => k, CodePointOrder.Instance).ToList();
                    stack.Push("}");
                    for (int i = keys.Count - 1; i >= 0; i--)
                    {
                        stack.Push(new NodeItem(map[keys[i]]));
                        stack.Push((i == 0 ? "" : ",") + Json.Write(Json.String(keys[i])) + ":");
                    }
                    sb.Append('{');
                    break;
                }
                case NodeItem { Node: JsonArray items }:
                    stack.Push("]");
                    for (int i = items.Count - 1; i >= 0; i--)
                    {
                        stack.Push(new NodeItem(items[i]));
                        if (i > 0)
                            stack.Push(",");
                    }
                    sb.Append('[');
                    break;
                case NodeItem other:
                    sb.Append(Json.Write(other.Node));
                    break;
            }
        }
        return sb.ToString();
    }

    sealed record NodeItem(JsonNode? Node);
}
