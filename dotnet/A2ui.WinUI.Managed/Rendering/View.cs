using System.Collections.ObjectModel;
using System.Collections.Specialized;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json.Nodes;
using A2ui.WinUI.Core;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.Media.Core;
using Windows.Media.Playback;

using Block = A2ui.WinUI.Core.Block;
using Pointer = A2ui.WinUI.Core.Pointer;

namespace A2ui.WinUI;

/// <summary>The component instance a node's event handlers act on; it changes when a List reuses the element.</summary>
internal sealed class TargetCell(Target target)
{
    Target target = target;
    public Target Get() => target;
    public void Set(Target value) => target = value;
}

/// <summary>One cached element (port of <c>view.rs::Node</c>).</summary>
internal sealed class Node
{
    public required string Kind;
    public required FrameworkElement Element;
    public Panel? InnerPanel;
    public ItemsRepeater? Repeater;
    public string Layout = "";
    public bool Touched;
    public readonly Dictionary<string, string> Applied = new();
    public FlexPanel? Flex;
    public List<string> Deps = new();
    public StyleKey? Style;
    public AutomationLiveSetting? Live;
    public ulong? Signature;
    public bool Custom;
    public required TargetCell Target;
    public LazyList? List;

    public Panel Inner => InnerPanel ?? throw new InvalidOperationException("no inner panel");
}

internal sealed class StyleKey
{
    public string? Key;
}

/// <summary>What a List shows: child ids, or a template repeated over a data list.</summary>
internal abstract record ListItems
{
    public sealed record Children(List<string> Ids) : ListItems
    {
        public bool Equals(Children? other) => other is not null && Ids.SequenceEqual(other.Ids);
        public override int GetHashCode() => Ids.Count;
    }
    public sealed record Template(string Component, string Path) : ListItems;

    /// <summary>Whether elements built for these items show <paramref name="other"/>'s.</summary>
    public bool Fit(ListItems other) => (this, other) switch
    {
        (Children a, Children b) => a.Ids.SequenceEqual(b.Ids),
        (Template a, Template b) => a.Component == b.Component,
        _ => false,
    };
}

/// <summary>The items of a List: built when the repeater shows them, containers reused.</summary>
internal sealed class LazyList
{
    public required ListLink Link;
    public ListItems Items = new ListItems.Children(new());
    public int Count;
    public string Base = "";
    public int? Index;
    public bool Horizontal;
    public string Align = "";
    public required IndexList Source;
    public readonly SortedDictionary<int, FrameworkElement> Realized = new();
    public readonly List<Pooled> Pool = new();

    public (string Id, string Base, int? Index) Item(int i) => SurfaceViewState.ItemOf(Items, i, Base, Index);
    public string Root(int i)
    {
        var (id, b, _) = Item(i);
        return SurfaceViewState.KeyOf(b, id);
    }
}

/// <summary>The repeater's items: the indices 0..count.</summary>
internal sealed class IndexList : ObservableCollection<int>
{
    public void Resize(int count)
    {
        while (Count > count)
            RemoveAt(Count - 1);
        while (Count < count)
            Add(Count);
    }

    public void Reset() => OnCollectionChanged(new NotifyCollectionChangedEventArgs(NotifyCollectionChangedAction.Reset));
}

internal sealed class Pooled(FrameworkElement container, List<(string Relative, Node Node)> nodes)
{
    public FrameworkElement Container { get; } = container;
    public List<(string Relative, Node Node)> Nodes { get; } = nodes;
}

/// <summary>What a List's element factory shares with the view.</summary>
internal sealed class ListLink(WeakReference<Renderer> renderer, string surface, string key)
{
    public WeakReference<Renderer> Renderer { get; } = renderer;
    public string Surface { get; } = surface;
    /// <summary>The List's node key; empty while the List is in a pool.</summary>
    public string Key = key;
    public readonly List<FrameworkElement> Recycled = new();
    public readonly List<(int Index, FrameworkElement Container)> Deferred = new();
    public readonly HashSet<string> Shapes = new();
}

/// <summary>A traversal visit: where a component appears and with what children.</summary>
internal sealed class Visit(string key, string id, string basePath, int? index, List<string> children, List<string> items)
{
    public string Key { get; } = key;
    public string Id { get; } = id;
    public string Base { get; } = basePath;
    public int? Index { get; } = index;
    public List<string> Children { get; } = children;
    public List<string> Items { get; } = items;
    public Visit Clone() => new(Key, Id, Base, Index, Children.ToList(), Items.ToList());
}

internal sealed record KindInfo(string Kind, List<string> Reads, List<EvalError> Errors, Block Block);

internal sealed record Shaped(string List, int Index, List<Visit> Visits, List<string> Lists, Dictionary<string, KindInfo> Kinds);

/// <summary>
/// One surface's WinUI element tree, kept in sync with its <see cref="SurfaceState"/> (port of
/// <c>view.rs::SurfaceView</c>). Elements are cached by key (<c>&lt;scope&gt;|&lt;id&gt;</c>) and reused.
/// </summary>
internal sealed partial class SurfaceViewState
{
    const double Spacing = 8;
    const int MaxShapes = 8;
    const string PageStyle = "A2uiPageStyle", CardStyle = "A2uiCardStyle", DividerStyle = "A2uiDividerStyle";
    const string ItemTemplate = "<DataTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"><ItemContainer IsTabStop=\"False\"/></DataTemplate>";

    readonly WeakReference<Renderer> renderer;
    readonly string surface;
    public readonly Border Host = new();
    /// <summary>The renderer, held while the surface is shown (see <see cref="HoldIfShown"/>).</summary>
    Renderer? held;
    readonly Dictionary<string, Node> nodes = new();
    Dictionary<string, Visit> visits = new();
    List<string> lists = new();
    (Island Island, ScrollViewer Scroll)? island;
    (ContentDialog Dialog, string Content)? dialog;
    readonly List<EvalError> errors = new();
    readonly HashSet<string> reported = new();
    Dictionary<string, string> parents = new();
    Dictionary<string, List<string>> announce = new();
    readonly List<ComponentRequest> requests = new();
    ResourceDictionary? styles;
    bool stylesLoaded;
    Shaped? shaped;

    public SurfaceViewState(Renderer renderer, string surface)
    {
        this.renderer = new WeakReference<Renderer>(renderer);
        this.surface = surface;
        // A shown surface keeps its renderer alive, as a SurfaceView does: from when it is loaded
        // until it is unloaded (moved elsewhere: unloaded from the old parent after loaded in the new).
        Host.Loaded += (_, _) => held = this.renderer.TryGetTarget(out var r) ? r : null;
        Host.Unloaded += (sender, _) =>
        {
            if (!((FrameworkElement)sender).IsLoaded)
                held = null;
        };
    }

    /// <summary>Holds the renderer if the host gave the surface's element a parent (it shows it).</summary>
    public void HoldIfShown()
    {
        if (Host.Parent is not null || island is not null)
            held = renderer.TryGetTarget(out var r) ? r : null;
    }

    public List<ComponentRequest> TakeRequests()
    {
        var taken = requests.ToList();
        requests.Clear();
        return taken;
    }

    /// <summary><c>EXPRESSION_ERROR</c> envelopes for evaluation errors not reported yet.</summary>
    public List<string> TakeErrors()
    {
        var output = new List<string>();
        foreach (var e in errors)
        {
            if (reported.Add(e.Message))
                output.Add(Document.Error(e.Code, e.Message, surface));
        }
        errors.Clear();
        return output;
    }

    public void ForgetReportedErrors() => reported.Clear();

    // ── hosting ──────────────────────────────────────────────────────────────────

    public void AttachToWindow(nint parent)
    {
        DetachIsland();
        var scroll = new ScrollViewer();
        var page = new Border();
        if (ThemeStyle(PageStyle) is { } style)
            page.Style = style;
        page.Child = scroll;
        Host.VerticalAlignment = VerticalAlignment.Top;
        scroll.Content = Host;
        island = (new Island(parent, page), scroll);
    }

    public void SetBounds(int x, int y, int width, int height) => island?.Island.SetBounds(x, y, width, height);

    public void DetachIsland()
    {
        if (island is { } i)
        {
            island = null;
            i.Scroll.Content = null;
            Host.VerticalAlignment = VerticalAlignment.Stretch;
            i.Island.Close();
        }
    }

    public void Close()
    {
        if (dialog is { } d)
        {
            dialog = null;
            d.Dialog.Hide();
        }
        try { DetachIsland(); } catch (Exception) { }
        Host.Child = null;
        foreach (var node in nodes.Values)
            StopMedia(node);
        nodes.Clear();
        visits.Clear();
    }

    // ── reconciliation ───────────────────────────────────────────────────────────

    public void Reconcile(SurfaceState s)
    {
        if (s.Root is null)
            return;
        foreach (var list in nodes.Where(n => n.Value.List is not null).Select(n => n.Key).ToList())
            CollectRecycled(list);
        var (visitList, listPaths) = Traverse(s, ("root", "", null), nodes);
        var visited = visitList.Select(v => v.Key).ToHashSet();
        foreach (var key in nodes.Keys.Where(k => !visited.Contains(k)).ToList())
            DropNode(key);
        parents = new();
        foreach (var v in visitList)
        {
            foreach (var c in v.Children.Concat(v.Items))
                parents[c] = v.Key;
        }
        for (int i = visitList.Count - 1; i >= 0; i--)
            Refresh(s, visitList[i], true);
        StartLiveSignatures(s, visitList);
        visits = visitList.ToDictionary(v => v.Key);
        lists = listPaths;

        var root = nodes.GetValueOrDefault("|root")?.Element;
        if (!ReferenceEquals(Host.Child, root))
        {
            if (root is not null)
                Detach(root);
            Host.Child = root;
        }
        if (dialog is { } d && nodes.GetValueOrDefault(d.Content)?.Element is { } content && !ReferenceEquals(d.Dialog.Content, content))
        {
            Detach(content);
            d.Dialog.Content = content;
        }
        RaiseLiveRegions();
    }

    void DropNode(string key)
    {
        if (nodes.Remove(key, out var node))
            Discard(node);
    }

    /// <summary>A node leaves the view: out of its parent, and a player stops.</summary>
    static void Discard(Node node)
    {
        StopMedia(node);
        Detach(node.Element);
    }

    void StartLiveSignatures(SurfaceState s, List<Visit> visitList)
    {
        foreach (var visit in visitList)
        {
            if (nodes.TryGetValue(visit.Key, out var node) && node.Signature is null && LiveRegion(visit.Key) is not null)
                node.Signature = ContentSignature(s.Components[visit.Id], s.Scope(visit.Base, visit.Index));
        }
    }

    // ── lists ────────────────────────────────────────────────────────────────────

    /// <summary>Builds item <paramref name="index"/> of the List at <paramref name="key"/> in <paramref name="container"/>.</summary>
    public bool Realize(SurfaceState s, string key, int index, ListLink link, FrameworkElement container)
    {
        CollectRecycled(key);
        if (nodes.GetValueOrDefault(key)?.List is not { } list)
            return false;
        if (index >= list.Count || !ReferenceEquals(link, list.Link))
            return false;
        var (id, itemBase, itemIndex) = list.Item(index);
        var root = KeyOf(itemBase, id);
        if (nodes.ContainsKey(root) && parents.TryGetValue(root, out var parent) && parent != key)
            return false;
        if (list.Realized.Remove(index, out var old) && !ReferenceEquals(old, container))
            PoolItem(key, root, itemBase, old);
        list = nodes[key].List!;
        var poolIndex = list.Pool.FindIndex(p => ReferenceEquals(p.Container, container));
        var reusedNodes = new List<(string Relative, Node Node)>();
        if (poolIndex >= 0)
        {
            reusedNodes = list.Pool[poolIndex].Nodes;
            list.Pool.RemoveAt(poolIndex);
        }
        foreach (var k in list.Realized.Where(p => ReferenceEquals(p.Value, container)).Select(p => p.Key).ToList())
            list.Realized.Remove(k);
        list.Realized[index] = container;

        var reused = new List<string>();
        foreach (var (relative, node) in reusedNodes)
        {
            var k = itemBase + relative;
            if (nodes.TryGetValue(k, out var replaced))
                Discard(replaced);
            nodes[k] = node;
            reused.Add(k);
        }
        var shapedNow = shaped is { } sh && sh.List == key && sh.Index == index ? sh : null;
        shaped = null;
        List<Visit> visitList;
        List<string> listPaths;
        Dictionary<string, KindInfo> kinds;
        if (shapedNow is not null)
        {
            (visitList, listPaths, kinds) = (shapedNow.Visits, shapedNow.Lists, shapedNow.Kinds);
        }
        else
        {
            (visitList, listPaths) = ItemTraversal(s, id, itemBase, itemIndex);
            kinds = new();
        }
        var seen = visitList.Select(v => v.Key).ToHashSet();
        for (int i = 0; i < visitList.Count; i++)
        {
            var visit = visitList[i];
            if (nodes.GetValueOrDefault(visit.Key)?.List is not { } inner)
                continue;
            if (ListItemsOf(s.Components[visit.Id], s.Scope(visit.Base, visit.Index)) is not { } li || !inner.Items.Fit(li.Items))
                continue;
            var refs = inner.Realized.Keys.Where(j => j < li.Count).Select(j => ItemOf(li.Items, j, visit.Base, visit.Index)).ToList();
            foreach (var (rid, rbase, rindex) in refs)
            {
                if (seen.Contains(KeyOf(rbase, rid)))
                    continue;
                var (more, moreLists) = ItemTraversal(s, rid, rbase, rindex);
                var fresh = more.Where(v => seen.Add(v.Key)).ToList();
                if (fresh.Count > 0)
                    visit.Items.Add(fresh[0].Key);
                visitList.AddRange(fresh);
                listPaths.AddRange(moreLists);
            }
        }
        var visitedKeys = visitList.Select(v => v.Key).ToHashSet();
        foreach (var stale in reused.Where(k => !visitedKeys.Contains(k)).ToList())
            DropNode(stale);
        foreach (var visit in visitList)
        {
            foreach (var child in visit.Children.Concat(visit.Items))
                parents[child] = visit.Key;
        }
        parents[root] = key;
        if (visits.TryGetValue(key, out var listVisit) && !listVisit.Items.Contains(root))
            listVisit.Items.Add(root);
        Exception? failed = null;
        for (int i = visitList.Count - 1; i >= 0; i--)
        {
            var visit = visitList[i];
            kinds.Remove(visit.Key, out var kind);
            try
            {
                RefreshWith(s, visit, true, kind);
            }
            catch (Exception e)
            {
                failed ??= e;
            }
        }
        StartLiveSignatures(s, visitList);
        foreach (var v in visitList)
            visits[v.Key] = v;
        foreach (var path in listPaths)
        {
            if (!lists.Contains(path))
                lists.Add(path);
        }
        PlaceItems(key, index);
        if (failed is not null)
            throw failed;
        return true;
    }

    /// <summary>The shape of item <paramref name="index"/>: the control type of each of its components.</summary>
    public string? ItemShape(SurfaceState s, string key, int index, ListLink link)
    {
        if (nodes.GetValueOrDefault(key)?.List is not { } list || index >= list.Count || !ReferenceEquals(link, list.Link))
            return null;
        var (id, itemBase, itemIndex) = list.Item(index);
        var (visitList, listPaths) = ItemTraversal(s, id, itemBase, itemIndex);
        var kinds = new Dictionary<string, KindInfo>();
        var shape = new List<string>(visitList.Count);
        foreach (var visit in visitList)
        {
            var reads = new List<string>();
            var errs = new List<EvalError>();
            var block = new BlockCell();
            var scope = s.Scope(visit.Base, visit.Index).Recording(reads).Reporting(errs).Blocking(block);
            var kind = ElementKind(s.Components[visit.Id], scope, true);
            var relative = visit.Key.StartsWith(itemBase, StringComparison.Ordinal) ? visit.Key[itemBase.Length..] : visit.Key;
            shape.Add($"{relative}={kind}");
            kinds[visit.Key] = new KindInfo(kind, reads, errs, block.Value);
        }
        shaped = new Shaped(key, index, visitList, listPaths, kinds);
        return string.Join(";", shape);
    }

    /// <summary>Builds the items asked for while the renderer was busy.</summary>
    public void RealizeDeferred(SurfaceState s, string key)
    {
        if (nodes.GetValueOrDefault(key)?.List?.Link is not { } link)
            return;
        var deferred = link.Deferred.ToList();
        link.Deferred.Clear();
        Exception? failed = null;
        foreach (var (index, container) in deferred)
        {
            try { Realize(s, key, index, link, container); }
            catch (Exception e) { failed ??= e; }
        }
        if (failed is not null)
            throw failed;
    }

    void CollectRecycled(string key)
    {
        if (nodes.GetValueOrDefault(key)?.List is not { } list)
            return;
        var recycled = list.Link.Recycled.ToList();
        list.Link.Recycled.Clear();
        foreach (var container in recycled)
        {
            list = nodes[key].List!;
            var found = list.Realized.FirstOrDefault(p => ReferenceEquals(p.Value, container));
            if (found.Value is null)
                continue;
            list.Realized.Remove(found.Key);
            var (id, itemBase, _) = list.Item(found.Key);
            PoolItem(key, KeyOf(itemBase, id), itemBase, container);
        }
    }

    void PoolItem(string key, string root, string itemBase, FrameworkElement container)
    {
        var keys = new List<string>();
        var stack = new Stack<string>();
        stack.Push(root);
        while (stack.Count > 0)
        {
            var item = stack.Pop();
            if (nodes.GetValueOrDefault(item)?.List is { } innerList)
            {
                var recycled = innerList.Link.Recycled.ToList();
                innerList.Link.Recycled.Clear();
                foreach (var k in innerList.Realized.Where(p => recycled.Any(r => ReferenceEquals(r, p.Value))).Select(p => p.Key).ToList())
                    innerList.Realized.Remove(k);
            }
            if (visits.Remove(item, out var visit))
            {
                foreach (var c in visit.Children.Concat(visit.Items))
                    stack.Push(c);
            }
            parents.Remove(item);
            keys.Add(item);
        }
        if (dialog is { } d && keys.Contains(d.Content))
        {
            d.Dialog.Hide();
            ModalClosed();
        }
        var pooled = new List<(string, Node)>();
        foreach (var item in keys)
        {
            if (!nodes.Remove(item, out var node))
                continue;
            var relative = item.StartsWith(itemBase, StringComparison.Ordinal) ? item[itemBase.Length..] : null;
            if (relative is null || !(relative.StartsWith('|') || relative.StartsWith('/')))
            {
                Discard(node);
                continue;
            }
            node.Touched = false;
            node.Signature = null;
            StopMedia(node);
            node.Applied.Remove("media");
            if (node.Element is TabView tabs)
                tabs.SelectedIndex = 0;
            if (node.List is not null)
                node.List.Link.Key = "";
            pooled.Add((relative, node));
        }
        if (visits.TryGetValue(key, out var listVisit))
            listVisit.Items.Remove(root);
        nodes.GetValueOrDefault(key)?.List?.Pool.Add(new Pooled(container, pooled));
    }

    void SyncList(string key, Component component, Scope scope)
    {
        if (ListItemsOf(component, scope) is not { } li)
            return;
        var horizontal = StringProp(component, "direction", scope) == "horizontal";
        var align = StringProp(component, "align", scope);
        var list = nodes[key].List!;
        list.Link.Key = key;
        if (list.Link.Deferred.Count > 0)
            RealizeLater(list.Link.Renderer, list.Link.Surface, key);
        (list.Base, list.Index) = (scope.Base, scope.Index);
        var fits = list.Items.Fit(li.Items);
        list.Items = li.Items;
        list.Source.Resize(li.Count);
        if (!fits)
        {
            list.Realized.Clear();
            list.Pool.Clear();
            list.Source.Reset();
        }
        foreach (var k in list.Realized.Keys.Where(i => i >= li.Count).ToList())
            list.Realized.Remove(k);
        (list.Count, list.Horizontal, list.Align) = (li.Count, horizontal, align);
        PlaceItems(key, null);
    }

    void PlaceItems(string key, int? only)
    {
        if (nodes.GetValueOrDefault(key)?.List is not { } list)
            return;
        foreach (var (index, container) in list.Realized)
        {
            if (only is { } o && index != o)
                continue;
            if (container is not ItemContainer item)
                continue;
            var root = nodes.GetValueOrDefault(list.Root(index))?.Element;
            if (!ReferenceEquals(item.Child, root))
            {
                if (root is not null)
                    Detach(root);
                item.Child = root;
            }
            if (root is not null)
                AlignCross(root, list.Horizontal, list.Align);
            AutomationProperties.SetLabeledBy(container, root is not null ? ItemLabel(root) : null);
            AutomationProperties.SetPositionInSet(container, index + 1);
            AutomationProperties.SetSizeOfSet(container, list.Count);
        }
    }

    bool InList(SurfaceState s, string key)
    {
        var current = parents.GetValueOrDefault(key);
        while (current is not null)
        {
            var bar = current.LastIndexOf('|');
            var id = bar >= 0 ? current[(bar + 1)..] : current;
            if (s.Component(id)?.Kind == "List")
                return true;
            current = parents.GetValueOrDefault(current);
        }
        return false;
    }

    string? LiveRegion(string key)
    {
        string? current = key;
        while (current is not null)
        {
            if (nodes.GetValueOrDefault(current)?.Live is not null)
                return current;
            current = parents.GetValueOrDefault(current);
        }
        return null;
    }

    void RaiseLiveRegions()
    {
        var pending = announce;
        announce = new();
        if (pending.Count == 0 || !AutomationPeer.ListenerExists(AutomationEvents.LiveRegionChanged))
            return;
        static bool Raise(FrameworkElement element)
        {
            if (FrameworkElementAutomationPeer.CreatePeerForElement(element) is { } peer)
            {
                peer.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
                return true;
            }
            return false;
        }
        foreach (var (region, changed) in pending)
        {
            if (nodes.GetValueOrDefault(region) is not { } node)
                continue;
            if (Raise(node.Element))
                continue;
            var setting = node.Live ?? AutomationLiveSetting.Polite;
            foreach (var k in changed.Where(k => k != region))
            {
                if (nodes.GetValueOrDefault(k)?.Element is { } element)
                {
                    AutomationProperties.SetLiveSetting(element, setting);
                    Raise(element);
                }
            }
        }
    }

    /// <summary>The data model changed at <paramref name="path"/>: updates the nodes whose bindings read it.</summary>
    public void DataChanged(SurfaceState s, string path)
    {
        if (visits.Count == 0 || lists.Any(list => Reshapes(path, list)))
        {
            Reconcile(s);
            return;
        }
        var affected = nodes.Where(n => n.Value.Deps.Any(dep => Pointer.Overlaps(path, dep)))
            .Select(n => visits.GetValueOrDefault(n.Key)).Where(v => v is not null).Select(v => v!.Clone())
            .OrderBy(v => v.Key, CodePointOrder.Instance).ToList();
        foreach (var visit in affected)
        {
            if (!Refresh(s, visit, false))
            {
                Reconcile(s);
                return;
            }
        }
        RaiseLiveRegions();
    }

    bool Refresh(SurfaceState s, Visit visit, bool replace) => RefreshWith(s, visit, replace, null);

    bool RefreshWith(SurfaceState s, Visit visit, bool replace, KindInfo? ahead)
    {
        var component = s.Components[visit.Id];
        var reads = ahead?.Reads ?? new List<string>();
        var errs = ahead?.Errors ?? new List<EvalError>();
        var block = new BlockCell { Value = ahead?.Block ?? Block.None };
        var newNode = !nodes.ContainsKey(visit.Key);
        var scope = s.Scope(visit.Base, visit.Index).Recording(reads).Reporting(errs).Blocking(block).Fresh(newNode);
        var kind = ahead?.Kind ?? ElementKind(component, scope, InList(s, visit.Key));
        if (nodes.TryGetValue(visit.Key, out var existing) && existing.Kind != kind)
        {
            if (!replace)
                return false;
            nodes.Remove(visit.Key);
            Discard(existing);
        }
        if (!nodes.ContainsKey(visit.Key))
            nodes[visit.Key] = Create(kind, visit);
        var children = new List<(FrameworkElement Element, double? Weight, bool Shrink)>();
        foreach (var k in visit.Children)
        {
            if (nodes.TryGetValue(k, out var n))
                children.Add((n.Element, WeightOf(s, k), Shrinkable(n.Kind)));
        }
        var node = nodes[visit.Key];
        node.Target.Set(TargetOf(visit));
        Update(node, component, scope, children);
        Accessibility(node.Element, component, scope);
        if (node.Custom)
        {
            var props = new JsonObject();
            foreach (var (name, value) in component.Props)
                props[name] = Eval.Evaluate(value, scope);
            var properties = Json.Write(props);
            var childElements = new List<(string, UIElement)>();
            foreach (var k in visit.Children)
            {
                var bar = k.LastIndexOf('|');
                var cid = bar >= 0 ? k[(bar + 1)..] : k;
                if (nodes.TryGetValue(k, out var cn))
                    childElements.Add((cid, cn.Element));
            }
            var signature = visit.Key + properties + string.Join(",", childElements.Select(c => ElementId(c.Item2)));
            if (Fresh(node, "custom", signature))
            {
                var catalog = Schema.CatalogOf(component, s.Catalogs, s.DefaultCatalog, out var err);
                requests.Add(new ComponentRequest(node.Target, component.Kind, err is null ? catalog.Id : "", properties, (ContentPresenter)node.Element, childElements));
            }
        }
        if (kind.StartsWith("List", StringComparison.Ordinal))
            SyncList(visit.Key, component, scope);
        node.Live = Json.AsString((component.Prop("@accessibility") as JsonObject)?["live"]) switch
        {
            "polite" => AutomationLiveSetting.Polite,
            "assertive" => AutomationLiveSetting.Assertive,
            _ => null,
        };
        if (LiveRegion(visit.Key) is { } region)
        {
            var sig = ContentSignature(component, scope);
            if (node.Signature is { } oldSig && oldSig != sig)
            {
                if (!announce.TryGetValue(region, out var list))
                    announce[region] = list = new();
                list.Add(visit.Key);
            }
            node.Signature = sig;
        }
        errors.AddRange(errs);
        node.Deps = reads.Distinct().OrderBy(r => r, CodePointOrder.Instance).ToList();
        return true;
    }

    static readonly ConditionalWeakTable<UIElement, object> elementIds = new();
    static long nextElementId;

    /// <summary>A number that identifies an element for as long as it lives (no hash collisions).</summary>
    static object ElementId(UIElement element) =>
        elementIds.GetValue(element, _ => Interlocked.Increment(ref nextElementId));

    Target TargetOf(Visit visit) => new(renderer, surface, visit.Key, visit.Id, visit.Base, visit.Index);

    public void OpenModal(string key)
    {
        if (dialog is not null || !nodes.TryGetValue(key, out var node) || !visits.TryGetValue(key, out var visit))
            return;
        if (visit.Children.Count < 2)
            return;
        var contentKey = visit.Children[1];
        if (nodes.GetValueOrDefault(contentKey)?.Element is not { } content)
            return;
        var d = new ContentDialog { XamlRoot = node.Element.XamlRoot };
        Detach(content);
        d.Content = content;
        d.CloseButtonText = "Close";
        var target = TargetOf(visit) with { Key = key };
        // Only this dialog's own closing counts: a dialog hidden because its item was pooled, or
        // the view closed, may report Closed after another one opened.
        d.Closed += (sender, _) => target.Dispatch(st =>
        {
            st.ModalClosed(target.Surface, sender);
            return new();
        });
        _ = d.ShowAsync();
        dialog = (d, contentKey);
    }

    /// <summary>The modal closed; with <paramref name="which"/>, only if it is that dialog.</summary>
    public void ModalClosed(ContentDialog? which = null)
    {
        if (dialog is { } d && (which is null || ReferenceEquals(which, d.Dialog)))
        {
            dialog = null;
            d.Dialog.Content = null;
        }
    }

    public void MarkTouched(string key)
    {
        if (nodes.TryGetValue(key, out var node))
            node.Touched = true;
    }
}
