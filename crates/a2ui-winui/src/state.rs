//! Per-renderer state, kept by the renderer object (`UiState`) and used only on the thread that
//! created it. XAML event handlers must be `Send`, so they hold a weak reference to the renderer
//! (`Handle`) and plain data (`Target`), and reach the state through the renderer object.
//!
//! `dispatch` borrows the state, runs the change, releases the borrow, and only then raises the
//! renderer's events, so host handlers may call back into the renderer. A XAML event raised while
//! the state is borrowed (a control echoing a value the renderer just set) is ignored. A call
//! the host makes (`dispatch_host`: a message, a custom component's write or action) is never
//! dropped: while the state is busy it waits, and runs in order once the work at hand is done.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::thread::ThreadId;

use a2ui_core::{pointer, ActionEffect, Change, Document, Outcome, ServerMessage};
use serde_json::Value;
use windows_core::{Interface, HSTRING};
use winui_bindings::Windows::Win32::ITrackerOwner;
use crate::tracker::{Owner, TrackedEvent};
use crate::backend::api::{ClientMessageEventArgs, ComponentRequestedEventArgs, Renderer, Surface};
use crate::backend::bindings::Windows::Foundation::{TypedEventHandler, Uri};
use crate::backend::bindings::Windows::System::Launcher;
use crate::backend::xaml::FrameworkElement;
use crate::backend::{DispatcherQueue, DispatcherQueueHandler};

use crate::dates::{self, Date, Time};
use crate::view::{mark_touched, selected_values, ComponentRequest, ListLink, SurfaceView};
use std::sync::Arc;

/// A weak reference to a renderer, which event handlers on any thread may hold.
pub type Handle = windows_core::Weak<Renderer>;

/// Identifies the component instance an event came from.
#[derive(Clone)]
pub struct Target {
    pub renderer: Handle,
    pub surface: String,
    pub key: String,
    pub component: String,
    pub base: String,
    pub index: Option<usize>,
}

/// The renderer's events; their handlers live in tracker handles of its XAML base (see `tracker`).
#[derive(Default)]
pub struct Events {
    pub surface_created: TrackedEvent<TypedEventHandler<Renderer, Surface>>,
    pub surface_deleted: TrackedEvent<TypedEventHandler<Renderer, Surface>>,
    pub client_message: TrackedEvent<TypedEventHandler<Renderer, ClientMessageEventArgs>>,
    pub component_requested: TrackedEvent<TypedEventHandler<Renderer, ComponentRequestedEventArgs>>,
}

pub enum Pending {
    SurfaceCreated(String),
    SurfaceDeleted(String),
    Client(String),
    OpenUrl(String),
    Component(Box<ComponentRequest>),
}

pub struct RendererState {
    pub document: Document,
    pub views: HashMap<String, SurfaceView>,
    /// The renderer, for the views' event handlers.
    handle: Handle,
    /// Events of work done inside XAML's layout (a List item built), raised once the
    /// layout is done: a host handler calling back into the renderer would change the tree, or
    /// lock what the layout holds, from inside it.
    postponed: Vec<Pending>,
    /// The renderer's XAML base, which holds the views' elements (see `tracker::Tracked`).
    owner: Option<Arc<Owner>>,
}

impl Events {
    /// Deletes the handles of handlers removed off the renderer's thread, from every event.
    fn delete_orphans(&self, owner: Option<&ITrackerOwner>) {
        self.surface_created.delete_orphans(owner);
        self.surface_deleted.delete_orphans(owner);
        self.client_message.delete_orphans(owner);
        self.component_requested.delete_orphans(owner);
    }
}

impl RendererState {
    pub fn new(handle: Handle) -> Self {
        Self { document: Document::new(), views: HashMap::new(), handle, postponed: Vec::new(), owner: None }
    }

    pub fn with_owner(self, owner: Arc<Owner>) -> Self {
        Self { owner: Some(owner), ..self }
    }

    pub fn with_handle(self, handle: Handle) -> Self {
        Self { handle, ..self }
    }
}

type Work = Box<dyn FnOnce(&mut RendererState) -> Vec<Pending>>;

/// What one run produced: the events to raise, and the renderer data model for client messages.
type Raise<'a> = &'a dyn Fn(Vec<Pending>, HSTRING);

/// A renderer's state, owned by the renderer object and used only on the thread that created it.
pub struct UiState {
    thread: ThreadId,
    /// The state's thread's queue (its XAML base's), to drop the state on when the renderer is
    /// released elsewhere. Kept here: the base is released before the state.
    queue: std::sync::OnceLock<DispatcherQueue>,
    /// The renderer's XAML base, as the state's elements know it: released with the renderer.
    owner: std::sync::OnceLock<Arc<Owner>>,
    state: RefCell<Option<RendererState>>,
    /// Host calls that came while the state was busy, in arrival order.
    waiting: RefCell<VecDeque<Work>>,
}

// SAFETY: the state is reached only through `local`, which checks that the caller is on
// `thread`; `Drop` on another thread hands the contents to `thread` (`drop_on`).
unsafe impl Send for UiState {}
unsafe impl Sync for UiState {}

impl Drop for UiState {
    fn drop(&mut self) {
        crate::tracker::trace(|| format!("renderer released (on its thread: {})", self.here()));
        // The renderer's base is gone, with the tracker handles holding the state's elements.
        if let Some(owner) = self.owner.get() {
            owner.release();
        }
        // Released on another thread (a .NET finalizer, say): the state goes to its own thread.
        let contents = (self.state.take(), std::mem::take(self.waiting.get_mut()));
        crate::on_thread::drop_on(self.thread, self.queue.get(), contents);
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self { thread: std::thread::current().id(), queue: std::sync::OnceLock::new(), owner: std::sync::OnceLock::new(), state: RefCell::new(None), waiting: RefCell::new(VecDeque::new()) }
    }
}

impl UiState {
    /// Sets the queue that drops the state when the renderer is released on another thread.
    pub fn set_queue(&self, queue: DispatcherQueue) {
        let _ = self.queue.set(queue);
    }

    /// Sets the owner to release when the renderer goes.
    pub fn set_owner(&self, owner: Arc<Owner>) {
        let _ = self.owner.set(owner);
    }


    /// Whether the caller is on the state's thread.
    pub fn here(&self) -> bool {
        std::thread::current().id() == self.thread
    }

    pub fn open(&self, state: RendererState) {
        *self.state.borrow_mut() = Some(state);
    }

    /// Takes the state out (the renderer is closed); waiting calls are dropped.
    pub fn close(&self) -> Option<RendererState> {
        self.waiting.borrow_mut().clear();
        self.state.try_borrow_mut().ok()?.take()
    }

    pub fn is_open(&self) -> bool {
        self.state.try_borrow().map_or(true, |s| s.is_some())
    }

    /// Whether the state is in use (the caller runs inside the renderer's own work).
    pub fn busy(&self) -> bool {
        self.state.try_borrow_mut().is_err()
    }

    /// `f` on the state, unless it is busy or closed; waiting calls run afterwards.
    pub fn with<R>(&self, f: impl FnOnce(&mut RendererState) -> R, raise: Raise) -> Option<R> {
        let result = {
            let mut state = self.state.try_borrow_mut().ok()?;
            f(state.as_mut()?)
        };
        self.drain(raise);
        Some(result)
    }

    /// Runs `f` and raises what it produced; does nothing while the state is busy.
    pub fn dispatch(&self, f: impl FnOnce(&mut RendererState) -> Vec<Pending>, raise: Raise) {
        self.run(f, raise);
        self.drain(raise);
    }

    /// Like `dispatch`, but while the state is busy, or earlier calls wait, `f` waits too.
    pub fn dispatch_host(&self, f: impl FnOnce(&mut RendererState) -> Vec<Pending> + 'static, raise: Raise) {
        if !self.busy() && self.waiting.borrow().is_empty() {
            return self.dispatch(f, raise);
        }
        self.waiting.borrow_mut().push_back(Box::new(f));
        self.drain(raise);
    }

    fn run(&self, f: impl FnOnce(&mut RendererState) -> Vec<Pending>, raise: Raise) {
        let out = {
            let Ok(mut state) = self.state.try_borrow_mut() else { return };
            let Some(state) = state.as_mut() else { return };
            let pending = f(state);
            // The opted-in data models as they are when the messages go out.
            let data_model = if pending.iter().any(|p| matches!(p, Pending::Client(_))) {
                state.document.renderer_data_model().map(|m| m.to_string()).unwrap_or_default()
            } else {
                String::new()
            };
            (pending, HSTRING::from(data_model))
        };
        if !out.0.is_empty() {
            raise(out.0, out.1);
        }
    }

    /// Runs `f`, raises what it produced and returns its value; `None` while the state is busy.
    /// Waiting calls are left for later: this runs inside XAML's layout.
    pub fn produce<R>(&self, f: impl FnOnce(&mut RendererState) -> (R, Vec<Pending>), raise: Raise) -> Option<R> {
        let mut out = None;
        self.run(
            |state| {
                let (value, pending) = f(state);
                out = Some(value);
                pending
            },
            raise,
        );
        out
    }

    /// Runs the waiting calls, oldest first, while the state is free.
    fn drain(&self, raise: Raise) {
        while !self.busy() {
            let Some(work) = self.waiting.borrow_mut().pop_front() else { return };
            self.run(work, raise);
        }
    }
}

/// The renderer object behind `renderer`, when it is one of this library's and the caller is on
/// its thread.
fn local(renderer: &Renderer) -> Option<&crate::api::RendererImpl> {
    let this = renderer.cast_object_ref::<crate::api::RendererImpl>().ok()?;
    this.ui.here().then_some(&**this)
}

/// Whether `renderer` is open and belongs to this thread (renderer state is per thread).
pub fn is_local(renderer: &Renderer) -> bool {
    local(renderer).is_some_and(|this| this.ui.is_open())
}

/// Raises the events a run of `renderer` produced.
fn raise(renderer: &Renderer, events: &Events, pending: Vec<Pending>, data_model: HSTRING) {
    let Ok(handle) = renderer.downgrade() else { return };
    // Raised on the renderer's thread, its XAML base's.
    let owner = renderer.cast::<ITrackerOwner>().ok();
    let owner = owner.as_ref();
    events.delete_orphans(owner);
    for item in pending {
        match item {
            Pending::SurfaceCreated(id) => {
                let Ok(surface) = crate::api::SurfaceImpl::create(handle.clone(), id.clone()) else { continue };
                events.surface_created.call(owner, |h| h.Invoke(renderer, &surface));
                // A host that showed the surface keeps its renderer alive from now on.
                with_state(&handle, |s| s.views.get(&id).map(|v| v.hold_if_shown()));
            }
            Pending::SurfaceDeleted(surface) => {
                let Ok(surface) = crate::api::SurfaceImpl::create(handle.clone(), surface) else { continue };
                events.surface_deleted.call(owner, |h| h.Invoke(renderer, &surface));
            }
            Pending::Client(json) => {
                let surface_id = a2ui_core::protocol::outbound_surface_id(&json).unwrap_or_default();
                let args: ClientMessageEventArgs = crate::api::ClientMessageEventArgsImpl {
                    json: HSTRING::from(json),
                    surface_id: HSTRING::from(surface_id),
                    renderer_data_model: data_model.clone(),
                }
                .into();
                events.client_message.call(owner, |h| h.Invoke(renderer, &args));
            }
            // `Document::activate` only yields allowed schemes; checked again before launching.
            Pending::OpenUrl(url) if a2ui_core::functions::url_allowed(&url) => {
                if let Ok(uri) = Uri::CreateUri(&HSTRING::from(url)) {
                    let _ = Launcher::LaunchUriAsync(&uri);
                }
            }
            Pending::OpenUrl(_) => {}
            Pending::Component(request) => {
                let Ok(args) = crate::api::ComponentRequestedEventArgsImpl::new(*request) else { continue };
                let args: ComponentRequestedEventArgs = args.into();
                events.component_requested.call(owner, |h| h.Invoke(renderer, &args));
            }
        }
    }
}

/// Runs `f` on the state of the renderer `handle` refers to (see `UiState::dispatch`). Does
/// nothing when the renderer is gone, closed or not on this thread.
pub fn dispatch(handle: Handle, f: impl FnOnce(&mut RendererState) -> Vec<Pending>) {
    let Some(renderer) = handle.upgrade() else { return };
    let Some(this) = local(&renderer) else { return };
    this.ui.dispatch(f, &|pending, model| raise(&renderer, &this.events, pending, model));
}

/// Runs a call the host made (see `UiState::dispatch_host`).
pub fn dispatch_host(handle: Handle, f: impl FnOnce(&mut RendererState) -> Vec<Pending> + 'static) {
    let Some(renderer) = handle.upgrade() else { return };
    let Some(this) = local(&renderer) else { return };
    this.ui.dispatch_host(f, &|pending, model| raise(&renderer, &this.events, pending, model));
}

/// Builds item `index` of a List in `container` for its repeater (see
/// `SurfaceView::realize`): `None` while the renderer is busy, `Some(false)` when there is no
/// such item.
pub(crate) fn realize(link: &Arc<ListLink>, index: usize, container: &FrameworkElement) -> Option<bool> {
    let renderer = link.renderer.upgrade()?;
    let this = local(&renderer)?;
    let key = link.key.lock().unwrap().clone();
    let mut later = false;
    let built = this.ui.produce(
        |state| {
            let mut pending = Vec::new();
            let built = state.on_view(&link.surface, &mut pending, |view, s| view.realize(s, &key, index, link, container)).unwrap_or(false);
            later = state.postponed.is_empty() && !pending.is_empty();
            state.postponed.extend(pending);
            (built, Vec::new())
        },
        &|pending, model| raise(&renderer, &this.events, pending, model),
    );
    if later {
        raise_later(link.renderer.clone());
    }
    built
}

/// Raises the postponed events (see `RendererState::postponed`) once the layout at hand is done.
fn raise_later(handle: Handle) {
    let Ok(queue) = DispatcherQueue::GetForCurrentThread() else { return };
    let _ = queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
        dispatch(handle.clone(), |state| std::mem::take(&mut state.postponed));
        Ok(())
    }));
}

/// The shape of item `index` of a List (see `SurfaceView::item_shape`); `None` while
/// the renderer is busy or when there is no such item.
pub(crate) fn item_shape(link: &Arc<ListLink>, index: usize) -> Option<String> {
    let renderer = link.renderer.upgrade()?;
    let this = local(&renderer)?;
    let key = link.key.lock().unwrap().clone();
    this.ui
        .produce(
            |state| {
                let shape = match (state.views.get_mut(&link.surface), state.document.surface(&link.surface)) {
                    (Some(view), Some(surface)) => view.item_shape(surface, &key, index, link),
                    _ => None,
                };
                (shape, Vec::new())
            },
            &|pending, model| raise(&renderer, &this.events, pending, model),
        )
        .flatten()
}

/// Builds the items of a List asked for while the renderer was busy, once it is free.
pub fn realize_later(handle: Handle, surface: String, list: String) {
    let Ok(queue) = DispatcherQueue::GetForCurrentThread() else { return };
    let _ = queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
        let (surface, list) = (surface.clone(), list.clone());
        dispatch(handle.clone(), move |state| {
            let mut pending = Vec::new();
            state.on_view(&surface, &mut pending, |view, s| view.realize_deferred(s, &list));
            pending
        });
        Ok(())
    }));
}

/// Like `dispatch`, but returns a value computed from the state (no events of its own).
pub fn with_state<R>(handle: &Handle, f: impl FnOnce(&mut RendererState) -> R) -> Option<R> {
    let renderer = handle.upgrade()?;
    let this = local(&renderer)?;
    this.ui.with(f, &|pending, model| raise(&renderer, &this.events, pending, model))
}

impl RendererState {
    pub fn apply(&mut self, message: ServerMessage) -> Vec<Pending> {
        let outcome = self.document.apply(message);
        self.handle(outcome)
    }

    fn handle(&mut self, outcome: Outcome) -> Vec<Pending> {
        let mut pending = Vec::new();
        for change in outcome.changes {
            match change {
                Change::SurfaceCreated(id) => {
                    match SurfaceView::new(self.handle.clone(), &id, self.owner.clone()) {
                        Ok(view) => {
                            self.views.insert(id.clone(), view);
                        }
                        Err(e) => pending.push(Pending::Client(a2ui_core::document::error(
                            "RENDER_ERROR",
                            &e.message(),
                            Some(&id),
                        ))),
                    }
                    self.reconcile(&id, &mut pending);
                    pending.push(Pending::SurfaceCreated(id));
                }
                Change::SurfaceUpdated(id) => {
                    if let Some(view) = self.views.get_mut(&id) {
                        view.forget_reported_errors();
                    }
                    self.reconcile(&id, &mut pending);
                }
                Change::DataUpdated(id, path) => {
                    let (Some(view), Some(surface)) = (self.views.get_mut(&id), self.document.surface(&id)) else { continue };
                    if let Err(e) = view.data_changed(surface, &path) {
                        pending.push(Pending::Client(a2ui_core::document::error("RENDER_ERROR", &e.message(), Some(&id))));
                    }
                    pending.extend(view.take_errors().into_iter().map(Pending::Client));
                    pending.extend(view.take_requests().into_iter().map(|r| Pending::Component(Box::new(r))));
                }
                Change::SurfaceDeleted(id) => {
                    if let Some(mut view) = self.views.remove(&id) {
                        view.close();
                    }
                    pending.push(Pending::SurfaceDeleted(id));
                }
                // An agent call was answered: the bindings that wait on it read the answer.
                Change::Reevaluate(id) => self.reconcile(&id, &mut pending),
            }
        }
        pending.extend(outcome.outbound.into_iter().map(Pending::Client));
        // Calls to agent functions that this update's bindings made.
        pending.extend(self.document.take_agent_calls().into_iter().map(Pending::Client));
        pending
    }

    /// `f` on a view and its surface, with what it left for the host and the agent added to
    /// `pending`.
    fn on_view<R>(
        &mut self,
        id: &str,
        pending: &mut Vec<Pending>,
        f: impl FnOnce(&mut SurfaceView, &a2ui_core::Surface) -> windows_core::Result<R>,
    ) -> Option<R> {
        let (Some(view), Some(surface)) = (self.views.get_mut(id), self.document.surface(id)) else { return None };
        let result = f(view, surface);
        if let Err(e) = &result {
            pending.push(Pending::Client(a2ui_core::document::error("RENDER_ERROR", &e.message(), Some(id))));
        }
        pending.extend(view.take_errors().into_iter().map(Pending::Client));
        pending.extend(view.take_requests().into_iter().map(|r| Pending::Component(Box::new(r))));
        pending.extend(self.document.take_agent_calls().into_iter().map(Pending::Client));
        result.ok()
    }

    fn reconcile(&mut self, id: &str, pending: &mut Vec<Pending>) {
        let (Some(view), Some(surface)) = (self.views.get_mut(id), self.document.surface(id)) else { return };
        if let Err(e) = view.reconcile(surface) {
            pending.push(Pending::Client(a2ui_core::document::error("RENDER_ERROR", &e.message(), Some(id))));
        }
        pending.extend(view.take_errors().into_iter().map(Pending::Client));
        pending.extend(view.take_requests().into_iter().map(|r| Pending::Component(Box::new(r))));
    }

    /// A custom component wrote `value` to the data path its `property` is bound to.
    pub fn write_property(&mut self, target: &Target, property: &str, value: Value) -> Vec<Pending> {
        let path = self.document.surface(&target.surface).and_then(|s| {
            let bound = s.component(&target.component)?.prop(property)?.get("@path")?.as_str()?;
            Some(pointer::resolve(&target.base, bound))
        });
        let Some(path) = path else { return Vec::new() };
        let outcome = self.document.write(&target.surface, &path, value);
        self.handle(outcome)
    }

    /// A custom component ran the action in its `property`.
    pub fn activate_property(&mut self, target: &Target, property: &str) -> Vec<Pending> {
        let action = self.document.surface(&target.surface).and_then(|s| s.component(&target.component)?.prop(property).cloned());
        let Some(action) = action else { return Vec::new() };
        match self.document.run_action(&target.surface, &target.component, &target.base, target.index, &action) {
            ActionEffect::Send(messages) => messages.into_iter().map(Pending::Client).collect(),
            ActionEffect::OpenUrl(url) => vec![Pending::OpenUrl(url)],
            ActionEffect::None => Vec::new(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // User input

    pub fn activate(&mut self, target: &Target) -> Vec<Pending> {
        // A component that is the `trigger` of a Modal opens that modal.
        let modal = self.document.surface(&target.surface).and_then(|s| {
            s.components
                .values()
                .find(|c| c.kind == "Modal" && c.prop("trigger").and_then(Value::as_str) == Some(target.component.as_str()))
                .map(|c| format!("{}|{}", target.base, c.id))
        });
        if let Some(key) = modal {
            let surface = target.surface.clone();
            self.open_modal(&surface, &key);
        }
        match self.document.activate(&target.surface, &target.component, &target.base, target.index) {
            ActionEffect::Send(messages) => messages.into_iter().map(Pending::Client).collect(),
            ActionEffect::OpenUrl(url) => vec![Pending::OpenUrl(url)],
            ActionEffect::None => Vec::new(),
        }
    }

    /// Data path the component's `value` is bound to, if it is bound.
    fn value_path(&self, target: &Target) -> Option<String> {
        let surface = self.document.surface(&target.surface)?;
        let component = surface.component(&target.component)?;
        let path = component.prop("value")?.get("@path")?.as_str()?;
        Some(pointer::resolve(&target.base, path))
    }

    pub fn write(&mut self, target: &Target, value: Value) -> Vec<Pending> {
        let Some(path) = self.value_path(target) else { return Vec::new() };
        // A control echoing what it shows (an input reused for another item, set to that item's
        // value) changes nothing, and does not count as the user's edit.
        let current = self.document.surface(&target.surface).and_then(|s| pointer::get(&s.data, &path));
        let unchanged = match (current, &value) {
            (Some(current), value) if current == value => true,
            (None, Value::Null) => true,
            (current, Value::String(text)) => current.map(a2ui_core::eval::display).unwrap_or_default() == *text,
            _ => false,
        };
        if unchanged {
            return Vec::new();
        }
        if let Some(view) = self.views.get_mut(&target.surface) {
            mark_touched(view, &target.key);
        }
        let outcome = self.document.write(&target.surface, &path, value);
        self.handle(outcome)
    }

    /// A date and/or time picker changed; `Some(None)` means that part was cleared.
    pub fn write_date(&mut self, target: &Target, date: Option<Option<Date>>, time: Option<Option<Time>>) -> Vec<Pending> {
        let Some(path) = self.value_path(target) else { return Vec::new() };
        let current = self
            .document
            .surface(&target.surface)
            .and_then(|s| pointer::get(&s.data, &path))
            .and_then(Value::as_str)
            .map(dates::split)
            .unwrap_or((None, None));
        let date = date.unwrap_or(current.0);
        let time = time.unwrap_or(current.1);
        let text = dates::format(date, time);
        self.write(target, if text.is_empty() { Value::Null } else { Value::String(text) })
    }

    fn selection(&self, target: &Target) -> Option<(Vec<String>, Vec<String>)> {
        let surface = self.document.surface(&target.surface)?;
        let component = surface.component(&target.component)?;
        let scope = surface.scope(&target.base, target.index);
        let values = component
            .prop("options")
            .map(|o| a2ui_core::eval::eval(o, &scope))
            .and_then(|o| o.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|o| o.get("value").map(a2ui_core::eval::display).unwrap_or_default())
            .collect();
        Some((values, selected_values(component, &scope)))
    }

    /// RadioButtons selection changed to `index`.
    pub fn choose(&mut self, target: &Target, index: i32, _checked: bool, _single: bool) -> Vec<Pending> {
        let Some((values, _)) = self.selection(target) else { return Vec::new() };
        let selected = usize::try_from(index).ok().and_then(|i| values.get(i)).cloned();
        let list: Vec<Value> = selected.into_iter().map(Value::String).collect();
        self.write(target, Value::Array(list))
    }

    /// A multi-choice checkbox or chip was toggled.
    pub fn toggle_choice(&mut self, target: &Target, value: &str, checked: bool, single: bool) -> Vec<Pending> {
        let Some((_, mut selected)) = self.selection(target) else { return Vec::new() };
        if single && checked {
            selected = vec![value.to_string()];
        } else if checked {
            if !selected.iter().any(|v| v == value) {
                selected.push(value.to_string());
            }
        } else {
            selected.retain(|v| v != value);
        }
        self.write(target, Value::Array(selected.into_iter().map(Value::String).collect()))
    }

    pub fn open_modal(&mut self, surface: &str, key: &str) {
        if let Some(view) = self.views.get_mut(surface) {
            let _ = view.open_modal(key);
        }
    }

    pub fn modal_closed(&mut self, surface: &str) {
        if let Some(view) = self.views.get_mut(surface) {
            view.modal_closed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn host_calls_made_while_busy_wait_and_keep_their_order() {
        let ui = UiState::default();
        ui.open(RendererState::new(Handle::new()));
        let raise: Raise = &|_, _| {};
        let order = Rc::new(RefCell::new(Vec::new()));
        let log = |n: u32| {
            let order = order.clone();
            move |_: &mut RendererState| {
                order.borrow_mut().push(n);
                Vec::new()
            }
        };
        ui.dispatch(
            |state| {
                // Inside the renderer's work: the host's calls wait instead of being dropped.
                ui.dispatch_host(
                    |s| {
                        s.document.set_strict(true);
                        Vec::new()
                    },
                    raise,
                );
                ui.dispatch_host(log(1), raise);
                ui.dispatch_host(log(2), raise);
                assert!(!state.document.strict());
                Vec::new()
            },
            raise,
        );
        assert_eq!(ui.with(|s| s.document.strict(), raise), Some(true));
        assert_eq!(*order.borrow(), [1, 2]);
        // An echo event while busy is still ignored.
        ui.dispatch(
            |_| {
                ui.dispatch(log(3), raise);
                Vec::new()
            },
            raise,
        );
        assert_eq!(*order.borrow(), [1, 2]);
    }
}
