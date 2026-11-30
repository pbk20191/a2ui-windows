//! a2ui-uwp: the A2UI v1.0 renderer on the system XAML framework (`Windows.UI.Xaml`, Windows 10
//! 1903+), exposed as WinRT classes (`A2ui.Uwp.*`, see `idl/A2ui.Uwp.idl`) from a static library
//! or, through `crates/a2ui-uwp-dll`, a DLL. It needs no Windows App Runtime.
//!
//! Archived: the renderer is a snapshot of the source it once shared with the WinUI 3 backend
//! (`archive/system-xaml/xaml-renderer`); `backend.rs` supplies the system XAML specifics.

mod backend;
#[path = "../../xaml-renderer/api.rs"]
mod api;
#[path = "../../xaml-renderer/dates.rs"]
mod dates;
#[path = "../../xaml-renderer/flex.rs"]
mod flex;
#[path = "../../xaml-renderer/markup.rs"]
mod markup;
#[path = "../../xaml-renderer/state.rs"]
mod state;
#[path = "../../xaml-renderer/view.rs"]
mod view;

pub use api::activation_factory;

use windows_core::{OutRef, Ref, HRESULT, HSTRING};
use uwp_bindings::Windows::Win32::IActivationFactory;

/// Activation entry point for `A2ui.Uwp.*` under a name of its own, so hosts that link the
/// static library (possibly with the WinUI 3 backend) can route class ids here without
/// clashing with their own `DllGetActivationFactory`.
///
/// # Safety
/// Called by the WinRT runtime or a host with a valid class id and output pointer.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn A2uiUwpGetActivationFactory(class_id: Ref<HSTRING>, factory_out: OutRef<IActivationFactory>) -> HRESULT {
    unsafe { api::get_activation_factory(class_id, factory_out) }
}
