//! XAML integration: the `SurfaceView` control and `XamlMetaDataProvider`, which describes the
//! library's classes to the XAML parser so that markup can name them:
//!
//! ```xml
//! <Grid xmlns:a2ui="using:A2ui.WinUI">
//!   <Grid.Resources><a2ui:Renderer x:Key="Agent"/></Grid.Resources>
//!   <a2ui:SurfaceView Renderer="{StaticResource Agent}" SurfaceId="main"/>
//! </Grid>
//! ```
//!
//! - `SurfaceView` derives from `ContentControl` by COM composition. `Renderer` and `SurfaceId`
//!   are dependency properties; when either changes, or the renderer creates or deletes the
//!   surface, the view shows `Surface.Content` or nothing. Its `ClientMessage` event repeats
//!   the renderer's messages about its surface.
//! - The provider answers for `SurfaceView` and `Renderer` the way a XAML compiler's generated
//!   `XamlTypeInfo` does: framework types (the base class, `String`, `Object`) are stubs that
//!   carry only their name, and the parser resolves them itself.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use windows_core::{implement, Array, AsImpl, EventRevoker, IInspectable, Interface, Ref, Result, Weak, HRESULT, HSTRING};
use crate::backend::api::*;
use crate::backend::bindings::Windows::Foundation::TypedEventHandler;
use crate::backend::bindings::Windows::UI::Xaml::Interop::{TypeKind, TypeName};
use crate::backend::bindings::Windows::Win32::{IActivationFactory, IActivationFactory_Impl, IReferenceTrackerExtension, IReferenceTrackerExtension_Impl, ITrackerOwner};
use crate::tracker::TrackedEvent;
use crate::backend::xaml::Controls::ContentControl;
use crate::backend::xaml::Markup::{
    IXamlMember, IXamlMember_Impl, IXamlMetadataProvider_Impl, IXamlType, IXamlType_Impl, XmlnsDefinition,
};
use crate::backend::xaml::{
    DependencyProperty, IDependencyObject, HorizontalAlignment, PropertyChangedCallback, PropertyMetadata,
    UIElement,
};
use crate::backend;

const E_NOTIMPL: HRESULT = HRESULT(0x80004001_u32 as i32);
const RPC_E_WRONG_THREAD: HRESULT = HRESULT(0x8001010E_u32 as i32);

/// Namespace of the XAML framework's own types.
const XAML: &str = "Microsoft.UI.Xaml";

fn class_name(name: &str) -> String {
    format!("{}.{name}", backend::NAMESPACE)
}

// ---------------------------------------------------------------------------------------------
// SurfaceView

struct Properties {
    renderer: DependencyProperty,
    surface_id: DependencyProperty,
}

// Dependency property objects are immutable identifiers, registered once per process and used
// from any UI thread.
unsafe impl Send for Properties {}
unsafe impl Sync for Properties {}

static PROPERTIES: OnceLock<Properties> = OnceLock::new();

fn properties() -> Result<&'static Properties> {
    if let Some(properties) = PROPERTIES.get() {
        return Ok(properties);
    }
    let owner = Kind::SurfaceView.type_name();
    let register = |name: &str, kind: Kind| -> Result<DependencyProperty> {
        let callback = PropertyChangedCallback::new(|object, _| {
            if let Some(view) = object.as_ref().and_then(|o| o.cast::<SurfaceView>().ok()) {
                refresh(&view)?;
            }
            Ok(())
        });
        let metadata = PropertyMetadata::CreateWithDefaultValueAndCallback(None::<&IInspectable>, &callback)?;
        DependencyProperty::Register(&HSTRING::from(name), &kind.type_name(), &owner, &metadata)
    };
    let properties =
        Properties { renderer: register("Renderer", Kind::Renderer)?, surface_id: register("SurfaceId", Kind::String)? };
    Ok(PROPERTIES.get_or_init(|| properties))
}

/// The renderer a view listens to; dropping it removes the handlers.
struct Subscription {
    renderer: Renderer,
    _created: EventRevoker,
    _deleted: EventRevoker,
    _client: EventRevoker,
}

/// Its handlers live in tracker handles of its XAML base, like the renderer's (see `tracker`).
#[a2ui_implement::implement(SurfaceView, IReferenceTrackerExtension)]
struct SurfaceViewImpl {
    /// The view's (XAML's) thread.
    thread: std::thread::ThreadId,
    /// Dropped wherever the view is released: removing its handlers works on any thread.
    subscription: Mutex<Option<Subscription>>,
    client_message: TrackedEvent<TypedEventHandler<SurfaceView, ClientMessageEventArgs>>,
}

// XAML reads the view's reference count from its `Release`: windows-rs returns the real one.
impl IReferenceTrackerExtension_Impl for SurfaceViewImpl_Impl {}

impl SurfaceViewImpl_Impl {
    /// The XAML base that holds the handlers, when the caller is on its thread.
    fn owner(&self) -> Option<ITrackerOwner> {
        if std::thread::current().id() != self.thread {
            return None;
        }
        self.base.as_option().as_ref()?.cast().ok()
    }

    fn object(&self) -> Result<IDependencyObject> {
        self.base.as_option().as_ref().ok_or_else(|| windows_core::Error::from_hresult(E_NOTIMPL))?.cast()
    }
}

// `DependencyObject.GetValue`, `SetValue` and `ClearValue` are called through the interface: selecting them
// in the bindings would give every control a `SetValue(property, value)` that hides its own
// `Value` setter (`NumberBox`, `Slider`).

/// The first slots of `IDependencyObject` (the same in both frameworks: `GetValue`, `SetValue`,
/// `ClearValue`).
#[repr(C)]
struct DependencyObjectVtbl {
    base: windows_core::IInspectable_Vtbl,
    get_value: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT,
    set_value: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT,
    clear_value: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
}

fn vtable(object: &IDependencyObject) -> &DependencyObjectVtbl {
    unsafe { &**(Interface::as_raw(object) as *const *const DependencyObjectVtbl) }
}

fn get_value(object: &IDependencyObject, property: &DependencyProperty) -> Result<Option<IInspectable>> {
    let mut value = std::ptr::null_mut();
    unsafe {
        (vtable(object).get_value)(Interface::as_raw(object), Interface::as_raw(property), &mut value).ok()?;
        // The out pointer carries a reference that is now ours.
        Ok((!value.is_null()).then(|| IInspectable::from_raw(value)))
    }
}

fn set_value(object: &IDependencyObject, property: &DependencyProperty, value: Option<&IInspectable>) -> Result<()> {
    let value = value.map_or(std::ptr::null_mut(), Interface::as_raw);
    unsafe { (vtable(object).set_value)(Interface::as_raw(object), Interface::as_raw(property), value).ok() }
}

/// Removes the local value of `property`, so styles and inherited values apply again.
pub(crate) fn clear_value(object: &IDependencyObject, property: &DependencyProperty) -> Result<()> {
    unsafe { (vtable(object).clear_value)(Interface::as_raw(object), Interface::as_raw(property)).ok() }
}

impl ISurfaceView_Impl for SurfaceViewImpl_Impl {
    fn Renderer(&self) -> Result<Renderer> {
        // An unset property reads as null.
        get_value(&self.object()?, &properties()?.renderer)?.ok_or_else(windows_core::Error::empty)?.cast()
    }

    fn SetRenderer(&self, value: Ref<Renderer>) -> Result<()> {
        let value = value.as_ref().map(|r| r.cast::<IInspectable>()).transpose()?;
        set_value(&self.object()?, &properties()?.renderer, value.as_ref())
    }

    fn SurfaceId(&self) -> Result<HSTRING> {
        Ok(get_value(&self.object()?, &properties()?.surface_id)?.map(|v| unbox_string(&v)).unwrap_or_default())
    }

    fn SetSurfaceId(&self, value: &HSTRING) -> Result<()> {
        set_value(&self.object()?, &properties()?.surface_id, Some(&crate::view::boxed(&value.to_string_lossy())))
    }

    fn ClientMessage(&self, handler: Ref<TypedEventHandler<SurfaceView, ClientMessageEventArgs>>) -> Result<i64> {
        self.client_message.add(self.owner().as_ref(), handler.ok()?)
    }

    fn RemoveClientMessage(&self, token: i64) -> Result<()> {
        self.client_message.remove(self.owner().as_ref(), token);
        Ok(())
    }
}

/// The surface a renderer→agent message is about: `surfaceId` in its one payload object
/// (`{"version": …, "action": {"surfaceId": …}}`).
fn unbox_string(value: &IInspectable) -> HSTRING {
    value.cast::<windows_reference::IReference<HSTRING>>().and_then(|r| r.Value()).unwrap_or_default()
}

/// Shows `content` unless the view already does.
fn show(view: &SurfaceView, content: Option<&UIElement>) -> Result<()> {
    let control: ContentControl = view.cast()?;
    let content = content.map(|c| c.cast::<IInspectable>()).transpose()?;
    if control.Content().ok() != content {
        control.SetContent(content.as_ref())?;
    }
    Ok(())
}

/// `f` on the view, if it still exists. The renderer's event handlers must be `Send`, so they
/// hold the view weakly.
fn with_view(view: &Weak<SurfaceView>, f: impl FnOnce(&SurfaceView) -> Result<()>) -> Result<()> {
    match view.upgrade() {
        Some(view) => f(&view),
        None => Ok(()),
    }
}

/// Follows the view's current `Renderer` and shows its surface `SurfaceId`, if it exists.
fn refresh(view: &SurfaceView) -> Result<()> {
    let this: &SurfaceViewImpl = unsafe { view.as_impl() };
    let renderer = view.Renderer().ok();
    let surface_id = view.SurfaceId()?;
    // Renderer state lives on the renderer's thread; a view on another UI thread (another
    // window) would stay empty without a word.
    if let Some(renderer) = &renderer
        && !crate::state::is_local(renderer) {
            return Err(windows_core::Error::new(
                RPC_E_WRONG_THREAD,
                "the renderer is closed or belongs to another thread than this SurfaceView",
            ));
        }
    {
        let mut subscription = this.subscription.lock().unwrap_or_else(|e| e.into_inner());
        if subscription.as_ref().map(|s| &s.renderer) != renderer.as_ref() {
            *subscription = None;
            if let Some(renderer) = &renderer {
                let weak = view.downgrade()?;
                let key = weak.clone();
                let created = renderer.SurfaceCreated(move |_, surface| {
                    let Some(surface) = surface.as_ref() else { return };
                    let _ = with_view(&key, |view| {
                        if surface.SurfaceId()? == view.SurfaceId()? {
                            show(view, Some(&surface.Content()?))?;
                        }
                        Ok(())
                    });
                })?;
                let key = weak.clone();
                let deleted = renderer.SurfaceDeleted(move |_, surface| {
                    let Some(surface) = surface.as_ref() else { return };
                    let _ = with_view(&key, |view| {
                        if surface.SurfaceId()? == view.SurfaceId()? {
                            show(view, None)?;
                        }
                        Ok(())
                    });
                })?;
                let key = weak;
                let client = renderer.ClientMessage(move |_, args| {
                    let Some(args) = args.as_ref() else { return };
                    let _ = with_view(&key, |view| {
                        let surface = args.SurfaceId()?;
                        if !surface.is_empty() && surface == view.SurfaceId()? {
                            let this: &SurfaceViewImpl = unsafe { view.as_impl() };
                            this.client_message.call(view.cast::<ITrackerOwner>().ok().as_ref(), |h| h.Invoke(view, args));
                        }
                        Ok(())
                    });
                })?;
                *subscription = Some(Subscription {
                    renderer: renderer.clone(),
                    _created: created,
                    _deleted: deleted,
                    _client: client,
                });
            }
        }
    }
    let content = match &renderer {
        Some(renderer) if !surface_id.is_empty() => renderer.GetSurface(&surface_id).and_then(|s| s.Content()).ok(),
        _ => None,
    };
    show(view, content.as_ref())
}

/// Factory for `SurfaceView`: activation and the dependency property statics.
#[implement(IActivationFactory, ISurfaceViewStatics)]
pub(crate) struct SurfaceViewFactory;

impl IActivationFactory_Impl for SurfaceViewFactory_Impl {
    fn ActivateInstance(&self) -> Result<IInspectable> {
        backend::ensure_thread()?;
        properties()?;
        let control = ContentControl::compose(SurfaceViewImpl {
            thread: std::thread::current().id(),
            subscription: Mutex::new(None),
            client_message: TrackedEvent::default(),
        })?;
        // Surfaces lay out to the available width, like the rest of a page.
        control.SetHorizontalContentAlignment(HorizontalAlignment::Stretch)?;
        let view: SurfaceView = control.cast()?;
        Ok(view.into())
    }
}

impl ISurfaceViewStatics_Impl for SurfaceViewFactory_Impl {
    fn RendererProperty(&self) -> Result<DependencyProperty> {
        Ok(properties()?.renderer.clone())
    }

    fn SurfaceIdProperty(&self) -> Result<DependencyProperty> {
        Ok(properties()?.surface_id.clone())
    }
}

// ---------------------------------------------------------------------------------------------
// XAML type information

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    SurfaceView,
    Renderer,
    // Framework types, resolved by the parser from their names.
    ContentControl,
    String,
    Object,
}

impl Kind {
    fn from_name(name: &str) -> Option<Self> {
        match name.strip_prefix(backend::NAMESPACE)?.strip_prefix('.')? {
            "SurfaceView" => Some(Kind::SurfaceView),
            "Renderer" => Some(Kind::Renderer),
            _ => None,
        }
    }

    fn full_name(self) -> String {
        match self {
            Kind::SurfaceView => class_name("SurfaceView"),
            Kind::Renderer => class_name("Renderer"),
            Kind::ContentControl => format!("{XAML}.Controls.ContentControl"),
            Kind::String => "String".into(),
            Kind::Object => "Object".into(),
        }
    }

    fn type_name(self) -> TypeName {
        let kind = match self {
            Kind::String | Kind::Object => TypeKind::Primitive,
            _ => TypeKind::Metadata,
        };
        TypeName { Name: HSTRING::from(self.full_name()), Kind: kind }
    }

    fn is_system(self) -> bool {
        matches!(self, Kind::ContentControl | Kind::String | Kind::Object)
    }
}

/// Type information for one of this library's classes, or None.
pub(crate) fn xaml_type(full_name: &str) -> Option<IXamlType> {
    Kind::from_name(full_name).map(|kind| XamlType(kind).into())
}

/// `XamlMetaDataProvider`: type information for markup that names this library's classes.
#[implement(XamlMetaDataProvider)]
pub(crate) struct MetadataProvider;

impl IXamlMetadataProvider_Impl for MetadataProvider_Impl {
    fn GetXamlType(&self, r#type: &TypeName) -> Result<IXamlType> {
        xaml_type(&r#type.Name.to_string_lossy()).ok_or_else(windows_core::Error::empty)
    }

    fn GetXamlTypeByFullName(&self, full_name: &HSTRING) -> Result<IXamlType> {
        xaml_type(&full_name.to_string_lossy()).ok_or_else(windows_core::Error::empty)
    }

    fn GetXmlnsDefinitions(&self) -> Result<Array<XmlnsDefinition>> {
        Ok(Array::new())
    }
}

/// Returned for "none" (a null interface with success).
fn none<T>() -> Result<T> {
    Err(windows_core::Error::empty())
}

fn not_implemented<T>() -> Result<T> {
    Err(E_NOTIMPL.into())
}

#[implement(IXamlType)]
struct XamlType(Kind);

impl IXamlType_Impl for XamlType_Impl {
    fn BaseType(&self) -> Result<IXamlType> {
        match self.0 {
            Kind::SurfaceView => Ok(XamlType(Kind::ContentControl).into()),
            Kind::Renderer => Ok(XamlType(Kind::Object).into()),
            _ => not_implemented(),
        }
    }
    fn ContentProperty(&self) -> Result<IXamlMember> {
        if self.0.is_system() { not_implemented() } else { none() }
    }
    fn FullName(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.0.full_name()))
    }
    fn IsArray(&self) -> Result<bool> {
        self.flag(false)
    }
    fn IsCollection(&self) -> Result<bool> {
        self.flag(false)
    }
    fn IsConstructible(&self) -> Result<bool> {
        self.flag(true)
    }
    fn IsDictionary(&self) -> Result<bool> {
        self.flag(false)
    }
    fn IsMarkupExtension(&self) -> Result<bool> {
        self.flag(false)
    }
    fn IsBindable(&self) -> Result<bool> {
        self.flag(false)
    }
    fn ItemType(&self) -> Result<IXamlType> {
        if self.0.is_system() { not_implemented() } else { none() }
    }
    fn KeyType(&self) -> Result<IXamlType> {
        if self.0.is_system() { not_implemented() } else { none() }
    }
    fn BoxedType(&self) -> Result<IXamlType> {
        if self.0.is_system() { not_implemented() } else { none() }
    }
    fn UnderlyingType(&self) -> Result<TypeName> {
        Ok(self.0.type_name())
    }
    fn ActivateInstance(&self) -> Result<IInspectable> {
        let name = match self.0 {
            Kind::SurfaceView => "SurfaceView",
            Kind::Renderer => "Renderer",
            _ => return not_implemented(),
        };
        let factory = crate::api::activation_factory(&class_name(name))
            .ok_or_else(|| windows_core::Error::from_hresult(E_NOTIMPL))?;
        unsafe { factory.ActivateInstance() }
    }
    fn CreateFromString(&self, _value: &HSTRING) -> Result<IInspectable> {
        not_implemented()
    }
    fn GetMember(&self, name: &HSTRING) -> Result<IXamlMember> {
        match (self.0, name.to_string_lossy().as_str()) {
            (Kind::SurfaceView, "Renderer") => Ok(XamlMember(Member::Renderer).into()),
            (Kind::SurfaceView, "SurfaceId") => Ok(XamlMember(Member::SurfaceId).into()),
            (kind, _) if kind.is_system() => not_implemented(),
            _ => none(),
        }
    }
    fn AddToVector(&self, _instance: Ref<IInspectable>, _value: Ref<IInspectable>) -> Result<()> {
        not_implemented()
    }
    fn AddToMap(&self, _instance: Ref<IInspectable>, _key: Ref<IInspectable>, _value: Ref<IInspectable>) -> Result<()> {
        not_implemented()
    }
    fn RunInitializer(&self) -> Result<()> {
        if self.0.is_system() { not_implemented() } else { Ok(()) }
    }
}

impl XamlType_Impl {
    /// A flag of one of this library's types; framework stubs answer only their name.
    fn flag(&self, value: bool) -> Result<bool> {
        if self.0.is_system() { not_implemented() } else { Ok(value) }
    }
}

#[derive(Clone, Copy)]
enum Member {
    Renderer,
    SurfaceId,
}

#[implement(IXamlMember)]
struct XamlMember(Member);

impl IXamlMember_Impl for XamlMember_Impl {
    fn IsAttachable(&self) -> Result<bool> {
        Ok(false)
    }
    fn IsDependencyProperty(&self) -> Result<bool> {
        Ok(true)
    }
    fn IsReadOnly(&self) -> Result<bool> {
        Ok(false)
    }
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(match self.0 {
            Member::Renderer => "Renderer",
            Member::SurfaceId => "SurfaceId",
        }))
    }
    fn TargetType(&self) -> Result<IXamlType> {
        Ok(XamlType(Kind::SurfaceView).into())
    }
    fn Type(&self) -> Result<IXamlType> {
        Ok(XamlType(match self.0 {
            Member::Renderer => Kind::Renderer,
            Member::SurfaceId => Kind::String,
        })
        .into())
    }
    fn GetValue(&self, instance: Ref<IInspectable>) -> Result<IInspectable> {
        let view: SurfaceView = instance.ok()?.cast()?;
        match self.0 {
            Member::Renderer => view.Renderer()?.cast(),
            Member::SurfaceId => Ok(crate::view::boxed(&view.SurfaceId()?.to_string_lossy())),
        }
    }
    fn SetValue(&self, instance: Ref<IInspectable>, value: Ref<IInspectable>) -> Result<()> {
        let view: SurfaceView = instance.ok()?.cast()?;
        match self.0 {
            Member::Renderer => {
                let renderer = value.as_ref().map(|v| v.cast::<Renderer>()).transpose()?;
                view.SetRenderer(renderer.as_ref())
            }
            Member::SurfaceId => view.SetSurfaceId(&value.as_ref().map(unbox_string).unwrap_or_default()),
        }
    }
}
