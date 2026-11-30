//! Generates output for the `implement` proc macro.
//!
//! Each function in this module focuses on generating one thing, or one kind of thing.
//! Each takes `ImplementInputs` as its input. `gen_all` calls all of the `gen_*` functions
//! and merges them into the final list of output items.
//!
//! `parse_quote` is used so that errors point at the specific generator rather than the
//! entire macro output.

use super::*;
use quote::{quote, quote_spanned};
use syn::{parse_quote, parse_quote_spanned};

/// Generates code for the `#[implements]` macro.
pub(crate) fn gen_all(inputs: &ImplementInputs) -> Vec<syn::Item> {
    let mut items: Vec<syn::Item> = Vec::with_capacity(64);

    items.push(gen_original_impl(inputs));
    items.push(gen_impl_struct(inputs));
    items.push(gen_impl_deref(inputs));
    items.push(gen_impl_impl(inputs));
    items.push(gen_iunknown_impl(inputs));
    items.push(gen_impl_com_object_inner(inputs));
    items.push(gen_impl_compose(inputs));
    items.push(gen_impl_has_identity(inputs));
    items.extend(gen_impl_from(inputs));
    items.extend(gen_impl_com_object_interfaces(inputs));

    for (i, interface_chain) in inputs.interface_chains.iter().enumerate() {
        items.push(gen_impl_as_impl(inputs, interface_chain, i));
    }

    items
}

/// Generates an `impl` block for the original `Foo` type.
///
/// This `impl` block will contain `into_outer` and `into_static` (if applicable).
fn gen_original_impl(inputs: &ImplementInputs) -> syn::Item {
    let original_ident = &inputs.original_ident;
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;

    let mut output: syn::ItemImpl = parse_quote! {
        impl #generics #original_ident::#generics_idents where #constraints {}
    };

    output.items.push(gen_into_outer(inputs));

    // Static COM objects can't be generic: an open generic type has no known representation,
    // and aggregated types currently rely on boxing during construction.
    if !inputs.is_generic {
        output.items.push(gen_into_static(inputs));
    }

    syn::Item::Impl(output)
}

/// Generates the structure definition for the `Foo_Impl` type.
fn gen_impl_struct(inputs: &ImplementInputs) -> syn::Item {
    let impl_ident = &inputs.impl_ident;
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;
    let original_ident = &inputs.original_ident;
    let vis = &inputs.original_type.vis;

    let mut impl_fields = quote! {
        // Aggregation slot: holds the inner non-delegating `IInspectable` when this type
        // composes a WinRT class, else `None`; `QueryInterface` falls through to it for
        // unhandled IIDs. `ComposeBase` is `repr(transparent)` over `Option<IInspectable>`
        // for `Sync`.
        base: ::windows_core::ComposeBase,
        identity: &'static ::windows_core::IInspectable_Vtbl,
    };

    for interface_chain in &inputs.interface_chains {
        let vtbl_ty = interface_chain.implement.to_vtbl_ident();
        let chain_field_ident = &interface_chain.field_ident;
        impl_fields.extend(quote! {
            #chain_field_ident: &'static #vtbl_ty,
        });
    }

    impl_fields.extend(quote! {
        this: #original_ident::#generics_idents,
        count: ::windows_core::imp::WeakRefCount,
        // A2UI DOTNET: the .NET ComWrappers identity of a composed object compiled to IL (null
        // until `Compose::compose`); see `crate::dotnet_identity` in the consuming crate.
        #[cfg(target_env = "dotnet")]
        dotnet_identity: ::core::sync::atomic::AtomicPtr<::core::ffi::c_void>,
    });

    parse_quote! {
        #[repr(C)]
        #[allow(non_camel_case_types)]
        #vis struct #impl_ident #generics where #constraints {
            #impl_fields
        }
    }
}

/// Generates the implementation of `core::ops::Deref` for the generated `Foo_Impl` type.
fn gen_impl_deref(inputs: &ImplementInputs) -> syn::Item {
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;
    let original_ident = &inputs.original_type.ident;
    let impl_ident = &inputs.impl_ident;

    parse_quote! {
        impl #generics ::core::ops::Deref for #impl_ident::#generics_idents where #constraints {
            type Target = #original_ident::#generics_idents;

            #[inline(always)]
            fn deref(&self) -> &Self::Target {
                &self.this
            }
        }
    }
}

/// Generates the vtable constants for `Foo_Impl`.
///
/// Associated constants support generic implementers where local constants cannot refer to
/// outer generic parameters.
fn gen_impl_impl(inputs: &ImplementInputs) -> syn::Item {
    let impl_ident = &inputs.impl_ident;
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;

    let mut output: syn::ItemImpl = parse_quote! {
        impl #generics #impl_ident::#generics_idents where #constraints {}
    };

    // The first interface supplies the runtime class name returned by
    // `IInspectable::GetRuntimeClassName`.
    let identity_type = if let Some(first) = inputs.interface_chains.first() {
        first.implement.to_ident()
    } else {
        quote! { ::windows_core::IInspectable }
    };

    output.items.push(parse_quote! {
        const VTABLE_IDENTITY: ::windows_core::IInspectable_Vtbl =
            ::windows_core::IInspectable_Vtbl::new::<
                #impl_ident::#generics_idents,
                #identity_type,
                -1,
            >();
    });

    for (interface_index, interface_chain) in inputs.interface_chains.iter().enumerate() {
        let vtbl_ty = interface_chain.implement.to_vtbl_ident();
        let vtable_const_ident = &interface_chain.vtable_const_ident;

        // Identity sits at -1 and each interface chain at -2, -3, ... in declaration order
        // (offset by one for the leading `base` field).
        let chain_offset_in_pointers: isize = -2 - interface_index as isize;
        output.items.push(parse_quote! {
            const #vtable_const_ident: #vtbl_ty = #vtbl_ty::new::<
                #impl_ident::#generics_idents,
                #chain_offset_in_pointers,
            >();
        });
    }

    syn::Item::Impl(output)
}

/// Generates the `IUnknownImpl` implementation for the `Foo_Impl` type.
fn gen_iunknown_impl(inputs: &ImplementInputs) -> syn::Item {
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;
    let impl_ident = &inputs.impl_ident;
    let original_ident = &inputs.original_type.ident;

    let trust_level = proc_macro2::Literal::usize_unsuffixed(inputs.trust_level);

    let mut output: syn::ItemImpl = parse_quote! {
        impl #generics ::windows_core::IUnknownImpl for #impl_ident::#generics_idents where #constraints {
            type Impl = #original_ident::#generics_idents;

            #[inline(always)]
            fn get_impl(&self) -> &Self::Impl {
                &self.this
            }

            #[inline(always)]
            fn get_impl_mut(&mut self) -> &mut Self::Impl {
                &mut self.this
            }

            #[inline(always)]
            fn into_inner(self) -> Self::Impl {
                self.this
            }

            #[inline(always)]
            fn AddRef(&self) -> u32 {
                // A2UI DOTNET: a composed object counts on its .NET identity.
                #[cfg(target_env = "dotnet")]
                {
                    let wrapper = self.dotnet_identity.load(::core::sync::atomic::Ordering::Acquire);
                    if !wrapper.is_null() {
                        return unsafe { crate::dotnet_identity::add_ref(wrapper) };
                    }
                }
                self.count.add_ref()
            }

            #[inline(always)]
            unsafe fn Release(self_: *mut Self) -> u32 {
                // A2UI DOTNET: never freed from here once it has a .NET identity; the identity's
                // finalizer frees it.
                #[cfg(target_env = "dotnet")]
                {
                    let wrapper = (*self_).dotnet_identity.load(::core::sync::atomic::Ordering::Acquire);
                    if !wrapper.is_null() {
                        // The wrapper's count can reach 0 while the managed identity waits for its
                        // finalizer, but the object is not freed then; 0 would tell the caller it is.
                        return crate::dotnet_identity::release(wrapper).max(1);
                    }
                }
                let remaining = (*self_).count.release();
                if remaining == 0 {
                    _ = ::windows_core::imp::box_from_raw(self_);
                }
                remaining
            }

            #[inline(always)]
            fn is_reference_count_one(&self) -> bool {
                // A2UI DOTNET: a wrapped object is shared with its .NET identity and XAML, so it is
                // never the only reference (`ComObject::get_mut` / `take` must refuse it).
                #[cfg(target_env = "dotnet")]
                if !self.dotnet_identity.load(::core::sync::atomic::Ordering::Acquire).is_null() {
                    return false;
                }
                self.count.is_one()
            }

            unsafe fn GetTrustLevel(&self, value: *mut i32) -> ::windows_core::HRESULT {
                if value.is_null() {
                    return ::windows_core::imp::E_POINTER;
                }
                *value = #trust_level;
                ::windows_core::HRESULT(0)
            }

            fn to_object(&self) -> ::windows_core::ComObject<Self::Impl> {
                // A2UI DOTNET: through `AddRef`, which counts on the .NET identity when there is one.
                ::windows_core::IUnknownImpl::AddRef(self);
                unsafe {
                    ::windows_core::ComObject::from_raw(
                        ::core::ptr::NonNull::new_unchecked(self as *const Self as *mut Self)
                    )
                }
            }
        }
    };

    let query_interface_fn = gen_query_interface(inputs);
    output.items.push(syn::ImplItem::Fn(query_interface_fn));

    syn::Item::Impl(output)
}

/// Generates the implementation of `ComObjectInner`.
fn gen_impl_com_object_inner(inputs: &ImplementInputs) -> syn::Item {
    let original_ident = &inputs.original_type.ident;
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;
    let impl_ident = &inputs.impl_ident;

    parse_quote! {
        impl #generics ::windows_core::ComObjectInner for #original_ident::#generics_idents where #constraints {
            type Outer = #impl_ident::#generics_idents;

            // Safe code must get only a `ComObject`, never an owned `Foo_Impl` with direct
            // reference-count controls.
            fn into_object(self) -> ::windows_core::ComObject<Self> {
                let boxed = ::windows_core::imp::box_new(self.into_outer());
                unsafe {
                    let ptr = ::windows_core::imp::box_into_raw(boxed);
                    ::windows_core::ComObject::from_raw(
                        ::core::ptr::NonNull::new_unchecked(ptr)
                    )
                }
            }
        }
    }
}

/// Generates `Compose`, letting `Foo` back a composable WinRT runtime class.
///
/// The factory writes the inner non-delegating `IInspectable` into the returned `base` slot.
fn gen_impl_compose(inputs: &ImplementInputs) -> syn::Item {
    let original_ident = &inputs.original_type.ident;
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;

    parse_quote! {
        impl #generics ::windows_core::Compose for #original_ident::#generics_idents where #constraints {
            unsafe fn compose<'a>(
                implementation: Self,
            ) -> (::windows_core::IInspectable, &'a mut ::core::option::Option<::windows_core::IInspectable>) {
                unsafe {
                    let inspectable: ::windows_core::IInspectable = implementation.into();
                    // The IInspectable points at the `identity` field; `base` lives at
                    // the previous pointer-sized slot, since `ComposeBase` is
                    // `repr(transparent)` over `Option<IInspectable>`.
                    let identity_ptr: *mut ::core::ffi::c_void = ::windows_core::Interface::as_raw(&inspectable);
                    let base_ptr = (identity_ptr as *mut *mut ::core::ffi::c_void).sub(1)
                        as *mut ::core::option::Option<::windows_core::IInspectable>;
                    // A2UI DOTNET: compiled to IL, the outer XAML sees is a .NET ComWrappers
                    // identity, so XAML may call its IUnknown during a garbage collection. The
                    // object's own reference (from `into`) is handed to that identity.
                    #[cfg(target_env = "dotnet")]
                    let inspectable = {
                        type Outer = <#original_ident::#generics_idents as ::windows_core::ComObjectInner>::Outer;
                        let wrapper = crate::dotnet_identity::attach::<Outer>(identity_ptr);
                        ::core::mem::forget(inspectable);
                        wrapper
                    };
                    (inspectable, &mut *base_ptr)
                }
            }
        }
    }
}

/// A2UI DOTNET: lets `crate::dotnet_identity` reach the object's identity slot.
fn gen_impl_has_identity(inputs: &ImplementInputs) -> syn::Item {
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;
    let impl_ident = &inputs.impl_ident;

    parse_quote! {
        #[cfg(target_env = "dotnet")]
        impl #generics crate::dotnet_identity::HasIdentity for #impl_ident::#generics_idents where #constraints {
            fn dotnet_identity(&self) -> &::core::sync::atomic::AtomicPtr<::core::ffi::c_void> {
                &self.dotnet_identity
            }
        }
    }
}

/// Generates the `query_interface` method.
fn gen_query_interface(inputs: &ImplementInputs) -> syn::ImplItemFn {
    let queries = inputs.interface_chains.iter().map(|interface_chain| {
        let chain_ty = interface_chain.implement.to_vtbl_ident();
        let chain_field = &interface_chain.field_ident;
        quote_spanned! {
            interface_chain.implement.span =>
            if #chain_ty::matches(&iid) {
                break 'found &self.#chain_field as *const _ as *const ::core::ffi::c_void;
            }
        }
    });

    // Dynamic casting requires that the object not contain non-static lifetimes.
    let enable_dyn_casting = inputs.original_type.generics.lifetimes().count() == 0;
    let dynamic_cast_query = if enable_dyn_casting {
        quote! {
            if iid == ::windows_core::DYNAMIC_CAST_IID {
                // Pseudo-interface: no AddRef. Writes the `&dyn Any` (two pointers wide)
                // directly to `interface`, so the caller must expect a fat pointer. Only
                // `Interface::cast_to_any` uses this.
                (interface as *mut *const dyn core::any::Any).write(self as &dyn ::core::any::Any as *const dyn ::core::any::Any);
                return ::windows_core::HRESULT(0);
            }
        }
    } else {
        quote!()
    };

    let identity_query = if inputs.agile {
        quote! {
            if iid == <::windows_core::IUnknown as ::windows_core::Interface>::IID
            || iid == <::windows_core::IInspectable as ::windows_core::Interface>::IID
            || iid == <::windows_core::imp::IAgileObject as ::windows_core::Interface>::IID {
                break 'found &self.identity as *const _ as *const ::core::ffi::c_void;
            }
        }
    } else {
        quote! {
            if iid == <::windows_core::IUnknown as ::windows_core::Interface>::IID
            || iid == <::windows_core::IInspectable as ::windows_core::Interface>::IID {
                break 'found &self.identity as *const _ as *const ::core::ffi::c_void;
            }
        }
    };

    let marshal_query = if inputs.agile {
        quote! {
            #[cfg(windows)]
            if iid == <::windows_core::imp::IMarshal as ::windows_core::Interface>::IID {
                return ::windows_core::imp::marshaler(self.to_interface(), interface);
            }
        }
    } else {
        quote! {}
    };

    let tear_off_query = quote! {
        let tear_off_ptr = self.count.query(&iid, &self.identity as *const _ as *mut _);
        if !tear_off_ptr.is_null() {
            *interface = tear_off_ptr;
            return ::windows_core::HRESULT(0);
        }
    };

    // When this implementation aggregates a composable WinRT class, an unrecognized IID
    // is forwarded to the inner non-delegating `IInspectable` stored in `self.base`.
    let aggregation_query = quote! {
        if let ::core::option::Option::Some(base) = self.base.as_option() {
            return ::windows_core::Interface::query(base, &iid as *const ::windows_core::GUID, interface);
        }
    };

    parse_quote! {
        unsafe fn QueryInterface(
            &self,
            iid: *const ::windows_core::GUID,
            interface: *mut *mut ::core::ffi::c_void,
        ) -> ::windows_core::HRESULT {
            unsafe {
                if iid.is_null() || interface.is_null() {
                    return ::windows_core::imp::E_POINTER;
                }

                let iid = *iid;

                // A2UI DOTNET: a composed object's identity is its .NET wrapper, and its weak
                // references come from the aggregated XAML base, not the Rust tear-off.
                #[cfg(target_env = "dotnet")]
                {
                    let wrapper = self.dotnet_identity.load(::core::sync::atomic::Ordering::Acquire);
                    if !wrapper.is_null() {
                        if iid == <::windows_core::IUnknown as ::windows_core::Interface>::IID
                            || iid == <::windows_core::IInspectable as ::windows_core::Interface>::IID
                        {
                            return crate::dotnet_identity::query(wrapper, &iid, interface);
                        }
                        if iid == <::windows_core::imp::IWeakReferenceSource as ::windows_core::Interface>::IID {
                            if let ::core::option::Option::Some(base) = self.base.as_option() {
                                return ::windows_core::Interface::query(base, &iid as *const ::windows_core::GUID, interface);
                            }
                        }
                    }
                }

                let interface_ptr: *const ::core::ffi::c_void = 'found: {
                    #identity_query
                    #(#queries)*
                    #marshal_query
                    #dynamic_cast_query
                    #tear_off_query
                    #aggregation_query

                    *interface = ::core::ptr::null_mut();
                    return ::windows_core::imp::E_NOINTERFACE;
                };

                debug_assert!(!interface_ptr.is_null());
                *interface = interface_ptr as *mut ::core::ffi::c_void;
                // A2UI DOTNET: through `AddRef`, which counts on the .NET identity when there is one.
                ::windows_core::IUnknownImpl::AddRef(self);
                return ::windows_core::HRESULT(0);
            }
        }
    }
}

/// Generates the `T::into_outer` function. This function is part of how we construct a
/// `ComObject<T>` from a `T`.
fn gen_into_outer(inputs: &ImplementInputs) -> syn::ImplItem {
    let generics_idents = &inputs.generics_idents;
    let impl_ident = &inputs.impl_ident;

    let mut initializers = quote! {
        // Empty until populated by `Compose::compose` for aggregating types.
        base: ::windows_core::ComposeBase::new(),
        identity: &#impl_ident::#generics_idents::VTABLE_IDENTITY,
    };

    for interface_chain in &inputs.interface_chains {
        let vtbl_field_ident = &interface_chain.field_ident;
        let vtable_const_ident = &interface_chain.vtable_const_ident;

        initializers.extend(quote_spanned! {
            interface_chain.implement.span =>
            #vtbl_field_ident: &#impl_ident::#generics_idents::#vtable_const_ident,
        });
    }

    // If the type is generic then into_outer() cannot be a const fn.
    let maybe_const = if inputs.is_generic {
        quote!()
    } else {
        quote!(const)
    };

    parse_quote! {
        // Builds the outer object. Internal only: app code must never own a `Foo_Impl`,
        // since mutable access to it would shear the refcount. Callers `into_static` and
        // `into_object` uphold this by only handing out `StaticComObject` / `ComObject`.
        #[inline(always)]
        #maybe_const fn into_outer(self) -> #impl_ident::#generics_idents {
            #impl_ident::#generics_idents {
                #initializers
                count: ::windows_core::imp::WeakRefCount::new(),
                this: self,
                // A2UI DOTNET
                #[cfg(target_env = "dotnet")]
                dotnet_identity: ::core::sync::atomic::AtomicPtr::new(::core::ptr::null_mut()),
            }
        }
    }
}

/// Generates the `T::into_static` function. This function is part of how we construct a
/// `StaticComObject<T>` from a `T`.
fn gen_into_static(inputs: &ImplementInputs) -> syn::ImplItem {
    assert!(!inputs.is_generic);
    parse_quote! {
        /// This converts a partially-constructed COM object (containing application state but
        /// without vtable and reference count yet set up) into a `StaticComObject`. This allows
        /// the COM object to be stored in static (global) variables.
        pub const fn into_static(self) -> ::windows_core::StaticComObject<Self> {
            ::windows_core::StaticComObject::from_outer(self.into_outer())
        }
    }
}

/// Generates `From<Foo>` conversions to `IUnknown`, `IInspectable`, and each declared
/// interface (shorthand for `ComObject::new(value).into_interface()`).
///
/// Only the declared interface chain roots get a conversion - the macro can't see an
/// interface's parents. For a base interface, go through the child:
/// `IFoo3::from(value).into()`.
fn gen_impl_from(inputs: &ImplementInputs) -> Vec<syn::Item> {
    let mut items = Vec::new();

    let original_ident = &inputs.original_type.ident;
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;

    items.push(parse_quote! {
        impl #generics ::core::convert::From<#original_ident::#generics_idents> for ::windows_core::IUnknown where #constraints {
            #[inline(always)]
            fn from(this: #original_ident::#generics_idents) -> Self {
                let com_object = ::windows_core::ComObject::new(this);
                com_object.into_interface()
            }
        }
    });

    items.push(parse_quote! {
        impl #generics ::core::convert::From<#original_ident::#generics_idents> for ::windows_core::IInspectable where #constraints {
            #[inline(always)]
            fn from(this: #original_ident::#generics_idents) -> Self {
                let com_object = ::windows_core::ComObject::new(this);
                com_object.into_interface()
            }
        }
    });

    for interface_chain in &inputs.interface_chains {
        let interface_ident = interface_chain.implement.to_ident();

        items.push(parse_quote_spanned! {
            interface_chain.implement.span =>
            impl #generics ::core::convert::From<#original_ident::#generics_idents> for #interface_ident where #constraints {
                #[inline(always)]
                fn from(this: #original_ident::#generics_idents) -> Self {
                    let com_object = ::windows_core::ComObject::new(this);
                    com_object.into_interface()
                }
            }
        });
    }

    items
}

/// Generates the `ComObjectInterface` implementation for each interface chain.
///
/// Each of these `impl` blocks says "this COM object implements this COM interface".
/// It allows the `ComObject` type to do conversions from the `ComObject` to `IFoo` instances,
/// _without_ doing a `QueryInterface` call.
fn gen_impl_com_object_interfaces(inputs: &ImplementInputs) -> Vec<syn::Item> {
    let mut items = Vec::new();

    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;
    let impl_ident = &inputs.impl_ident;

    items.push(parse_quote! {
        impl #generics ::windows_core::ComObjectInterface<::windows_core::IUnknown> for #impl_ident::#generics_idents where #constraints {
            #[inline(always)]
            fn as_interface_ref(&self) -> ::windows_core::InterfaceRef<'_, ::windows_core::IUnknown> {
                unsafe {
                    let interface_ptr = &self.identity;
                    ::core::mem::transmute(interface_ptr)
                }
            }
        }
    });

    items.push(parse_quote! {
        impl #generics ::windows_core::ComObjectInterface<::windows_core::IInspectable> for #impl_ident::#generics_idents where #constraints {
            #[inline(always)]
            fn as_interface_ref(&self) -> ::windows_core::InterfaceRef<'_, ::windows_core::IInspectable> {
                unsafe {
                    let interface_ptr = &self.identity;
                    ::core::mem::transmute(interface_ptr)
                }
            }
        }
    });

    for interface_chain in &inputs.interface_chains {
        let chain_field = &interface_chain.field_ident;
        let interface_ident = interface_chain.implement.to_ident();

        items.push(parse_quote_spanned! {
            interface_chain.implement.span =>
            #[allow(clippy::needless_lifetimes)]
            impl #generics ::windows_core::ComObjectInterface<#interface_ident> for #impl_ident::#generics_idents where #constraints {
                #[inline(always)]
                fn as_interface_ref(&self) -> ::windows_core::InterfaceRef<'_, #interface_ident> {
                    unsafe {
                        ::core::mem::transmute(&self.#chain_field)
                    }
                }
            }
        });
    }

    items
}

/// Generates the implementation of the `AsImpl` trait for a given interface chain.
fn gen_impl_as_impl(
    inputs: &ImplementInputs,
    interface_chain: &InterfaceChain,
    interface_chain_index: usize,
) -> syn::Item {
    let generics = &inputs.generics;
    let generics_idents = &inputs.generics_idents;
    let constraints = &inputs.constraints;
    let interface_ident = interface_chain.implement.to_ident();
    let original_ident = &inputs.original_type.ident;
    let impl_ident = &inputs.impl_ident;

    parse_quote_spanned! {
        interface_chain.implement.span =>
        impl #generics ::windows_core::AsImpl<#original_ident::#generics_idents> for #interface_ident where #constraints {
            // SAFETY: the offset is guaranteed to be in bounds, and the implementation struct
            // is guaranteed to live at least as long as `self`.
            #[inline(always)]
            unsafe fn as_impl_ptr(&self) -> ::core::ptr::NonNull<#original_ident::#generics_idents> {
                unsafe {
                    let this = ::windows_core::Interface::as_raw(self);
                    // Subtract the vtable offset plus 2 (the `base` and `identity` fields)
                    // to reach the impl struct.
                    let this = (this as *mut *mut ::core::ffi::c_void).sub(2 + #interface_chain_index) as *mut #impl_ident::#generics_idents;
                    ::core::ptr::NonNull::new_unchecked(::core::ptr::addr_of!((*this).this) as *const #original_ident::#generics_idents as *mut #original_ident::#generics_idents)
                }
            }
        }
    }
}
