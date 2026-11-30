//! One surface's WinUI element tree, kept in sync with `a2ui_core::Surface`.
//!
//! Elements are cached by key (`<template scope>|<component id>`) and reused across updates so
//! that focus, caret and IME state survive data changes. Each `reconcile` walks the component
//! graph from `root` with an explicit stack, then builds children before their parents.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use a2ui_core::eval::{display, eval, eval_bool, eval_number, eval_string, first_failed_check};
use a2ui_core::markdown::{self, BlockKind};
use a2ui_core::{pointer, Component, Scope, Surface};
use serde_json::Value;
use windows_core::{implement, ComObject, EventRevoker, IInspectable, Interface, Ref, Result, HSTRING};
use crate::backend::xaml::Automation::Peers::{
    AccessibilityView, AutomationEvents, AutomationLiveSetting, AutomationPeer, FrameworkElementAutomationPeer,
};
use crate::backend::xaml::Automation::AutomationProperties;
use crate::backend::xaml::Input::KeyboardNavigationMode;
use crate::backend::xaml::Controls::Primitives::ToggleButton;
use crate::backend::xaml::Controls::*;
use crate::backend::xaml::Markup::XamlReader;
use crate::backend::xaml::Media::Imaging::BitmapImage;
use crate::backend::xaml::Media::{ImageBrush, ImageSource, Stretch, VisualTreeHelper};
use crate::backend::xaml::Documents::Block;
use crate::backend::xaml::Shapes::Rectangle;
use crate::backend::xaml::*;
use crate::backend::bindings::Windows::Foundation::Uri;
use crate::backend::bindings::Windows::Media::Core::MediaSource;
use crate::backend::bindings::Windows::Media::Playback::IMediaPlaybackSource;
use crate::backend::bindings::Windows::Win32::HWND;
use crate::backend::Island;
use crate::index_vector::IndexVector;
use crate::recycling::{RecyclePool, RecyclingElementFactory};

use crate::flex::{self, Flex, FlexHandle, Item};
use crate::state::{dispatch, Handle, Target};
use crate::tracker::{keep, Owner, Tracked};

const SPACING: f64 = 8.0;

/// One cached element.
struct Node {
    /// Component type plus any variant that needs a different control (e.g. `TextField:number`).
    kind: String,
    /// The element, held for the renderer (see `tracker::Tracked`).
    element: Tracked<FrameworkElement>,
    /// Inner panel for composite elements (List, multi-choice, date+time).
    inner: Option<Tracked<Panel>>,
    /// Layout signature of Row/Column definitions, to avoid rebuilding them.
    layout: String,
    /// Set once the user has edited an input; check messages are shown after that.
    touched: bool,
    /// Last value applied per property; setting a XAML property again (even to an equal value)
    /// can re-template a control and drop focus or IME input, so unchanged values are skipped.
    applied: HashMap<String, String>,
    /// Layout parameters of a `FlexPanel` (Row, Column, chips).
    flex: Option<FlexHandle>,
    /// Data paths read by the last update (bindings, checks, element kind).
    deps: Vec<String>,
    /// The named style a `Loaded` handler resolves (see `set_named_style`), once one was set.
    style_key: Option<Arc<Mutex<Option<&'static str>>>>,
    /// `@accessibility.live` when polite or assertive.
    live: Option<AutomationLiveSetting>,
    /// Hash of the evaluated properties, kept for nodes inside a live region to tell when the
    /// region's content changed.
    signature: Option<u64>,
    /// A component the host draws (`ComponentRequested`); `element` is its `ContentPresenter`.
    custom: bool,
    /// Where the node is, for its event handlers: it changes when a List reuses the element
    /// for another item.
    target: TargetCell,
    /// The items of a List.
    list: Option<LazyList>,
}

impl Node {
    fn inner(&self) -> Result<Panel> {
        self.inner.as_ref().ok_or_else(windows_core::Error::empty)?.get()
    }
}

/// Takes a node's element out of its parent, if the element is still there.
fn detach_node(node: &Node) {
    if let Ok(element) = node.element.get() {
        detach(&element);
    }
}

/// The component instance a node's event handlers act on, shared with the handlers (and with
/// the host, for a component it draws).
#[derive(Clone)]
pub(crate) struct TargetCell(Arc<Mutex<Target>>);

impl TargetCell {
    pub(crate) fn get(&self) -> Target {
        self.0.lock().unwrap().clone()
    }

    fn set(&self, target: Target) {
        *self.0.lock().unwrap() = target;
    }
}

/// The items of a List. They are built only when the repeater shows them; item containers come
/// from the List's `RecyclePool`, and the elements of an item scrolled away stay in its container
/// and show the next item it is handed out for.
struct LazyList {
    link: Arc<ListLink>,
    /// What the List shows, and how many.
    items: Items,
    count: usize,
    /// The List's own scope: that of its child ids.
    base: String,
    index: Option<usize>,
    horizontal: bool,
    align: String,
    /// The repeater's items: the indices.
    source: ComObject<IndexVector>,
    /// The item container of each realized item, by index.
    realized: BTreeMap<usize, Tracked<FrameworkElement>>,
    pool: Vec<Pooled>,
}

impl LazyList {
    /// Item `i`: its component, and the base and index of its scope.
    fn item(&self, i: usize) -> (String, String, Option<usize>) {
        item_of(&self.items, i, &self.base, self.index)
    }

    /// The key of item `i`'s node.
    fn root(&self, i: usize) -> String {
        let (id, base, _) = self.item(i);
        key_of(&base, &id)
    }
}

/// What a List shows: child ids, or a template repeated over a data list.
#[derive(Clone, PartialEq)]
enum Items {
    Children(Vec<String>),
    Template { component: String, path: String },
}

impl Items {
    /// Whether elements built for these items show `other`'s: the same children, or the same
    /// template over any data list (a List in a reused item repeats over that item's).
    fn fit(&self, other: &Items) -> bool {
        match (self, other) {
            (Items::Children(a), Items::Children(b)) => a == b,
            (Items::Template { component: a, .. }, Items::Template { component: b, .. }) => a == b,
            _ => false,
        }
    }
}

/// The control type of a component, evaluated ahead of its node (for an item's shape), with
/// what the evaluation recorded: the node takes it over instead of evaluating it again.
struct Kind {
    kind: String,
    reads: Vec<String>,
    errors: Vec<a2ui_core::eval::EvalError>,
    block: a2ui_core::agent::Block,
}

/// The traversal and control types of an item, computed for its shape and taken over by the
/// item's building, which follows at once.
struct Shaped {
    list: String,
    index: usize,
    visits: Vec<Visit>,
    lists: Vec<String>,
    kinds: HashMap<String, Kind>,
}

/// The elements of an item the repeater gave back, parked in their container: its nodes,
/// keyed relative to the item's data path (`|id`, `/nested/0|id`). They show the next item the
/// List's `DataTemplate` hands that container out for.
struct Pooled {
    container: Tracked<FrameworkElement>,
    nodes: Vec<(String, Node)>,
}

/// What a List's element factory shares with the view. The factory runs inside XAML's
/// layout, so what it cannot do there it leaves here for the view.
pub(crate) struct ListLink {
    pub(crate) renderer: Handle,
    /// The renderer's XAML base, holding the containers below.
    owner: Option<Arc<Owner>>,
    pub(crate) surface: String,
    /// The List's node key (it changes when the List is inside a reused item); empty while
    /// the List is in a pool.
    pub(crate) key: Mutex<String>,
    /// Item containers the repeater gave back, not yet moved to the pool.
    recycled: Mutex<Vec<Tracked<FrameworkElement>>>,
    /// Items asked for while the renderer was busy: built into these containers afterwards.
    deferred: Mutex<Vec<(usize, Tracked<FrameworkElement>)>>,
    /// The item shapes that have a template key of their own (`MAX_SHAPES` at most).
    shapes: Mutex<HashSet<String>>,
}

/// The most item shapes a List keeps apart. Each has its own containers, given back
/// ones included, so a List over very varied data would otherwise keep many items it scrolled
/// past; further shapes share one key, and their elements are replaced as needed.
const MAX_SHAPES: usize = 8;

/// A component for the host to draw: what `ComponentRequested` tells it.
pub struct ComponentRequest {
    /// Where the component is; it changes when a List reuses the component's element for another
    /// item, and the host's `Write` and `Activate` follow it.
    pub(crate) target: TargetCell,
    pub kind: String,
    pub catalog: String,
    /// The properties, evaluated, as a JSON object.
    pub properties: String,
    /// Shows the host's element, or the type name (`type_label`) while there is none.
    pub container: ContentPresenter,
    /// The elements of the children it names, by component id.
    pub children: Vec<(String, UIElement)>,
}

/// A visit produced by the traversal: where a component appears and with what children.
#[derive(Clone)]
struct Visit {
    key: String,
    id: String,
    base: String,
    index: Option<usize>,
    children: Vec<String>,
    /// The realized items of a List, which the List does not lay out itself.
    items: Vec<String>,
}

pub struct SurfaceView {
    renderer: Handle,
    surface: String,
    /// Stable root returned as `Surface.Content` / placed in the island.
    pub host: Tracked<Border>,
    /// The renderer's XAML base, which holds the elements (see `tracker::Tracked`).
    owner: Option<Arc<Owner>>,
    nodes: HashMap<String, Node>,
    /// The last traversal, by key, for updating single nodes after a data change.
    visits: HashMap<String, Visit>,
    /// Data paths of template lists: a change to their length changes the tree's shape.
    lists: Vec<String>,
    /// Island in a host window; the scroll viewer lets a tall surface scroll vertically.
    island: Option<(Island, ScrollViewer)>,
    /// Open modal: dialog, key of its content node, and the `Closed` registration.
    dialog: Option<(ContentDialog, String, EventRevoker)>,
    /// Evaluation errors of the last updates, not yet reported to the agent.
    errors: Vec<a2ui_core::eval::EvalError>,
    /// Messages already reported, so a binding that fails on every data change is reported
    /// once (until the components change).
    reported: HashSet<String>,
    /// Parent key of each visited key, to find the live region a node belongs to.
    parents: HashMap<String, String>,
    /// Live regions whose content changed in this update, with the nodes that changed.
    announce: HashMap<String, Vec<String>>,
    /// Custom components that appeared or changed, for the host to draw.
    requests: Vec<ComponentRequest>,
    /// The theme styles (`theme_styles_xaml`), loaded on first use.
    styles: std::cell::OnceCell<Option<ResourceDictionary>>,
    /// The shape of the List item being handed out, for its building.
    shaped: Option<Shaped>,
    /// Keeps the renderer alive while `host` is shown.
    keep: KeepAlive,
}

/// A shown surface keeps its renderer alive, as a `SurfaceView` does: a host that shows
/// `Surface.Content` and lets the renderer go (a local variable) would otherwise get a surface
/// that stops responding once the collector frees the renderer. The host element holds the
/// renderer from when it is given a parent (`hold_if_shown`, right after `SurfaceCreated`) or
/// loaded, until it is unloaded: the cycle host → renderer → state → host lasts only while the
/// surface is on screen.
struct KeepAlive {
    held: Arc<Mutex<Option<crate::backend::api::Renderer>>>,
}

impl KeepAlive {
    fn new(host: &Border, renderer: &Handle) -> Result<Self> {
        let held: Arc<Mutex<Option<crate::backend::api::Renderer>>> = Arc::default();
        let (slot, weak) = (held.clone(), renderer.clone());
        // Registrations that go with the host: a revoker would hold it, natively.
        keep(host.Loaded(move |_, _| {
            *slot.lock().unwrap() = weak.upgrade();
        })?);
        let slot = held.clone();
        keep(host.Unloaded(move |sender, _| {
            // Moved to another parent: unloaded from the old one after loaded in the new one.
            let loaded = sender.as_ref().and_then(|s| s.cast::<FrameworkElement>().ok()).and_then(|e| e.IsLoaded().ok());
            if loaded != Some(true) {
                *slot.lock().unwrap() = None;
            }
        })?);
        Ok(Self { held })
    }
}

impl SurfaceView {
    /// Holds the renderer if the host gave the surface's element a parent (it shows it): until
    /// it is loaded, nothing else keeps the renderer of a host that dropped it.
    pub fn hold_if_shown(&self) {
        if self.host.get().and_then(|h| h.Parent()).is_ok() || self.island.is_some() {
            *self.keep.held.lock().unwrap() = self.renderer.upgrade();
        }
    }

    pub fn new(renderer: Handle, surface: &str, owner: Option<Arc<Owner>>) -> Result<Self> {
        let host = Border::new()?;
        let keep = KeepAlive::new(&host, &renderer)?;
        Ok(Self {
            renderer,
            surface: surface.to_string(),
            host: Tracked::new(owner.as_ref(), &host)?,
            owner,
            keep,
            nodes: HashMap::new(),
            visits: HashMap::new(),
            lists: Vec::new(),
            island: None,
            dialog: None,
            errors: Vec::new(),
            reported: HashSet::new(),
            parents: HashMap::new(),
            announce: HashMap::new(),
            requests: Vec::new(),
            styles: std::cell::OnceCell::new(),
            shaped: None,
        })
    }

    /// The custom components to raise `ComponentRequested` for.
    pub fn take_requests(&mut self) -> Vec<ComponentRequest> {
        std::mem::take(&mut self.requests)
    }

    /// `EXPRESSION_ERROR` envelopes for evaluation errors not reported yet (protocol, "Dynamic
    /// Value Binding Failure": the binding resolves to null and the renderer reports it).
    pub fn take_errors(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for error in std::mem::take(&mut self.errors) {
            if self.reported.insert(error.message.clone()) {
                out.push(a2ui_core::document::error(error.code, &error.message, Some(&self.surface)));
            }
        }
        out
    }

    /// The components changed: errors may be reported again.
    pub fn forget_reported_errors(&mut self) {
        self.reported.clear();
    }

    // -----------------------------------------------------------------------------------------
    // Hosting

    pub fn attach_to_window(&mut self, parent: HWND) -> Result<()> {
        self.detach_island()?;
        // The island covers the host window: paint the theme's page background, otherwise
        // dark-theme text (white) would sit on the window's default white background.
        let scroll = ScrollViewer::new()?;
        let page = Border::new()?;
        if let Some(style) = self.theme_style(PAGE_STYLE) {
            page.SetStyle(&style)?;
        }
        page.SetChild(&scroll)?;
        // Content keeps its natural height at the top of the window, as on a web page.
        let host = self.host.get()?;
        host.SetVerticalAlignment(VerticalAlignment::Top)?;
        scroll.SetContent(&host)?;
        let island = Island::new(parent, &page.cast()?)?;
        self.island = Some((island, scroll));
        Ok(())
    }

    pub fn set_bounds(&self, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
        match &self.island {
            Some((island, _)) => island.set_bounds(x, y, width, height),
            None => Ok(()),
        }
    }

    pub fn detach_island(&mut self) -> Result<()> {
        if let Some((island, scroll)) = self.island.take() {
            scroll.SetContent(None::<&IInspectable>)?;
            self.host.get()?.SetVerticalAlignment(VerticalAlignment::Stretch)?;
            island.close()?;
        }
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some((dialog, _, _)) = self.dialog.take() {
            let _ = dialog.Hide();
        }
        let _ = self.detach_island();
        if let Ok(host) = self.host.get() {
            let _ = host.SetChild(None::<&UIElement>);
        }
        self.nodes.clear();
        self.visits.clear();
    }

    // -----------------------------------------------------------------------------------------
    // Reconciliation

    pub fn reconcile(&mut self, surface: &Surface) -> Result<()> {
        if surface.root().is_none() {
            return Ok(()); // buffered until `root` exists
        }
        // Items the repeaters gave back are not shown any more: keep them for reuse.
        let lists: Vec<String> = self.nodes.iter().filter(|(_, n)| n.list.is_some()).map(|(k, _)| k.clone()).collect();
        for list in lists {
            self.collect_recycled(&list);
        }
        let (visits, lists) = traverse(surface, (String::from("root"), String::new(), None), &self.nodes);
        let visited: HashSet<&str> = visits.iter().map(|v| v.key.as_str()).collect();

        // Drop nodes that are no longer reachable.
        let stale: Vec<String> = self.nodes.keys().filter(|k| !visited.contains(k.as_str())).cloned().collect();
        for key in stale {
            self.drop_node(&key);
        }

        self.parents = visits.iter().flat_map(|v| v.children.iter().chain(&v.items).map(|c| (c.clone(), v.key.clone()))).collect();
        // Children first, so parents can attach them.
        for visit in visits.iter().rev() {
            self.refresh(surface, visit, true)?;
        }
        self.start_live_signatures(surface, &visits);
        self.visits = visits.into_iter().map(|v| (v.key.clone(), v)).collect();
        self.lists = lists;

        let root = self.nodes.get("|root").and_then(|n| n.element.get().ok());
        let host = self.host.get()?;
        let current = host.Child().ok();
        if !same_opt(current.as_ref(), root.as_ref()) {
            if let Some(root) = &root {
                detach(root);
            }
            host.SetChild(as_ui(root.as_ref())?.as_ref())?;
        }

        // Keep an open modal's content in sync.
        if let Some((dialog, key, _)) = &self.dialog
            && let Some(content) = self.nodes.get(key).and_then(|n| n.element.get().ok())
                && !same_opt(dialog.Content().ok().as_ref(), Some(&content)) {
                    detach(&content);
                    dialog.SetContent(&content)?;
                }
        self.raise_live_regions();
        Ok(())
    }

    fn drop_node(&mut self, key: &str) {
        if let Some(node) = self.nodes.remove(key) {
            detach_node(&node);
        }
    }

    /// Children are built before their parents, so a node created inside a new live region
    /// only learns about the region now: it starts with its current content.
    fn start_live_signatures(&mut self, surface: &Surface, visits: &[Visit]) {
        for visit in visits {
            if self.nodes.get(&visit.key).is_some_and(|n| n.signature.is_none()) && self.live_region(&visit.key).is_some() {
                let scope = surface.scope(&visit.base, visit.index);
                let signature = content_signature(&surface.components[&visit.id], &scope);
                self.nodes.get_mut(&visit.key).unwrap().signature = Some(signature);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Lists: items built when shown, and reused

    /// Builds item `index` of the List at `key` in `container`, which the List's
    /// `DataTemplate` handed out for it: the elements of the item last shown in it, if any, are
    /// updated to show this one. Whether there is such an item. `link` is the asking repeater's.
    pub(crate) fn realize(
        &mut self,
        surface: &Surface,
        key: &str,
        index: usize,
        link: &Arc<ListLink>,
        container: &FrameworkElement,
    ) -> Result<bool> {
        self.collect_recycled(key);
        let Some(list) = self.nodes.get_mut(key).and_then(|n| n.list.as_mut()) else { return Ok(false) };
        // Another List's repeater (one in a pooled item) does not take this List's items.
        if index >= list.count || !Arc::ptr_eq(link, &list.link) {
            return Ok(false);
        }
        let (id, base, item_index) = list.item(index);
        let root = key_of(&base, &id);
        // Another List shows the same item (the same template over the same data, or a child id
        // it also has): the item's elements are that List's.
        if self.nodes.contains_key(&root) && self.parents.get(&root).is_some_and(|parent| parent != key) {
            return Ok(false);
        }
        // Still realized in another container (given back, not collected yet): parked there.
        let tracked = Tracked::new(self.owner.as_ref(), container)?;
        let list = self.nodes.get_mut(key).and_then(|n| n.list.as_mut()).unwrap();
        if let Some(old) = list.realized.remove(&index).filter(|old| !old.is(container)) {
            self.pool_item(key, &root, &base, old);
        }
        let list = self.nodes.get_mut(key).and_then(|n| n.list.as_mut()).unwrap();
        let reused = match list.pool.iter().position(|p| p.container.is(container)) {
            Some(i) => list.pool.swap_remove(i).nodes,
            None => Vec::new(),
        };
        // The container shows this item only.
        list.realized.retain(|_, c| !c.is(container));
        list.realized.insert(index, tracked);

        // The reused nodes take this item's place; what this item lacks is dropped.
        let reused: Vec<String> = reused
            .into_iter()
            .map(|(relative, node)| {
                let key = format!("{base}{relative}");
                if let Some(old) = self.nodes.insert(key.clone(), node) {
                    detach_node(&old);
                }
                key
            })
            .collect();
        let shaped = self.shaped.take().filter(|s| s.list == key && s.index == index);
        let (mut visits, mut lists, mut kinds) = match shaped {
            Some(shaped) => (shaped.visits, shaped.lists, shaped.kinds),
            None => {
                let (visits, lists) = item_traversal(surface, &id, &base, item_index);
                (visits, lists, HashMap::new())
            }
        };
        // Lists in the reused elements keep their realized items: those are visited too (once
        // each: a List may repeat itself through its template).
        let mut seen: HashSet<String> = visits.iter().map(|v| v.key.clone()).collect();
        let mut i = 0;
        while i < visits.len() {
            let realized = self.nodes.get(&visits[i].key).and_then(|n| n.list.as_ref()).and_then(|list| {
                let visit = &visits[i];
                let scope = surface.scope(&visit.base, visit.index);
                let (items, count) = list_items(&surface.components[&visit.id], &scope)?;
                let refs: Vec<(String, String, Option<usize>)> =
                    list.realized.keys().filter(|j| **j < count).map(|j| item_of(&items, *j, &visit.base, visit.index)).collect();
                list.items.fit(&items).then_some(refs)
            });
            if let Some(refs) = realized {
                for (id, base, index) in refs {
                    if seen.contains(&key_of(&base, &id)) {
                        continue;
                    }
                    let (more, more_lists) = item_traversal(surface, &id, &base, index);
                    let more: Vec<Visit> = more.into_iter().filter(|v| seen.insert(v.key.clone())).collect();
                    if let Some(root) = more.first() {
                        visits[i].items.push(root.key.clone());
                    }
                    visits.extend(more);
                    lists.extend(more_lists);
                }
            }
            i += 1;
        }
        let visited: HashSet<&str> = visits.iter().map(|v| v.key.as_str()).collect();
        let stale: Vec<String> = reused.into_iter().filter(|k| !visited.contains(k.as_str())).collect();
        for stale in stale {
            self.drop_node(&stale);
        }
        for visit in &visits {
            for child in visit.children.iter().chain(&visit.items) {
                self.parents.insert(child.clone(), visit.key.clone());
            }
        }
        self.parents.insert(root.clone(), key.to_string());
        if let Some(visit) = self.visits.get_mut(key)
            && !visit.items.contains(&root)
        {
            visit.items.push(root);
        }
        // A node that fails (a bad value) does not keep the others from showing this item.
        let mut failed = None;
        for visit in visits.iter().rev() {
            let kind = kinds.remove(&visit.key);
            if let Err(e) = self.refresh_with(surface, visit, true, kind) {
                failed.get_or_insert(e);
            }
        }
        self.start_live_signatures(surface, &visits);
        self.visits.extend(visits.into_iter().map(|v| (v.key.clone(), v)));
        for path in lists {
            if !self.lists.contains(&path) {
                self.lists.push(path);
            }
        }
        self.place_items(key, Some(index))?;
        match failed {
            Some(e) => Err(e),
            None => Ok(true),
        }
    }

    /// The shape of item `index` of the List at `key`: the control type of each of its
    /// components, by key relative to the item. Items of one shape reuse each other's elements
    /// without replacing any. `None` when the List (asked through `link`) has no such item. The
    /// traversal and control types are kept for building the item (`realize`), which follows.
    pub(crate) fn item_shape(&mut self, surface: &Surface, key: &str, index: usize, link: &Arc<ListLink>) -> Option<String> {
        let list = self.nodes.get(key)?.list.as_ref()?;
        if index >= list.count || !Arc::ptr_eq(link, &list.link) {
            return None;
        }
        let (id, base, item_index) = list.item(index);
        let (visits, lists) = item_traversal(surface, &id, &base, item_index);
        let mut kinds = HashMap::new();
        let mut shape = Vec::with_capacity(visits.len());
        for visit in &visits {
            let (reads, errors, block) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()), a2ui_core::agent::BlockCell::default());
            let scope = surface.scope(&visit.base, visit.index).recording(&reads).reporting(&errors).blocking(&block);
            // Inside a List item, by definition.
            let kind = element_kind(&surface.components[&visit.id], &scope, true);
            shape.push(format!("{}={kind}", visit.key.strip_prefix(base.as_str()).unwrap_or(&visit.key)));
            kinds.insert(visit.key.clone(), Kind { kind, reads: reads.into_inner(), errors: errors.into_inner(), block: block.get() });
        }
        self.shaped = Some(Shaped { list: key.to_string(), index, visits, lists, kinds });
        Some(shape.join(";"))
    }

    /// Builds the items asked for while the renderer was busy into the containers handed out.
    pub fn realize_deferred(&mut self, surface: &Surface, key: &str) -> Result<()> {
        let Some(link) = self.nodes.get(key).and_then(|n| n.list.as_ref()).map(|l| l.link.clone()) else { return Ok(()) };
        let deferred = std::mem::take(&mut *link.deferred.lock().unwrap());
        // An item that fails does not keep the others from being built.
        let mut failed = Ok(());
        for (index, container) in deferred {
            let Ok(container) = container.get() else { continue };
            if let Err(e) = self.realize(surface, key, index, &link, &container) {
                failed = failed.and(Err(e));
            }
        }
        failed
    }

    /// Parks the items whose containers the repeater gave back.
    fn collect_recycled(&mut self, key: &str) {
        let Some(list) = self.nodes.get(key).and_then(|n| n.list.as_ref()) else { return };
        let recycled = std::mem::take(&mut *list.link.recycled.lock().unwrap());
        for container in recycled {
            let list = self.nodes.get_mut(key).and_then(|n| n.list.as_mut()).unwrap();
            let Some(index) = list.realized.iter().find(|(_, c)| c.same(&container)).map(|(i, _)| *i) else { continue };
            list.realized.remove(&index);
            let (id, base, _) = list.item(index);
            self.pool_item(key, &key_of(&base, &id), &base, container);
        }
    }

    /// Takes the nodes of the item at `root` (its scope at `base`) out of the view and parks them
    /// with its container. Its elements stay in the container, ready to show another item.
    fn pool_item(&mut self, key: &str, root: &str, base: &str, container: Tracked<FrameworkElement>) {
        // The item's nodes, from its root down.
        let mut keys = Vec::new();
        let mut stack = vec![root.to_string()];
        while let Some(item) = stack.pop() {
            // A List inside forgets the items its repeater gave back (their nodes go with this
            // item, and are dropped when it is shown again).
            if let Some(list) = self.nodes.get_mut(&item).and_then(|n| n.list.as_mut()) {
                let recycled = std::mem::take(&mut *list.link.recycled.lock().unwrap());
                list.realized.retain(|_, c| !recycled.iter().any(|r| r.same(c)));
            }
            if let Some(visit) = self.visits.remove(&item) {
                stack.extend(visit.children.into_iter().chain(visit.items));
            }
            self.parents.remove(&item);
            keys.push(item);
        }
        // An open modal of the item closes: its content would show the next item.
        if self.dialog.as_ref().is_some_and(|(_, content, _)| keys.contains(content)) {
            if let Some((dialog, _, _)) = &self.dialog {
                let _ = dialog.Hide();
            }
            self.modal_closed();
        }
        let mut nodes = Vec::new();
        for item in keys {
            let Some(mut node) = self.nodes.remove(&item) else { continue };
            // A node outside the item's scope (a List inside it over an absolute path) is not
            // part of what the container shows next.
            let Some(relative) = item.strip_prefix(base).filter(|rest| rest.starts_with(['|', '/'])) else {
                detach_node(&node);
                continue;
            };
            // Another item's state is not this one's: what was touched, announced, played or
            // selected.
            node.touched = false;
            node.signature = None;
            stop_media(&node);
            node.applied.remove("media");
            if let Ok(tabs) = node.element.get().and_then(|e| e.cast::<TabView>()) {
                let _ = tabs.SetSelectedIndex(0);
            }
            // A List in the pool has no key: its repeater waits until the item is shown again.
            if let Some(list) = &node.list {
                list.link.key.lock().unwrap().clear();
            }
            nodes.push((relative.to_string(), node));
        }
        if let Some(visit) = self.visits.get_mut(key) {
            visit.items.retain(|k| k != root);
        }
        if let Some(list) = self.nodes.get_mut(key).and_then(|n| n.list.as_mut()) {
            list.pool.push(Pooled { container, nodes });
        }
    }

    /// Brings a List in line with what it shows: the repeater's items are the indices, added or
    /// removed at the end; other items altogether (other child ids or template) reset them.
    fn sync_list(&mut self, key: &str, component: &Component, scope: &Scope) -> Result<()> {
        let Some((items, count)) = list_items(component, scope) else { return Ok(()) };
        let horizontal = string_prop(component, "direction", scope) == "horizontal";
        let align = string_prop(component, "align", scope);
        let list = self.nodes.get_mut(key).and_then(|n| n.list.as_mut()).unwrap();
        *list.link.key.lock().unwrap() = key.to_string();
        // Items its repeater asked for while it was in the pool.
        if !list.link.deferred.lock().unwrap().is_empty() {
            crate::state::realize_later(list.link.renderer.clone(), list.link.surface.clone(), key.to_string());
        }
        (list.base, list.index) = (scope.base.to_string(), scope.index);
        let fits = list.items.fit(&items);
        list.items = items;
        list.source.resize(count);
        if !fits {
            // The elements built for the old items do not show the new ones.
            list.realized.clear();
            list.pool.clear();
            list.source.reset();
        }
        list.realized.retain(|i, _| *i < count);
        (list.count, list.horizontal, list.align) = (count, horizontal, align);
        self.place_items(key, None)
    }

    /// Puts each realized item's element (or only item `only`'s) in its container, and tells the
    /// container where it is.
    fn place_items(&self, key: &str, only: Option<usize>) -> Result<()> {
        let Some(list) = self.nodes.get(key).and_then(|n| n.list.as_ref()) else { return Ok(()) };
        for (index, container) in list.realized.iter().filter(|(i, _)| only.is_none_or(|only| **i == only)) {
            let container = container.get()?;
            let item: ItemContainer = container.cast()?;
            let root = self.nodes.get(&list.root(*index)).and_then(|n| n.element.get().ok());
            if !same_opt(item.Child().ok().as_ref(), root.as_ref()) {
                if let Some(root) = &root {
                    detach(root);
                }
                item.SetChild(as_ui(root.as_ref())?.as_ref())?;
            }
            if let Some(root) = &root {
                align_cross(root, list.horizontal, &list.align)?;
            }
            // The repeater adds no list semantics: each item says where it is in the list.
            AutomationProperties::SetLabeledBy(&container, root.as_ref().and_then(item_label).as_ref())?;
            AutomationProperties::SetPositionInSet(&container, *index as i32 + 1)?;
            AutomationProperties::SetSizeOfSet(&container, list.count as i32)?;
        }
        Ok(())
    }

    /// Whether the component at `key` is inside a List item: the List scrolls for it.
    fn in_list(&self, surface: &Surface, key: &str) -> bool {
        let mut current = self.parents.get(key);
        while let Some(parent) = current {
            let id = parent.rsplit_once('|').map_or(parent.as_str(), |(_, id)| id);
            if surface.component(id).is_some_and(|c| c.kind == "List") {
                return true;
            }
            current = self.parents.get(parent);
        }
        false
    }

    /// The live region (`@accessibility.live`) `key` belongs to: itself or its nearest ancestor.
    fn live_region(&self, key: &str) -> Option<String> {
        let mut current = Some(key.to_string());
        while let Some(key) = current {
            if self.nodes.get(&key).is_some_and(|n| n.live.is_some()) {
                return Some(key);
            }
            current = self.parents.get(&key).cloned();
        }
        None
    }

    /// Tells assistive technology (Narrator) that the content of changed live regions changed;
    /// setting `LiveSetting` alone announces nothing.
    fn raise_live_regions(&mut self) {
        let announce = std::mem::take(&mut self.announce);
        if announce.is_empty() || !AutomationPeer::ListenerExists(AutomationEvents::LiveRegionChanged).unwrap_or(false) {
            return;
        }
        let raise = |element: &FrameworkElement| match FrameworkElementAutomationPeer::CreatePeerForElement(element) {
            Ok(peer) => peer.RaiseAutomationEvent(AutomationEvents::LiveRegionChanged).is_ok(),
            Err(_) => false,
        };
        for (region, changed) in announce {
            let Some(node) = self.nodes.get(&region) else { continue };
            let Ok(element) = node.element.get() else { continue };
            if raise(&element) {
                continue;
            }
            // A region without an automation peer (a Card is a Border) cannot raise the event:
            // the changed elements inside it announce themselves, with the region's setting.
            let setting = node.live.unwrap_or(AutomationLiveSetting::Polite);
            for key in changed.iter().filter(|k| **k != region) {
                if let Some(element) = self.nodes.get(key).and_then(|n| n.element.get().ok()) {
                    let _ = AutomationProperties::SetLiveSetting(&element, setting);
                    raise(&element);
                }
            }
        }
    }

    /// The data model changed at `path`: updates only the nodes whose bindings read an
    /// overlapping path. Falls back to a full reconcile when the tree's shape may change (a
    /// template list's length, or a control type that depends on data).
    pub fn data_changed(&mut self, surface: &Surface, path: &str) -> Result<()> {
        if self.visits.is_empty() || self.lists.iter().any(|list| reshapes(path, list)) {
            return self.reconcile(surface);
        }
        let mut affected: Vec<Visit> = self
            .nodes
            .iter()
            .filter(|(_, node)| node.deps.iter().any(|dep| pointer::overlaps(path, dep)))
            .filter_map(|(key, _)| self.visits.get(key).cloned())
            .collect();
        affected.sort_by(|a, b| a.key.cmp(&b.key));
        for visit in &affected {
            if !self.refresh(surface, visit, false)? {
                return self.reconcile(surface);
            }
        }
        self.raise_live_regions();
        Ok(())
    }

    /// Creates or updates the node of one visit, recording the data paths it reads. Returns
    /// false, without changes, when the control type changed and `replace` is not allowed.
    fn refresh(&mut self, surface: &Surface, visit: &Visit, replace: bool) -> Result<bool> {
        self.refresh_with(surface, visit, replace, None)
    }

    /// `refresh`, with the control type evaluated ahead (`item_shape`) when there is one.
    fn refresh_with(&mut self, surface: &Surface, visit: &Visit, replace: bool, ahead: Option<Kind>) -> Result<bool> {
        let component = &surface.components[&visit.id];
        let (ahead, reads, errors, block) = match ahead {
            Some(k) => (Some(k.kind), k.reads, k.errors, k.block),
            None => (None, Vec::new(), Vec::new(), a2ui_core::agent::Block::default()),
        };
        let (reads, errors, block) = (RefCell::new(reads), RefCell::new(errors), a2ui_core::agent::BlockCell::new(block));
        // A node created now is a new binding: it tries again an agent call that failed elsewhere.
        let new_node = !self.nodes.contains_key(&visit.key);
        let scope = surface.scope(&visit.base, visit.index).recording(&reads).reporting(&errors).blocking(&block).fresh(new_node);
        let kind = match ahead {
            Some(kind) => kind,
            None => element_kind(component, &scope, self.in_list(surface, &visit.key)),
        };
        if self.nodes.get(&visit.key).is_some_and(|n| n.kind != kind) {
            if !replace {
                return Ok(false);
            }
            if let Some(old) = self.nodes.remove(&visit.key) {
                detach_node(&old);
            }
        }
        if !self.nodes.contains_key(&visit.key) {
            let node = self.create(&kind, visit)?;
            self.nodes.insert(visit.key.clone(), node);
        }
        let children: Vec<(FrameworkElement, Option<f64>, bool)> = visit
            .children
            .iter()
            .filter_map(|k| {
                let n = self.nodes.get(k)?;
                Some((n.element.get().ok()?, weight_of(surface, k), shrinkable(&n.kind)))
            })
            .collect();
        let target = self.target(visit);
        let node = self.nodes.get_mut(&visit.key).unwrap();
        node.target.set(target.clone());
        update(node, component, &scope, &children)?;
        accessibility(&node.element.get()?, component, &scope)?;
        if node.custom {
            let properties: serde_json::Map<String, Value> =
                component.props.iter().map(|(name, value)| (name.clone(), eval(value, &scope))).collect();
            let properties = Value::Object(properties).to_string();
            let children: Vec<(String, UIElement)> = visit
                .children
                .iter()
                .filter_map(|k| {
                    let id = k.rsplit_once('|').map_or(k.as_str(), |(_, id)| id).to_string();
                    Some((id, self.nodes.get(k)?.element.get().ok()?.cast().ok()?))
                })
                .collect();
            // Asked again when what it shows changes: its properties, or a child element.
            // A reused element shows another item: asked again even with the same properties.
            let signature =
                format!("{}{properties}{:?}", visit.key, children.iter().map(|(_, e)| e.as_raw()).collect::<Vec<_>>());
            let node = self.nodes.get_mut(&visit.key).unwrap();
            if fresh(node, "custom", &signature) {
                let catalog = a2ui_core::schema::catalog_of(component, &surface.catalogs, surface.default_catalog())
                    .map(|c| c.id.clone())
                    .unwrap_or_default();
                self.requests.push(ComponentRequest {
                    target: node.target.clone(),
                    kind: component.kind.clone(),
                    catalog,
                    properties,
                    container: node.element.get()?.cast()?,
                    children,
                });
            }
        }
        if kind.starts_with("List") {
            self.sync_list(&visit.key, component, &scope)?;
        }
        let node = self.nodes.get_mut(&visit.key).unwrap();
        node.live = match component.prop("@accessibility").and_then(|a| a.get("live")).and_then(Value::as_str) {
            Some("polite") => Some(AutomationLiveSetting::Polite),
            Some("assertive") => Some(AutomationLiveSetting::Assertive),
            _ => None,
        };
        // Inside a live region, a change of what this node shows is announced (not its creation).
        if let Some(region) = self.live_region(&visit.key) {
            let signature = content_signature(component, &scope);
            let node = self.nodes.get_mut(&visit.key).unwrap();
            if node.signature.is_some_and(|old| old != signature) {
                self.announce.entry(region).or_default().push(visit.key.clone());
            }
            node.signature = Some(signature);
        }
        self.errors.extend(errors.into_inner());
        let node = self.nodes.get_mut(&visit.key).unwrap();
        let mut deps = reads.into_inner();
        deps.sort();
        deps.dedup();
        node.deps = deps;
        Ok(true)
    }

    fn target(&self, visit: &Visit) -> Target {
        Target {
            renderer: self.renderer.clone(),
            surface: self.surface.clone(),
            key: visit.key.clone(),
            component: visit.id.clone(),
            base: visit.base.clone(),
            index: visit.index,
        }
    }

    /// Opens the modal at `key`, showing the element of its `content` child.
    pub fn open_modal(&mut self, key: &str) -> Result<()> {
        if self.dialog.is_some() {
            return Ok(());
        }
        let Some(node) = self.nodes.get(key) else { return Ok(()) };
        let Some(visit) = self.visits.get(key).cloned() else { return Ok(()) };
        let Some(content_key) = visit.children.get(1).cloned() else { return Ok(()) };
        let Some(content) = self.nodes.get(&content_key).and_then(|n| n.element.get().ok()) else { return Ok(()) };
        let dialog = ContentDialog::new()?;
        dialog.SetXamlRoot(&node.element.get()?.XamlRoot()?)?;
        detach(&content);
        dialog.SetContent(&content)?;
        dialog.SetCloseButtonText(&HSTRING::from("Close"))?;
        let target = Target { key: key.to_string(), ..self.target(&visit) };
        let closed = dialog.Closed(move |_, _| {
            let target = target.clone();
            dispatch(target.renderer.clone(), move |state| {
                state.modal_closed(&target.surface);
                Vec::new()
            });
        })?;
        let _ = dialog.ShowAsync()?;
        self.dialog = Some((dialog, content_key, closed));
        Ok(())
    }

    pub fn modal_closed(&mut self) {
        if let Some((dialog, _, _)) = self.dialog.take() {
            let _ = dialog.SetContent(None::<&IInspectable>);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Element creation (once per node); `update` sets everything that can change.

    fn create(&self, kind: &str, visit: &Visit) -> Result<Node> {
        let target = TargetCell(Arc::new(Mutex::new(self.target(visit))));
        // Handlers are registered for as long as their element lives (`keep`): they hold
        // nothing of it, and a revoker would hold it natively.
        let mut inner = None;
        let mut flex = None;
        let mut custom = false;
        let mut list = None;
        let element: FrameworkElement = match kind {
            "Text" => {
                let text = TextBlock::new()?;
                text.SetTextWrapping(TextWrapping::Wrap)?;
                text.cast()?
            }
            "Image:avatar" => Border::new()?.cast()?,
            k if k.starts_with("Image") => Image::new()?.cast()?,
            "Icon:svg" => Border::new()?.cast()?,
            "Icon" => FontIcon::new()?.cast()?,
            "Text:rich" => {
                let text = RichTextBlock::new()?;
                text.SetTextWrapping(TextWrapping::Wrap)?;
                text.cast()?
            }
            "Video" => {
                let player = MediaPlayerElement::new()?;
                player.SetAreTransportControlsEnabled(true)?;
                player.SetAutoPlay(false)?;
                player.SetHeight(200.0)?;
                // The full control bar needs ~450 px; the compact one fits narrow surfaces.
                let controls = player.TransportControls()?;
                controls.SetIsCompact(true)?;
                controls.SetIsZoomButtonVisible(false)?;
                player.cast()?
            }
            "AudioPlayer" => {
                // Description above a player that shows only its transport controls.
                let panel = StackPanel::new()?;
                panel.SetSpacing(4.0)?;
                let description = TextBlock::new()?;
                description.SetTextWrapping(TextWrapping::Wrap)?;
                let player = MediaPlayerElement::new()?;
                player.SetAreTransportControlsEnabled(true)?;
                player.SetAutoPlay(false)?;
                player.SetHeight(72.0)?;
                let controls = player.TransportControls()?;
                controls.SetIsCompact(true)?;
                controls.SetIsZoomButtonVisible(false)?;
                panel.Children()?.Append(&description)?;
                panel.Children()?.Append(&player)?;
                inner = Some(panel.clone().cast()?);
                panel.cast()?
            }
            "Row" | "Column" => {
                let (panel, handle) = flex::new_panel()?;
                flex = Some(handle);
                panel.cast()?
            }
            "List" | "List:inline" | "List:horizontal" => {
                // Only the items in view are in the tree: an item is built when the repeater
                // shows it. A vertical List inside another List's item uses that List's scrolling.
                let repeater = ItemsRepeater::new()?;
                let layout = StackLayout::new()?;
                layout.SetSpacing(SPACING)?;
                repeater.SetLayout(&layout)?;
                // Tab visits every control in the List (the repeater's default stops at one).
                repeater.SetTabFocusNavigation(KeyboardNavigationMode::Local)?;
                // The repeater makes an item's data (its index) the container's DataContext;
                // what is inside, a host's element among it, inherits the page's instead.
                keep(repeater.ElementPrepared(|_, args| {
                    if let Some(args) = args.as_ref()
                        && let (Ok(element), Ok(property)) = (args.Element(), FrameworkElement::DataContextProperty())
                        && let Ok(object) = element.cast::<IDependencyObject>()
                    {
                        let _ = crate::markup::clear_value(&object, &property);
                    }
                })?);
                let link = Arc::new(ListLink {
                    renderer: self.renderer.clone(),
                    owner: self.owner.clone(),
                    surface: self.surface.clone(),
                    key: Mutex::new(visit.key.clone()),
                    recycled: Mutex::new(Vec::new()),
                    deferred: Mutex::new(Vec::new()),
                    shapes: Mutex::new(HashSet::new()),
                });
                let source = IndexVector::new();
                repeater.SetItemsSource(&source.to_interface::<IInspectable>())?;
                list = Some(LazyList {
                    link: link.clone(),
                    items: Items::Children(Vec::new()),
                    count: 0,
                    base: visit.base.clone(),
                    index: visit.index,
                    horizontal: kind == "List:horizontal",
                    align: String::new(),
                    source,
                    realized: BTreeMap::new(),
                    pool: Vec::new(),
                });
                let shapes = link.clone();
                let items =
                    RecyclingElementFactory::new(
                    RecyclePool::new(ITEM_TEMPLATE, self.owner.clone()),
                    Box::new(move |data| item_shape_key(&shapes, data)),
                    self.owner.clone(),
                )?;
                repeater.SetItemTemplate(&IElementFactory::from(TemplateFactory { link, items }))?;
                inner = Some(repeater.cast()?);
                if kind == "List:inline" {
                    repeater.cast()?
                } else {
                    let scroll = ScrollViewer::new()?;
                    scroll.SetContent(&repeater)?;
                    scroll.cast()?
                }
            }
            "Card" => {
                let card = Border::new()?;
                card.SetCornerRadius(CornerRadius { TopLeft: 8.0, TopRight: 8.0, BottomRight: 8.0, BottomLeft: 8.0 })?;
                card.SetPadding(Thickness { Left: 16.0, Top: 16.0, Right: 16.0, Bottom: 16.0 })?;
                card.SetBorderThickness(Thickness { Left: 1.0, Top: 1.0, Right: 1.0, Bottom: 1.0 })?;
                if let Some(style) = self.theme_style(CARD_STYLE) {
                    card.SetStyle(&style)?;
                }
                card.cast()?
            }
            "Tabs" => {
                let tabs = TabView::new()?;
                tabs.SetIsAddTabButtonVisible(false)?;
                tabs.SetCanReorderTabs(false)?;
                tabs.cast()?
            }
            // The trigger opens the modal: see `RendererState::activate`.
            "Modal" => Border::new()?.cast()?,
            "Divider:horizontal" | "Divider:vertical" => {
                let line = Rectangle::new()?;
                if let Some(style) = self.theme_style(DIVIDER_STYLE) {
                    line.SetStyle(&style)?;
                }
                if kind.ends_with("horizontal") {
                    line.SetHeight(1.0)?;
                } else {
                    line.SetWidth(1.0)?;
                }
                line.cast()?
            }
            "Button" => {
                let button = Button::new()?;
                let target = target.clone();
                keep(button.Click(move |_, _| {
                    let target = target.get();
                    dispatch(target.renderer.clone(), move |state| state.activate(&target));
                })?);
                button.cast()?
            }
            "TextField:text" | "TextField:longText" => {
                let text = TextBox::new()?;
                if kind.ends_with("longText") {
                    text.SetAcceptsReturn(true)?;
                    text.SetTextWrapping(TextWrapping::Wrap)?;
                    text.SetMinHeight(80.0)?;
                }
                let target = target.clone();
                keep(text.TextChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<TextBox>()) else { return };
                    let Ok(text) = sender.Text() else { return };
                    write_value(&target, Value::String(text.to_string_lossy()));
                })?);
                text.cast()?
            }
            "TextField:obscured" => {
                let password = PasswordBox::new()?;
                let target = target.clone();
                keep(password.PasswordChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<PasswordBox>()) else { return };
                    let Ok(text) = sender.Password() else { return };
                    write_value(&target, Value::String(text.to_string_lossy()));
                })?);
                password.cast()?
            }
            "TextField:number" => {
                let number = NumberBox::new()?;
                let target = target.clone();
                keep(number.ValueChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let Ok(value) = sender.Value() else { return };
                    write_value(&target, number_value(value));
                })?);
                number.cast()?
            }
            "CheckBox" => {
                let check = CheckBox::new()?;
                for checked in [true, false] {
                    let target = target.clone();
                    let handler = move |_: windows_core::Ref<IInspectable>, _: windows_core::Ref<RoutedEventArgs>| {
                        write_value(&target, Value::Bool(checked));
                    };
                    keep(if checked { check.Checked(handler)? } else { check.Unchecked(handler)? });
                }
                check.cast()?
            }
            "ChoicePicker:radio" => {
                let radios = RadioButtons::new()?;
                let target = target.clone();
                keep(radios.SelectionChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<RadioButtons>()) else { return };
                    let Ok(index) = sender.SelectedIndex() else { return };
                    let target = target.get();
                    dispatch(target.renderer.clone(), move |state| state.choose(&target, index, true, true));
                })?);
                radios.cast()?
            }
            "ChoicePicker:checkbox" | "ChoicePicker:chips" | "ChoicePicker:chipsSingle" => {
                let panel: Panel = if kind == "ChoicePicker:checkbox" {
                    let stack = StackPanel::new()?;
                    stack.SetSpacing(4.0)?;
                    stack.cast()?
                } else {
                    // Chips wrap onto further lines.
                    let (panel, handle) = flex::new_panel()?;
                    handle.set(Flex { horizontal: true, wrap: true, spacing: 4.0, ..Flex::default() });
                    panel
                };
                inner = Some(panel.clone());
                panel.cast()?
            }
            "Slider" => {
                let slider = Slider::new()?;
                // A slider has no natural width; keep it usable when centered.
                slider.SetMinWidth(160.0)?;
                let target = target.clone();
                keep(slider.ValueChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<Slider>()) else { return };
                    let Ok(value) = sender.Value() else { return };
                    write_value(&target, number_value(value));
                })?);
                slider.cast()?
            }
            "DateTimeInput:date" => {
                let picker = CalendarDatePicker::new()?;
                let target = target.clone();
                keep(picker.DateChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let date = sender.Date().ok().map(crate::dates::from_datetime);
                    let target = target.get();
                    dispatch(target.renderer.clone(), move |state| state.write_date(&target, Some(date), None));
                })?);
                picker.cast()?
            }
            "DateTimeInput:time" => {
                let picker = TimePicker::new()?;
                let target = target.clone();
                keep(picker.SelectedTimeChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let time = sender.SelectedTime().ok().map(crate::dates::from_timespan);
                    let target = target.get();
                    dispatch(target.renderer.clone(), move |state| state.write_date(&target, None, Some(time)));
                })?);
                picker.cast()?
            }
            "DateTimeInput:both" => {
                // Date and time side by side, the time on a second line when narrow.
                let (panel, handle) = flex::new_panel()?;
                handle.set(Flex { horizontal: true, wrap: true, spacing: SPACING as f32, ..Flex::default() });
                let date = CalendarDatePicker::new()?;
                let time = TimePicker::new()?;
                let t = target.clone();
                keep(date.DateChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let date = sender.Date().ok().map(crate::dates::from_datetime);
                    let t = t.get();
                    dispatch(t.renderer.clone(), move |state| state.write_date(&t, Some(date), None));
                })?);
                let t = target.clone();
                keep(time.SelectedTimeChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let value = sender.SelectedTime().ok().map(crate::dates::from_timespan);
                    let t = t.get();
                    dispatch(t.renderer.clone(), move |state| state.write_date(&t, None, Some(value)));
                })?);
                panel.Children()?.Append(&date)?;
                panel.Children()?.Append(&time)?;
                inner = Some(panel.clone().cast()?);
                panel.cast()?
            }
            _ => {
                // A type the renderer does not draw (a custom catalog's): the host draws it in
                // this presenter (`ComponentRequested`). Until it does, the presenter shows the
                // type name, as it shows any string content.
                let container = ContentPresenter::new()?;
                container.SetContent(&type_label(kind))?;
                custom = true;
                container.cast()?
            }
        };
        let element = Tracked::new(self.owner.as_ref(), &element)?;
        let inner = inner.map(|inner| Tracked::new(self.owner.as_ref(), &inner)).transpose()?;
        Ok(Node { kind: kind.to_string(), element, inner, layout: String::new(), touched: false, applied: HashMap::new(), flex, deps: Vec::new(), style_key: None, live: None, signature: None, custom, target, list })
    }
}

// ---------------------------------------------------------------------------------------------
// Traversal

fn key_of(base: &str, id: &str) -> String {
    format!("{base}|{id}")
}

/// Visits every component reachable from `start` (pre-order, explicit stack, cycle-safe). A
/// List's items are visited only when realized (`nodes`). Also returns the data paths
/// of the template lists it met.
fn traverse(surface: &Surface, start: (String, String, Option<usize>), nodes: &HashMap<String, Node>) -> (Vec<Visit>, Vec<String>) {
    let mut visits = Vec::new();
    let mut lists = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![start];
    while let Some((id, base, index)) = stack.pop() {
        let key = key_of(&base, &id);
        let Some(component) = surface.component(&id) else { continue };
        if !seen.insert(key.clone()) {
            continue;
        }
        let scope = surface.scope(&base, index);
        let (refs, item_refs) = match (component.kind.as_str(), list_items(component, &scope)) {
            ("List", Some((items, count))) => {
                // Only the items realized (a List in a reused item keeps them: they show the same
                // indices of its new data list).
                let realized = nodes.get(&key).and_then(|n| n.list.as_ref()).filter(|l| l.items.fit(&items));
                let item_refs = realized
                    .map(|l| l.realized.keys().filter(|i| **i < count).map(|i| item_of(&items, *i, &base, index)).collect())
                    .unwrap_or_default();
                if let Items::Template { path, .. } = items {
                    lists.push(path);
                }
                (Vec::new(), item_refs)
            }
            _ => (child_refs(component, &scope, &mut lists), Vec::new()),
        };
        let keys = |refs: &[(String, String, Option<usize>)]| -> Vec<String> {
            refs.iter()
                .filter(|(child, child_base, _)| surface.component(child).is_some() && !seen.contains(&key_of(child_base, child)))
                .map(|(child, child_base, _)| key_of(child_base, child))
                .collect()
        };
        let (children, items) = (keys(&refs), keys(&item_refs));
        for (child, child_base, child_index) in refs.into_iter().chain(item_refs).rev() {
            stack.push((child, child_base, child_index));
        }
        visits.push(Visit { key, id, base, index, children, items });
    }
    (visits, lists)
}

/// The components of a List item (`component` in the scope at `base` and `index`), without the
/// items of the Lists inside it.
fn item_traversal(surface: &Surface, component: &str, base: &str, index: Option<usize>) -> (Vec<Visit>, Vec<String>) {
    traverse(surface, (component.to_string(), base.to_string(), index), &HashMap::new())
}

/// What a List shows, and how many items.
fn list_items(component: &Component, scope: &Scope) -> Option<(Items, usize)> {
    match component.prop("children")? {
        Value::Array(ids) => {
            let ids: Vec<String> = ids.iter().filter_map(|id| id.as_str().map(str::to_string)).collect();
            let count = ids.len();
            Some((Items::Children(ids), count))
        }
        Value::Object(_) => {
            let (component, path, count) = template_of(component, scope)?;
            Some((Items::Template { component, path }, count))
        }
        _ => None,
    }
}

/// Item `i` of a List whose own scope is at `base` and `index`: its component, and the base and
/// index of its scope (a child shares the List's; a template's item has its data list item's).
fn item_of(items: &Items, i: usize, base: &str, index: Option<usize>) -> (String, String, Option<usize>) {
    match items {
        Items::Children(ids) => (ids.get(i).cloned().unwrap_or_default(), base.to_string(), index),
        Items::Template { component, path } => (component.clone(), item_base(path, i), Some(i)),
    }
}

/// The template of a component whose `children` repeat over a data list: the template
/// component, the list's data path and its length.
fn template_of(component: &Component, scope: &Scope) -> Option<(String, String, usize)> {
    let template = component.prop("children")?.as_object()?;
    let id = template.get("componentId")?.as_str()?;
    let path = pointer::resolve(scope.base, template.get("path")?.as_str()?);
    let count = pointer::get(scope.data, &path).and_then(Value::as_array).map_or(0, Vec::len);
    Some((id.to_string(), path, count))
}

/// The data path of item `index` of the list at `path`: the base of its template's scope.
fn item_base(path: &str, index: usize) -> String {
    format!("{}/{index}", path.trim_end_matches('/'))
}

/// Whether a change at `changed` can alter the length of the template list at `list`: it
/// replaces the list or an ancestor, or one item. Changes inside an item cannot.
fn reshapes(changed: &str, list: &str) -> bool {
    pointer::overlaps(changed, list) && pointer::tokens(changed).len() <= pointer::tokens(list).len() + 1
}

/// `(component id, template scope, item index)` of each child, in display order.
fn child_refs(component: &Component, scope: &Scope, lists: &mut Vec<String>) -> Vec<(String, String, Option<usize>)> {
    let same = |id: &Value| id.as_str().map(|id| (id.to_string(), scope.base.to_string(), scope.index));
    match component.kind.as_str() {
        "Card" | "Button" => component.prop("child").and_then(same).into_iter().collect(),
        "Modal" => ["trigger", "content"].iter().filter_map(|p| component.prop(p).and_then(same)).collect(),
        "Tabs" => component
            .prop("tabs")
            .and_then(Value::as_array)
            .map(|tabs| tabs.iter().filter_map(|t| t.get("child").and_then(same)).collect())
            .unwrap_or_default(),
        "Row" | "Column" | "List" => match component.prop("children") {
            Some(Value::Array(ids)) => ids.iter().filter_map(same).collect(),
            Some(Value::Object(_)) => {
                let Some((id, path, count)) = template_of(component, scope) else { return Vec::new() };
                let refs = (0..count).map(|i| (id.clone(), item_base(&path, i), Some(i))).collect();
                lists.push(path);
                refs
            }
            _ => Vec::new(),
        },
        _ => custom_child_refs(component, scope, lists),
    }
}

/// The children of a custom component: the components its catalog types as `ComponentId`, a
/// `ChildList` template expanded over its data list.
fn custom_child_refs(component: &Component, scope: &Scope, lists: &mut Vec<String>) -> Vec<(String, String, Option<usize>)> {
    let Some(catalogs) = scope.catalogs else { return Vec::new() };
    let default = scope.catalog.unwrap_or(a2ui_core::protocol::BASIC_CATALOG_ID);
    let props = Value::Object(component.props.clone());
    let mut refs = Vec::new();
    for (id, path) in a2ui_core::schema::references(component, catalogs, default) {
        let template = path.strip_suffix("/componentId").and_then(|p| props.pointer(p)).and_then(|t| t.get("path")).and_then(Value::as_str);
        match template {
            Some(data_path) => {
                let list_path = pointer::resolve(scope.base, data_path);
                let count = pointer::get(scope.data, &list_path).and_then(Value::as_array).map_or(0, Vec::len);
                lists.push(list_path.clone());
                refs.extend((0..count).map(|i| (id.clone(), item_base(&list_path, i), Some(i))));
            }
            None => refs.push((id, scope.base.to_string(), scope.index)),
        }
    }
    refs
}

fn weight_of(surface: &Surface, key: &str) -> Option<f64> {
    let id = key.rsplit_once('|').map_or(key, |(_, id)| id);
    surface.component(id)?.prop("weight")?.as_f64()
}

/// Control type for a component; a change here replaces the element.
/// `in_list`: the component is inside a List item (a vertical List there scrolls with that List).
fn element_kind(component: &Component, scope: &Scope, in_list: bool) -> String {
    let variant = |name: &str| component.prop(name).map(|v| eval_string(v, scope)).unwrap_or_default();
    let kind = component.kind.as_str();
    match kind {
        "Text" if !markdown::is_plain(&markdown::parse(&variant("text"))) => "Text:rich".into(),
        "Image" if variant("variant") == "avatar" => "Image:avatar".into(),
        "List" if variant("direction") == "horizontal" => "List:horizontal".into(),
        "List" if in_list => "List:inline".into(),
        "Icon" if component.prop("name").is_some_and(|n| n.get("svgPath").is_some()) => "Icon:svg".into(),
        "Divider" => format!("Divider:{}", if variant("axis") == "vertical" { "vertical" } else { "horizontal" }),
        "TextField" => match variant("variant").as_str() {
            "number" => "TextField:number".into(),
            "obscured" => "TextField:obscured".into(),
            "longText" => "TextField:longText".into(),
            _ => "TextField:text".into(),
        },
        "ChoicePicker" => {
            let single = variant("variant") != "multipleSelection";
            match (variant("displayStyle") == "chips", single) {
                (true, true) => "ChoicePicker:chipsSingle".into(),
                (true, false) => "ChoicePicker:chips".into(),
                (false, true) => "ChoicePicker:radio".into(),
                (false, false) => "ChoicePicker:checkbox".into(),
            }
        }
        "DateTimeInput" => {
            let date = component.prop("enableDate").is_some_and(|v| eval_bool(v, scope));
            let time = component.prop("enableTime").is_some_and(|v| eval_bool(v, scope));
            match (date, time) {
                (true, true) => "DateTimeInput:both".into(),
                (false, true) => "DateTimeInput:time".into(),
                _ => "DateTimeInput:date".into(),
            }
        }
        _ => kind.to_string(),
    }
}

// ---------------------------------------------------------------------------------------------
// Updates

fn string_prop(component: &Component, name: &str, scope: &Scope) -> String {
    component.prop(name).map(|v| eval_string(v, scope)).unwrap_or_default()
}

/// Records `value` for `key`; true when it differs from what was applied last.
fn fresh(node: &mut Node, key: &str, value: &str) -> bool {
    if node.applied.get(key).map(String::as_str) == Some(value) {
        return false;
    }
    node.applied.insert(key.to_string(), value.to_string());
    true
}

fn update(
    node: &mut Node,
    component: &Component,
    scope: &Scope,
    children: &[(FrameworkElement, Option<f64>, bool)],
) -> Result<()> {
    let element = node.element.get()?;
    let text = |name: &str| string_prop(component, name, scope);
    let header = |name: &str| -> Option<IInspectable> {
        let label = text(name);
        (!label.is_empty()).then(|| boxed(&label))
    };
    match node.kind.as_str() {
        "Text" => {
            let block: TextBlock = element.cast()?;
            let (content, style) = markdown_lite(&text("text"), &text("variant"));
            set_if_changed_text(&block, &content)?;
            if fresh(node, "style", style) {
                // Body text keeps the implicit TextBlock style.
                set_named_style(node, (style != "BodyTextBlockStyle").then_some(style))?;
            }
        }
        "Image:avatar" => {
            if !fresh(node, "image", &text("url")) {
                return Ok(());
            }
            let border: Border = element.cast()?;
            border.SetWidth(40.0)?;
            border.SetHeight(40.0)?;
            border.SetCornerRadius(CornerRadius { TopLeft: 20.0, TopRight: 20.0, BottomRight: 20.0, BottomLeft: 20.0 })?;
            let brush = ImageBrush::new()?;
            if let Some(source) = bitmap(&text("url")) {
                brush.SetImageSource(&source)?;
            }
            brush.SetStretch(Stretch::UniformToFill)?;
            border.SetBackground(&brush)?;
        }
        k if k.starts_with("Image") => {
            if !fresh(node, "image", &format!("{}|{}|{}", text("url"), text("fit"), text("variant"))) {
                return Ok(());
            }
            let image: Image = element.cast()?;
            // Without a picture (an element reused from another item) it shows none.
            match bitmap(&text("url")) {
                Some(source) => image.SetSource(&source)?,
                None => image.SetSource(None::<&ImageSource>)?,
            }
            image.SetStretch(match text("fit").as_str() {
                "contain" | "scaleDown" => Stretch::Uniform,
                "cover" => Stretch::UniformToFill,
                "none" => Stretch::None,
                _ => Stretch::Fill,
            })?;
            match text("variant").as_str() {
                "icon" => {
                    image.SetWidth(24.0)?;
                    image.SetHeight(24.0)?;
                }
                variant => {
                    image.SetWidth(f64::NAN)?;
                    image.SetHeight(match variant {
                        "smallFeature" => 64.0,
                        "largeFeature" => 200.0,
                        "header" => 180.0,
                        _ => 120.0,
                    })?;
                }
            }
        }
        "Icon" => {
            let icon: FontIcon = element.cast()?;
            let name = text("name");
            if fresh(node, "glyph", &name) {
                icon.SetGlyph(&HSTRING::from(glyph(&name)))?;
                icon.SetFontSize(20.0)?;
            }
        }
        "Icon:svg" => {
            let border: Border = element.cast()?;
            let path = component.prop("name").and_then(|n| n.get("svgPath")).map(|p| eval_string(p, scope)).unwrap_or_default();
            if !fresh(node, "svg", &path) {
                return Ok(());
            }
            let xaml = format!(
                "<PathIcon xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" Data=\"{}\"/>",
                xml_escape(&path)
            );
            if let Ok(icon) = XamlReader::Load(&HSTRING::from(xaml)).and_then(|i| i.cast::<UIElement>()) {
                border.SetChild(&icon)?;
            }
            border.SetWidth(20.0)?;
            border.SetHeight(20.0)?;
        }
        "Text:rich" => {
            let content = text("text");
            let variant = text("variant");
            if fresh(node, "text", &format!("{variant}|{content}")) {
                let rich: RichTextBlock = element.cast()?;
                rich.SetFontSize(if variant == "caption" { 12.0 } else { 14.0 })?;
                let blocks = rich.Blocks()?;
                blocks.Clear()?;
                for xaml in markdown_xaml(&content) {
                    blocks.Append(&XamlReader::Load(&HSTRING::from(xaml))?.cast::<Block>()?)?;
                }
            }
        }
        "Video" => {
            let url = text("url");
            let poster = text("posterUrl");
            if fresh(node, "media", &format!("{url}|{poster}")) {
                let player: MediaPlayerElement = element.cast()?;
                set_media_source(&player, &url)?;
                let poster = bitmap(&poster).map(|b| b.cast::<ImageSource>()).transpose()?;
                player.SetPosterSource(poster.as_ref())?;
            }
        }
        "AudioPlayer" => {
            let items = node.inner()?.Children()?;
            let description: TextBlock = items.GetAt(0)?.cast()?;
            let label = text("description");
            set_if_changed_text(&description, &label)?;
            description.SetVisibility(if label.is_empty() { Visibility::Collapsed } else { Visibility::Visible })?;
            if fresh(node, "media", &text("url")) {
                set_media_source(&items.GetAt(1)?.cast()?, &text("url"))?;
            }
        }
        "Row" | "Column" => {
            layout_linear(node, &element.cast()?, node.kind == "Row", children, &text("justify"), &text("align"))?;
        }
        "List" | "List:inline" | "List:horizontal" => {
            let repeater: ItemsRepeater = node.inner()?.cast()?;
            let horizontal = node.kind == "List:horizontal";
            let layout: StackLayout = repeater.Layout()?.cast()?;
            layout.SetOrientation(if horizontal { Orientation::Horizontal } else { Orientation::Vertical })?;
            if horizontal {
                let scroll: ScrollViewer = element.cast()?;
                scroll.SetHorizontalScrollBarVisibility(ScrollBarVisibility::Auto)?;
                scroll.SetHorizontalScrollMode(ScrollMode::Enabled)?;
                scroll.SetVerticalScrollBarVisibility(ScrollBarVisibility::Disabled)?;
            }
            // The items are placed by the view (`sync_list`).
        }
        "Card" => {
            let card: Border = element.cast()?;
            set_border_child(&card, children.first().map(|(e, _, _)| e))?;
        }
        "Tabs" => {
            let tabs: TabView = element.cast()?;
            let items = tabs.TabItems()?;
            let titles = tab_titles(component, scope);
            while (items.Size()? as usize) > titles.len() {
                items.RemoveAt(items.Size()? - 1)?;
            }
            while (items.Size()? as usize) < titles.len() {
                let item = TabViewItem::new()?;
                item.SetIsClosable(false)?;
                items.Append(&item.cast::<IInspectable>()?)?;
            }
            for (i, title) in titles.iter().enumerate() {
                let item: TabViewItem = items.GetAt(i as u32)?.cast()?;
                if fresh(node, &format!("tab{i}"), title) {
                    item.SetHeader(&boxed(title))?;
                }
                if let Some((child, _, _)) = children.get(i)
                    && !same_opt(item.Content().ok().as_ref(), Some(child)) {
                        detach(child);
                        item.SetContent(child)?;
                    }
            }
        }
        "Modal" => {
            let host: Border = element.cast()?;
            set_border_child(&host, children.first().map(|(e, _, _)| e))?;
        }
        "Divider:horizontal" | "Divider:vertical" => {}
        "Button" => {
            let button: Button = element.cast()?;
            if let Some((child, _, _)) = children.first()
                && !same_opt(button.Content().ok().as_ref(), Some(child)) {
                    detach(child);
                    button.SetContent(child)?;
                }
            let variant = text("variant");
            if fresh(node, "variant", &variant) {
                // The default variant keeps the implicit Button style.
                let style = match variant.as_str() {
                    "primary" => Some("AccentButtonStyle"),
                    "borderless" => Some("SubtleButtonStyle"),
                    _ => None,
                };
                set_named_style(node, style)?;
            }
            let ok = component.prop("@checks").is_none_or(|c| first_failed_check(c, scope).is_none());
            if fresh(node, "enabled", if ok { "1" } else { "0" }) {
                button.SetIsEnabled(ok)?;
            }
        }
        "TextField:text" | "TextField:longText" => {
            let field: TextBox = element.cast()?;
            if fresh(node, "label", &text("label")) {
                field.SetHeader(header("label").as_ref())?;
            }
            if fresh(node, "placeholder", &text("placeholder")) {
                field.SetPlaceholderText(&HSTRING::from(text("placeholder")))?;
            }
            let value = text("value");
            if field.Text()?.to_string_lossy() != value {
                field.SetText(&HSTRING::from(value))?;
            }
            let message = check_message(node, component, scope);
            if fresh(node, "description", message.as_deref().unwrap_or("")) {
                field.SetDescription(message.map(|m| boxed(&m)).as_ref())?;
            }
        }
        "TextField:obscured" => {
            let field: PasswordBox = element.cast()?;
            if fresh(node, "label", &text("label")) {
                field.SetHeader(header("label").as_ref())?;
            }
            if fresh(node, "placeholder", &text("placeholder")) {
                field.SetPlaceholderText(&HSTRING::from(text("placeholder")))?;
            }
            let value = text("value");
            if field.Password()?.to_string_lossy() != value {
                field.SetPassword(&HSTRING::from(value))?;
            }
            let message = check_message(node, component, scope);
            if fresh(node, "description", message.as_deref().unwrap_or("")) {
                field.SetDescription(message.map(|m| boxed(&m)).as_ref())?;
            }
        }
        "TextField:number" => {
            let field: NumberBox = element.cast()?;
            if fresh(node, "label", &text("label")) {
                field.SetHeader(header("label").as_ref())?;
            }
            if fresh(node, "placeholder", &text("placeholder")) {
                field.SetPlaceholderText(&HSTRING::from(text("placeholder")))?;
            }
            let value = component.prop("value").and_then(|v| eval_number(v, scope)).unwrap_or(f64::NAN);
            let current = field.Value()?;
            if !(current == value || current.is_nan() && value.is_nan()) {
                field.SetValue(value)?;
            }
            let message = check_message(node, component, scope);
            if fresh(node, "description", message.as_deref().unwrap_or("")) {
                field.SetDescription(message.map(|m| boxed(&m)).as_ref())?;
            }
        }
        "CheckBox" => {
            let check: CheckBox = element.cast()?;
            if fresh(node, "label", &text("label")) {
                check.SetContent(&boxed(&text("label")))?;
            }
            let value = component.prop("value").is_some_and(|v| eval_bool(v, scope));
            if check.IsChecked()? != value {
                check.SetIsChecked(Some(value))?;
            }
        }
        "ChoicePicker:radio" => {
            let radios: RadioButtons = element.cast()?;
            if fresh(node, "label", &text("label")) {
                radios.SetHeader(header("label").as_ref())?;
            }
            let (labels, values) = options(component, scope);
            let items = radios.Items()?;
            let same = items.Size()? as usize == labels.len()
                && labels.iter().enumerate().all(|(i, l)| items.GetAt(i as u32).map(|v| display_inspectable(&v) == *l).unwrap_or(false));
            if !same {
                items.Clear()?;
                for label in &labels {
                    items.Append(&boxed(label))?;
                }
            }
            let selected = selected_values(component, scope);
            let index = values.iter().position(|v| selected.contains(v)).map_or(-1, |i| i as i32);
            if radios.SelectedIndex()? != index {
                radios.SetSelectedIndex(index)?;
            }
        }
        "ChoicePicker:checkbox" | "ChoicePicker:chips" | "ChoicePicker:chipsSingle" => {
            let panel = node.inner()?;
            let (labels, values) = options(component, scope);
            let label = text("label");
            // The list starts with the label (checkboxes): a new label rebuilds it too.
            let signature = format!("{label:?}{labels:?}{values:?}");
            if node.layout != signature {
                node.layout = signature;
                let items = panel.Children()?;
                items.Clear()?;
                let listed = node.kind == "ChoicePicker:checkbox";
                if !label.is_empty() && listed {
                    let title = TextBlock::new()?;
                    title.SetText(&HSTRING::from(label.as_str()))?;
                    items.Append(&title)?;
                }
                let single = node.kind == "ChoicePicker:chipsSingle";
                for (option_label, option_value) in labels.iter().zip(values.iter()) {
                    let toggle: ToggleButton = match node.kind.as_str() {
                        "ChoicePicker:checkbox" => CheckBox::new()?.cast()?,
                        _ => ToggleButton::new()?,
                    };
                    toggle.SetContent(&boxed(option_label))?;
                    for checked in [true, false] {
                        let target = node.target.clone();
                        let value = option_value.clone();
                        let handler = move |_: windows_core::Ref<IInspectable>, _: windows_core::Ref<RoutedEventArgs>| {
                            let target = target.get();
                            let value = value.clone();
                            dispatch(target.renderer.clone(), move |state| state.toggle_choice(&target, &value, checked, single));
                        };
                        keep(if checked { toggle.Checked(handler)? } else { toggle.Unchecked(handler)? });
                    }
                    items.Append(&toggle)?;
                }
            }
            let selected = selected_values(component, scope);
            let items = panel.Children()?;
            let offset = items.Size()? as usize - values.len();
            for (i, value) in values.iter().enumerate() {
                let toggle: ToggleButton = items.GetAt((i + offset) as u32)?.cast()?;
                let want = selected.contains(value);
                if toggle.IsChecked()? != want {
                    toggle.SetIsChecked(Some(want))?;
                }
            }
        }
        "Slider" => {
            let slider: Slider = element.cast()?;
            if fresh(node, "label", &text("label")) {
                slider.SetHeader(header("label").as_ref())?;
            }
            let min = component.prop("min").and_then(|v| eval_number(v, scope)).unwrap_or(0.0);
            let max = component.prop("max").and_then(|v| eval_number(v, scope)).unwrap_or(100.0);
            slider.SetMinimum(min)?;
            slider.SetMaximum(max)?;
            // Without `steps` the value is continuous (XAML's default step is 1).
            let steps = component.prop("steps").and_then(|v| eval_number(v, scope)).filter(|s| *s >= 1.0).unwrap_or(100.0);
            if fresh(node, "range", &format!("{min}|{max}|{steps}")) {
                slider.SetStepFrequency((max - min) / steps)?;
            }
            let value = component.prop("value").and_then(|v| eval_number(v, scope)).unwrap_or(min);
            if slider.Value()? != value {
                slider.SetValue(value)?;
            }
        }
        "DateTimeInput:date" | "DateTimeInput:time" | "DateTimeInput:both" => {
            let value = text("value");
            let (date, time) = crate::dates::split(&value);
            let label = header("label");
            let (date_picker, time_picker): (Option<CalendarDatePicker>, Option<TimePicker>) = match node.kind.as_str() {
                "DateTimeInput:date" => (Some(element.cast()?), None),
                "DateTimeInput:time" => (None, Some(element.cast()?)),
                _ => {
                    let items = node.inner()?.Children()?;
                    (Some(items.GetAt(0)?.cast()?), Some(items.GetAt(1)?.cast()?))
                }
            };
            if let Some(picker) = date_picker {
                if fresh(node, "label", &text("label")) {
                    picker.SetHeader(label.as_ref())?;
                }
                if picker.Date().ok().map(crate::dates::from_datetime) != date {
                    picker.SetDate(date.map(crate::dates::to_datetime))?;
                }
                // Without a limit the picker's own default applies (also for an element reused
                // from an item that had one).
                let object: IDependencyObject = picker.cast()?;
                match crate::dates::split(&text("min")).0 {
                    Some(min) => picker.SetMinDate(crate::dates::to_datetime(min))?,
                    None => crate::markup::clear_value(&object, &CalendarDatePicker::MinDateProperty()?)?,
                }
                match crate::dates::split(&text("max")).0 {
                    Some(max) => picker.SetMaxDate(crate::dates::to_datetime(max))?,
                    None => crate::markup::clear_value(&object, &CalendarDatePicker::MaxDateProperty()?)?,
                }
            }
            if let Some(picker) = time_picker {
                if node.kind == "DateTimeInput:time" {
                    picker.SetHeader(label.as_ref())?;
                }
                if picker.SelectedTime().ok().map(crate::dates::from_timespan) != time {
                    picker.SetSelectedTime(time.map(crate::dates::to_timespan))?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Row/Column as a `FlexPanel`: weighted children share the free space, text-like children
/// shrink when the line overflows, `justify` places leftover space and `align` sets each child's
/// cross-axis alignment.
fn layout_linear(
    node: &mut Node,
    panel: &Panel,
    row: bool,
    children: &[(FrameworkElement, Option<f64>, bool)],
    justify: &str,
    align: &str,
) -> Result<()> {
    let flex = Flex {
        horizontal: row,
        wrap: false,
        justify: justify.to_string(),
        spacing: SPACING as f32,
        items: children.iter().map(|&(_, weight, shrink)| Item { weight, shrink }).collect(),
    };
    let changed = node.flex.as_ref().is_some_and(|f| f.set(flex));
    let elements: Vec<FrameworkElement> = children.iter().map(|(e, _, _)| e.clone()).collect();
    for element in &elements {
        align_cross(element, row, align)?;
    }
    set_panel_children(panel, &elements)?;
    if changed {
        panel.InvalidateMeasure()?;
    }
    Ok(())
}

/// Whether a child may shrink below its natural size in a Row or Column. Controls with a fixed
/// natural size (buttons, icons, pickers) keep it; text and containers wrap instead.
fn shrinkable(kind: &str) -> bool {
    !["Image", "Icon", "Button", "CheckBox", "Divider", "Video", "AudioPlayer", "DateTimeInput"]
        .iter()
        .any(|k| kind.starts_with(k))
}

/// Cross-axis alignment: vertical for children of a horizontal container, else horizontal.
fn align_cross(element: &FrameworkElement, horizontal_container: bool, align: &str) -> Result<()> {
    if horizontal_container {
        element.SetVerticalAlignment(match align {
            "start" => VerticalAlignment::Top,
            "center" => VerticalAlignment::Center,
            "end" => VerticalAlignment::Bottom,
            _ => VerticalAlignment::Stretch,
        })
    } else {
        element.SetHorizontalAlignment(match align {
            "start" => HorizontalAlignment::Left,
            "center" => HorizontalAlignment::Center,
            "end" => HorizontalAlignment::Right,
            _ => HorizontalAlignment::Stretch,
        })
    }
}

fn accessibility(element: &FrameworkElement, component: &Component, scope: &Scope) -> Result<()> {
    let Some(attrs) = component.prop("@accessibility") else { return Ok(()) };
    if let Some(label) = attrs.get("label") {
        AutomationProperties::SetName(element, &HSTRING::from(eval_string(label, scope)))?;
    }
    if let Some(description) = attrs.get("description") {
        AutomationProperties::SetHelpText(element, &HSTRING::from(eval_string(description, scope)))?;
    }
    if let Some(live) = attrs.get("live").and_then(Value::as_str) {
        AutomationProperties::SetLiveSetting(
            element,
            match live {
                "polite" => AutomationLiveSetting::Polite,
                "assertive" => AutomationLiveSetting::Assertive,
                _ => AutomationLiveSetting::Off,
            },
        )?;
    }
    if let Some(hidden) = attrs.get("hidden") {
        let view = if eval_bool(hidden, scope) { AccessibilityView::Raw } else { AccessibilityView::Content };
        AutomationProperties::SetAccessibilityView(element, view)?;
    }
    Ok(())
}

/// Hash of a component's evaluated properties: what it shows, for live region announcements.
fn content_signature(component: &Component, scope: &Scope) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for (name, value) in &component.props {
        (name, eval(value, scope).to_string()).hash(&mut hasher);
    }
    hasher.finish()
}

/// Failed-check message for an input, shown once the user has edited it.
fn check_message(node: &Node, component: &Component, scope: &Scope) -> Option<String> {
    let checks = component.prop("@checks")?;
    let has_value = component.prop("value").is_some_and(|v| !matches!(eval(v, scope), Value::Null | Value::String(_)) || !string_prop(component, "value", scope).is_empty());
    if !node.touched && !has_value {
        return None;
    }
    first_failed_check(checks, scope)
}

pub(crate) fn mark_touched(view: &mut SurfaceView, key: &str) {
    if let Some(node) = view.nodes.get_mut(key) {
        node.touched = true;
    }
}

fn options(component: &Component, scope: &Scope) -> (Vec<String>, Vec<String>) {
    let list = component.prop("options").map(|o| eval(o, scope)).unwrap_or(Value::Null);
    let items = list.as_array().cloned().unwrap_or_default();
    let labels = items.iter().map(|o| o.get("label").map(|l| eval_string(l, scope)).unwrap_or_default()).collect();
    let values = items.iter().map(|o| o.get("value").map(display).unwrap_or_default()).collect();
    (labels, values)
}

pub(crate) fn selected_values(component: &Component, scope: &Scope) -> Vec<String> {
    match component.prop("value").map(|v| eval(v, scope)) {
        Some(Value::Array(items)) => items.iter().map(display).collect(),
        Some(Value::String(s)) if !s.is_empty() => vec![s],
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// Element helpers

/// COM identity: the same object seen through different interfaces has different interface
/// pointers, so compare the `IUnknown` pointers.
fn same(a: &impl Interface, b: &impl Interface) -> bool {
    match (a.cast::<windows_core::IUnknown>(), b.cast::<windows_core::IUnknown>()) {
        (Ok(a), Ok(b)) => a.as_raw() == b.as_raw(),
        _ => false,
    }
}

fn same_opt(a: Option<&impl Interface>, b: Option<&impl Interface>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// What a custom component's presenter shows while the host has set no element.
pub fn type_label(kind: &str) -> IInspectable {
    boxed(&format!("[{kind}]"))
}

/// Removes `element` from its logical parent, whatever kind of container that is.
fn detach(element: &FrameworkElement) {
    if let Some(container) = item_container_of(element) {
        let _ = container.SetChild(None::<&UIElement>);
        return;
    }
    let Ok(parent) = element.Parent() else { return };
    if let Ok(panel) = parent.cast::<Panel>() {
        if let Ok(children) = panel.Children() {
            let mut index = 0;
            if children.IndexOf(&element.cast::<UIElement>().unwrap(), &mut index).unwrap_or(false) {
                let _ = children.RemoveAt(index);
            }
        }
    } else if let Ok(border) = parent.cast::<Border>() {
        let _ = border.SetChild(None::<&UIElement>);
    } else if let Ok(content) = parent.cast::<ContentControl>() {
        let _ = content.SetContent(None::<&IInspectable>);
    } else if let Ok(presenter) = parent.cast::<ContentPresenter>() {
        let _ = presenter.SetContent(None::<&IInspectable>);
    }
}

/// The `ItemContainer` whose child `element` is. The container keeps its child in a panel of its
/// template, so the child's parent is that panel, and the panel's (visual) parent the container.
fn item_container_of(element: &FrameworkElement) -> Option<ItemContainer> {
    let panel = element.Parent().ok()?;
    let container: ItemContainer = VisualTreeHelper::GetParent(&panel).ok()?.cast().ok()?;
    same_opt(container.Child().ok().as_ref(), Some(element)).then_some(container)
}

/// Labels the List item that holds `element` again, by the first text or control in it: for a
/// host's element, set after the item was labelled.
pub(crate) fn relabel_item(element: &FrameworkElement) {
    let mut current = Some(element.clone());
    while let Some(element) = current {
        if let Some(container) = item_container_of(&element) {
            let label = container.Child().ok().and_then(|c| c.cast::<FrameworkElement>().ok()).and_then(|c| item_label(&c));
            let _ = AutomationProperties::SetLabeledBy(&container, label.as_ref());
            return;
        }
        current = element
            .Parent()
            .ok()
            .or_else(|| VisualTreeHelper::GetParent(&element).ok())
            .and_then(|p| p.cast().ok());
    }
}


/// The element that names a List item: the first text or control in it, depth first. Without
/// a label the item would be announced by its class name.
fn item_label(item: &FrameworkElement) -> Option<UIElement> {
    let mut stack = vec![item.clone()];
    while let Some(element) = stack.pop() {
        if element.cast::<TextBlock>().is_ok() || element.cast::<RichTextBlock>().is_ok() || element.cast::<Control>().is_ok() {
            return element.cast().ok();
        }
        let mut children = Vec::new();
        if let Ok(panel) = element.cast::<Panel>()
            && let Ok(items) = panel.Children()
        {
            children.extend((0..items.Size().unwrap_or(0)).filter_map(|i| items.GetAt(i).ok()?.cast().ok()));
        } else if let Ok(border) = element.cast::<Border>() {
            children.extend(border.Child().ok().and_then(|c| c.cast().ok()));
        } else if let Ok(presenter) = element.cast::<ContentPresenter>() {
            children.extend(presenter.Content().ok().and_then(|c| c.cast().ok()));
        }
        stack.extend(children.into_iter().rev());
    }
    None
}

fn set_panel_children(panel: &Panel, desired: &[FrameworkElement]) -> Result<()> {
    let children = panel.Children()?;
    let same = children.Size()? as usize == desired.len()
        && desired.iter().enumerate().all(|(i, d)| children.GetAt(i as u32).map(|c| same(&c, d)).unwrap_or(false));
    if same {
        return Ok(());
    }
    children.Clear()?;
    for child in desired {
        detach(child);
        children.Append(child)?;
    }
    Ok(())
}

/// The item template of a List: an `ItemContainer` (the list item assistive technology
/// sees), not a tab stop. The List's `RecyclePool` makes and reuses the containers, by item
/// shape; the view fills them.
const ITEM_TEMPLATE: &str = r#"<DataTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><ItemContainer IsTabStop="False"/></DataTemplate>"#;

/// The element factory of a List. The repeater asks for an item by index when it
/// comes into view: the List's `RecyclingElementFactory` hands out a container for the item's
/// shape (one given back earlier when it has one), and the view builds the item in it. A
/// container given back goes back to the pool, its item's elements parked in it.
#[implement(IElementFactory)]
struct TemplateFactory {
    link: Arc<ListLink>,
    items: RecyclingElementFactory,
}

impl IElementFactory_Impl for TemplateFactory_Impl {
    fn GetElement(&self, args: Ref<ElementFactoryGetArgs>) -> Result<UIElement> {
        let args = args.ok()?;
        let index = args.Data()?.cast::<windows_reference::IReference<i32>>()?.Value()? as usize;
        let container: FrameworkElement = self.items.get_element(args)?.cast()?;
        let link = &self.link;
        let key = link.key.lock().unwrap().clone();
        let built = if key.is_empty() { None } else { crate::state::realize(link, index, &container) };
        // The renderer is busy (layout ran inside its own work), or the List is in a pool: the
        // item is built in the container once the work is done or the List is shown. (No such
        // item: the container is left as it is, and the repeater soon gives it back.)
        if built.is_none() {
            link.deferred.lock().unwrap().push((index, Tracked::new(link.owner.as_ref(), &container)?));
            if !key.is_empty() {
                crate::state::realize_later(link.renderer.clone(), link.surface.clone(), key);
            }
        }
        container.cast()
    }

    fn RecycleElement(&self, args: Ref<ElementFactoryRecycleArgs>) -> Result<()> {
        let args = args.ok()?;
        let element: FrameworkElement = args.Element()?.cast()?;
        // Not shown any more: an item waiting to be built in it is not built.
        self.link.deferred.lock().unwrap().retain(|(_, c)| !c.is(&element));
        self.link.recycled.lock().unwrap().push(Tracked::new(self.link.owner.as_ref(), &element)?);
        self.items.recycle_element(args)
    }
}

/// The template key of a List item: its shape (`SurfaceView::item_shape`), so that a
/// container given back is handed out again for an item of the same shape, whose elements fit
/// without any being replaced. While the renderer is busy, or the List is in a pool, the shape
/// is not known: the item gets the key of no shape, and its elements are replaced as needed.
fn item_shape_key(link: &Arc<ListLink>, data: &IInspectable) -> String {
    let Ok(index) = data.cast::<windows_reference::IReference<i32>>().and_then(|i| i.Value()) else { return String::new() };
    if link.key.lock().unwrap().is_empty() {
        return String::new();
    }
    let shape = crate::state::item_shape(link, index as usize).unwrap_or_default();
    let mut shapes = link.shapes.lock().unwrap();
    if shapes.contains(&shape) || shapes.len() < MAX_SHAPES && shapes.insert(shape.clone()) {
        shape
    } else {
        String::new()
    }
}

fn set_border_child(border: &Border, child: Option<&FrameworkElement>) -> Result<()> {
    let current = border.Child().ok();
    if same_opt(current.as_ref(), child) {
        return Ok(());
    }
    if let Some(child) = child {
        detach(child);
    }
    border.SetChild(as_ui(child)?.as_ref())
}

fn as_ui(element: Option<&FrameworkElement>) -> Result<Option<UIElement>> {
    element.map(|e| e.cast::<UIElement>()).transpose()
}

fn set_if_changed_text(block: &TextBlock, text: &str) -> Result<()> {
    if block.Text()?.to_string_lossy() != text {
        block.SetText(&HSTRING::from(text))?;
    }
    Ok(())
}

/// Boxes a string as `IInspectable` for `Object`-typed properties (`Content`, `Header`).
pub(crate) fn boxed(text: &str) -> IInspectable {
    windows_reference::IReference::<HSTRING>::from(text).into()
}

fn display_inspectable(value: &IInspectable) -> String {
    value
        .cast::<windows_reference::IReference<HSTRING>>()
        .and_then(|r| r.Value())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default()
}

/// Looks up a theme resource (style or brush) from the application resources.
fn resource<T: Interface>(name: &str) -> Option<T> {
    let resources = Application::Current().ok()?.Resources().ok()?;
    let key = boxed(name);
    if !resources.HasKey(&key).unwrap_or(false) {
        return None;
    }
    resources.Lookup(&key).ok()?.cast().ok()
}

/// Applies a named style (`TitleTextBlockStyle`, `AccentButtonStyle`, …) the way
/// `{StaticResource}` resolves it: the nearest ancestor's `Resources` entry, else the
/// application's. The element is usually not in the tree yet, so the application's style is set
/// now and the lookup runs again each time the element is loaded. `None` clears the local style,
/// so implicit styles (`<Style TargetType="Button">` in a page's resources) apply.
fn set_named_style(node: &mut Node, key: Option<&'static str>) -> Result<()> {
    let element = node.element.get()?;
    if let Some(cell) = &node.style_key {
        *cell.lock().unwrap() = key;
    }
    let Some(key) = key else {
        return crate::markup::clear_value(&element.cast()?, &FrameworkElement::StyleProperty()?);
    };
    apply_named_style(&element, key);
    // One handler per element, reading the current key: it goes with the element (`keep`).
    if node.style_key.is_none() {
        let cell = Arc::new(Mutex::new(Some(key)));
        let current = cell.clone();
        keep(element.Loaded(move |sender, _| {
            let key = *current.lock().unwrap();
            if let (Some(key), Some(element)) = (key, sender.as_ref().and_then(|s| s.cast::<FrameworkElement>().ok())) {
                apply_named_style(&element, key);
            }
        })?);
        node.style_key = Some(cell);
    }
    Ok(())
}

fn apply_named_style(element: &FrameworkElement, key: &str) {
    let Some(style) = nearest_resource::<Style>(element, key).or_else(|| resource::<Style>(key)) else { return };
    if element.Style().ok().as_ref() != Some(&style) {
        let _ = element.SetStyle(&style);
    }
}

/// A resource that the `Resources` of one of the element's ancestors defines for `name`, nearest
/// first. A dictionary answers for keys it does not
/// define too (with the framework's or application's value), so only a value that differs from
/// the application's counts.
fn nearest_resource<T: Interface>(element: &FrameworkElement, name: &str) -> Option<T> {
    let key = boxed(name);
    let global = resource::<IInspectable>(name);
    let mut current = VisualTreeHelper::GetParent(element).ok();
    while let Some(object) = current {
        if let Ok(found) = object.cast::<FrameworkElement>().and_then(|e| e.Resources()).and_then(|r| r.Lookup(&key))
            && Some(&found) != global.as_ref() {
                return found.cast().ok();
            }
        current = VisualTreeHelper::GetParent(&object).ok();
    }
    None
}

// Brushes are set through styles whose setters are `{ThemeResource}` references, not as brush
// objects: XAML then resolves them for each element's own theme (`RequestedTheme` on an
// ancestor) and again when the theme changes. A brush looked up in code would keep the
// application theme's color.

const PAGE_STYLE: &str = "A2uiPageStyle";
const CARD_STYLE: &str = "A2uiCardStyle";
const DIVIDER_STYLE: &str = "A2uiDividerStyle";

fn theme_styles_xaml() -> String {
    format!(
        r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
  xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <Style x:Key="{PAGE_STYLE}" TargetType="Border">
    <Setter Property="Background" Value="{{ThemeResource {page}}}"/>
  </Style>
  <Style x:Key="{CARD_STYLE}" TargetType="Border">
    <Setter Property="Background" Value="{{ThemeResource {card}}}"/>
    <Setter Property="BorderBrush" Value="{{ThemeResource {stroke}}}"/>
  </Style>
  <Style x:Key="{DIVIDER_STYLE}" TargetType="Rectangle">
    <Setter Property="Fill" Value="{{ThemeResource {divider}}}"/>
  </Style>
</ResourceDictionary>"#,
        page = "ApplicationPageBackgroundThemeBrush",
        card = "CardBackgroundFillColorDefaultBrush",
        stroke = "CardStrokeColorDefaultBrush",
        divider = "DividerStrokeColorDefaultBrush",
    )
}

/// One of the renderer's theme-aware styles (parsed once per thread).
impl SurfaceView {
    /// One of the theme styles, loaded on first use.
    fn theme_style(&self, key: &str) -> Option<Style> {
        let styles = self.styles.get_or_init(|| XamlReader::Load(&HSTRING::from(theme_styles_xaml())).and_then(|d| d.cast()).ok());
        styles.as_ref()?.Lookup(&boxed(key)).ok()?.cast().ok()
    }
}

fn bitmap(url: &str) -> Option<BitmapImage> {
    if url.is_empty() {
        return None;
    }
    let uri = Uri::CreateUri(&HSTRING::from(url)).ok()?;
    BitmapImage::CreateInstanceWithUriSource(&uri).ok()
}

/// Text style for `Text`: Markdown-style headings select a larger style (M1 has no full Markdown).
fn markdown_lite(text: &str, variant: &str) -> (String, &'static str) {
    // Plain text: at most one paragraph or heading without inline formatting.
    let blocks = markdown::parse(text);
    let Some(block) = blocks.first() else { return (String::new(), "BodyTextBlockStyle") };
    let style = match block.kind {
        BlockKind::Heading(1) => "TitleTextBlockStyle",
        BlockKind::Heading(2) => "SubtitleTextBlockStyle",
        BlockKind::Heading(_) => "BodyStrongTextBlockStyle",
        _ if variant == "caption" => "CaptionTextBlockStyle",
        _ => "BodyTextBlockStyle",
    };
    (markdown::text_of(block), style)
}

/// One XAML `Paragraph` per Markdown block, for a `RichTextBlock`.
fn markdown_xaml(text: &str) -> Vec<String> {
    const NS: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
    const MONO: &str = "Cascadia Mono, Consolas";
    let blocks = markdown::parse(text);
    let list = |kind: &BlockKind| matches!(kind, BlockKind::Bullet | BlockKind::Numbered(_));
    let mut out = Vec::with_capacity(blocks.len());
    for (i, block) in blocks.iter().enumerate() {
        let gap = match blocks.get(i + 1).map(|b| &b.kind) {
            None => 0,
            Some(next) if list(&block.kind) && list(next) => 2,
            Some(_) => 8,
        };
        let (left, attrs, prefix) = match &block.kind {
            BlockKind::Heading(level) => {
                let size = match level {
                    1 => 28,
                    2 => 20,
                    3 => 18,
                    _ => 14,
                };
                (0, format!(r#" FontSize="{size}""#), String::new())
            }
            BlockKind::Bullet => (20, r#" TextIndent="-14""#.to_string(), "\u{2022}  ".to_string()),
            BlockKind::Numbered(n) => (24, r#" TextIndent="-18""#.to_string(), format!("{n}. ")),
            BlockKind::Quote => {
                (16, r#" Foreground="{ThemeResource TextFillColorSecondaryBrush}""#.to_string(), String::new())
            }
            BlockKind::Code => (0, format!(r#" FontFamily="{MONO}""#), String::new()),
            BlockKind::Paragraph => (0, String::new(), String::new()),
        };
        let mut runs = String::new();
        if !prefix.is_empty() {
            runs.push_str(&format!(r#"<Run Text="{}"/>"#, xml_escape(&prefix)));
        }
        for (j, span) in block.spans.iter().enumerate() {
            if block.kind == BlockKind::Code && j > 0 {
                runs.push_str("<LineBreak/>");
            }
            if span.bold {
                runs.push_str("<Bold>");
            }
            runs.push_str(&format!(r#"<Run Text="{}""#, xml_escape(&span.text)));
            if span.italic {
                runs.push_str(r#" FontStyle="Italic""#);
            }
            if span.strike {
                runs.push_str(r#" TextDecorations="Strikethrough""#);
            }
            if span.code && block.kind != BlockKind::Code {
                runs.push_str(&format!(r#" FontFamily="{MONO}""#));
            }
            runs.push_str("/>");
            if span.bold {
                runs.push_str("</Bold>");
            }
        }
        // A FontWeight attribute is not applied when loaded this way; the Bold element is.
        if matches!(block.kind, BlockKind::Heading(_)) {
            runs = format!("<Bold>{runs}</Bold>");
        }
        out.push(format!(r#"<Paragraph xmlns="{NS}" Margin="{left},0,0,{gap}"{attrs}>{runs}</Paragraph>"#));
    }
    out
}

/// Points a player at `url` (no source when it is not a valid URI).
fn set_media_source(player: &MediaPlayerElement, url: &str) -> Result<()> {
    let source = Uri::CreateUri(&HSTRING::from(url))
        .and_then(|uri| MediaSource::CreateFromUri(&uri))
        .ok()
        .map(|s| s.cast::<IMediaPlaybackSource>())
        .transpose()?;
    player.SetSource(source.as_ref())
}

/// Stops a media node that leaves the tree; a detached player would keep playing.
fn stop_media(node: &Node) {
    let player: Option<MediaPlayerElement> = match node.kind.as_str() {
        "Video" => node.element.get().ok().and_then(|e| e.cast().ok()),
        "AudioPlayer" => node.inner().ok().and_then(|p| p.Children().ok()?.GetAt(1).ok()?.cast().ok()),
        _ => None,
    };
    if let Some(player) = player {
        if let Ok(media) = player.MediaPlayer() {
            let _ = media.Pause();
        }
        let _ = player.SetSource(None::<&IMediaPlaybackSource>);
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        stop_media(self);
    }
}

/// Escapes agent or user text for a XAML attribute value. Besides the XML entities: a value that
/// starts with `{` would be read as a markup extension (`{StaticResource …}`), so it gets the
/// `{}` escape prefix, and characters XML 1.0 does not allow (most control characters) are
/// dropped, since either would make the whole markup fail to load.
fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 2);
    if text.starts_with('{') {
        escaped.push_str("{}");
    }
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '"' => escaped.push_str("&quot;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\t' | '\n' | '\r' => escaped.push(c),
            c if c < ' ' || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => escaped.push(c),
        }
    }
    escaped
}

/// Segoe Fluent Icons glyph for a basic-catalog icon name.
fn glyph(name: &str) -> &'static str {
    match name {
        "accountCircle" | "person" => "\u{E77B}",
        "add" => "\u{E710}",
        "arrowBack" => "\u{E72B}",
        "arrowForward" => "\u{E72A}",
        "attachFile" => "\u{E723}",
        "calendarToday" | "event" => "\u{E787}",
        "call" | "phone" => "\u{E717}",
        "camera" => "\u{E722}",
        "check" => "\u{E73E}",
        "close" => "\u{E711}",
        "delete" => "\u{E74D}",
        "download" => "\u{E896}",
        "edit" => "\u{E70F}",
        "error" => "\u{E783}",
        "fastForward" => "\u{EB9D}",
        "favorite" => "\u{EB52}",
        "favoriteOff" => "\u{EB51}",
        "folder" => "\u{E8B7}",
        "help" => "\u{E897}",
        "home" => "\u{E80F}",
        "info" => "\u{E946}",
        "locationOn" => "\u{E707}",
        "lock" => "\u{E72E}",
        "lockOpen" => "\u{E785}",
        "mail" => "\u{E715}",
        "menu" => "\u{E700}",
        "moreVert" | "moreHoriz" => "\u{E712}",
        "notifications" => "\u{EA8F}",
        "notificationsOff" => "\u{E7ED}",
        "pause" => "\u{E769}",
        "payment" => "\u{E8C7}",
        "photo" => "\u{EB9F}",
        "play" => "\u{E768}",
        "print" => "\u{E749}",
        "refresh" => "\u{E72C}",
        "rewind" => "\u{EB9E}",
        "search" => "\u{E721}",
        "send" => "\u{E724}",
        "settings" => "\u{E713}",
        "share" => "\u{E72D}",
        "shoppingCart" => "\u{E7BF}",
        "skipNext" => "\u{E893}",
        "skipPrevious" => "\u{E892}",
        "star" => "\u{E735}",
        "starHalf" => "\u{E7C6}",
        "starOff" => "\u{E734}",
        "stop" => "\u{E71A}",
        "upload" => "\u{E898}",
        "visibility" => "\u{E890}",
        "visibilityOff" => "\u{ED1A}",
        "volumeDown" => "\u{E993}",
        "volumeMute" | "volumeOff" => "\u{E74F}",
        "volumeUp" => "\u{E995}",
        "warning" => "\u{E7BA}",
        _ => "\u{E897}",
    }
}

fn write_value(target: &TargetCell, value: Value) {
    let target = target.get();
    dispatch(target.renderer.clone(), move |state| state.write(&target, value));
}

/// Titles of a Tabs component's tabs.
fn tab_titles(component: &Component, scope: &Scope) -> Vec<String> {
    component
        .prop("tabs")
        .and_then(Value::as_array)
        .map(|t| t.iter().map(|tab| tab.get("title").map(|v| eval_string(v, scope)).unwrap_or_default()).collect())
        .unwrap_or_default()
}

/// JSON for a control's number: whole values as integers (3, not 3.0), NaN (empty) as null.
fn number_value(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        serde_json::Number::from_f64(value).map(Value::Number).unwrap_or(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::{reshapes, xml_escape};

    #[test]
    fn attribute_text_cannot_become_markup() {
        assert_eq!(xml_escape("{StaticResource X}"), "{}{StaticResource X}");
        assert_eq!(xml_escape("a {b} \"c\" <d> & e"), "a {b} &quot;c&quot; &lt;d&gt; &amp; e");
        assert_eq!(xml_escape("bell\u{7}tab\t"), "belltab\t");
    }

    #[test]
    fn only_list_or_item_replacement_reshapes_a_template() {
        assert!(reshapes("/", "/items"));
        assert!(reshapes("/items", "/items"));
        assert!(reshapes("/items/2", "/items"));
        assert!(!reshapes("/items/1/name", "/items"));
        assert!(!reshapes("/title", "/items"));
    }
}
