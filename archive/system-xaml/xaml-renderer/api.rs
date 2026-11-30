//! The renderer's WinRT classes (`Renderer`, `Surface`, `ClientMessageEventArgs`, `Host`; the
//! XAML classes `SurfaceView` and `XamlMetaDataProvider` are in `markup.rs`),
//! shared by both backends; the namespace (`A2ui.WinUI` or `A2ui.Uwp`) comes from the backend.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use windows_core::{implement, IInspectable, OutRef, Ref, Result, HRESULT, HSTRING};
use crate::backend::api::*;
use crate::backend::{DispatcherQueue, DispatcherQueueHandler};
use crate::backend::xaml::UIElement;
use crate::backend::bindings::Windows::Foundation::{IClosable, IClosable_Impl, TypedEventHandler};
use crate::backend::bindings::Windows::Win32::{IActivationFactory, IActivationFactory_Impl, HWND, MSG};

use crate::state::{self, dispatch, with_state, Events};
use crate::{backend, view};

const CLASS_E_CLASSNOTAVAILABLE: HRESULT = HRESULT(0x80040111_u32 as i32);
const E_NOTIMPL: HRESULT = HRESULT(0x80004001_u32 as i32);
const E_INVALIDARG: HRESULT = HRESULT(0x80070057_u32 as i32);
const RO_E_CLOSED: HRESULT = HRESULT(0x80000013_u32 as i32);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[implement(Renderer, IClosable)]
struct RendererImpl {
    id: u64,
    queue: DispatcherQueue,
    events: Arc<Events>,
}

impl IRenderer_Impl for RendererImpl_Impl {
    fn Capabilities(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(
            serde_json::json!({ "1.0": { "supportedCatalogIds": [a2ui_core::protocol::BASIC_CATALOG_ID] } }).to_string(),
        ))
    }

    fn ProcessMessage(&self, json: &HSTRING) -> Result<()> {
        let message = a2ui_core::protocol::parse(&json.to_string_lossy())
            .map_err(|e| windows_core::Error::new(E_INVALIDARG, e.to_string()))?;
        let id = self.id;
        if self.queue.HasThreadAccess().unwrap_or(false) {
            dispatch(id, move |state| state.apply(message));
        } else {
            // The handler type is `Fn`; it runs once, so take the message out of a cell.
            let message = std::sync::Mutex::new(Some(message));
            self.queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
                if let Some(message) = message.lock().unwrap().take() {
                    dispatch(id, move |state| state.apply(message));
                }
                Ok(())
            }))?;
        }
        Ok(())
    }

    fn GetDataModel(&self, surface_id: &HSTRING) -> Result<HSTRING> {
        let surface_id = surface_id.to_string_lossy();
        with_state(self.id, |s| s.document.data_model(&surface_id).map(|d| d.to_string()))
            .flatten()
            .map(HSTRING::from)
            .ok_or_else(|| windows_core::Error::new(E_INVALIDARG, "unknown surface"))
    }

    fn GetSurface(&self, surface_id: &HSTRING) -> Result<Surface> {
        let surface_id = surface_id.to_string_lossy();
        if with_state(self.id, |s| s.views.contains_key(&surface_id)).unwrap_or(false) {
            Ok(SurfaceImpl { renderer: self.id, surface_id }.into())
        } else {
            Err(windows_core::Error::new(E_INVALIDARG, "unknown surface"))
        }
    }

    fn SurfaceCreated(&self, handler: Ref<TypedEventHandler<Renderer, Surface>>) -> Result<i64> {
        self.events.surface_created.add(handler.ok()?)
    }

    fn RemoveSurfaceCreated(&self, token: i64) -> Result<()> {
        self.events.surface_created.remove(token);
        Ok(())
    }

    fn SurfaceDeleted(&self, handler: Ref<TypedEventHandler<Renderer, Surface>>) -> Result<i64> {
        self.events.surface_deleted.add(handler.ok()?)
    }

    fn RemoveSurfaceDeleted(&self, token: i64) -> Result<()> {
        self.events.surface_deleted.remove(token);
        Ok(())
    }

    fn ClientMessage(&self, handler: Ref<TypedEventHandler<Renderer, ClientMessageEventArgs>>) -> Result<i64> {
        self.events.client_message.add(handler.ok()?)
    }

    fn RemoveClientMessage(&self, token: i64) -> Result<()> {
        self.events.client_message.remove(token);
        Ok(())
    }
}

impl IClosable_Impl for RendererImpl_Impl {
    fn Close(&self) -> Result<()> {
        state::unregister(self.id);
        self.events.surface_created.clear();
        self.events.surface_deleted.clear();
        self.events.client_message.clear();
        Ok(())
    }
}

#[implement(ClientMessageEventArgs)]
pub(crate) struct ClientMessageEventArgsImpl {
    pub(crate) json: HSTRING,
}

impl IClientMessageEventArgs_Impl for ClientMessageEventArgsImpl_Impl {
    fn Json(&self) -> Result<HSTRING> {
        Ok(self.json.clone())
    }
}

/// A handle to one surface of one renderer; all calls go to the renderer's UI-thread state.
#[implement(Surface)]
pub(crate) struct SurfaceImpl {
    pub(crate) renderer: u64,
    pub(crate) surface_id: String,
}

impl SurfaceImpl_Impl {
    fn with_view<R>(&self, f: impl FnOnce(&mut view::SurfaceView) -> Result<R>) -> Result<R> {
        with_state(self.renderer, |s| s.views.get_mut(&self.surface_id).map(f))
            .flatten()
            .unwrap_or_else(|| Err(windows_core::Error::new(RO_E_CLOSED, "surface was deleted")))
    }
}

impl ISurface_Impl for SurfaceImpl_Impl {
    fn SurfaceId(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.surface_id.as_str()))
    }

    fn Content(&self) -> Result<UIElement> {
        self.with_view(|v| windows_core::Interface::cast(&v.host))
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
        let queue = backend::ensure_thread()?;
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let events = Arc::new(Events::default());
        let renderer: Renderer = RendererImpl { id, queue, events: events.clone() }.into();
        state::register(id, events, windows_core::Interface::downgrade(&renderer)?);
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
