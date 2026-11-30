//! System XAML backend (`Windows.UI.Xaml`, part of Windows 10 1903 and later): what the shared
//! renderer (`crates/xaml-renderer`) needs from the framework besides its controls. Nothing here
//! needs the Windows App Runtime.
//!
//! - Threads: `WindowsXamlManager.InitializeForCurrentThread` prepares XAML and the thread's
//!   `Windows.System.DispatcherQueue` for hosts that are not XAML apps.
//! - Win32 islands: `DesktopWindowXamlSource` attached to the host window through the COM
//!   interface `IDesktopWindowXamlSourceNative`; the island is a child window.
//! - Keyboard: each island's `IDesktopWindowXamlSourceNative2::PreTranslateMessage`, tried in
//!   turn for the islands of the calling thread.

use std::cell::RefCell;
use std::ffi::c_void;

use uwp_bindings::Windows::Foundation::IClosable;
use uwp_bindings::Windows::UI::Xaml::Hosting::{DesktopWindowXamlSource, WindowsXamlManager};
use uwp_bindings::Windows::UI::Xaml::UIElement;
use uwp_bindings::Windows::Win32::{
    CoInitializeEx, GetClientRect, SetWindowPos, COINIT_APARTMENTTHREADED, HWND, MSG, RECT, SWP_NOACTIVATE,
    SWP_NOZORDER, SWP_SHOWWINDOW,
};
use windows_core::{IUnknown_Vtbl, Interface, Result, GUID, HRESULT};

pub use uwp_bindings as bindings;
pub use uwp_bindings::A2ui::Uwp as api;
pub use uwp_bindings::Windows::System::{DispatcherQueue, DispatcherQueueHandler};
pub use uwp_bindings::Windows::UI::Xaml as xaml;

/// WinRT namespace of the public classes.
pub const NAMESPACE: &str = "A2ui.Uwp";
/// Theme brush for secondary text (Markdown quotes).
pub const SECONDARY_TEXT_BRUSH: &str = "SystemControlForegroundBaseMediumBrush";

/// The system theme's equivalent of a WinUI 3 resource key the renderer uses.
pub fn resource_key(name: &str) -> &str {
    match name {
        "CardBackgroundFillColorDefaultBrush" => "SystemControlBackgroundChromeMediumLowBrush",
        "CardStrokeColorDefaultBrush" | "DividerStrokeColorDefaultBrush" => "SystemControlForegroundBaseLowBrush",
        "BodyStrongTextBlockStyle" => "BaseTextBlockStyle",
        "SubtleButtonStyle" => "TextBlockButtonStyle",
        other => other,
    }
}

thread_local! {
    static MANAGER: RefCell<Option<WindowsXamlManager>> = const { RefCell::new(None) };
    /// `IDesktopWindowXamlSourceNative2` of every island on this thread, for `PreTranslateMessage`.
    static ISLANDS: RefCell<Vec<Native>> = const { RefCell::new(Vec::new()) };
}

/// Makes the current thread ready for system XAML content and returns its dispatcher queue.
pub fn ensure_thread() -> Result<DispatcherQueue> {
    let ready = MANAGER.with(|m| m.borrow().is_some());
    if !ready {
        // A UI thread is normally STA already; RPC_E_CHANGED_MODE just means it was initialized.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as u32) };
        // In a UWP app (CoreWindow) XAML is already running and this may fail; the dispatcher
        // queue below is what matters.
        if let Ok(manager) = WindowsXamlManager::InitializeForCurrentThread() {
            MANAGER.with(|m| *m.borrow_mut() = Some(manager));
        }
    }
    DispatcherQueue::GetForCurrentThread()
}

/// Lets the islands of this thread see `message` first (focus and keyboard navigation).
pub fn pre_translate_message(message: *const MSG) -> bool {
    if message.is_null() {
        return false;
    }
    ISLANDS.with(|islands| islands.borrow().iter().any(|native| native.pre_translate_message(unsafe { &*message })))
}

// ---------------------------------------------------------------------------------------------
// COM interop interfaces of windows.ui.xaml.hosting.desktopwindowxamlsource.h (not in metadata)

const IID_NATIVE: GUID = GUID::from_u128(0x3cbcf1bf_2f76_4e9c_96ab_e84b37972554);
const IID_NATIVE2: GUID = GUID::from_u128(0xe3dcd8c7_3057_4692_99c3_7b7720afda31);

#[repr(C)]
struct NativeVtbl {
    base: IUnknown_Vtbl,
    attach_to_window: unsafe extern "system" fn(*mut c_void, HWND) -> HRESULT,
    window_handle: unsafe extern "system" fn(*mut c_void, *mut HWND) -> HRESULT,
}

#[repr(C)]
struct Native2Vtbl {
    base: NativeVtbl,
    pre_translate_message: unsafe extern "system" fn(*mut c_void, *const MSG, *mut i32) -> HRESULT,
}

/// An owned `IDesktopWindowXamlSourceNative[2]` pointer (released on drop).
struct Native(*mut c_void);

impl Native {
    fn query(source: &DesktopWindowXamlSource, iid: &GUID) -> Result<Self> {
        let mut ptr = std::ptr::null_mut();
        unsafe { source.query(iid, &mut ptr).ok()? };
        Ok(Self(ptr))
    }

    fn vtbl(&self) -> &NativeVtbl {
        unsafe { &**(self.0 as *const *const NativeVtbl) }
    }

    fn attach_to_window(&self, parent: HWND) -> Result<()> {
        unsafe { (self.vtbl().attach_to_window)(self.0, parent).ok() }
    }

    fn window_handle(&self) -> Result<HWND> {
        let mut hwnd = HWND::default();
        unsafe { (self.vtbl().window_handle)(self.0, &mut hwnd).ok()? };
        Ok(hwnd)
    }

    /// Only for pointers obtained with `IID_NATIVE2`.
    fn pre_translate_message(&self, message: &MSG) -> bool {
        let vtbl = unsafe { &**(self.0 as *const *const Native2Vtbl) };
        let mut handled = 0;
        unsafe { (vtbl.pre_translate_message)(self.0, message, &mut handled).is_ok() && handled != 0 }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe { (self.vtbl().base.Release)(self.0) };
    }
}

// ---------------------------------------------------------------------------------------------
// Win32 island

/// XAML content in a host window: a `DesktopWindowXamlSource` and its child window.
pub struct Island {
    source: DesktopWindowXamlSource,
    hwnd: HWND,
    /// Address of this island's `Native2` in `ISLANDS`, to remove it on close.
    key: usize,
}

impl Island {
    /// Shows `content` filling the client area of `parent`.
    pub fn new(parent: HWND, content: &UIElement) -> Result<Self> {
        let source = DesktopWindowXamlSource::new()?;
        let hwnd = {
            let native = Native::query(&source, &IID_NATIVE)?;
            native.attach_to_window(parent)?;
            native.window_handle()?
        };
        source.SetContent(content)?;
        let native2 = Native::query(&source, &IID_NATIVE2)?;
        let key = native2.0 as usize;
        ISLANDS.with(|islands| islands.borrow_mut().push(native2));
        let island = Self { source, hwnd, key };
        let mut rect = RECT::default();
        unsafe { GetClientRect(parent, &mut rect).ok()? };
        island.set_bounds(0, 0, rect.right - rect.left, rect.bottom - rect.top)?;
        Ok(island)
    }

    pub fn set_bounds(&self, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
        unsafe {
            SetWindowPos(self.hwnd, None, x, y, width, height, (SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW) as u32)
                .ok()
        }
    }

    pub fn close(self) -> Result<()> {
        ISLANDS.with(|islands| islands.borrow_mut().retain(|native| native.0 as usize != self.key));
        self.source.SetContent(None::<&UIElement>)?;
        self.source.cast::<IClosable>()?.Close()
    }
}
