//! a2ui compiled to IL for JIT .NET hosts (`cargo dotnet build --target windows`).
//!
//! A C# host routes CsWinRT's activation of `A2ui.WinUI.*` here (`A2ui.WinUI.Interop.IlActivation`),
//! so the renderer runs inside the application with no native DLL. See
//! `docs/superpowers/specs/2026-11-30-dotnet-il-identity-design.md`.
#![feature(adt_const_params, unsized_const_params)]
#![allow(incomplete_features)]

pub use renderer;
use windows_core::Interface;

/// The activation factory for the class named by the UTF-16 `class_id` (`len` code units), as an
/// owned `IActivationFactory` pointer, or 0 when the class is not the renderer's.
///
/// # Safety
/// `class_id` points to `len` readable UTF-16 code units.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn a2ui_il_activation_factory(class_id: *const u16, len: usize) -> isize {
    // SAFETY: the caller passes a valid UTF-16 buffer.
    let name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(class_id, len) });
    match renderer::activation_factory(&name) {
        Some(factory) => factory.into_raw() as isize,
        None => 0,
    }
}

/// The .NET identity of a composed renderer object (declared by `a2ui-winui`'s `dotnet_identity`):
/// `A2ui.WinUI.Interop.RustComIdentity.Create`, the wrapper's IUnknown with one reference.
#[unsafe(no_mangle)]
pub extern "C" fn a2ui_dotnet_identity_create(identity: *mut std::ffi::c_void, qi: usize, destroy: usize) -> *mut std::ffi::c_void {
    mycorrhiza::intrinsics::RustcCLRInteropManagedClass::<"A2ui.WinUI.Interop", "A2ui.WinUI.Interop.RustComIdentity">::static3::<
        "Create",
        isize,
        isize,
        isize,
        isize,
    >(identity as isize, qi as isize, destroy as isize) as *mut std::ffi::c_void
}
