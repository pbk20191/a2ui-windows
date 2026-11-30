//! a2ui-winui: the A2UI v1.0 renderer on WinUI 3 (Windows App SDK), exposed as WinRT classes
//! (`A2ui.WinUI.*`, see `idl/A2ui.WinUI.idl`) from a static library or, through
//! `crates/a2ui-winui-dll`, a DLL.
//!
//! `backend.rs` holds the WinUI 3 specifics (bindings, the island, the composed `Application`).
//! The system XAML backend is archived in `archive/system-xaml` with its own copy of the renderer.

mod api;
mod backend;
mod dates;
mod flex;
mod index_vector;
mod markup;
mod on_thread;
#[cfg(target_env = "dotnet")]
mod dotnet_identity;
mod recycling;
mod state;
mod tracker;
mod view;

pub use api::activation_factory;

use windows_core::{OutRef, Ref, HRESULT, HSTRING};
use winui_bindings::Windows::Win32::IActivationFactory;

/// Activation entry point for `A2ui.WinUI.*` under a name of its own, so hosts that link the
/// static library can route class ids here without clashing with their own `DllGetActivationFactory`.
///
/// # Safety
/// Called by the WinRT runtime or a host with a valid class id and output pointer.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn A2uiWinUIGetActivationFactory(class_id: Ref<HSTRING>, factory_out: OutRef<IActivationFactory>) -> HRESULT {
    unsafe { api::get_activation_factory(class_id, factory_out) }
}
