//! A2UI DOTNET: tests of the .NET identity hooks (see the crate readme). Kept apart from the
//! vendored `tests.rs`, which stays upstream's file.

use quote::quote;

/// The expansion of `implement_dotnet`, with all whitespace removed.
fn expand(attributes: proc_macro2::TokenStream, item: proc_macro2::TokenStream) -> String {
    crate::implement_core(attributes, item).to_string().split_whitespace().collect()
}

/// Compiled to IL, a composed object gets a .NET COM identity.
#[test]
fn composed_class_gets_identity_hooks_under_dotnet() {
    let output = expand(quote!(IFoo), quote!(struct Foo { x: u32 }));
    for expected in [
        "#[cfg(target_env=\"dotnet\")]dotnet_identity:::core::sync::atomic::AtomicPtr<::core::ffi::c_void>",
        "crate::dotnet_identity::attach::<Outer>(identity_ptr)",
        "crate::dotnet_identity::add_ref(wrapper)",
        "crate::dotnet_identity::release(wrapper)",
        "crate::dotnet_identity::query(wrapper,&iid,interface)",
        // The identity's finalizer clears the slot before the object is dropped.
        "implcrate::dotnet_identity::HasIdentityforFoo_Impl",
        // A wrapped object is never "the only reference" (ComObject::take/get_mut).
        "fnis_reference_count_one(&self)->bool{#[cfg(target_env=\"dotnet\")]if!self.dotnet_identity",
    ] {
        assert!(output.contains(expected), "missing `{expected}` in:\n{output}");
    }
}
