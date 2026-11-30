//! Per-renderer state on the UI thread, reached from WinRT methods and XAML event handlers by
//! renderer id. Handlers only carry plain data (`Target`), so they are `Send` as WinRT requires.
//!
//! `dispatch` borrows the state, runs the change, releases the borrow, and only then raises the
//! renderer's events, so host handlers may call back into the renderer. A XAML event raised while
//! the state is borrowed (a control echoing a value the renderer just set) is ignored.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use a2ui_core::{pointer, ActionEffect, Change, Document, Outcome, Scope, ServerMessage};
use serde_json::Value;
use windows_core::{Event, HSTRING};
use crate::backend::api::{ClientMessageEventArgs, Renderer, Surface};
use crate::backend::bindings::Windows::Foundation::{TypedEventHandler, Uri};
use crate::backend::bindings::Windows::System::Launcher;

use crate::dates::{self, Date, Time};
use crate::view::{mark_touched, selected_values, SurfaceView};

/// Identifies the component instance an event came from.
#[derive(Clone)]
pub struct Target {
    pub renderer: u64,
    pub surface: String,
    pub key: String,
    pub component: String,
    pub base: String,
    pub index: Option<usize>,
}

#[derive(Default)]
pub struct Events {
    pub surface_created: Event<TypedEventHandler<Renderer, Surface>>,
    pub surface_deleted: Event<TypedEventHandler<Renderer, Surface>>,
    pub client_message: Event<TypedEventHandler<Renderer, ClientMessageEventArgs>>,
}

pub enum Pending {
    SurfaceCreated(String),
    SurfaceDeleted(String),
    Client(String),
    OpenUrl(String),
}

pub struct RendererState {
    pub document: Document,
    pub views: HashMap<String, SurfaceView>,
    events: Arc<Events>,
    /// Weak reference to the WinRT object, used as the `sender` of events.
    sender: windows_core::Weak<Renderer>,
    id: u64,
}

thread_local! {
    static STATES: RefCell<HashMap<u64, Rc<RefCell<RendererState>>>> = RefCell::new(HashMap::new());
}

pub fn register(id: u64, events: Arc<Events>, sender: windows_core::Weak<Renderer>) {
    let state = RendererState { document: Document::new(), views: HashMap::new(), events, sender, id };
    STATES.with(|s| s.borrow_mut().insert(id, Rc::new(RefCell::new(state))));
}

pub fn unregister(id: u64) {
    let state = STATES.with(|s| s.borrow_mut().remove(&id));
    if let Some(state) = state
        && let Ok(mut state) = state.try_borrow_mut() {
            for view in state.views.values_mut() {
                view.close();
            }
        }
}

/// Runs `f` on the renderer's state and raises the events it returns. Does nothing when the
/// renderer is unknown on this thread or its state is already borrowed (re-entrant XAML event).
pub fn dispatch(id: u64, f: impl FnOnce(&mut RendererState) -> Vec<Pending>) {
    let Some(state) = STATES.with(|s| s.borrow().get(&id).cloned()) else { return };
    let (pending, events, sender) = {
        let Ok(mut state) = state.try_borrow_mut() else { return };
        let pending = f(&mut state);
        (pending, state.events.clone(), state.sender.clone())
    };
    if pending.is_empty() {
        return;
    }
    let Some(sender) = sender.upgrade() else { return };
    for item in pending {
        match item {
            Pending::SurfaceCreated(surface) => {
                let surface: Surface = crate::api::SurfaceImpl { renderer: id, surface_id: surface }.into();
                events.surface_created.call(|h| h.Invoke(&sender, &surface));
            }
            Pending::SurfaceDeleted(surface) => {
                let surface: Surface = crate::api::SurfaceImpl { renderer: id, surface_id: surface }.into();
                events.surface_deleted.call(|h| h.Invoke(&sender, &surface));
            }
            Pending::Client(json) => {
                let args: ClientMessageEventArgs = crate::api::ClientMessageEventArgsImpl { json: HSTRING::from(json) }.into();
                events.client_message.call(|h| h.Invoke(&sender, &args));
            }
            Pending::OpenUrl(url) => {
                if let Ok(uri) = Uri::CreateUri(&HSTRING::from(url)) {
                    let _ = Launcher::LaunchUriAsync(&uri);
                }
            }
        }
    }
}

/// Whether `renderer` is open and belongs to this thread (renderer state is per thread).
pub fn is_local(renderer: &Renderer) -> bool {
    STATES.with(|s| {
        s.borrow().values().any(|state| match state.try_borrow() {
            Ok(state) => state.sender.upgrade().as_ref() == Some(renderer),
            // Borrowed: a renderer of this thread is running.
            Err(_) => true,
        })
    })
}

/// Like `dispatch`, but returns a value computed from the state (no events are raised).
pub fn with_state<R>(id: u64, f: impl FnOnce(&mut RendererState) -> R) -> Option<R> {
    let state = STATES.with(|s| s.borrow().get(&id).cloned())?;
    let mut state = state.try_borrow_mut().ok()?;
    Some(f(&mut state))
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
                    match SurfaceView::new(self.id, &id) {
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
                Change::SurfaceUpdated(id) => self.reconcile(&id, &mut pending),
                Change::DataUpdated(id, path) => {
                    let (Some(view), Some(surface)) = (self.views.get_mut(&id), self.document.surface(&id)) else { continue };
                    if let Err(e) = view.data_changed(surface, &path) {
                        pending.push(Pending::Client(a2ui_core::document::error("RENDER_ERROR", &e.message(), Some(&id))));
                    }
                }
                Change::SurfaceDeleted(id) => {
                    if let Some(mut view) = self.views.remove(&id) {
                        view.close();
                    }
                    pending.push(Pending::SurfaceDeleted(id));
                }
                // An agent call was answered (this snapshot does not route calls).
                Change::Reevaluate(id) => self.reconcile(&id, &mut pending),
            }
        }
        pending.extend(outcome.outbound.into_iter().map(Pending::Client));
        pending
    }

    fn reconcile(&mut self, id: &str, pending: &mut Vec<Pending>) {
        let (Some(view), Some(surface)) = (self.views.get_mut(id), self.document.surface(id)) else { return };
        if let Err(e) = view.reconcile(surface) {
            pending.push(Pending::Client(a2ui_core::document::error("RENDER_ERROR", &e.message(), Some(id))));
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
        if let Some(view) = self.views.get_mut(&target.surface) {
            mark_touched(view, &target.key);
        }
        let Some(path) = self.value_path(target) else { return Vec::new() };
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
        let scope = Scope::new(&surface.data, &target.base, target.index);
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

    /// RadioButtons selection changed to `index` (WinUI 3; the system backend uses `toggle_choice`).
    #[cfg(xaml = "winui")]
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
