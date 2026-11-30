//! WinUI 3 backend: what the renderer needs from the XAML framework besides its controls.
//! Preparing the host's UI thread, Win32 islands, and the Windows App Runtime's flat exports,
//! resolved at run time.
//!
//! WinUI 3 hosts already have an `Application` and a `DispatcherQueue`; for any other host (Win32,
//! WPF, WinForms, console) the renderer creates them on first use, once per thread.

use std::cell::RefCell;
use std::sync::OnceLock;

use windows_core::{Array, Ref, Result, HRESULT, HSTRING};
use winui_bindings::Microsoft::UI::Content::{ContentSizePolicy, DesktopChildSiteBridge};
use winui_bindings::Microsoft::UI::Dispatching::DispatcherQueueController;
use winui_bindings::Microsoft::UI::WindowId;
use winui_bindings::Microsoft::UI::Xaml::Controls::XamlControlsResources;
use winui_bindings::Microsoft::UI::Xaml::Hosting::{DesktopWindowXamlSource, WindowsXamlManager};
use winui_bindings::Microsoft::UI::Xaml::Markup::{IXamlMetadataProvider, IXamlMetadataProvider_Impl, IXamlType, XmlnsDefinition};
use winui_bindings::Microsoft::UI::Xaml::XamlTypeInfo::XamlControlsXamlMetaDataProvider;
use winui_bindings::Microsoft::UI::Xaml::{Application, IApplicationOverrides, IApplicationOverrides_Impl, LaunchActivatedEventArgs, UIElement};
use winui_bindings::Windows::Foundation::IClosable;
use winui_bindings::Windows::Graphics::RectInt32;
use winui_bindings::Windows::UI::Xaml::Interop::TypeName;
use winui_bindings::Windows::Win32::{CoInitializeEx, GetClientRect, GetProcAddress, LoadLibraryW, COINIT_APARTMENTTHREADED, HWND, MSG, RECT};
use windows_core::Interface;

pub use winui_bindings as bindings;
pub use winui_bindings::A2ui::WinUI as api;
pub use winui_bindings::Microsoft::UI::Dispatching::{DispatcherQueue, DispatcherQueueHandler};
pub use winui_bindings::Microsoft::UI::Xaml as xaml;

/// WinRT namespace of the public classes.
pub const NAMESPACE: &str = "A2ui.WinUI";

/// Minimal composed `Application` for hosts without one: supplies XAML type information for the
/// built-in controls and this library's classes (so `XamlReader.Load` markup can name them).
#[a2ui_implement::implement(IApplicationOverrides, IXamlMetadataProvider)]
struct HostApplication {
    provider: XamlControlsXamlMetaDataProvider,
}

impl IApplicationOverrides_Impl for HostApplication_Impl {
    fn OnLaunched(&self, _args: Ref<LaunchActivatedEventArgs>) -> Result<()> {
        Ok(())
    }
}

impl IXamlMetadataProvider_Impl for HostApplication_Impl {
    fn GetXamlType(&self, r#type: &TypeName) -> Result<IXamlType> {
        match crate::markup::xaml_type(&r#type.Name.to_string_lossy()) {
            Some(own) => Ok(own),
            None => self.provider.GetXamlType(r#type),
        }
    }
    fn GetXamlTypeByFullName(&self, full_name: &HSTRING) -> Result<IXamlType> {
        match crate::markup::xaml_type(&full_name.to_string_lossy()) {
            Some(own) => Ok(own),
            None => self.provider.GetXamlTypeByFullName(full_name),
        }
    }
    fn GetXmlnsDefinitions(&self) -> Result<Array<XmlnsDefinition>> {
        self.provider.GetXmlnsDefinitions()
    }
}

thread_local! {
    /// The dispatcher queue controller this library created for the thread, if it created one.
    /// The thread's XAML runtime lives until its dispatcher queue shuts down, and releasing the
    /// controller shuts the queue down, so it is kept until the thread exits.
    static CONTROLLER: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
}

/// Makes the current thread ready for WinUI 3 content and returns its dispatcher queue. Each step
/// is skipped when the thread (or the host) already did it, so calling it again is cheap.
///
/// Only the dispatcher queue controller is kept. In the Windows App SDK the XAML runtime of a
/// thread does not depend on its `WindowsXamlManager` being held (`InitializeForCurrentThread`
/// returns the same manager until the queue shuts down), and the runtime holds the
/// `Application` it was given.
pub fn ensure_thread() -> Result<DispatcherQueue> {
    if let (Ok(queue), Ok(_)) = (DispatcherQueue::GetForCurrentThread(), Application::Current()) {
        return Ok(queue);
    }
    // A UI thread is normally STA already; RPC_E_CHANGED_MODE just means it was initialized.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as u32) };
    if DispatcherQueue::GetForCurrentThread().is_err() {
        let controller = DispatcherQueueController::CreateOnCurrentThread()?;
        CONTROLLER.with(|c| *c.borrow_mut() = Some(controller));
    }
    if Application::Current().is_err() {
        let app = Application::compose(HostApplication { provider: XamlControlsXamlMetaDataProvider::new()? })?;
        WindowsXamlManager::InitializeForCurrentThread()?;
        app.Resources()?.MergedDictionaries()?.Append(&XamlControlsResources::new()?)?;
    }
    DispatcherQueue::GetForCurrentThread()
}

// ---------------------------------------------------------------------------------------------
// Windows App Runtime flat exports, resolved on first use so that loading this library never
// requires the runtime.

fn proc_address(dll: &HSTRING, name: &'static [u8]) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe {
        let module = LoadLibraryW(dll);
        if module.0.is_null() {
            return None;
        }
        GetProcAddress(module, windows_core::PCSTR(name.as_ptr()))
    }
}

/// `Microsoft.UI.Windowing.Core.dll!ContentPreTranslateMessage`. Read as a one-byte `bool`: that is
/// correct whether the export returns C++ `bool` or `BOOL` (whose low byte carries the value).
pub fn pre_translate_message(message: *const MSG) -> bool {
    type Fn = unsafe extern "system" fn(*const MSG) -> bool;
    static FN: OnceLock<Option<Fn>> = OnceLock::new();
    let f = FN.get_or_init(|| {
        proc_address(&HSTRING::from("Microsoft.UI.Windowing.Core.dll"), b"ContentPreTranslateMessage\0")
            .map(|f| unsafe { core::mem::transmute::<_, Fn>(f) })
    });
    match f {
        Some(f) if !message.is_null() => unsafe { f(message) },
        _ => false,
    }
}

/// `Microsoft.Internal.FrameworkUdk.dll!Windowing_GetWindowIdFromWindow`.
pub fn window_id(hwnd: HWND) -> Result<WindowId> {
    type Fn = unsafe extern "system" fn(HWND, *mut WindowId) -> HRESULT;
    static FN: OnceLock<Option<Fn>> = OnceLock::new();
    let f = FN.get_or_init(|| {
        proc_address(&HSTRING::from("Microsoft.Internal.FrameworkUdk.dll"), b"Windowing_GetWindowIdFromWindow\0")
            .map(|f| unsafe { core::mem::transmute::<_, Fn>(f) })
    });
    let Some(f) = f else { return Err(windows_core::Error::from_hresult(HRESULT(0x8007007F_u32 as i32))) };
    let mut id = WindowId::default();
    unsafe { f(hwnd, &mut id).ok()? };
    Ok(id)
}

// ---------------------------------------------------------------------------------------------
// Win32 island

/// XAML content in a host window: `DesktopWindowXamlSource` with its site bridge.
pub struct Island {
    source: DesktopWindowXamlSource,
    bridge: DesktopChildSiteBridge,
}

impl Island {
    /// Shows `content` filling the client area of `parent`.
    pub fn new(parent: HWND, content: &UIElement) -> Result<Self> {
        let source = DesktopWindowXamlSource::new()?;
        source.Initialize(window_id(parent)?)?;
        let bridge = source.SiteBridge()?;
        bridge.SetResizePolicy(ContentSizePolicy::ResizeContentToParentWindow)?;
        source.SetContent(content)?;
        let mut rect = RECT::default();
        unsafe { GetClientRect(parent, &mut rect).ok()? };
        let island = Self { source, bridge };
        island.set_bounds(0, 0, rect.right - rect.left, rect.bottom - rect.top)?;
        island.bridge.Show()?;
        Ok(island)
    }

    pub fn set_bounds(&self, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
        self.bridge.MoveAndResize(RectInt32 { X: x, Y: y, Width: width, Height: height })
    }

    pub fn close(self) -> Result<()> {
        self.source.SetContent(None::<&UIElement>)?;
        self.source.cast::<IClosable>()?.Close()
    }
}
