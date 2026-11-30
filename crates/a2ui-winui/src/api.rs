//! The renderer's WinRT classes (`Renderer`, `Surface`, `ClientMessageEventArgs`, `Host`; the
//! XAML classes `SurfaceView` and `XamlMetaDataProvider` are in `markup.rs`).

use std::sync::Mutex;

use windows_core::{implement, Weak, IInspectable, IUnknownImpl, Interface, OutRef, Ref, Result, HRESULT, HSTRING};
use crate::backend::api::*;
use crate::backend::{DispatcherQueue, DispatcherQueueHandler};
use crate::backend::xaml::UIElement;
use crate::backend::bindings::Windows::Foundation::{IClosable, IClosable_Impl, TypedEventHandler};
use crate::backend::bindings::Windows::Win32::{IActivationFactory, IActivationFactory_Impl, IReferenceTrackerExtension, IReferenceTrackerExtension_Impl, ITrackerOwner, HWND, MSG};
use crate::backend::xaml::DependencyObject;
use crate::backend::xaml::Controls::ContentPresenter;

use crate::state::{dispatch_host, with_state, Events, Handle, RendererState, UiState};
use crate::{backend, view};

const CLASS_E_CLASSNOTAVAILABLE: HRESULT = HRESULT(0x80040111_u32 as i32);
const E_NOTIMPL: HRESULT = HRESULT(0x80004001_u32 as i32);
const E_INVALIDARG: HRESULT = HRESULT(0x80070057_u32 as i32);
const RO_E_CLOSED: HRESULT = HRESULT(0x80000013_u32 as i32);
const E_ILLEGAL_METHOD_CALL: HRESULT = HRESULT(0x8000000E_u32 as i32);
const RPC_E_WRONG_THREAD: HRESULT = HRESULT(0x8001010E_u32 as i32);

/// Composes a XAML `DependencyObject`, whose tracker handles hold the handlers (see `tracker`).
#[a2ui_implement::implement(Renderer, IClosable, IReferenceTrackerExtension)]
pub(crate) struct RendererImpl {
    pub(crate) events: Events,
    /// The renderer's state, used on the thread that created the renderer.
    pub(crate) ui: UiState,
    /// The capabilities as of the last `AddCatalog`, readable from any thread.
    capabilities: Mutex<String>,
}

impl RendererImpl_Impl {
    fn handle(&self) -> Result<Handle> {
        self.to_interface::<Renderer>().downgrade()
    }

    /// The renderer's thread's queue, from its XAML base (readable on any thread).
    fn queue(&self) -> Result<DispatcherQueue> {
        self.to_interface::<Renderer>().cast::<DependencyObject>()?.DispatcherQueue()
    }

    /// The XAML base that holds the handlers, when the caller is on its thread.
    fn owner(&self) -> Option<ITrackerOwner> {
        self.ui.here().then(|| self.to_interface::<Renderer>().cast().ok()).flatten()
    }

    /// Runs `f` on the renderer's state, which lives on its UI thread.
    fn on_ui_thread<R>(&self, f: impl FnOnce(&mut RendererState) -> R) -> Result<R> {
        if !self.ui.here() {
            return Err(windows_core::Error::new(RPC_E_WRONG_THREAD, "call the renderer on its UI thread"));
        }
        if self.ui.busy() {
            return Err(windows_core::Error::new(E_ILLEGAL_METHOD_CALL, "the renderer is busy: call it after its event handlers return"));
        }
        with_state(&self.handle()?, f).ok_or_else(|| windows_core::Error::new(RO_E_CLOSED, "the renderer is closed"))
    }
}

impl IRenderer_Impl for RendererImpl_Impl {
    fn Capabilities(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.capabilities.lock().unwrap().as_str()))
    }

    fn Strict(&self) -> Result<bool> {
        self.on_ui_thread(|s| s.document.strict())
    }

    fn SetStrict(&self, value: bool) -> Result<()> {
        self.on_ui_thread(|s| s.document.set_strict(value))
    }

    fn AddCatalog(&self, json: &HSTRING) -> Result<()> {
        let json: serde_json::Value = serde_json::from_str(&json.to_string_lossy())
            .map_err(|e| windows_core::Error::new(E_INVALIDARG, format!("catalog is not JSON: {e}")))?;
        let capabilities = self
            .on_ui_thread(|s| s.document.add_catalog(json).map(|_| s.document.capabilities().to_string()))?
            .map_err(|e| windows_core::Error::new(E_INVALIDARG, e))?;
        *self.capabilities.lock().unwrap() = capabilities;
        Ok(())
    }

    fn ProcessMessage(&self, json: &HSTRING) -> Result<()> {
        // A malformed message is the agent's mistake: it is reported to the agent (an `error`
        // through ClientMessage), not to the host as a failed call.
        let message = a2ui_core::protocol::parse(&json.to_string_lossy()).map_err(|e| e.envelope);
        let apply = move |state: &mut crate::state::RendererState| match message {
            Ok(message) => state.apply(message),
            Err(envelope) => vec![crate::state::Pending::Client(envelope)],
        };
        let handle = self.handle()?;
        let queue = self.queue()?;
        if queue.HasThreadAccess().unwrap_or(false) {
            dispatch_host(handle, apply);
        } else {
            // The handler type is `Fn`; it runs once, so take the work out of a cell.
            let apply = std::sync::Mutex::new(Some(apply));
            queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
                if let Some(apply) = apply.lock().unwrap().take() {
                    dispatch_host(handle.clone(), apply);
                }
                Ok(())
            }))?;
        }
        Ok(())
    }

    fn GetDataModel(&self, surface_id: &HSTRING) -> Result<HSTRING> {
        let surface_id = surface_id.to_string_lossy();
        with_state(&self.handle()?, |s| s.document.data_model(&surface_id).map(|d| d.to_string()))
            .flatten()
            .map(HSTRING::from)
            .ok_or_else(|| windows_core::Error::new(E_INVALIDARG, "unknown surface"))
    }

    fn GetSurface(&self, surface_id: &HSTRING) -> Result<Surface> {
        let surface_id = surface_id.to_string_lossy();
        let handle = self.handle()?;
        if with_state(&handle, |s| s.views.contains_key(&surface_id)).unwrap_or(false) {
            SurfaceImpl::create(handle, surface_id)
        } else {
            Err(windows_core::Error::new(E_INVALIDARG, "unknown surface"))
        }
    }

    fn SurfaceCreated(&self, handler: Ref<TypedEventHandler<Renderer, Surface>>) -> Result<i64> {
        self.events.surface_created.add(self.owner().as_ref(), handler.ok()?)
    }

    fn RemoveSurfaceCreated(&self, token: i64) -> Result<()> {
        self.events.surface_created.remove(self.owner().as_ref(), token);
        Ok(())
    }

    fn SurfaceDeleted(&self, handler: Ref<TypedEventHandler<Renderer, Surface>>) -> Result<i64> {
        self.events.surface_deleted.add(self.owner().as_ref(), handler.ok()?)
    }

    fn RemoveSurfaceDeleted(&self, token: i64) -> Result<()> {
        self.events.surface_deleted.remove(self.owner().as_ref(), token);
        Ok(())
    }

    fn ClientMessage(&self, handler: Ref<TypedEventHandler<Renderer, ClientMessageEventArgs>>) -> Result<i64> {
        self.events.client_message.add(self.owner().as_ref(), handler.ok()?)
    }

    fn RemoveClientMessage(&self, token: i64) -> Result<()> {
        self.events.client_message.remove(self.owner().as_ref(), token);
        Ok(())
    }

    fn ComponentRequested(&self, handler: Ref<TypedEventHandler<Renderer, ComponentRequestedEventArgs>>) -> Result<i64> {
        self.events.component_requested.add(self.owner().as_ref(), handler.ok()?)
    }

    fn RemoveComponentRequested(&self, token: i64) -> Result<()> {
        self.events.component_requested.remove(self.owner().as_ref(), token);
        Ok(())
    }
}

// XAML reads the renderer's reference count from its `Release`: windows-rs returns the real one.
impl IReferenceTrackerExtension_Impl for RendererImpl_Impl {}

impl IClosable_Impl for RendererImpl_Impl {
    fn Close(&self) -> Result<()> {
        if !self.ui.here() {
            return Err(windows_core::Error::new(RPC_E_WRONG_THREAD, "close the renderer on its UI thread"));
        }
        let owner = self.owner();
        if let Some(mut state) = self.ui.close() {
            for view in state.views.values_mut() {
                view.close();
            }
        }
        self.events.surface_created.clear(owner.as_ref());
        self.events.surface_deleted.clear(owner.as_ref());
        self.events.client_message.clear(owner.as_ref());
        self.events.component_requested.clear(owner.as_ref());
        Ok(())
    }
}

#[implement(ClientMessageEventArgs)]
pub(crate) struct ClientMessageEventArgsImpl {
    pub(crate) json: HSTRING,
    pub(crate) surface_id: HSTRING,
    pub(crate) renderer_data_model: HSTRING,
}

impl IClientMessageEventArgs_Impl for ClientMessageEventArgsImpl_Impl {
    fn Json(&self) -> Result<HSTRING> {
        Ok(self.json.clone())
    }

    fn SurfaceId(&self) -> Result<HSTRING> {
        Ok(self.surface_id.clone())
    }

    fn RendererDataModel(&self) -> Result<HSTRING> {
        Ok(self.renderer_data_model.clone())
    }
}

#[implement(ComponentRequestedEventArgs)]
pub(crate) struct ComponentRequestedEventArgsImpl {
    target: view::TargetCell,
    kind: String,
    catalog: String,
    properties: String,
    /// The presenter and the children's elements, held weakly: the renderer's state owns them. A
    /// host handler that keeps the arguments (to `Write` from its control's events) then holds no
    /// element, so the control, its handler and the arguments do not keep one another alive
    /// once the renderer is gone (a cycle through native references the collector cannot see).
    container: Weak<ContentPresenter>,
    children: Vec<(String, Weak<UIElement>)>,
}

impl ComponentRequestedEventArgsImpl {
    pub(crate) fn new(request: view::ComponentRequest) -> Result<Self> {
        let view::ComponentRequest { target, kind, catalog, properties, container, children } = request;
        let children = children.into_iter().map(|(id, element)| Ok((id, element.downgrade()?))).collect::<Result<_>>()?;
        Ok(Self { target, kind, catalog, properties, container: container.downgrade()?, children })
    }

    fn container(&self) -> Result<ContentPresenter> {
        self.container.upgrade().ok_or_else(|| windows_core::Error::new(RO_E_CLOSED, "the renderer is gone"))
    }
}

impl IComponentRequestedEventArgs_Impl for ComponentRequestedEventArgsImpl_Impl {
    fn SurfaceId(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.target.get().surface.as_str()))
    }

    fn ComponentId(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.target.get().component.as_str()))
    }

    fn Component(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.kind.as_str()))
    }

    fn CatalogId(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.catalog.as_str()))
    }

    fn Properties(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.properties.as_str()))
    }

    fn Element(&self) -> Result<UIElement> {
        // Until the host sets one, the presenter shows the type name (a string): no element, so
        // null (an empty error is a null result), not a failed cast.
        match self.container()?.Content() {
            Ok(content) => content.cast().map_err(|_| windows_core::Error::empty()),
            Err(_) => Err(windows_core::Error::empty()),
        }
    }

    fn SetElement(&self, value: Ref<UIElement>) -> Result<()> {
        let container = self.container()?;
        match value.as_ref() {
            Some(element) => container.SetContent(element)?,
            None => container.SetContent(&view::type_label(&self.kind))?,
        }
        // In a List item, the item is named by what the host's element shows.
        view::relabel_item(&container.cast()?);
        Ok(())
    }

    fn GetChild(&self, component_id: &HSTRING) -> Result<UIElement> {
        let id = component_id.to_string_lossy();
        match self.children.iter().find(|(child, _)| *child == id) {
            Some((_, element)) => element.upgrade().ok_or_else(|| windows_core::Error::new(RO_E_CLOSED, "the renderer is gone")),
            None => Err(windows_core::Error::empty()),
        }
    }

    fn Write(&self, property: &HSTRING, json: &HSTRING) -> Result<()> {
        let value: serde_json::Value = serde_json::from_str(&json.to_string_lossy())
            .map_err(|e| windows_core::Error::new(E_INVALIDARG, format!("value is not JSON: {e}")))?;
        let (target, property) = (self.target.get(), property.to_string_lossy());
        dispatch_host(target.renderer.clone(), move |state| state.write_property(&target, &property, value));
        Ok(())
    }

    fn Activate(&self, property: &HSTRING) -> Result<()> {
        let (target, property) = (self.target.get(), property.to_string_lossy());
        dispatch_host(target.renderer.clone(), move |state| state.activate_property(&target, &property));
        Ok(())
    }
}

/// A handle to one surface of one renderer; all calls go to the renderer's UI-thread state.
/// Composes a XAML `DependencyObject`, like `Renderer` and `SurfaceView`, so it takes part in
/// XAML's reference tracking the same way (it holds no handlers yet).
#[a2ui_implement::implement(Surface, IReferenceTrackerExtension)]
pub(crate) struct SurfaceImpl {
    pub(crate) renderer: Handle,
    pub(crate) surface_id: String,
}

impl SurfaceImpl_Impl {
    fn with_view<R>(&self, f: impl FnOnce(&mut view::SurfaceView) -> Result<R>) -> Result<R> {
        with_state(&self.renderer, |s| s.views.get_mut(&self.surface_id).map(f))
            .flatten()
            .unwrap_or_else(|| Err(windows_core::Error::new(RO_E_CLOSED, "surface was deleted")))
    }
}

impl SurfaceImpl {
    /// A `Surface` for `surface_id` of `renderer`, on the renderer's (XAML) thread.
    pub(crate) fn create(renderer: Handle, surface_id: String) -> Result<Surface> {
        DependencyObject::compose(SurfaceImpl { renderer, surface_id })?.cast()
    }
}

// XAML reads the surface's reference count from its `Release`: windows-rs returns the real one.
impl IReferenceTrackerExtension_Impl for SurfaceImpl_Impl {}

impl ISurface_Impl for SurfaceImpl_Impl {
    fn SurfaceId(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.surface_id.as_str()))
    }

    fn Content(&self) -> Result<UIElement> {
        self.with_view(|v| windows_core::Interface::cast(&v.host.get()?))
    }

    fn AttachToWindow(&self, parent_hwnd: u64) -> Result<()> {
        self.with_view(|v| v.attach_to_window(HWND(parent_hwnd as usize as *mut _)))
    }

    fn SetBounds(&self, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
        self.with_view(|v| v.set_bounds(x, y, width, height))
    }

    fn Detach(&self) -> Result<()> {
        self.with_view(|v| v.detach_island())
    }
}

#[implement(IActivationFactory)]
struct RendererFactory;

impl IActivationFactory_Impl for RendererFactory_Impl {
    fn ActivateInstance(&self) -> Result<IInspectable> {
        backend::ensure_thread()?;
        let state = RendererState::new(Handle::new());
        let capabilities = Mutex::new(state.document.capabilities().to_string());
        let this = RendererImpl { ui: UiState::default(), events: Events::default(), capabilities };
        let base = DependencyObject::compose(this)?;
        let renderer: Renderer = base.cast()?;
        let this = renderer.cast_object_ref::<RendererImpl>()?;
        this.ui.set_queue(base.DispatcherQueue()?);
        let owner = crate::tracker::Owner::new(&base.cast()?);
        this.ui.set_owner(owner.clone());
        this.ui.open(state.with_handle(renderer.downgrade()?).with_owner(owner));
        Ok(renderer.into())
    }
}

/// Factory for the static `Host` class: implements the statics interface, cannot activate.
#[implement(IActivationFactory, IHostStatics)]
struct HostFactory;

impl IActivationFactory_Impl for HostFactory_Impl {
    fn ActivateInstance(&self) -> Result<IInspectable> {
        Err(E_NOTIMPL.into())
    }
}

impl IHostStatics_Impl for HostFactory_Impl {
    fn PreTranslateMessage(&self, message: u64) -> Result<bool> {
        Ok(backend::pre_translate_message(message as usize as *const MSG))
    }
}

#[implement(IActivationFactory)]
struct MetadataProviderFactory;

impl IActivationFactory_Impl for MetadataProviderFactory_Impl {
    fn ActivateInstance(&self) -> Result<IInspectable> {
        let provider: XamlMetaDataProvider = crate::markup::MetadataProvider.into();
        Ok(provider.into())
    }
}

fn factory(class_id: &str) -> Option<IActivationFactory> {
    match class_id.strip_prefix(backend::NAMESPACE)?.strip_prefix('.')? {
        "Renderer" => Some(RendererFactory.into()),
        "Host" => Some(HostFactory.into()),
        "SurfaceView" => Some(crate::markup::SurfaceViewFactory.into()),
        "XamlMetaDataProvider" => Some(MetadataProviderFactory.into()),
        _ => None,
    }
}

/// Body of the library's activation entry point (exported by each backend under its own name).
///
/// # Safety
/// Called by the WinRT runtime or a host with a valid class id and output pointer.
pub unsafe fn get_activation_factory(class_id: Ref<HSTRING>, factory_out: OutRef<IActivationFactory>) -> HRESULT {
    let found = factory(&class_id.to_string_lossy());
    let code = if found.is_some() { HRESULT(0) } else { CLASS_E_CLASSNOTAVAILABLE };
    _ = factory_out.write(found);
    code
}

/// For Rust hosts that link the backend crate directly: the activation factory for a class id.
pub fn activation_factory(class_id: &str) -> Option<IActivationFactory> {
    factory(class_id)
}
