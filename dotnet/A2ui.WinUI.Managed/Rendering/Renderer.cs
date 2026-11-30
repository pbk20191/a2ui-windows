using System.Runtime.InteropServices;
using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Windows.Foundation;

namespace A2ui.WinUI;

/// <summary>Renders A2UI surfaces. Create on the host's UI thread.</summary>
public sealed class Renderer : IDisposable
{
    const int RPC_E_WRONG_THREAD = unchecked((int)0x8001010E);

    internal readonly DispatcherQueue Queue;
    readonly int thread = Environment.CurrentManagedThreadId;
    internal RendererState? State;
    readonly Queue<Func<RendererState, List<Pending>>> waiting = new();
    bool busy;
    volatile string capabilities;

    public Renderer()
    {
        Queue = ThreadPreparation.EnsureThread();
        State = new RendererState(this);
        capabilities = Json.Write(State.Document.Capabilities());
    }

    /// <summary>The <c>a2uiRendererCapabilities</c> object (JSON).</summary>
    public string Capabilities => capabilities;

    /// <summary>Strict validation (off by default).</summary>
    public bool Strict
    {
        get => OnUiThread(s => s.Document.Strict);
        set => OnUiThread(s => s.Document.Strict = value);
    }

    /// <summary>Adds a catalog for surfaces created from now on. Throws <see cref="ArgumentException"/>
    /// when it is not a valid catalog or its id is taken.</summary>
    public void AddCatalog(string json)
    {
        if (!Json.TryParse(json, out var node))
            throw new ArgumentException("catalog is not JSON");
        capabilities = OnUiThread(s =>
        {
            s.Document.AddCatalog(node!);
            return Json.Write(s.Document.Capabilities());
        });
    }

    /// <summary>Processes one agent→renderer message; any thread. A malformed message is answered
    /// to the agent (a <c>ClientMessage</c> with an <c>error</c>), not thrown.</summary>
    public void ProcessMessage(string json)
    {
        ServerMessage? message = null;
        string? envelope = null;
        try
        {
            message = Protocol.Parse(json);
        }
        catch (ProtocolException e)
        {
            envelope = e.Envelope;
        }
        List<Pending> Apply(RendererState state) => message is not null ? state.Apply(message) : [new Pending.Client(envelope!)];
        if (Queue.HasThreadAccess)
            DispatchHost(Apply);
        else
            Queue.TryEnqueue(() => DispatchHost(Apply));
    }

    /// <summary>The data model of a surface (JSON). Throws <see cref="ArgumentException"/> for an unknown surface.</summary>
    public string GetDataModel(string surfaceId)
    {
        var model = With(s => s.Document.HasSurface(surfaceId) ? Json.Write(s.Document.DataModel(surfaceId)) : null);
        return model ?? throw new ArgumentException("unknown surface");
    }

    /// <summary>The surface with this id. Throws <see cref="ArgumentException"/> for an unknown surface.</summary>
    public Surface GetSurface(string surfaceId)
    {
        if (With(s => s.Views.ContainsKey(surfaceId)))
            return new Surface(this, surfaceId);
        throw new ArgumentException("unknown surface");
    }

    public event TypedEventHandler<Renderer, Surface>? SurfaceCreated;
    public event TypedEventHandler<Renderer, Surface>? SurfaceDeleted;
    public event TypedEventHandler<Renderer, ClientMessageEventArgs>? ClientMessage;
    /// <summary>A component the renderer does not draw appeared or changed: the host makes or updates its element.</summary>
    public event TypedEventHandler<Renderer, ComponentRequestedEventArgs>? ComponentRequested;

    /// <summary>Closes the renderer (<c>IClosable.Close</c>): its surfaces empty and its events are cleared.</summary>
    public void Dispose()
    {
        if (!Here)
            throw new COMException("close the renderer on its UI thread", RPC_E_WRONG_THREAD);
        waiting.Clear();
        if (!busy && State is { } state)
        {
            State = null;
            foreach (var view in state.Views.Values)
                view.Close();
        }
        SurfaceCreated = null;
        SurfaceDeleted = null;
        ClientMessage = null;
        ComponentRequested = null;
    }

    // ── state access ─────────────────────────────────────────────────────────────

    internal bool Here => Environment.CurrentManagedThreadId == thread;
    internal bool IsOpen => State is not null;

    T OnUiThread<T>(Func<RendererState, T> f)
    {
        if (!Here)
            throw new COMException("call the renderer on its UI thread", RPC_E_WRONG_THREAD);
        if (busy)
            throw new InvalidOperationException("the renderer is busy: call it after its event handlers return");
        if (State is null)
            throw new ObjectDisposedException(nameof(Renderer), "the renderer is closed");
        return With(f)!;
    }

    void OnUiThread(Action<RendererState> f) => OnUiThread(s => { f(s); return 0; });

    /// <summary><paramref name="f"/> on the state unless it is busy, closed or not on this thread (default then).</summary>
    internal T? With<T>(Func<RendererState, T> f)
    {
        if (!Here || busy || State is not { } state)
            return default;
        T result;
        busy = true;
        try { result = f(state); }
        finally { busy = false; }
        Drain();
        return result;
    }

    /// <summary>Runs <paramref name="f"/> and raises what it produced; ignored while busy (a control echoing a value).</summary>
    internal void Dispatch(Func<RendererState, List<Pending>> f)
    {
        if (!Here)
            return;
        Run(f);
        Drain();
    }

    /// <summary>A call the host made: waits while the state is busy, and runs in order.</summary>
    internal void DispatchHost(Func<RendererState, List<Pending>> f)
    {
        if (!Here)
            return;
        if (!busy && waiting.Count == 0)
        {
            Dispatch(f);
            return;
        }
        waiting.Enqueue(f);
        Drain();
    }

    /// <summary>Runs <paramref name="f"/> inside layout: raises what it produced, returns its value; default while busy.</summary>
    internal T? Produce<T>(Func<RendererState, (T Value, List<Pending> Pending)> f)
    {
        T? value = default;
        Run(s =>
        {
            var (v, pending) = f(s);
            value = v;
            return pending;
        });
        return value;
    }

    void Run(Func<RendererState, List<Pending>> f)
    {
        if (busy || State is not { } state)
            return;
        List<Pending> pending;
        string dataModel;
        busy = true;
        try
        {
            pending = f(state);
            dataModel = pending.Any(p => p is Pending.Client)
                ? (state.Document.RendererDataModel() is { } m ? Json.Write(m) : "")
                : "";
        }
        finally
        {
            busy = false;
        }
        if (pending.Count > 0)
            Raise(pending, dataModel);
    }

    void Drain()
    {
        while (!busy && waiting.Count > 0)
            Run(waiting.Dequeue());
    }

    /// <summary>Raises what a run produced. A host handler that throws is ignored, as with the Rust
    /// package: there the projection's handler fails with an HRESULT the renderer does not act on,
    /// so the other events of the run are raised and nothing leaves ProcessMessage. (As there, a
    /// throwing handler ends that event's invocation list.)</summary>
    void Raise(List<Pending> pending, string dataModel)
    {
        static void Safely(Action raise)
        {
            try { raise(); }
            catch (Exception) { }
        }
        foreach (var item in pending)
        {
            switch (item)
            {
                case Pending.SurfaceCreatedP created:
                {
                    var surface = new Surface(this, created.Id);
                    Safely(() => SurfaceCreated?.Invoke(this, surface));
                    // A host that showed the surface keeps its renderer alive from now on.
                    With(s => { s.Views.GetValueOrDefault(created.Id)?.HoldIfShown(); return 0; });
                    break;
                }
                case Pending.SurfaceDeletedP deleted:
                    Safely(() => SurfaceDeleted?.Invoke(this, new Surface(this, deleted.Id)));
                    break;
                case Pending.Client client:
                {
                    var surfaceId = Protocol.OutboundSurfaceId(client.Json) ?? "";
                    var args = new ClientMessageEventArgs(client.Json, surfaceId, dataModel);
                    Safely(() => ClientMessage?.Invoke(this, args));
                    break;
                }
                case Pending.OpenUrl open when Functions.UrlAllowed(open.Url):
                    if (Uri.TryCreate(open.Url, UriKind.Absolute, out var uri))
                        _ = Windows.System.Launcher.LaunchUriAsync(uri);
                    break;
                case Pending.Component component:
                {
                    var args = new ComponentRequestedEventArgs(component.Request);
                    Safely(() => ComponentRequested?.Invoke(this, args));
                    break;
                }
            }
        }
    }

    /// <summary>Raises events postponed during layout once the layout at hand is done.</summary>
    internal void RaiseLater() => Queue.TryEnqueue(() => Dispatch(s =>
    {
        var postponed = s.Postponed;
        s.Postponed = new();
        return postponed;
    }));
}

/// <summary>What one run produced, for the renderer to raise.</summary>
internal abstract record Pending
{
    public sealed record SurfaceCreatedP(string Id) : Pending;
    public sealed record SurfaceDeletedP(string Id) : Pending;
    public sealed record Client(string Json) : Pending;
    public sealed record OpenUrl(string Url) : Pending;
    public sealed record Component(ComponentRequest Request) : Pending;
}

/// <summary>Identifies the component instance an event came from. Element handlers hold it, so it
/// holds the renderer weakly: elements kept by the host do not keep a renderer it dropped alive.</summary>
internal sealed record Target(WeakReference<Renderer> Owner, string Surface, string Key, string Component, string Base, int? Index)
{
    public void Dispatch(Func<RendererState, List<Pending>> f)
    {
        if (Owner.TryGetTarget(out var r))
            r.Dispatch(f);
    }

    public void DispatchHost(Func<RendererState, List<Pending>> f)
    {
        if (Owner.TryGetTarget(out var r))
            r.DispatchHost(f);
    }
}

/// <summary>A renderer's state, used only on its UI thread (port of <c>state.rs::RendererState</c>).</summary>
internal sealed class RendererState(Renderer renderer)
{
    public readonly Document Document = new();
    public readonly Dictionary<string, SurfaceViewState> Views = new();
    public readonly Renderer Renderer = renderer;
    /// <summary>Events of work done inside XAML's layout, raised once the layout is done.</summary>
    public List<Pending> Postponed = new();

    /// <summary>Applies one message. An exception (a bug, or input the core missed) is reported to
    /// the agent as <c>RENDER_ERROR</c> instead of leaving a dispatcher callback and ending the app.</summary>
    public List<Pending> Apply(ServerMessage message)
    {
        try
        {
            return Handle(Document.Apply(message));
        }
        catch (Exception e)
        {
            var surfaceId = message switch
            {
                CreateSurface m => m.SurfaceId,
                UpdateComponents m => m.SurfaceId,
                UpdateDataModel m => m.SurfaceId,
                DeleteSurface m => m.SurfaceId,
                _ => null,
            };
            return [new Pending.Client(Document.Error("RENDER_ERROR", e.Message, surfaceId))];
        }
    }

    List<Pending> Handle(Outcome outcome)
    {
        var pending = new List<Pending>();
        foreach (var change in outcome.Changes)
        {
            switch (change)
            {
                case Change.SurfaceCreated(var id):
                    try
                    {
                        Views[id] = new SurfaceViewState(Renderer, id);
                    }
                    catch (Exception e)
                    {
                        pending.Add(new Pending.Client(Document.Error("RENDER_ERROR", e.Message, id)));
                    }
                    Reconcile(id, pending);
                    pending.Add(new Pending.SurfaceCreatedP(id));
                    break;
                case Change.SurfaceUpdated(var id):
                    if (Views.TryGetValue(id, out var v))
                        v.ForgetReportedErrors();
                    Reconcile(id, pending);
                    break;
                case Change.DataUpdated(var id, var path):
                    if (Views.TryGetValue(id, out var view) && Document.Surface(id) is { } surface)
                    {
                        try
                        {
                            view.DataChanged(surface, path);
                        }
                        catch (Exception e)
                        {
                            pending.Add(new Pending.Client(Document.Error("RENDER_ERROR", e.Message, id)));
                        }
                        pending.AddRange(view.TakeErrors().Select(e => new Pending.Client(e)));
                        pending.AddRange(view.TakeRequests().Select(r => new Pending.Component(r)));
                    }
                    break;
                case Change.SurfaceDeleted(var id):
                    if (Views.Remove(id, out var deleted))
                        deleted.Close();
                    pending.Add(new Pending.SurfaceDeletedP(id));
                    break;
                case Change.Reevaluate(var id):
                    Reconcile(id, pending);
                    break;
            }
        }
        pending.AddRange(outcome.Outbound.Select(o => new Pending.Client(o)));
        pending.AddRange(Document.TakeAgentCalls().Select(o => new Pending.Client(o)));
        return pending;
    }

    /// <summary><paramref name="f"/> on a view and its surface, with what it left for the host and agent added.</summary>
    public T? OnView<T>(string id, List<Pending> pending, Func<SurfaceViewState, SurfaceState, T> f)
    {
        if (!Views.TryGetValue(id, out var view) || Document.Surface(id) is not { } surface)
            return default;
        T? result = default;
        try
        {
            result = f(view, surface);
        }
        catch (Exception e)
        {
            pending.Add(new Pending.Client(Document.Error("RENDER_ERROR", e.Message, id)));
        }
        pending.AddRange(view.TakeErrors().Select(e => new Pending.Client(e)));
        pending.AddRange(view.TakeRequests().Select(r => new Pending.Component(r)));
        pending.AddRange(Document.TakeAgentCalls().Select(o => new Pending.Client(o)));
        return result;
    }

    void Reconcile(string id, List<Pending> pending)
    {
        if (!Views.TryGetValue(id, out var view) || Document.Surface(id) is not { } surface)
            return;
        try
        {
            view.Reconcile(surface);
        }
        catch (Exception e)
        {
            pending.Add(new Pending.Client(Document.Error("RENDER_ERROR", e.Message, id)));
        }
        pending.AddRange(view.TakeErrors().Select(e => new Pending.Client(e)));
        pending.AddRange(view.TakeRequests().Select(r => new Pending.Component(r)));
    }

    /// <summary>A custom component wrote <paramref name="value"/> to the path its <paramref name="property"/> is bound to.</summary>
    public List<Pending> WriteProperty(Target target, string property, JsonNode? value)
    {
        var bound = Json.AsString((Document.Surface(target.Surface)?.Component(target.Component)?.Prop(property) as JsonObject)?["@path"]);
        if (bound is null)
            return new();
        return Handle(Document.Write(target.Surface, Pointer.Resolve(target.Base, bound), value));
    }

    /// <summary>A custom component ran the action in its <paramref name="property"/>.</summary>
    public List<Pending> ActivateProperty(Target target, string property)
    {
        var component = Document.Surface(target.Surface)?.Component(target.Component);
        if (component is null || !component.Has(property))
            return new();
        return Effect(Document.RunAction(target.Surface, target.Component, target.Base, target.Index, component.Prop(property)));
    }

    static List<Pending> Effect(ActionEffect effect) => effect switch
    {
        ActionEffect.Send s => s.Envelopes.Select(e => (Pending)new Pending.Client(e)).ToList(),
        ActionEffect.OpenUrl o => [new Pending.OpenUrl(o.Url)],
        _ => new(),
    };

    // ── user input ───────────────────────────────────────────────────────────────

    public List<Pending> Activate(Target target)
    {
        var surface = Document.Surface(target.Surface);
        var modal = surface?.Components.Values.FirstOrDefault(c => c.Kind == "Modal" && Json.AsString(c.Prop("trigger")) == target.Component);
        if (modal is not null)
            OpenModal(target.Surface, $"{target.Base}|{modal.Id}");
        return Effect(Document.Activate(target.Surface, target.Component, target.Base, target.Index));
    }

    string? ValuePath(Target target)
    {
        var bound = Json.AsString((Document.Surface(target.Surface)?.Component(target.Component)?.Prop("value") as JsonObject)?["@path"]);
        return bound is null ? null : Pointer.Resolve(target.Base, bound);
    }

    public List<Pending> Write(Target target, JsonNode? value)
    {
        if (ValuePath(target) is not { } path)
            return new();
        var surface = Document.Surface(target.Surface);
        var exists = Pointer.TryGet(surface?.Data, path, out var current);
        bool unchanged = exists && Json.Equal(current, value)
            || !exists && Json.IsNull(value)
            || Json.AsString(value) is { } text && (exists ? Eval.Display(current) : "") == text;
        if (unchanged)
            return new();
        if (Views.TryGetValue(target.Surface, out var view))
            view.MarkTouched(target.Key);
        return Handle(Document.Write(target.Surface, path, value));
    }

    /// <summary>A date and/or time picker changed; an inner null clears that part, an outer null leaves it.</summary>
    public List<Pending> WriteDate(Target target, Optional<Dates.Date?> date, Optional<Dates.Time?> time)
    {
        if (ValuePath(target) is not { } path)
            return new();
        var current = Json.AsString(Pointer.Get(Document.Surface(target.Surface)?.Data, path)) is { } s ? Dates.Split(s) : (null, null);
        var d = date.HasValue ? date.Value : current.Date;
        var t = time.HasValue ? time.Value : current.Time;
        var text = Dates.Format(d, t);
        return Write(target, text.Length == 0 ? null : Json.String(text));
    }

    (List<string> Values, List<string> Selected)? Selection(Target target)
    {
        var surface = Document.Surface(target.Surface);
        if (surface?.Component(target.Component) is not { } component)
            return null;
        var scope = surface.Scope(target.Base, target.Index);
        var options = component.Has("options") ? Eval.Evaluate(component.Prop("options"), scope) as JsonArray : null;
        var values = (options ?? new JsonArray()).Select(o => o is JsonObject oo && oo.ContainsKey("value") ? Eval.Display(oo["value"]) : "").ToList();
        return (values, SurfaceViewState.SelectedValues(component, scope));
    }

    public List<Pending> Choose(Target target, int index)
    {
        if (Selection(target) is not { } sel)
            return new();
        var list = new JsonArray();
        if (index >= 0 && index < sel.Values.Count)
            list.Add(Json.String(sel.Values[index]));
        return Write(target, list);
    }

    public List<Pending> ToggleChoice(Target target, string value, bool isChecked, bool single)
    {
        if (Selection(target) is not { } sel)
            return new();
        var selected = sel.Selected;
        if (single && isChecked)
            selected = [value];
        else if (isChecked)
        {
            if (!selected.Contains(value))
                selected.Add(value);
        }
        else
        {
            selected.RemoveAll(v => v == value);
        }
        return Write(target, new JsonArray(selected.Select(v => (JsonNode?)Json.String(v)).ToArray()));
    }

    public void OpenModal(string surface, string key)
    {
        if (Views.TryGetValue(surface, out var view))
        {
            try { view.OpenModal(key); }
            catch (Exception) { }
        }
    }

    public void ModalClosed(string surface, Microsoft.UI.Xaml.Controls.ContentDialog? which = null)
    {
        if (Views.TryGetValue(surface, out var view))
            view.ModalClosed(which);
    }
}

/// <summary>An optional value whose absence differs from null.</summary>
internal readonly record struct Optional<T>(bool HasValue, T Value)
{
    public static Optional<T> None => default;
    public static Optional<T> Some(T value) => new(true, value);
}
