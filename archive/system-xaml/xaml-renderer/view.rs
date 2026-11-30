//! One surface's WinUI element tree, kept in sync with `a2ui_core::Surface`.
//!
//! Elements are cached by key (`<template scope>|<component id>`) and reused across updates so
//! that focus, caret and IME state survive data changes. Each `reconcile` walks the component
//! graph from `root` with an explicit stack, then builds children before their parents.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use a2ui_core::eval::{display, eval, eval_bool, eval_number, eval_string, first_failed_check};
use a2ui_core::markdown::{self, BlockKind};
use a2ui_core::{pointer, Component, Scope, Surface};
use serde_json::Value;
use windows_core::{EventRevoker, IInspectable, Interface, Result, HSTRING};
use crate::backend::xaml::Automation::Peers::{AccessibilityView, AutomationLiveSetting};
use crate::backend::xaml::Automation::AutomationProperties;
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

use crate::flex::{self, Flex, FlexHandle, Item};
use crate::state::{dispatch, Target};

const SPACING: f64 = 8.0;

/// One cached element.
struct Node {
    /// Component type plus any variant that needs a different control (e.g. `TextField:number`).
    kind: String,
    element: FrameworkElement,
    /// Inner panel for composite elements (List, multi-choice, date+time).
    inner: Option<Panel>,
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
    revokers: Vec<EventRevoker>,
    /// `Loaded` handler that resolves the element's named style (see `set_named_style`).
    style_loaded: Option<EventRevoker>,
}

/// A visit produced by the traversal: where a component appears and with what children.
#[derive(Clone)]
struct Visit {
    key: String,
    id: String,
    base: String,
    index: Option<usize>,
    children: Vec<String>,
}

pub struct SurfaceView {
    renderer: u64,
    surface: String,
    /// Stable root returned as `Surface.Content` / placed in the island.
    pub host: Border,
    nodes: HashMap<String, Node>,
    /// The last traversal, by key, for updating single nodes after a data change.
    visits: HashMap<String, Visit>,
    /// Data paths of template lists: a change to their length changes the tree's shape.
    lists: Vec<String>,
    /// Island in a host window; the scroll viewer lets a tall surface scroll vertically.
    island: Option<(Island, ScrollViewer)>,
    /// Open modal: dialog, key of its content node, and the `Closed` registration.
    dialog: Option<(ContentDialog, String, EventRevoker)>,
}

impl SurfaceView {
    pub fn new(renderer: u64, surface: &str) -> Result<Self> {
        Ok(Self {
            renderer,
            surface: surface.to_string(),
            host: Border::new()?,
            nodes: HashMap::new(),
            visits: HashMap::new(),
            lists: Vec::new(),
            island: None,
            dialog: None,
        })
    }

    // -----------------------------------------------------------------------------------------
    // Hosting

    pub fn attach_to_window(&mut self, parent: HWND) -> Result<()> {
        self.detach_island()?;
        // The island covers the host window: paint the theme's page background, otherwise
        // dark-theme text (white) would sit on the window's default white background.
        let scroll = ScrollViewer::new()?;
        let page = Border::new()?;
        if let Some(style) = theme_style(PAGE_STYLE) {
            page.SetStyle(&style)?;
        }
        page.SetChild(&scroll)?;
        // Content keeps its natural height at the top of the window, as on a web page.
        self.host.SetVerticalAlignment(VerticalAlignment::Top)?;
        scroll.SetContent(&self.host)?;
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
            self.host.SetVerticalAlignment(VerticalAlignment::Stretch)?;
            island.close()?;
        }
        Ok(())
    }

    pub fn close(&mut self) {
        if let Some((dialog, _, _)) = self.dialog.take() {
            let _ = dialog.Hide();
        }
        let _ = self.detach_island();
        let _ = self.host.SetChild(None::<&UIElement>);
        self.nodes.clear();
        self.visits.clear();
    }

    // -----------------------------------------------------------------------------------------
    // Reconciliation

    pub fn reconcile(&mut self, surface: &Surface) -> Result<()> {
        if surface.root().is_none() {
            return Ok(()); // buffered until `root` exists
        }
        let (visits, lists) = traverse(surface);
        let visited: HashSet<&str> = visits.iter().map(|v| v.key.as_str()).collect();

        // Drop nodes that are no longer reachable.
        let stale: Vec<String> = self.nodes.keys().filter(|k| !visited.contains(k.as_str())).cloned().collect();
        for key in stale {
            if let Some(node) = self.nodes.remove(&key) {
                detach(&node.element);
            }
        }

        // Children first, so parents can attach them.
        for visit in visits.iter().rev() {
            self.refresh(surface, visit, true)?;
        }
        self.visits = visits.into_iter().map(|v| (v.key.clone(), v)).collect();
        self.lists = lists;

        let root = self.nodes.get("|root").map(|n| n.element.clone());
        let current = self.host.Child().ok();
        if !same_opt(current.as_ref(), root.as_ref()) {
            if let Some(root) = &root {
                detach(root);
            }
            self.host.SetChild(as_ui(root.as_ref())?.as_ref())?;
        }

        // Keep an open modal's content in sync.
        if let Some((dialog, key, _)) = &self.dialog
            && let Some(content) = self.nodes.get(key).map(|n| n.element.clone())
                && !same_opt(dialog.Content().ok().as_ref(), Some(&content)) {
                    detach(&content);
                    dialog.SetContent(&content)?;
                }
        Ok(())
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
        Ok(())
    }

    /// Creates or updates the node of one visit, recording the data paths it reads. Returns
    /// false, without changes, when the control type changed and `replace` is not allowed.
    fn refresh(&mut self, surface: &Surface, visit: &Visit, replace: bool) -> Result<bool> {
        let component = &surface.components[&visit.id];
        let reads = RefCell::new(Vec::new());
        let scope = Scope::new(&surface.data, &visit.base, visit.index).recording(&reads);
        let kind = element_kind(component, &scope);
        if self.nodes.get(&visit.key).is_some_and(|n| n.kind != kind) {
            if !replace {
                return Ok(false);
            }
            if let Some(old) = self.nodes.remove(&visit.key) {
                detach(&old.element);
            }
        }
        if !self.nodes.contains_key(&visit.key) {
            let node = self.create(&kind, visit)?;
            self.nodes.insert(visit.key.clone(), node);
        }
        let children: Vec<(FrameworkElement, Option<f64>, bool)> = visit
            .children
            .iter()
            .filter_map(|k| self.nodes.get(k).map(|n| (n.element.clone(), weight_of(surface, k), shrinkable(&n.kind))))
            .collect();
        let target = self.target(visit);
        let node = self.nodes.get_mut(&visit.key).unwrap();
        update(node, component, &scope, &children, &target)?;
        accessibility(&node.element, component, &scope)?;
        let mut deps = reads.into_inner();
        deps.sort();
        deps.dedup();
        node.deps = deps;
        Ok(true)
    }

    fn target(&self, visit: &Visit) -> Target {
        Target {
            renderer: self.renderer,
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
        let Some(content) = self.nodes.get(&content_key).map(|n| n.element.clone()) else { return Ok(()) };
        let dialog = ContentDialog::new()?;
        dialog.SetXamlRoot(&node.element.XamlRoot()?)?;
        detach(&content);
        dialog.SetContent(&content)?;
        dialog.SetCloseButtonText(&HSTRING::from("Close"))?;
        let target = Target { key: key.to_string(), ..self.target(&visit) };
        let closed = dialog.Closed(move |_, _| {
            let target = target.clone();
            dispatch(target.renderer, move |state| {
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
        let target = self.target(visit);
        let mut revokers = Vec::new();
        let mut inner = None;
        let mut flex = None;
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
            "List" => {
                let scroll = ScrollViewer::new()?;
                let panel = StackPanel::new()?;
                panel.SetSpacing(SPACING)?;
                scroll.SetContent(&panel)?;
                inner = Some(panel.cast()?);
                scroll.cast()?
            }
            "Card" => {
                let card = Border::new()?;
                card.SetCornerRadius(CornerRadius { TopLeft: 8.0, TopRight: 8.0, BottomRight: 8.0, BottomLeft: 8.0 })?;
                card.SetPadding(Thickness { Left: 16.0, Top: 16.0, Right: 16.0, Bottom: 16.0 })?;
                card.SetBorderThickness(Thickness { Left: 1.0, Top: 1.0, Right: 1.0, Bottom: 1.0 })?;
                if let Some(style) = theme_style(CARD_STYLE) {
                    card.SetStyle(&style)?;
                }
                card.cast()?
            }
            #[cfg(xaml = "winui")]
            "Tabs" => {
                let tabs = TabView::new()?;
                tabs.SetIsAddTabButtonVisible(false)?;
                tabs.SetCanReorderTabs(false)?;
                tabs.cast()?
            }
            // The system framework has no TabView.
            #[cfg(xaml = "uwp")]
            "Tabs" => Pivot::new()?.cast()?,
            // The trigger opens the modal: see `RendererState::activate`.
            "Modal" => Border::new()?.cast()?,
            "Divider:horizontal" | "Divider:vertical" => {
                let line = Rectangle::new()?;
                if let Some(style) = theme_style(DIVIDER_STYLE) {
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
                revokers.push(button.Click(move |_, _| {
                    let target = target.clone();
                    dispatch(target.renderer, move |state| state.activate(&target));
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
                revokers.push(text.TextChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<TextBox>()) else { return };
                    let Ok(text) = sender.Text() else { return };
                    write_value(&target, Value::String(text.to_string_lossy()));
                })?);
                text.cast()?
            }
            "TextField:obscured" => {
                let password = PasswordBox::new()?;
                let target = target.clone();
                revokers.push(password.PasswordChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<PasswordBox>()) else { return };
                    let Ok(text) = sender.Password() else { return };
                    write_value(&target, Value::String(text.to_string_lossy()));
                })?);
                password.cast()?
            }
            #[cfg(xaml = "winui")]
            "TextField:number" => {
                let number = NumberBox::new()?;
                let target = target.clone();
                revokers.push(number.ValueChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let Ok(value) = sender.Value() else { return };
                    write_value(&target, number_value(value));
                })?);
                number.cast()?
            }
            // The system framework has no NumberBox: a text box that writes the number it parses
            // (text that does not parse yet, like "1e", writes nothing).
            #[cfg(xaml = "uwp")]
            "TextField:number" => {
                let field = TextBox::new()?;
                let target = target.clone();
                revokers.push(field.TextChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<TextBox>()) else { return };
                    let Ok(text) = sender.Text() else { return };
                    let text = text.to_string_lossy();
                    match text.trim() {
                        "" => write_value(&target, Value::Null),
                        text => {
                            if let Ok(number) = text.parse::<f64>() {
                                write_value(&target, number_value(number));
                            }
                        }
                    }
                })?);
                field.cast()?
            }
            "CheckBox" => {
                let check = CheckBox::new()?;
                for checked in [true, false] {
                    let target = target.clone();
                    let handler = move |_: windows_core::Ref<IInspectable>, _: windows_core::Ref<RoutedEventArgs>| {
                        write_value(&target, Value::Bool(checked));
                    };
                    revokers.push(if checked { check.Checked(handler)? } else { check.Unchecked(handler)? });
                }
                check.cast()?
            }
            #[cfg(xaml = "winui")]
            "ChoicePicker:radio" => {
                let radios = RadioButtons::new()?;
                let target = target.clone();
                revokers.push(radios.SelectionChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<RadioButtons>()) else { return };
                    let Ok(index) = sender.SelectedIndex() else { return };
                    let target = target.clone();
                    dispatch(target.renderer, move |state| state.choose(&target, index, true, true));
                })?);
                radios.cast()?
            }
            "ChoicePicker:checkbox" | "ChoicePicker:radioGroup" | "ChoicePicker:chips" | "ChoicePicker:chipsSingle" => {
                let panel: Panel = if kind == "ChoicePicker:checkbox" || kind == "ChoicePicker:radioGroup" {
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
                revokers.push(slider.ValueChanged(move |sender, _| {
                    let Ok(sender) = sender.ok().and_then(|s| s.cast::<Slider>()) else { return };
                    let Ok(value) = sender.Value() else { return };
                    write_value(&target, number_value(value));
                })?);
                slider.cast()?
            }
            "DateTimeInput:date" => {
                let picker = CalendarDatePicker::new()?;
                let target = target.clone();
                revokers.push(picker.DateChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let date = sender.Date().ok().map(crate::dates::from_datetime);
                    let target = target.clone();
                    dispatch(target.renderer, move |state| state.write_date(&target, Some(date), None));
                })?);
                picker.cast()?
            }
            "DateTimeInput:time" => {
                let picker = TimePicker::new()?;
                let target = target.clone();
                revokers.push(picker.SelectedTimeChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let time = sender.SelectedTime().ok().map(crate::dates::from_timespan);
                    let target = target.clone();
                    dispatch(target.renderer, move |state| state.write_date(&target, None, Some(time)));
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
                revokers.push(date.DateChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let date = sender.Date().ok().map(crate::dates::from_datetime);
                    let t = t.clone();
                    dispatch(t.renderer, move |state| state.write_date(&t, Some(date), None));
                })?);
                let t = target.clone();
                revokers.push(time.SelectedTimeChanged(move |sender, _| {
                    let Ok(sender) = sender.ok() else { return };
                    let value = sender.SelectedTime().ok().map(crate::dates::from_timespan);
                    let t = t.clone();
                    dispatch(t.renderer, move |state| state.write_date(&t, None, Some(value)));
                })?);
                panel.Children()?.Append(&date)?;
                panel.Children()?.Append(&time)?;
                inner = Some(panel.clone().cast()?);
                panel.cast()?
            }
            _ => {
                // Unknown component (e.g. from another catalog): show its type name.
                let text = TextBlock::new()?;
                text.SetText(&HSTRING::from(format!("[{}]", kind)))?;
                text.cast()?
            }
        };
        Ok(Node { kind: kind.to_string(), element, inner, layout: String::new(), touched: false, applied: HashMap::new(), flex, deps: Vec::new(), revokers, style_loaded: None })
    }
}

// ---------------------------------------------------------------------------------------------
// Traversal

fn key_of(base: &str, id: &str) -> String {
    format!("{base}|{id}")
}

/// Visits every component reachable from `root` (pre-order, explicit stack, cycle-safe). Also
/// returns the data paths of the template lists it expanded.
fn traverse(surface: &Surface) -> (Vec<Visit>, Vec<String>) {
    let mut visits = Vec::new();
    let mut lists = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![(String::from("root"), String::new(), None::<usize>)];
    while let Some((id, base, index)) = stack.pop() {
        let key = key_of(&base, &id);
        let Some(component) = surface.component(&id) else { continue };
        if !seen.insert(key.clone()) {
            continue;
        }
        let scope = Scope::new(&surface.data, &base, index);
        let refs = child_refs(component, &scope, &mut lists);
        let children: Vec<String> = refs
            .iter()
            .filter(|(child, child_base, _)| surface.component(child).is_some() && !seen.contains(&key_of(child_base, child)))
            .map(|(child, child_base, _)| key_of(child_base, child))
            .collect();
        for (child, child_base, child_index) in refs.into_iter().rev() {
            stack.push((child, child_base, child_index));
        }
        visits.push(Visit { key, id, base, index, children });
    }
    (visits, lists)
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
            Some(Value::Object(template)) => {
                let (Some(id), Some(path)) =
                    (template.get("componentId").and_then(Value::as_str), template.get("path").and_then(Value::as_str))
                else {
                    return Vec::new();
                };
                let list_path = pointer::resolve(scope.base, path);
                let count = pointer::get(scope.data, &list_path).and_then(Value::as_array).map_or(0, Vec::len);
                lists.push(list_path.clone());
                (0..count).map(|i| (id.to_string(), format!("{}/{i}", list_path.trim_end_matches('/')), Some(i))).collect()
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn weight_of(surface: &Surface, key: &str) -> Option<f64> {
    let id = key.rsplit_once('|').map_or(key, |(_, id)| id);
    surface.component(id)?.prop("weight")?.as_f64()
}

/// Control type for a component; a change here replaces the element.
fn element_kind(component: &Component, scope: &Scope) -> String {
    let variant = |name: &str| component.prop(name).map(|v| eval_string(v, scope)).unwrap_or_default();
    let kind = component.kind.as_str();
    match kind {
        "Text" if !markdown::is_plain(&markdown::parse(&variant("text"))) => "Text:rich".into(),
        "Image" if variant("variant") == "avatar" => "Image:avatar".into(),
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
                // RadioButtons is WinUI only; the system backend groups RadioButton controls.
                (false, true) if cfg!(xaml = "uwp") => "ChoicePicker:radioGroup".into(),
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
    target: &Target,
) -> Result<()> {
    let element = node.element.clone();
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
            if let Some(source) = bitmap(&text("url")) {
                image.SetSource(&source)?;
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
                "smallFeature" => image.SetHeight(64.0)?,
                "largeFeature" => image.SetHeight(200.0)?,
                "header" => image.SetHeight(180.0)?,
                _ => image.SetHeight(120.0)?,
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
            let items = node.inner.as_ref().unwrap().Children()?;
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
        "List" => {
            let scroll: ScrollViewer = element.cast()?;
            let panel: StackPanel = node.inner.as_ref().unwrap().cast()?;
            let horizontal = text("direction") == "horizontal";
            panel.SetOrientation(if horizontal { Orientation::Horizontal } else { Orientation::Vertical })?;
            if horizontal {
                scroll.SetHorizontalScrollBarVisibility(ScrollBarVisibility::Auto)?;
                scroll.SetHorizontalScrollMode(ScrollMode::Enabled)?;
                scroll.SetVerticalScrollBarVisibility(ScrollBarVisibility::Disabled)?;
            }
            let elements: Vec<FrameworkElement> = children.iter().map(|(e, _, _)| e.clone()).collect();
            for child in &elements {
                align_cross(child, !horizontal, &text("align"))?;
            }
            set_panel_children(&panel.cast()?, &elements)?;
        }
        "Card" => {
            let card: Border = element.cast()?;
            set_border_child(&card, children.first().map(|(e, _, _)| e))?;
        }
        #[cfg(xaml = "uwp")]
        "Tabs" => {
            let tabs: Pivot = element.cast()?;
            let items = tabs.Items()?;
            let titles = tab_titles(component, scope);
            while (items.Size()? as usize) > titles.len() {
                items.RemoveAt(items.Size()? - 1)?;
            }
            while (items.Size()? as usize) < titles.len() {
                items.Append(&PivotItem::new()?.cast::<IInspectable>()?)?;
            }
            for (i, title) in titles.iter().enumerate() {
                let item: PivotItem = items.GetAt(i as u32)?.cast()?;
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
        #[cfg(xaml = "winui")]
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
        #[cfg(xaml = "uwp")]
        "TextField:number" => {
            let field: TextBox = element.cast()?;
            if fresh(node, "label", &text("label")) {
                field.SetHeader(header("label").as_ref())?;
            }
            if fresh(node, "placeholder", &text("placeholder")) {
                field.SetPlaceholderText(&HSTRING::from(text("placeholder")))?;
            }
            // Leave the text alone while it already reads as the bound number ("1." is 1).
            let value = component.prop("value").and_then(|v| eval_number(v, scope));
            let current = field.Text()?.to_string_lossy().trim().parse::<f64>().ok();
            if current != value {
                let shown = value.map(|v| display(&number_value(v))).unwrap_or_default();
                field.SetText(&HSTRING::from(shown))?;
            }
            let message = check_message(node, component, scope);
            if fresh(node, "description", message.as_deref().unwrap_or("")) {
                field.SetDescription(message.map(|m| boxed(&m)).as_ref())?;
            }
        }
        #[cfg(xaml = "winui")]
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
        #[cfg(xaml = "winui")]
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
        "ChoicePicker:checkbox" | "ChoicePicker:radioGroup" | "ChoicePicker:chips" | "ChoicePicker:chipsSingle" => {
            let panel = node.inner.clone().unwrap();
            let (labels, values) = options(component, scope);
            let signature = format!("{labels:?}{values:?}");
            let label = text("label");
            if node.layout != signature {
                node.layout = signature;
                node.revokers.clear();
                let items = panel.Children()?;
                items.Clear()?;
                let listed = node.kind == "ChoicePicker:checkbox" || node.kind == "ChoicePicker:radioGroup";
                if !label.is_empty() && listed {
                    let title = TextBlock::new()?;
                    title.SetText(&HSTRING::from(label.as_str()))?;
                    items.Append(&title)?;
                }
                let single = node.kind == "ChoicePicker:chipsSingle" || node.kind == "ChoicePicker:radioGroup";
                for (option_label, option_value) in labels.iter().zip(values.iter()) {
                    let toggle: ToggleButton = match node.kind.as_str() {
                        "ChoicePicker:checkbox" => CheckBox::new()?.cast()?,
                        // Radio buttons in one panel form a group by themselves.
                        #[cfg(xaml = "uwp")]
                        "ChoicePicker:radioGroup" => RadioButton::new()?.cast()?,
                        _ => ToggleButton::new()?,
                    };
                    toggle.SetContent(&boxed(option_label))?;
                    for checked in [true, false] {
                        let target = target.clone();
                        let value = option_value.clone();
                        let handler = move |_: windows_core::Ref<IInspectable>, _: windows_core::Ref<RoutedEventArgs>| {
                            let target = target.clone();
                            let value = value.clone();
                            dispatch(target.renderer, move |state| state.toggle_choice(&target, &value, checked, single));
                        };
                        node.revokers.push(if checked { toggle.Checked(handler)? } else { toggle.Unchecked(handler)? });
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
                    let items = node.inner.as_ref().unwrap().Children()?;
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
                if let Some(min) = crate::dates::split(&text("min")).0 {
                    picker.SetMinDate(crate::dates::to_datetime(min))?;
                }
                if let Some(max) = crate::dates::split(&text("max")).0 {
                    picker.SetMaxDate(crate::dates::to_datetime(max))?;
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

/// Removes `element` from its logical parent, whatever kind of container that is.
fn detach(element: &FrameworkElement) {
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
    }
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

#[cfg(xaml = "winui")]
fn display_inspectable(value: &IInspectable) -> String {
    value
        .cast::<windows_reference::IReference<HSTRING>>()
        .and_then(|r| r.Value())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default()
}

/// Looks up a theme resource (style or brush) from the application resources.
/// A theme resource by its WinUI 3 key (mapped to the backend's own key).
fn resource<T: Interface>(name: &str) -> Option<T> {
    let resources = Application::Current().ok()?.Resources().ok()?;
    let key = boxed(crate::backend::resource_key(name));
    if !resources.HasKey(&key).unwrap_or(false) {
        // The system framework finds its theme resources through `Lookup` only.
        if cfg!(xaml = "winui") {
            return None;
        }
    }
    resources.Lookup(&key).ok()?.cast().ok()
}

/// Applies a named style (`TitleTextBlockStyle`, `AccentButtonStyle`, …) the way
/// `{StaticResource}` resolves it: the nearest ancestor's `Resources` entry, else the
/// application's. The element is usually not in the tree yet, so the application's style is set
/// now and the lookup runs again each time the element is loaded. `None` clears the local style,
/// so implicit styles (`<Style TargetType="Button">` in a page's resources) apply.
fn set_named_style(node: &mut Node, key: Option<&'static str>) -> Result<()> {
    let element = node.element.clone();
    node.style_loaded = None;
    let Some(key) = key else {
        return crate::markup::clear_value(&element.cast()?, &FrameworkElement::StyleProperty()?);
    };
    apply_named_style(&element, key);
    node.style_loaded = Some(element.Loaded(move |sender, _| {
        if let Some(element) = sender.as_ref().and_then(|s| s.cast::<FrameworkElement>().ok()) {
            apply_named_style(&element, key);
        }
    })?);
    Ok(())
}

fn apply_named_style(element: &FrameworkElement, key: &str) {
    let Some(style) = nearest_resource::<Style>(element, key).or_else(|| resource::<Style>(key)) else { return };
    if element.Style().ok().as_ref() != Some(&style) {
        let _ = element.SetStyle(&style);
    }
}

/// A resource that the `Resources` of one of the element's ancestors defines for `name` (under its
/// WinUI 3 name or the backend's own), nearest first. A dictionary answers for keys it does not
/// define too (with the framework's or application's value), so only a value that differs from
/// the application's counts.
fn nearest_resource<T: Interface>(element: &FrameworkElement, name: &str) -> Option<T> {
    let own = crate::backend::resource_key(name);
    let names = if own == name { vec![name] } else { vec![name, own] };
    let keys: Vec<(IInspectable, Option<IInspectable>)> =
        names.into_iter().map(|n| (boxed(n), resource::<IInspectable>(n))).collect();
    let mut current = VisualTreeHelper::GetParent(element).ok();
    while let Some(object) = current {
        if let Ok(resources) = object.cast::<FrameworkElement>().and_then(|e| e.Resources()) {
            for (key, global) in &keys {
                if let Ok(found) = resources.Lookup(key)
                    && Some(&found) != global.as_ref() {
                        return found.cast().ok();
                    }
            }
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

thread_local! {
    static STYLES: RefCell<Option<ResourceDictionary>> = const { RefCell::new(None) };
}

fn theme_styles_xaml() -> String {
    let key = crate::backend::resource_key;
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
        page = key("ApplicationPageBackgroundThemeBrush"),
        card = key("CardBackgroundFillColorDefaultBrush"),
        stroke = key("CardStrokeColorDefaultBrush"),
        divider = key("DividerStrokeColorDefaultBrush"),
    )
}

/// One of the renderer's theme-aware styles (parsed once per thread).
fn theme_style(key: &str) -> Option<Style> {
    STYLES.with(|styles| {
        let mut styles = styles.borrow_mut();
        if styles.is_none() {
            *styles = XamlReader::Load(&HSTRING::from(theme_styles_xaml())).and_then(|d| d.cast()).ok();
        }
        styles.as_ref()?.Lookup(&boxed(key)).ok()?.cast().ok()
    })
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
                (16, format!(r#" Foreground="{{ThemeResource {}}}""#, crate::backend::SECONDARY_TEXT_BRUSH), String::new())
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
        "Video" => node.element.cast().ok(),
        "AudioPlayer" => node.inner.as_ref().and_then(|p| p.Children().ok()?.GetAt(1).ok()?.cast().ok()),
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

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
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

fn write_value(target: &Target, value: Value) {
    let target = target.clone();
    dispatch(target.renderer, move |state| state.write(&target, value));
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
    use super::reshapes;

    #[test]
    fn only_list_or_item_replacement_reshapes_a_template() {
        assert!(reshapes("/", "/items"));
        assert!(reshapes("/items", "/items"));
        assert!(reshapes("/items/2", "/items"));
        assert!(!reshapes("/items/1/name", "/items"));
        assert!(!reshapes("/title", "/items"));
    }
}
