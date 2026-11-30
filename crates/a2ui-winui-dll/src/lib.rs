//! The renderer as a WinRT component DLL. Only the DLL exports the standard
//! `DllGetActivationFactory` (registration-free manifests, `LoadLibrary`); the static library
//! exports just `A2uiWinUIGetActivationFactory`, so it links into hosts that define their own.

use windows_core::{OutRef, Ref, HRESULT, HSTRING};
use winui_bindings::Windows::Win32::IActivationFactory;

/// Standard WinRT component entry point.
///
/// # Safety
/// Called by the WinRT runtime or a host with a valid class id and output pointer.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetActivationFactory(class_id: Ref<HSTRING>, factory_out: OutRef<IActivationFactory>) -> HRESULT {
    unsafe { renderer::A2uiWinUIGetActivationFactory(class_id, factory_out) }
}
