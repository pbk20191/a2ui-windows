pub mod Windows {
    pub mod Foundation {
        windows_core::imp::define_interface!(
            IClosable,
            IClosable_Vtbl,
            0x30d5a829_7fa4_4026_83bb_d75bae4ea99e
        );
        impl windows_core::RuntimeType for IClosable {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::for_interface::<Self>();
            const NAME: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(b"Windows.Foundation.IClosable");
        }
        windows_core::imp::interface_hierarchy!(
            IClosable,
            windows_core::IUnknown,
            windows_core::IInspectable
        );
        impl IClosable {
            pub fn Close(&self) -> windows_core::Result<()> {
                unsafe {
                    (windows_core::Interface::vtable(self).Close)(windows_core::Interface::as_raw(
                        self,
                    ))
                    .ok()
                }
            }
        }
        #[repr(C)]
        pub struct IClosable_Vtbl {
            pub base__: windows_core::IInspectable_Vtbl,
            pub Close: unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
        }
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct Rect {
            pub X: f32,
            pub Y: f32,
            pub Width: f32,
            pub Height: f32,
        }
        impl windows_core::imp::TypeKind for Rect {
            type TypeKind = windows_core::imp::CopyType;
        }
        impl windows_core::RuntimeType for Rect {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(
                    b"struct(Windows.Foundation.Rect;f4;f4;f4;f4)",
                );
            const NAME: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(b"Windows.Foundation.Rect");
        }
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct Size {
            pub Width: f32,
            pub Height: f32,
        }
        impl windows_core::imp::TypeKind for Size {
            type TypeKind = windows_core::imp::CopyType;
        }
        impl windows_core::RuntimeType for Size {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(
                    b"struct(Windows.Foundation.Size;f4;f4)",
                );
            const NAME: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(b"Windows.Foundation.Size");
        }
        pub mod Collections {
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct IIterable<T>(windows_core::IUnknown, core::marker::PhantomData<T>)
            where
                T: windows_core::RuntimeType + 'static;
            impl<T: windows_core::RuntimeType + 'static>
                windows_core::imp::CanInto<windows_core::IUnknown> for IIterable<T>
            {
            }
            impl<T: windows_core::RuntimeType + 'static>
                windows_core::imp::CanInto<windows_core::IInspectable> for IIterable<T>
            {
            }
            unsafe impl<T: windows_core::RuntimeType + 'static> windows_core::Interface for IIterable<T> {
                type Vtable = IIterable_Vtbl<T>;
                const IID: windows_core::GUID = windows_core::GUID::from_signature(
                    <Self as windows_core::RuntimeType>::SIGNATURE,
                );
            }
            impl<T: windows_core::RuntimeType + 'static> windows_core::RuntimeType for IIterable<T> {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::new()
                        .push_slice(b"pinterface({faa585ea-6214-4217-afda-7f46de5869b3}")
                        .push_slice(b";")
                        .push_other(T::SIGNATURE)
                        .push_slice(b")");
                const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::new()
                    .push_slice(b"Windows.Foundation.Collections.IIterable`1<")
                    .push_other(T::NAME)
                    .push_slice(b">");
            }
            impl<T: windows_core::RuntimeType + 'static> IIterable<T> {
                pub fn First(&self) -> windows_core::Result<windows_collections::IIterator<T>> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).First)(
                            windows_core::Interface::as_raw(self),
                            &mut result__,
                        )
                        .and_then(|| windows_core::imp::Type::from_abi(result__))
                    }
                }
            }
            #[repr(C)]
            pub struct IIterable_Vtbl<T>
            where
                T: windows_core::RuntimeType + 'static,
            {
                pub base__: windows_core::IInspectable_Vtbl,
                pub First: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut *mut core::ffi::c_void,
                ) -> windows_core::HRESULT,
                T: core::marker::PhantomData<T>,
            }
            impl<T: windows_core::RuntimeType> IntoIterator for IIterable<T> {
                type Item = T;
                type IntoIter = windows_collections::BufferedIterator<Self::Item>;
                fn into_iter(self) -> Self::IntoIter {
                    IntoIterator::into_iter(&self)
                }
            }
            impl<T: windows_core::RuntimeType> IntoIterator for &IIterable<T> {
                type Item = T;
                type IntoIter = windows_collections::BufferedIterator<Self::Item>;
                fn into_iter(self) -> Self::IntoIter {
                    windows_collections::BufferedIterator::new(self.First().unwrap())
                }
            }
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct IVector<T>(windows_core::IUnknown, core::marker::PhantomData<T>)
            where
                T: windows_core::RuntimeType + 'static;
            impl<T: windows_core::RuntimeType + 'static>
                windows_core::imp::CanInto<windows_core::IUnknown> for IVector<T>
            {
            }
            impl<T: windows_core::RuntimeType + 'static>
                windows_core::imp::CanInto<windows_core::IInspectable> for IVector<T>
            {
            }
            unsafe impl<T: windows_core::RuntimeType + 'static> windows_core::Interface for IVector<T> {
                type Vtable = IVector_Vtbl<T>;
                const IID: windows_core::GUID = windows_core::GUID::from_signature(
                    <Self as windows_core::RuntimeType>::SIGNATURE,
                );
            }
            impl<T: windows_core::RuntimeType + 'static> windows_core::RuntimeType for IVector<T> {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::new()
                        .push_slice(b"pinterface({913337e9-11a1-4345-a3a2-4e7f956e222d}")
                        .push_slice(b";")
                        .push_other(T::SIGNATURE)
                        .push_slice(b")");
                const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::new()
                    .push_slice(b"Windows.Foundation.Collections.IVector`1<")
                    .push_other(T::NAME)
                    .push_slice(b">");
            }
            impl<T: windows_core::RuntimeType + 'static> IVector<T> {
                pub fn GetAt(&self, index: u32) -> windows_core::Result<T> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).GetAt)(
                            windows_core::Interface::as_raw(self),
                            index,
                            &mut result__,
                        )
                        .and_then(|| windows_core::imp::Type::from_abi(result__))
                    }
                }
                pub fn Size(&self) -> windows_core::Result<u32> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).Size)(
                            windows_core::Interface::as_raw(self),
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
                pub fn Append<P0>(&self, value: P0) -> windows_core::Result<()>
                where
                    P0: windows_core::Param<T>,
                {
                    unsafe {
                        (windows_core::Interface::vtable(self).Append)(
                            windows_core::Interface::as_raw(self),
                            value.param().abi(),
                        )
                        .ok()
                    }
                }
                pub fn First(&self) -> windows_core::Result<windows_collections::IIterator<T>> {
                    let this = &windows_core::Interface::cast::<IIterable<T>>(self)?;
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(this).First)(
                            windows_core::Interface::as_raw(this),
                            &mut result__,
                        )
                        .and_then(|| windows_core::imp::Type::from_abi(result__))
                    }
                }
            }
            impl<T: windows_core::RuntimeType + 'static> IntoIterator for IVector<T> {
                type Item = T;
                type IntoIter = windows_collections::BufferedIterator<Self::Item>;
                fn into_iter(self) -> Self::IntoIter {
                    IntoIterator::into_iter(&self)
                }
            }
            impl<T: windows_core::RuntimeType + 'static> IntoIterator for &IVector<T> {
                type Item = T;
                type IntoIter = windows_collections::BufferedIterator<Self::Item>;
                fn into_iter(self) -> Self::IntoIter {
                    windows_collections::BufferedIterator::new(self.First().unwrap())
                }
            }
            #[repr(C)]
            pub struct IVector_Vtbl<T>
            where
                T: windows_core::RuntimeType + 'static,
            {
                pub base__: windows_core::IInspectable_Vtbl,
                pub GetAt: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    u32,
                    *mut windows_core::imp::AbiType<T>,
                ) -> windows_core::HRESULT,
                pub Size: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut u32,
                ) -> windows_core::HRESULT,
                GetView: usize,
                IndexOf: usize,
                SetAt: usize,
                InsertAt: usize,
                RemoveAt: usize,
                pub Append: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    windows_core::imp::AbiType<T>,
                ) -> windows_core::HRESULT,
                T: core::marker::PhantomData<T>,
            }
        }
    }
    pub mod System {
        #[repr(transparent)]
        #[derive(Clone, Debug, Eq, PartialEq)]
        pub struct DispatcherQueue(windows_core::IUnknown);
        windows_core::imp::interface_hierarchy!(
            DispatcherQueue,
            windows_core::IUnknown,
            windows_core::IInspectable
        );
        impl DispatcherQueue {
            pub fn TryEnqueue<P0>(&self, callback: P0) -> windows_core::Result<bool>
            where
                P0: windows_core::Param<DispatcherQueueHandler>,
            {
                unsafe {
                    let mut result__ = core::mem::zeroed();
                    (windows_core::Interface::vtable(self).TryEnqueue)(
                        windows_core::Interface::as_raw(self),
                        callback.param().abi(),
                        &mut result__,
                    )
                    .map(|| result__)
                }
            }
            pub fn GetForCurrentThread() -> windows_core::Result<Self> {
                Self::IDispatcherQueueStatics(|this| unsafe {
                    let mut result__ = core::mem::zeroed();
                    (windows_core::Interface::vtable(this).GetForCurrentThread)(
                        windows_core::Interface::as_raw(this),
                        &mut result__,
                    )
                    .and_then(|| windows_core::imp::Type::from_abi(result__))
                })
            }
            fn IDispatcherQueueStatics<
                R,
                F: FnOnce(&IDispatcherQueueStatics) -> windows_core::Result<R>,
            >(
                callback: F,
            ) -> windows_core::Result<R> {
                static SHARED: windows_core::imp::FactoryCache<
                    DispatcherQueue,
                    IDispatcherQueueStatics,
                > = windows_core::imp::FactoryCache::new();
                SHARED.call(callback)
            }
        }
        impl windows_core::RuntimeType for DispatcherQueue {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::for_class::<Self, IDispatcherQueue>();
        }
        unsafe impl windows_core::Interface for DispatcherQueue {
            type Vtable = <IDispatcherQueue as windows_core::Interface>::Vtable;
            const IID: windows_core::GUID = <IDispatcherQueue as windows_core::Interface>::IID;
        }
        impl windows_core::RuntimeName for DispatcherQueue {
            const NAME: &'static str = "Windows.System.DispatcherQueue";
        }
        unsafe impl Send for DispatcherQueue {}
        unsafe impl Sync for DispatcherQueue {}
        windows_core::imp::define_interface!(
            DispatcherQueueHandler,
            DispatcherQueueHandler_Vtbl,
            0xdfa2dc9c_1a2d_4917_98f2_939af1d6e0c8
        );
        impl windows_core::RuntimeType for DispatcherQueueHandler {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::for_interface::<Self>();
        }
        impl DispatcherQueueHandler {
            pub fn new<F: Fn() -> windows_core::Result<()> + Send + 'static>(invoke: F) -> Self {
                let com = windows_core::imp::DelegateBox::<Self, F>::new(
                    &DispatcherQueueHandlerBox::<F>::VTABLE,
                    invoke,
                );
                unsafe { core::mem::transmute(windows_core::imp::box_new(com)) }
            }
            pub fn Invoke(&self) -> windows_core::Result<()> {
                unsafe {
                    (windows_core::Interface::vtable(self).Invoke)(windows_core::Interface::as_raw(
                        self,
                    ))
                    .ok()
                }
            }
        }
        #[repr(C)]
        pub struct DispatcherQueueHandler_Vtbl {
            base__: windows_core::IUnknown_Vtbl,
            Invoke:
                unsafe extern "system" fn(this: *mut core::ffi::c_void) -> windows_core::HRESULT,
        }
        struct DispatcherQueueHandlerBox<F: Fn() -> windows_core::Result<()> + Send + 'static>(
            core::marker::PhantomData<(fn() -> F,)>,
        );
        impl<F: Fn() -> windows_core::Result<()> + Send + 'static> DispatcherQueueHandlerBox<F> {
            const VTABLE: DispatcherQueueHandler_Vtbl = DispatcherQueueHandler_Vtbl {
                base__: windows_core::IUnknown_Vtbl {
                    QueryInterface:
                        windows_core::imp::DelegateBox::<DispatcherQueueHandler, F>::QueryInterface,
                    AddRef: windows_core::imp::DelegateBox::<DispatcherQueueHandler, F>::AddRef,
                    Release: windows_core::imp::DelegateBox::<DispatcherQueueHandler, F>::Release,
                },
                Invoke: Self::Invoke,
            };
            unsafe extern "system" fn Invoke(
                this: *mut core::ffi::c_void,
            ) -> windows_core::HRESULT {
                unsafe {
                    let this = &mut *(this as *mut *mut core::ffi::c_void
                        as *mut windows_core::imp::DelegateBox<DispatcherQueueHandler, F>);
                    (this.invoke)().into()
                }
            }
        }
        windows_core::imp::define_interface!(
            IDispatcherQueue,
            IDispatcherQueue_Vtbl,
            0x603e88e4_a338_4ffe_a457_a5cfb9ceb899
        );
        impl windows_core::RuntimeType for IDispatcherQueue {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::for_interface::<Self>();
            const NAME: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(b"Windows.System.IDispatcherQueue");
        }
        #[repr(C)]
        pub struct IDispatcherQueue_Vtbl {
            pub base__: windows_core::IInspectable_Vtbl,
            CreateTimer: usize,
            pub TryEnqueue: unsafe extern "system" fn(
                *mut core::ffi::c_void,
                *mut core::ffi::c_void,
                *mut bool,
            ) -> windows_core::HRESULT,
        }
        windows_core::imp::define_interface!(
            IDispatcherQueueStatics,
            IDispatcherQueueStatics_Vtbl,
            0xa96d83d7_9371_4517_9245_d0824ac12c74
        );
        impl windows_core::RuntimeType for IDispatcherQueueStatics {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::for_interface::<Self>();
            const NAME: windows_core::imp::ConstBuffer = windows_core::imp::ConstBuffer::from_slice(
                b"Windows.System.IDispatcherQueueStatics",
            );
        }
        #[repr(C)]
        pub struct IDispatcherQueueStatics_Vtbl {
            pub base__: windows_core::IInspectable_Vtbl,
            pub GetForCurrentThread: unsafe extern "system" fn(
                *mut core::ffi::c_void,
                *mut *mut core::ffi::c_void,
            )
                -> windows_core::HRESULT,
        }
    }
    pub mod UI {
        pub mod Xaml {
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct DependencyObject(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                DependencyObject,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            impl DependencyObject {
                fn IDependencyObjectFactory<
                    R,
                    F: FnOnce(&IDependencyObjectFactory) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        DependencyObject,
                        IDependencyObjectFactory,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
            }
            impl windows_core::RuntimeType for DependencyObject {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IDependencyObject>();
            }
            unsafe impl windows_core::Interface for DependencyObject {
                type Vtable = <IDependencyObject as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IDependencyObject as windows_core::Interface>::IID;
            }
            impl windows_core::RuntimeName for DependencyObject {
                const NAME: &'static str = "Windows.UI.Xaml.DependencyObject";
            }
            unsafe impl Send for DependencyObject {}
            unsafe impl Sync for DependencyObject {}
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct FrameworkElement(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                FrameworkElement,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            windows_core::imp::required_hierarchy!(FrameworkElement, UIElement, DependencyObject);
            impl FrameworkElement {
                pub fn FindName(
                    &self,
                    name: &windows_core::HSTRING,
                ) -> windows_core::Result<windows_core::IInspectable> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).FindName)(
                            windows_core::Interface::as_raw(self),
                            core::mem::transmute_copy(name),
                            &mut result__,
                        )
                        .and_then(|| windows_core::imp::Type::from_abi(result__))
                    }
                }
                pub fn MeasureOverride(
                    &self,
                    availablesize: super::super::Foundation::Size,
                ) -> windows_core::Result<super::super::Foundation::Size> {
                    let this = &windows_core::Interface::cast::<IFrameworkElementOverrides>(self)?;
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(this).MeasureOverride)(
                            windows_core::Interface::as_raw(this),
                            availablesize,
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
                pub fn ArrangeOverride(
                    &self,
                    finalsize: super::super::Foundation::Size,
                ) -> windows_core::Result<super::super::Foundation::Size> {
                    let this = &windows_core::Interface::cast::<IFrameworkElementOverrides>(self)?;
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(this).ArrangeOverride)(
                            windows_core::Interface::as_raw(this),
                            finalsize,
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
                pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                    let this = &windows_core::Interface::cast::<IFrameworkElementOverrides>(self)?;
                    unsafe {
                        (windows_core::Interface::vtable(this).OnApplyTemplate)(
                            windows_core::Interface::as_raw(this),
                        )
                        .ok()
                    }
                }
                pub fn DesiredSize(&self) -> windows_core::Result<super::super::Foundation::Size> {
                    let this = &windows_core::Interface::cast::<IUIElement>(self)?;
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(this).DesiredSize)(
                            windows_core::Interface::as_raw(this),
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
                pub fn Measure(
                    &self,
                    availablesize: super::super::Foundation::Size,
                ) -> windows_core::Result<()> {
                    let this = &windows_core::Interface::cast::<IUIElement>(self)?;
                    unsafe {
                        (windows_core::Interface::vtable(this).Measure)(
                            windows_core::Interface::as_raw(this),
                            availablesize,
                        )
                        .ok()
                    }
                }
                pub fn Arrange(
                    &self,
                    finalrect: super::super::Foundation::Rect,
                ) -> windows_core::Result<()> {
                    let this = &windows_core::Interface::cast::<IUIElement>(self)?;
                    unsafe {
                        (windows_core::Interface::vtable(this).Arrange)(
                            windows_core::Interface::as_raw(this),
                            finalrect,
                        )
                        .ok()
                    }
                }
                pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                    let this = &windows_core::Interface::cast::<IUIElement>(self)?;
                    unsafe {
                        (windows_core::Interface::vtable(this).InvalidateMeasure)(
                            windows_core::Interface::as_raw(this),
                        )
                        .ok()
                    }
                }
                pub fn XamlRoot(&self) -> windows_core::Result<XamlRoot> {
                    let this = &windows_core::Interface::cast::<IUIElement10>(self)?;
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(this).XamlRoot)(
                            windows_core::Interface::as_raw(this),
                            &mut result__,
                        )
                        .and_then(|| windows_core::imp::Type::from_abi(result__))
                    }
                }
                pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                where
                    P0: windows_core::Param<XamlRoot>,
                {
                    let this = &windows_core::Interface::cast::<IUIElement10>(self)?;
                    unsafe {
                        (windows_core::Interface::vtable(this).SetXamlRoot)(
                            windows_core::Interface::as_raw(this),
                            value.param().abi(),
                        )
                        .ok()
                    }
                }
                fn IFrameworkElementFactory<
                    R,
                    F: FnOnce(&IFrameworkElementFactory) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        FrameworkElement,
                        IFrameworkElementFactory,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IFrameworkElementStatics<
                    R,
                    F: FnOnce(&IFrameworkElementStatics) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        FrameworkElement,
                        IFrameworkElementStatics,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IFrameworkElementStatics2<
                    R,
                    F: FnOnce(&IFrameworkElementStatics2) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        FrameworkElement,
                        IFrameworkElementStatics2,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IFrameworkElementStatics4<
                    R,
                    F: FnOnce(&IFrameworkElementStatics4) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        FrameworkElement,
                        IFrameworkElementStatics4,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IFrameworkElementStatics5<
                    R,
                    F: FnOnce(&IFrameworkElementStatics5) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        FrameworkElement,
                        IFrameworkElementStatics5,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IFrameworkElementStatics6<
                    R,
                    F: FnOnce(&IFrameworkElementStatics6) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        FrameworkElement,
                        IFrameworkElementStatics6,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
            }
            impl windows_core::RuntimeType for FrameworkElement {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IFrameworkElement>();
            }
            unsafe impl windows_core::Interface for FrameworkElement {
                type Vtable = <IFrameworkElement as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IFrameworkElement as windows_core::Interface>::IID;
            }
            impl windows_core::RuntimeName for FrameworkElement {
                const NAME: &'static str = "Windows.UI.Xaml.FrameworkElement";
            }
            unsafe impl Send for FrameworkElement {}
            unsafe impl Sync for FrameworkElement {}
            windows_core::imp::define_interface!(
                IDependencyObject,
                IDependencyObject_Vtbl,
                0x5c526665_f60e_4912_af59_5fe0680f089d
            );
            impl windows_core::RuntimeType for IDependencyObject {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IDependencyObject",
                    );
            }
            #[repr(C)]
            pub struct IDependencyObject_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IDependencyObjectFactory,
                IDependencyObjectFactory_Vtbl,
                0x9a03af92_7d8a_4937_884f_ecf34fe02acb
            );
            impl windows_core::RuntimeType for IDependencyObjectFactory {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IDependencyObjectFactory",
                    );
            }
            #[repr(C)]
            pub struct IDependencyObjectFactory_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IFrameworkElement,
                IFrameworkElement_Vtbl,
                0xa391d09b_4a99_4b7c_9d8d_6fa5d01f6fbf
            );
            impl windows_core::RuntimeType for IFrameworkElement {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElement",
                    );
            }
            #[repr(C)]
            pub struct IFrameworkElement_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                Triggers: usize,
                Resources: usize,
                SetResources: usize,
                Tag: usize,
                SetTag: usize,
                Language: usize,
                SetLanguage: usize,
                ActualWidth: usize,
                ActualHeight: usize,
                Width: usize,
                SetWidth: usize,
                Height: usize,
                SetHeight: usize,
                MinWidth: usize,
                SetMinWidth: usize,
                MaxWidth: usize,
                SetMaxWidth: usize,
                MinHeight: usize,
                SetMinHeight: usize,
                MaxHeight: usize,
                SetMaxHeight: usize,
                HorizontalAlignment: usize,
                SetHorizontalAlignment: usize,
                VerticalAlignment: usize,
                SetVerticalAlignment: usize,
                Margin: usize,
                SetMargin: usize,
                Name: usize,
                SetName: usize,
                BaseUri: usize,
                DataContext: usize,
                SetDataContext: usize,
                Style: usize,
                SetStyle: usize,
                Parent: usize,
                FlowDirection: usize,
                SetFlowDirection: usize,
                Loaded: usize,
                RemoveLoaded: usize,
                Unloaded: usize,
                RemoveUnloaded: usize,
                SizeChanged: usize,
                RemoveSizeChanged: usize,
                LayoutUpdated: usize,
                RemoveLayoutUpdated: usize,
                pub FindName: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut core::ffi::c_void,
                    *mut *mut core::ffi::c_void,
                ) -> windows_core::HRESULT,
            }
            windows_core::imp::define_interface!(
                IFrameworkElementFactory,
                IFrameworkElementFactory_Vtbl,
                0xdeaee126_03ca_4966_b576_604cce93b5e8
            );
            impl windows_core::RuntimeType for IFrameworkElementFactory {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElementFactory",
                    );
            }
            #[repr(C)]
            pub struct IFrameworkElementFactory_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IFrameworkElementOverrides,
                IFrameworkElementOverrides_Vtbl,
                0xda007e54_b3c2_4b9a_aa8e_d3f071262b97
            );
            impl windows_core::RuntimeType for IFrameworkElementOverrides {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElementOverrides",
                    );
            }
            impl windows_core::RuntimeName for IFrameworkElementOverrides {
                const NAME: &'static str = "Windows.UI.Xaml.IFrameworkElementOverrides";
            }
            pub trait IFrameworkElementOverrides_Impl: windows_core::IUnknownImpl {
                fn MeasureOverride(
                    &self,
                    availableSize: &super::super::Foundation::Size,
                ) -> windows_core::Result<super::super::Foundation::Size>;
                fn ArrangeOverride(
                    &self,
                    finalSize: &super::super::Foundation::Size,
                ) -> windows_core::Result<super::super::Foundation::Size>;
                fn OnApplyTemplate(&self) -> windows_core::Result<()>;
            }
            impl IFrameworkElementOverrides_Vtbl {
                pub const fn new<Identity: IFrameworkElementOverrides_Impl, const OFFSET: isize>()
                -> Self {
                    unsafe extern "system" fn MeasureOverride<
                        Identity: IFrameworkElementOverrides_Impl,
                        const OFFSET: isize,
                    >(
                        this: *mut core::ffi::c_void,
                        availablesize: super::super::Foundation::Size,
                        result__: *mut super::super::Foundation::Size,
                    ) -> windows_core::HRESULT {
                        unsafe {
                            let this: &Identity =
                                &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                            match IFrameworkElementOverrides_Impl::MeasureOverride(
                                this,
                                core::mem::transmute(&availablesize),
                            ) {
                                Ok(ok__) => {
                                    result__.write(ok__);
                                    windows_core::HRESULT(0)
                                }
                                Err(err) => err.into(),
                            }
                        }
                    }
                    unsafe extern "system" fn ArrangeOverride<
                        Identity: IFrameworkElementOverrides_Impl,
                        const OFFSET: isize,
                    >(
                        this: *mut core::ffi::c_void,
                        finalsize: super::super::Foundation::Size,
                        result__: *mut super::super::Foundation::Size,
                    ) -> windows_core::HRESULT {
                        unsafe {
                            let this: &Identity =
                                &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                            match IFrameworkElementOverrides_Impl::ArrangeOverride(
                                this,
                                core::mem::transmute(&finalsize),
                            ) {
                                Ok(ok__) => {
                                    result__.write(ok__);
                                    windows_core::HRESULT(0)
                                }
                                Err(err) => err.into(),
                            }
                        }
                    }
                    unsafe extern "system" fn OnApplyTemplate<
                        Identity: IFrameworkElementOverrides_Impl,
                        const OFFSET: isize,
                    >(
                        this: *mut core::ffi::c_void,
                    ) -> windows_core::HRESULT {
                        unsafe {
                            let this: &Identity =
                                &*((this as *const *const ()).offset(OFFSET) as *const Identity);
                            IFrameworkElementOverrides_Impl::OnApplyTemplate(this).into()
                        }
                    }
                    Self {
                        base__: windows_core::IInspectable_Vtbl::new::<
                            Identity,
                            IFrameworkElementOverrides,
                            OFFSET,
                        >(),
                        MeasureOverride: MeasureOverride::<Identity, OFFSET>,
                        ArrangeOverride: ArrangeOverride::<Identity, OFFSET>,
                        OnApplyTemplate: OnApplyTemplate::<Identity, OFFSET>,
                    }
                }
                pub fn matches(iid: &windows_core::GUID) -> bool {
                    iid == &<IFrameworkElementOverrides as windows_core::Interface>::IID
                }
            }
            #[repr(C)]
            pub struct IFrameworkElementOverrides_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                pub MeasureOverride: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    super::super::Foundation::Size,
                    *mut super::super::Foundation::Size,
                )
                    -> windows_core::HRESULT,
                pub ArrangeOverride: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    super::super::Foundation::Size,
                    *mut super::super::Foundation::Size,
                )
                    -> windows_core::HRESULT,
                pub OnApplyTemplate:
                    unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
            }
            windows_core::imp::define_interface!(
                IFrameworkElementStatics,
                IFrameworkElementStatics_Vtbl,
                0x48383032_fbeb_4f8a_aed2_ee21fb27a57b
            );
            impl windows_core::RuntimeType for IFrameworkElementStatics {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElementStatics",
                    );
            }
            #[repr(C)]
            pub struct IFrameworkElementStatics_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IFrameworkElementStatics2,
                IFrameworkElementStatics2_Vtbl,
                0x9695db02_c0d8_4fa2_b100_3fa2df8b9538
            );
            impl windows_core::RuntimeType for IFrameworkElementStatics2 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElementStatics2",
                    );
            }
            #[repr(C)]
            pub struct IFrameworkElementStatics2_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IFrameworkElementStatics4,
                IFrameworkElementStatics4_Vtbl,
                0x9c41b155_c5d8_4663_bff2_d8d54fb5dbb3
            );
            impl windows_core::RuntimeType for IFrameworkElementStatics4 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElementStatics4",
                    );
            }
            #[repr(C)]
            pub struct IFrameworkElementStatics4_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IFrameworkElementStatics5,
                IFrameworkElementStatics5_Vtbl,
                0x525d3941_0b3c_4be6_9978_19a8025c09d8
            );
            impl windows_core::RuntimeType for IFrameworkElementStatics5 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElementStatics5",
                    );
            }
            #[repr(C)]
            pub struct IFrameworkElementStatics5_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IFrameworkElementStatics6,
                IFrameworkElementStatics6_Vtbl,
                0xfcc1529a_69db_4582_a7be_cf6a1cfdacd0
            );
            impl windows_core::RuntimeType for IFrameworkElementStatics6 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IFrameworkElementStatics6",
                    );
            }
            #[repr(C)]
            pub struct IFrameworkElementStatics6_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IRoutedEventArgs,
                IRoutedEventArgs_Vtbl,
                0x5c985ac6_d802_4b38_a223_bf070c43fedf
            );
            impl windows_core::RuntimeType for IRoutedEventArgs {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(b"Windows.UI.Xaml.IRoutedEventArgs");
            }
            #[repr(C)]
            pub struct IRoutedEventArgs_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IRoutedEventArgsFactory,
                IRoutedEventArgsFactory_Vtbl,
                0xb61c4d87_70e5_412e_b520_1a41ee76bbf4
            );
            impl windows_core::RuntimeType for IRoutedEventArgsFactory {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IRoutedEventArgsFactory",
                    );
            }
            #[repr(C)]
            pub struct IRoutedEventArgsFactory_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElement,
                IUIElement_Vtbl,
                0x676d0be9_b65c_41c6_ba40_58cf87f201c1
            );
            impl windows_core::RuntimeType for IUIElement {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(b"Windows.UI.Xaml.IUIElement");
            }
            #[repr(C)]
            pub struct IUIElement_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                pub DesiredSize: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut super::super::Foundation::Size,
                )
                    -> windows_core::HRESULT,
                AllowDrop: usize,
                SetAllowDrop: usize,
                Opacity: usize,
                SetOpacity: usize,
                Clip: usize,
                SetClip: usize,
                RenderTransform: usize,
                SetRenderTransform: usize,
                Projection: usize,
                SetProjection: usize,
                RenderTransformOrigin: usize,
                SetRenderTransformOrigin: usize,
                IsHitTestVisible: usize,
                SetIsHitTestVisible: usize,
                Visibility: usize,
                SetVisibility: usize,
                RenderSize: usize,
                UseLayoutRounding: usize,
                SetUseLayoutRounding: usize,
                Transitions: usize,
                SetTransitions: usize,
                CacheMode: usize,
                SetCacheMode: usize,
                IsTapEnabled: usize,
                SetIsTapEnabled: usize,
                IsDoubleTapEnabled: usize,
                SetIsDoubleTapEnabled: usize,
                IsRightTapEnabled: usize,
                SetIsRightTapEnabled: usize,
                IsHoldingEnabled: usize,
                SetIsHoldingEnabled: usize,
                ManipulationMode: usize,
                SetManipulationMode: usize,
                PointerCaptures: usize,
                KeyUp: usize,
                RemoveKeyUp: usize,
                KeyDown: usize,
                RemoveKeyDown: usize,
                GotFocus: usize,
                RemoveGotFocus: usize,
                LostFocus: usize,
                RemoveLostFocus: usize,
                DragEnter: usize,
                RemoveDragEnter: usize,
                DragLeave: usize,
                RemoveDragLeave: usize,
                DragOver: usize,
                RemoveDragOver: usize,
                Drop: usize,
                RemoveDrop: usize,
                PointerPressed: usize,
                RemovePointerPressed: usize,
                PointerMoved: usize,
                RemovePointerMoved: usize,
                PointerReleased: usize,
                RemovePointerReleased: usize,
                PointerEntered: usize,
                RemovePointerEntered: usize,
                PointerExited: usize,
                RemovePointerExited: usize,
                PointerCaptureLost: usize,
                RemovePointerCaptureLost: usize,
                PointerCanceled: usize,
                RemovePointerCanceled: usize,
                PointerWheelChanged: usize,
                RemovePointerWheelChanged: usize,
                Tapped: usize,
                RemoveTapped: usize,
                DoubleTapped: usize,
                RemoveDoubleTapped: usize,
                Holding: usize,
                RemoveHolding: usize,
                RightTapped: usize,
                RemoveRightTapped: usize,
                ManipulationStarting: usize,
                RemoveManipulationStarting: usize,
                ManipulationInertiaStarting: usize,
                RemoveManipulationInertiaStarting: usize,
                ManipulationStarted: usize,
                RemoveManipulationStarted: usize,
                ManipulationDelta: usize,
                RemoveManipulationDelta: usize,
                ManipulationCompleted: usize,
                RemoveManipulationCompleted: usize,
                pub Measure: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    super::super::Foundation::Size,
                ) -> windows_core::HRESULT,
                pub Arrange: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    super::super::Foundation::Rect,
                ) -> windows_core::HRESULT,
                CapturePointer: usize,
                ReleasePointerCapture: usize,
                ReleasePointerCaptures: usize,
                AddHandler: usize,
                RemoveHandler: usize,
                TransformToVisual: usize,
                pub InvalidateMeasure:
                    unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
            }
            windows_core::imp::define_interface!(
                IUIElement10,
                IUIElement10_Vtbl,
                0xd531c629_ad2c_5f6b_adcf_fb87287d18d7
            );
            impl windows_core::RuntimeType for IUIElement10 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(b"Windows.UI.Xaml.IUIElement10");
            }
            #[repr(C)]
            pub struct IUIElement10_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                ActualOffset: usize,
                ActualSize: usize,
                pub XamlRoot: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut *mut core::ffi::c_void,
                ) -> windows_core::HRESULT,
                pub SetXamlRoot: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut core::ffi::c_void,
                )
                    -> windows_core::HRESULT,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics,
                IUIElementStatics_Vtbl,
                0x58d3573b_f52c_45be_988b_a5869564873c
            );
            impl windows_core::RuntimeType for IUIElementStatics {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics10,
                IUIElementStatics10_Vtbl,
                0x60d25362_4b3e_53da_8b78_38db94ae8f26
            );
            impl windows_core::RuntimeType for IUIElementStatics10 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics10",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics10_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics2,
                IUIElementStatics2_Vtbl,
                0x58d3574b_f53c_45be_989b_a5869564874c
            );
            impl windows_core::RuntimeType for IUIElementStatics2 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics2",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics2_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics3,
                IUIElementStatics3_Vtbl,
                0xd1f87ade_eca1_4561_a32b_64601b4e0597
            );
            impl windows_core::RuntimeType for IUIElementStatics3 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics3",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics3_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics4,
                IUIElementStatics4_Vtbl,
                0x1d157d61_16af_411f_b774_272375a4ac2c
            );
            impl windows_core::RuntimeType for IUIElementStatics4 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics4",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics4_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics5,
                IUIElementStatics5_Vtbl,
                0x59bd7d91_8fa3_4c65_ba1b_40df38556cbb
            );
            impl windows_core::RuntimeType for IUIElementStatics5 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics5",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics5_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics6,
                IUIElementStatics6_Vtbl,
                0x647e03b7_036a_4dea_9540_1dd7fd1266f1
            );
            impl windows_core::RuntimeType for IUIElementStatics6 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics6",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics6_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics7,
                IUIElementStatics7_Vtbl,
                0xda9b4493_a695_4145_ae93_888024396a0f
            );
            impl windows_core::RuntimeType for IUIElementStatics7 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics7",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics7_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics8,
                IUIElementStatics8_Vtbl,
                0x17be3487_4875_4915_b0b1_a4c0f851df3f
            );
            impl windows_core::RuntimeType for IUIElementStatics8 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics8",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics8_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElementStatics9,
                IUIElementStatics9_Vtbl,
                0x71467e77_8ca3_5ed7_95db_d51cdad77f81
            );
            impl windows_core::RuntimeType for IUIElementStatics9 {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(
                        b"Windows.UI.Xaml.IUIElementStatics9",
                    );
            }
            #[repr(C)]
            pub struct IUIElementStatics9_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IXamlRoot,
                IXamlRoot_Vtbl,
                0x34b50756_1696_5b6d_8e9b_c71464ccad5a
            );
            impl windows_core::RuntimeType for IXamlRoot {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
                const NAME: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::from_slice(b"Windows.UI.Xaml.IXamlRoot");
            }
            #[repr(C)]
            pub struct IXamlRoot_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct RoutedEventArgs(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                RoutedEventArgs,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            impl RoutedEventArgs {
                fn IRoutedEventArgsFactory<
                    R,
                    F: FnOnce(&IRoutedEventArgsFactory) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<
                        RoutedEventArgs,
                        IRoutedEventArgsFactory,
                    > = windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
            }
            impl windows_core::RuntimeType for RoutedEventArgs {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IRoutedEventArgs>();
            }
            unsafe impl windows_core::Interface for RoutedEventArgs {
                type Vtable = <IRoutedEventArgs as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IRoutedEventArgs as windows_core::Interface>::IID;
            }
            impl windows_core::RuntimeName for RoutedEventArgs {
                const NAME: &'static str = "Windows.UI.Xaml.RoutedEventArgs";
            }
            unsafe impl Send for RoutedEventArgs {}
            unsafe impl Sync for RoutedEventArgs {}
            windows_core::imp::define_interface!(
                RoutedEventHandler,
                RoutedEventHandler_Vtbl,
                0xa856e674_b0b6_4bc3_bba8_1ba06e40d4b5
            );
            impl windows_core::RuntimeType for RoutedEventHandler {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            impl RoutedEventHandler {
                pub fn new<
                    F: Fn(
                            windows_core::Ref<windows_core::IInspectable>,
                            windows_core::Ref<RoutedEventArgs>,
                        ) -> windows_core::Result<()>
                        + Send
                        + 'static,
                >(
                    invoke: F,
                ) -> Self {
                    let com = windows_core::imp::DelegateBox::<Self, F>::new(
                        &RoutedEventHandlerBox::<F>::VTABLE,
                        invoke,
                    );
                    unsafe { core::mem::transmute(windows_core::imp::box_new(com)) }
                }
                pub fn Invoke<P0, P1>(&self, sender: P0, e: P1) -> windows_core::Result<()>
                where
                    P0: windows_core::Param<windows_core::IInspectable>,
                    P1: windows_core::Param<RoutedEventArgs>,
                {
                    unsafe {
                        (windows_core::Interface::vtable(self).Invoke)(
                            windows_core::Interface::as_raw(self),
                            sender.param().abi(),
                            e.param().abi(),
                        )
                        .ok()
                    }
                }
            }
            #[repr(C)]
            pub struct RoutedEventHandler_Vtbl {
                base__: windows_core::IUnknown_Vtbl,
                Invoke: unsafe extern "system" fn(
                    this: *mut core::ffi::c_void,
                    sender: *mut core::ffi::c_void,
                    e: *mut core::ffi::c_void,
                ) -> windows_core::HRESULT,
            }
            struct RoutedEventHandlerBox<
                F: Fn(
                        windows_core::Ref<windows_core::IInspectable>,
                        windows_core::Ref<RoutedEventArgs>,
                    ) -> windows_core::Result<()>
                    + Send
                    + 'static,
            >(core::marker::PhantomData<(fn() -> F,)>);
            impl<
                F: Fn(
                        windows_core::Ref<windows_core::IInspectable>,
                        windows_core::Ref<RoutedEventArgs>,
                    ) -> windows_core::Result<()>
                    + Send
                    + 'static,
            > RoutedEventHandlerBox<F>
            {
                const VTABLE: RoutedEventHandler_Vtbl = RoutedEventHandler_Vtbl {
                    base__: windows_core::IUnknown_Vtbl {
                        QueryInterface:
                            windows_core::imp::DelegateBox::<RoutedEventHandler, F>::QueryInterface,
                        AddRef: windows_core::imp::DelegateBox::<RoutedEventHandler, F>::AddRef,
                        Release: windows_core::imp::DelegateBox::<RoutedEventHandler, F>::Release,
                    },
                    Invoke: Self::Invoke,
                };
                unsafe extern "system" fn Invoke(
                    this: *mut core::ffi::c_void,
                    sender: *mut core::ffi::c_void,
                    e: *mut core::ffi::c_void,
                ) -> windows_core::HRESULT {
                    unsafe {
                        let this = &mut *(this as *mut *mut core::ffi::c_void
                            as *mut windows_core::imp::DelegateBox<RoutedEventHandler, F>);
                        (this.invoke)(
                            core::mem::transmute_copy(&sender),
                            core::mem::transmute_copy(&e),
                        )
                        .into()
                    }
                }
            }
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct UIElement(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                UIElement,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            windows_core::imp::required_hierarchy!(UIElement, DependencyObject);
            impl UIElement {
                pub fn DesiredSize(&self) -> windows_core::Result<super::super::Foundation::Size> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).DesiredSize)(
                            windows_core::Interface::as_raw(self),
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
                pub fn Measure(
                    &self,
                    availablesize: super::super::Foundation::Size,
                ) -> windows_core::Result<()> {
                    unsafe {
                        (windows_core::Interface::vtable(self).Measure)(
                            windows_core::Interface::as_raw(self),
                            availablesize,
                        )
                        .ok()
                    }
                }
                pub fn Arrange(
                    &self,
                    finalrect: super::super::Foundation::Rect,
                ) -> windows_core::Result<()> {
                    unsafe {
                        (windows_core::Interface::vtable(self).Arrange)(
                            windows_core::Interface::as_raw(self),
                            finalrect,
                        )
                        .ok()
                    }
                }
                pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                    unsafe {
                        (windows_core::Interface::vtable(self).InvalidateMeasure)(
                            windows_core::Interface::as_raw(self),
                        )
                        .ok()
                    }
                }
                pub fn XamlRoot(&self) -> windows_core::Result<XamlRoot> {
                    let this = &windows_core::Interface::cast::<IUIElement10>(self)?;
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(this).XamlRoot)(
                            windows_core::Interface::as_raw(this),
                            &mut result__,
                        )
                        .and_then(|| windows_core::imp::Type::from_abi(result__))
                    }
                }
                pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                where
                    P0: windows_core::Param<XamlRoot>,
                {
                    let this = &windows_core::Interface::cast::<IUIElement10>(self)?;
                    unsafe {
                        (windows_core::Interface::vtable(this).SetXamlRoot)(
                            windows_core::Interface::as_raw(this),
                            value.param().abi(),
                        )
                        .ok()
                    }
                }
                fn IUIElementStatics<
                    R,
                    F: FnOnce(&IUIElementStatics) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics10<
                    R,
                    F: FnOnce(&IUIElementStatics10) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics10> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics2<
                    R,
                    F: FnOnce(&IUIElementStatics2) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics2> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics3<
                    R,
                    F: FnOnce(&IUIElementStatics3) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics3> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics4<
                    R,
                    F: FnOnce(&IUIElementStatics4) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics4> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics5<
                    R,
                    F: FnOnce(&IUIElementStatics5) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics5> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics6<
                    R,
                    F: FnOnce(&IUIElementStatics6) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics6> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics7<
                    R,
                    F: FnOnce(&IUIElementStatics7) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics7> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics8<
                    R,
                    F: FnOnce(&IUIElementStatics8) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics8> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
                fn IUIElementStatics9<
                    R,
                    F: FnOnce(&IUIElementStatics9) -> windows_core::Result<R>,
                >(
                    callback: F,
                ) -> windows_core::Result<R> {
                    static SHARED: windows_core::imp::FactoryCache<UIElement, IUIElementStatics9> =
                        windows_core::imp::FactoryCache::new();
                    SHARED.call(callback)
                }
            }
            impl windows_core::RuntimeType for UIElement {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IUIElement>();
            }
            unsafe impl windows_core::Interface for UIElement {
                type Vtable = <IUIElement as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IUIElement as windows_core::Interface>::IID;
            }
            impl windows_core::RuntimeName for UIElement {
                const NAME: &'static str = "Windows.UI.Xaml.UIElement";
            }
            unsafe impl Send for UIElement {}
            unsafe impl Sync for UIElement {}
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct XamlRoot(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                XamlRoot,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            impl windows_core::RuntimeType for XamlRoot {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IXamlRoot>();
            }
            unsafe impl windows_core::Interface for XamlRoot {
                type Vtable = <IXamlRoot as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IXamlRoot as windows_core::Interface>::IID;
            }
            impl windows_core::RuntimeName for XamlRoot {
                const NAME: &'static str = "Windows.UI.Xaml.XamlRoot";
            }
            unsafe impl Send for XamlRoot {}
            unsafe impl Sync for XamlRoot {}
            pub mod Controls {
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct Border(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    Border,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    Border,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl Border {
                    pub fn new() -> windows_core::Result<Self> {
                        Self::IActivationFactory(|f| f.ActivateInstance::<Self>())
                    }
                    fn IActivationFactory<
                        R,
                        F: FnOnce(&windows_core::imp::IGenericFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            Border,
                            windows_core::imp::IGenericFactory,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    pub fn SetChild<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::UIElement>,
                    {
                        unsafe {
                            (windows_core::Interface::vtable(self).SetChild)(
                                windows_core::Interface::as_raw(self),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn IBorderStatics<R, F: FnOnce(&IBorderStatics) -> windows_core::Result<R>>(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Border, IBorderStatics> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IBorderStatics2<
                        R,
                        F: FnOnce(&IBorderStatics2) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Border, IBorderStatics2> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for Border {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IBorder>();
                }
                unsafe impl windows_core::Interface for Border {
                    type Vtable = <IBorder as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID = <IBorder as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for Border {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.Border";
                }
                unsafe impl Send for Border {}
                unsafe impl Sync for Border {}
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct Button(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    Button,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    Button,
                    Primitives::ButtonBase,
                    ContentControl,
                    Control,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl Button {
                    pub fn Click<F>(
                        &self,
                        handler: F,
                    ) -> windows_core::Result<windows_core::EventRevoker>
                    where
                        F: Fn(
                                windows_core::Ref<windows_core::IInspectable>,
                                windows_core::Ref<super::RoutedEventArgs>,
                            ) + Send
                            + 'static,
                    {
                        let this = &windows_core::Interface::cast::<Primitives::IButtonBase>(self)?;
                        let handler = <super::RoutedEventHandler>::new(move |a0, a1| {
                            handler(a0, a1);
                            Ok(())
                        });
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            let token__ = (windows_core::Interface::vtable(this).Click)(
                                windows_core::Interface::as_raw(this),
                                windows_core::Interface::as_raw(&handler),
                                &mut result__,
                            )
                            .map(|| result__)?;
                            Ok(windows_core::EventRevoker::new(
                                this.clone(),
                                token__,
                                windows_core::Interface::vtable(this).RemoveClick,
                            ))
                        }
                    }
                    pub fn new() -> windows_core::Result<Self> {
                        Self::IButtonFactory(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::ptr::null_mut(),
                                core::ptr::null_mut(),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    pub fn compose<T>(compose: T) -> windows_core::Result<Self>
                    where
                        T: windows_core::Compose,
                    {
                        Self::IButtonFactory(|this| unsafe {
                            let (derived__, base__) = windows_core::Compose::compose(compose);
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(&derived__),
                                base__ as *mut _ as _,
                                &mut result__,
                            )
                            .ok()?;
                            let _ = &derived__;
                            windows_core::imp::Type::from_abi(result__)
                        })
                    }
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn IButtonFactory<R, F: FnOnce(&IButtonFactory) -> windows_core::Result<R>>(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Button, IButtonFactory> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IButtonStaticsWithFlyout<
                        R,
                        F: FnOnce(&IButtonStaticsWithFlyout) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            Button,
                            IButtonStaticsWithFlyout,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for Button {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IButton>();
                }
                unsafe impl windows_core::Interface for Button {
                    type Vtable = <IButton as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID = <IButton as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for Button {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.Button";
                }
                unsafe impl Send for Button {}
                unsafe impl Sync for Button {}
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct ContentControl(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    ContentControl,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    ContentControl,
                    Control,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl ContentControl {
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn IContentControlFactory<
                        R,
                        F: FnOnce(&IContentControlFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            ContentControl,
                            IContentControlFactory,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IContentControlStatics<
                        R,
                        F: FnOnce(&IContentControlStatics) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            ContentControl,
                            IContentControlStatics,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for ContentControl {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IContentControl>();
                }
                unsafe impl windows_core::Interface for ContentControl {
                    type Vtable = <IContentControl as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID =
                        <IContentControl as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for ContentControl {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.ContentControl";
                }
                unsafe impl Send for ContentControl {}
                unsafe impl Sync for ContentControl {}
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct ContentDialog(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    ContentDialog,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    ContentDialog,
                    ContentControl,
                    Control,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl ContentDialog {
                    pub fn ShowAsync(
                        &self,
                    ) -> windows_core::Result<windows_future::IAsyncOperation<ContentDialogResult>>
                    {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).ShowAsync)(
                                windows_core::Interface::as_raw(self),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn new() -> windows_core::Result<Self> {
                        Self::IContentDialogFactory(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::ptr::null_mut(),
                                core::ptr::null_mut(),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    pub fn compose<T>(compose: T) -> windows_core::Result<Self>
                    where
                        T: windows_core::Compose,
                    {
                        Self::IContentDialogFactory(|this| unsafe {
                            let (derived__, base__) = windows_core::Compose::compose(compose);
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(&derived__),
                                base__ as *mut _ as _,
                                &mut result__,
                            )
                            .ok()?;
                            let _ = &derived__;
                            windows_core::imp::Type::from_abi(result__)
                        })
                    }
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn IContentDialogFactory<
                        R,
                        F: FnOnce(&IContentDialogFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            ContentDialog,
                            IContentDialogFactory,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IContentDialogStatics<
                        R,
                        F: FnOnce(&IContentDialogStatics) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            ContentDialog,
                            IContentDialogStatics,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IContentDialogStatics2<
                        R,
                        F: FnOnce(&IContentDialogStatics2) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            ContentDialog,
                            IContentDialogStatics2,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for ContentDialog {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IContentDialog>();
                }
                unsafe impl windows_core::Interface for ContentDialog {
                    type Vtable = <IContentDialog as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID =
                        <IContentDialog as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for ContentDialog {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.ContentDialog";
                }
                unsafe impl Send for ContentDialog {}
                unsafe impl Sync for ContentDialog {}
                #[repr(transparent)]
                #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
                pub struct ContentDialogResult(pub i32);
                impl ContentDialogResult {
                    pub const None: Self = Self(0);
                    pub const Primary: Self = Self(1);
                    pub const Secondary: Self = Self(2);
                }
                impl windows_core::imp::TypeKind for ContentDialogResult {
                    type TypeKind = windows_core::imp::CopyType;
                }
                impl windows_core::RuntimeType for ContentDialogResult {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"enum(Windows.UI.Xaml.Controls.ContentDialogResult;i4)",
                        );
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ContentDialogResult",
                        );
                }
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct Control(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    Control,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    Control,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl Control {
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn IControlFactory<
                        R,
                        F: FnOnce(&IControlFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Control, IControlFactory> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IControlStatics<
                        R,
                        F: FnOnce(&IControlStatics) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Control, IControlStatics> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IControlStatics2<
                        R,
                        F: FnOnce(&IControlStatics2) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Control, IControlStatics2> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IControlStatics3<
                        R,
                        F: FnOnce(&IControlStatics3) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Control, IControlStatics3> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IControlStatics4<
                        R,
                        F: FnOnce(&IControlStatics4) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Control, IControlStatics4> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IControlStatics5<
                        R,
                        F: FnOnce(&IControlStatics5) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Control, IControlStatics5> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IControlStatics7<
                        R,
                        F: FnOnce(&IControlStatics7) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Control, IControlStatics7> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for Control {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IControl>();
                }
                unsafe impl windows_core::Interface for Control {
                    type Vtable = <IControl as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID = <IControl as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for Control {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.Control";
                }
                unsafe impl Send for Control {}
                unsafe impl Sync for Control {}
                windows_core::imp::define_interface!(
                    IBorder,
                    IBorder_Vtbl,
                    0x797c4539_45bd_4633_a044_bfb02ef5170f
                );
                impl windows_core::RuntimeType for IBorder {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IBorder",
                        );
                }
                #[repr(C)]
                pub struct IBorder_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    BorderBrush: usize,
                    SetBorderBrush: usize,
                    BorderThickness: usize,
                    SetBorderThickness: usize,
                    Background: usize,
                    SetBackground: usize,
                    CornerRadius: usize,
                    SetCornerRadius: usize,
                    Padding: usize,
                    SetPadding: usize,
                    Child: usize,
                    pub SetChild: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IBorderStatics,
                    IBorderStatics_Vtbl,
                    0xb81d1639_e911_4fd7_a4c4_b9c7f008b7fc
                );
                impl windows_core::RuntimeType for IBorderStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IBorderStatics",
                        );
                }
                #[repr(C)]
                pub struct IBorderStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IBorderStatics2,
                    IBorderStatics2_Vtbl,
                    0xa26d4476_803f_5040_a0f3_e66db3733166
                );
                impl windows_core::RuntimeType for IBorderStatics2 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IBorderStatics2",
                        );
                }
                #[repr(C)]
                pub struct IBorderStatics2_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IButton,
                    IButton_Vtbl,
                    0x280335ae_5570_46c7_8e0b_602be71229a2
                );
                impl windows_core::RuntimeType for IButton {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IButton",
                        );
                }
                #[repr(C)]
                pub struct IButton_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IButtonFactory,
                    IButtonFactory_Vtbl,
                    0x80a13c19_843a_451c_8cf5_44c701b0e216
                );
                impl windows_core::RuntimeType for IButtonFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IButtonFactory",
                        );
                }
                #[repr(C)]
                pub struct IButtonFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub CreateInstance: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IButtonStaticsWithFlyout,
                    IButtonStaticsWithFlyout_Vtbl,
                    0x90143898_a16c_4759_b2f0_a5f7e625169e
                );
                impl windows_core::RuntimeType for IButtonStaticsWithFlyout {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IButtonStaticsWithFlyout",
                        );
                }
                #[repr(C)]
                pub struct IButtonStaticsWithFlyout_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IContentControl,
                    IContentControl_Vtbl,
                    0xa26dd1dc_cd44_435c_be94_01d6241c231c
                );
                impl windows_core::RuntimeType for IContentControl {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IContentControl",
                        );
                }
                #[repr(C)]
                pub struct IContentControl_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IContentControlFactory,
                    IContentControlFactory_Vtbl,
                    0xab017b19_196e_4ed5_a27f_55c58fb1673f
                );
                impl windows_core::RuntimeType for IContentControlFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IContentControlFactory",
                        );
                }
                #[repr(C)]
                pub struct IContentControlFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IContentControlStatics,
                    IContentControlStatics_Vtbl,
                    0x116982a4_5cf5_4c05_a53f_15e4876c85ec
                );
                impl windows_core::RuntimeType for IContentControlStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IContentControlStatics",
                        );
                }
                #[repr(C)]
                pub struct IContentControlStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IContentDialog,
                    IContentDialog_Vtbl,
                    0x38dc4404_d24e_40d8_9415_349464c1afdc
                );
                impl windows_core::RuntimeType for IContentDialog {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IContentDialog",
                        );
                }
                #[repr(C)]
                pub struct IContentDialog_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    Title: usize,
                    SetTitle: usize,
                    TitleTemplate: usize,
                    SetTitleTemplate: usize,
                    FullSizeDesired: usize,
                    SetFullSizeDesired: usize,
                    PrimaryButtonText: usize,
                    SetPrimaryButtonText: usize,
                    SecondaryButtonText: usize,
                    SetSecondaryButtonText: usize,
                    PrimaryButtonCommand: usize,
                    SetPrimaryButtonCommand: usize,
                    SecondaryButtonCommand: usize,
                    SetSecondaryButtonCommand: usize,
                    PrimaryButtonCommandParameter: usize,
                    SetPrimaryButtonCommandParameter: usize,
                    SecondaryButtonCommandParameter: usize,
                    SetSecondaryButtonCommandParameter: usize,
                    IsPrimaryButtonEnabled: usize,
                    SetIsPrimaryButtonEnabled: usize,
                    IsSecondaryButtonEnabled: usize,
                    SetIsSecondaryButtonEnabled: usize,
                    Closing: usize,
                    RemoveClosing: usize,
                    Closed: usize,
                    RemoveClosed: usize,
                    Opened: usize,
                    RemoveOpened: usize,
                    PrimaryButtonClick: usize,
                    RemovePrimaryButtonClick: usize,
                    SecondaryButtonClick: usize,
                    RemoveSecondaryButtonClick: usize,
                    Hide: usize,
                    pub ShowAsync: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IContentDialogFactory,
                    IContentDialogFactory_Vtbl,
                    0x05557178_9d8e_4315_b37d_680c14012c35
                );
                impl windows_core::RuntimeType for IContentDialogFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IContentDialogFactory",
                        );
                }
                #[repr(C)]
                pub struct IContentDialogFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub CreateInstance: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IContentDialogStatics,
                    IContentDialogStatics_Vtbl,
                    0x23ab47a6_508a_4f33_b786_f2fa96d869af
                );
                impl windows_core::RuntimeType for IContentDialogStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IContentDialogStatics",
                        );
                }
                #[repr(C)]
                pub struct IContentDialogStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IContentDialogStatics2,
                    IContentDialogStatics2_Vtbl,
                    0x329825b2_8fb0_4125_bb07_e79a5a03819f
                );
                impl windows_core::RuntimeType for IContentDialogStatics2 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IContentDialogStatics2",
                        );
                }
                #[repr(C)]
                pub struct IContentDialogStatics2_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControl,
                    IControl_Vtbl,
                    0xa8912263_2951_4f58_a9c5_5a134eaa7f07
                );
                impl windows_core::RuntimeType for IControl {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControl",
                        );
                }
                #[repr(C)]
                pub struct IControl_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControlFactory,
                    IControlFactory_Vtbl,
                    0xb12b1d5a_6419_4e16_b212_a45336b75778
                );
                impl windows_core::RuntimeType for IControlFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControlFactory",
                        );
                }
                #[repr(C)]
                pub struct IControlFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControlStatics,
                    IControlStatics_Vtbl,
                    0x473b305b_877d_4c35_8fca_46a05f96607a
                );
                impl windows_core::RuntimeType for IControlStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControlStatics",
                        );
                }
                #[repr(C)]
                pub struct IControlStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControlStatics2,
                    IControlStatics2_Vtbl,
                    0x32233e36_ab74_4a25_a556_45293135b2c5
                );
                impl windows_core::RuntimeType for IControlStatics2 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControlStatics2",
                        );
                }
                #[repr(C)]
                pub struct IControlStatics2_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControlStatics3,
                    IControlStatics3_Vtbl,
                    0xaad15e61_e4b9_4d72_b653_934149aa5003
                );
                impl windows_core::RuntimeType for IControlStatics3 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControlStatics3",
                        );
                }
                #[repr(C)]
                pub struct IControlStatics3_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControlStatics4,
                    IControlStatics4_Vtbl,
                    0x59fda728_c05a_4ec2_8a4b_06ad69b66e15
                );
                impl windows_core::RuntimeType for IControlStatics4 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControlStatics4",
                        );
                }
                #[repr(C)]
                pub struct IControlStatics4_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControlStatics5,
                    IControlStatics5_Vtbl,
                    0xf635b5a3_ef8e_404f_877b_5580473710a6
                );
                impl windows_core::RuntimeType for IControlStatics5 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControlStatics5",
                        );
                }
                #[repr(C)]
                pub struct IControlStatics5_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IControlStatics7,
                    IControlStatics7_Vtbl,
                    0xaee1ca45_c910_5dab_a266_fdf50c0bedd2
                );
                impl windows_core::RuntimeType for IControlStatics7 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IControlStatics7",
                        );
                }
                #[repr(C)]
                pub struct IControlStatics7_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IPanel,
                    IPanel_Vtbl,
                    0xa50a4bbd_8361_469c_90da_e9a40c7474df
                );
                impl windows_core::RuntimeType for IPanel {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IPanel",
                        );
                }
                #[repr(C)]
                pub struct IPanel_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub Children: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IPanelFactory,
                    IPanelFactory_Vtbl,
                    0xeee68111_c7cc_433f_95cd_d630c34302dd
                );
                impl windows_core::RuntimeType for IPanelFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IPanelFactory",
                        );
                }
                #[repr(C)]
                pub struct IPanelFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub CreateInstance: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IPanelStatics,
                    IPanelStatics_Vtbl,
                    0xf23d6b5d_8330_47a6_a046_25f509b25232
                );
                impl windows_core::RuntimeType for IPanelStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.IPanelStatics",
                        );
                }
                #[repr(C)]
                pub struct IPanelStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBlock,
                    ITextBlock_Vtbl,
                    0xae2d9271_3b4a_45fc_8468_f7949548f4d5
                );
                impl windows_core::RuntimeType for ITextBlock {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBlock",
                        );
                }
                #[repr(C)]
                pub struct ITextBlock_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    FontSize: usize,
                    SetFontSize: usize,
                    FontFamily: usize,
                    SetFontFamily: usize,
                    FontWeight: usize,
                    SetFontWeight: usize,
                    FontStyle: usize,
                    SetFontStyle: usize,
                    FontStretch: usize,
                    SetFontStretch: usize,
                    CharacterSpacing: usize,
                    SetCharacterSpacing: usize,
                    Foreground: usize,
                    SetForeground: usize,
                    TextWrapping: usize,
                    SetTextWrapping: usize,
                    TextTrimming: usize,
                    SetTextTrimming: usize,
                    TextAlignment: usize,
                    SetTextAlignment: usize,
                    Text: usize,
                    pub SetText: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    ITextBlockStatics,
                    ITextBlockStatics_Vtbl,
                    0x193ec042_a847_4552_b4e8_db36655b840a
                );
                impl windows_core::RuntimeType for ITextBlockStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBlockStatics",
                        );
                }
                #[repr(C)]
                pub struct ITextBlockStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBlockStatics2,
                    ITextBlockStatics2_Vtbl,
                    0x88100b1b_ff24_4b93_a0e6_f029c94871f1
                );
                impl windows_core::RuntimeType for ITextBlockStatics2 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBlockStatics2",
                        );
                }
                #[repr(C)]
                pub struct ITextBlockStatics2_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBlockStatics3,
                    ITextBlockStatics3_Vtbl,
                    0x8d16b9eb_20a1_4eab_bbf2_1d6bdcbcd705
                );
                impl windows_core::RuntimeType for ITextBlockStatics3 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBlockStatics3",
                        );
                }
                #[repr(C)]
                pub struct ITextBlockStatics3_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBlockStatics5,
                    ITextBlockStatics5_Vtbl,
                    0x8e4d9c70_0d4e_48df_ae7f_bb7a9af6852e
                );
                impl windows_core::RuntimeType for ITextBlockStatics5 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBlockStatics5",
                        );
                }
                #[repr(C)]
                pub struct ITextBlockStatics5_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBlockStatics6,
                    ITextBlockStatics6_Vtbl,
                    0x3d1013a9_f9a6_43a2_99d3_573b89a83ca3
                );
                impl windows_core::RuntimeType for ITextBlockStatics6 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBlockStatics6",
                        );
                }
                #[repr(C)]
                pub struct ITextBlockStatics6_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBlockStatics7,
                    ITextBlockStatics7_Vtbl,
                    0xcfd57e3b_0256_585d_8b3f_feafb69d3320
                );
                impl windows_core::RuntimeType for ITextBlockStatics7 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBlockStatics7",
                        );
                }
                #[repr(C)]
                pub struct ITextBlockStatics7_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBox,
                    ITextBox_Vtbl,
                    0xe48f5a8b_1dff_4352_a1f4_e516514ec882
                );
                impl windows_core::RuntimeType for ITextBox {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBox",
                        );
                }
                #[repr(C)]
                pub struct ITextBox_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub Text: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    ITextBoxFactory,
                    ITextBoxFactory_Vtbl,
                    0x710e4278_8529_47d3_8d8e_307e34cff081
                );
                impl windows_core::RuntimeType for ITextBoxFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxFactory",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub CreateInstance: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    ITextBoxStatics,
                    ITextBoxStatics_Vtbl,
                    0x7e37f4fb_a4bc_4625_8838_8eb2a9091283
                );
                impl windows_core::RuntimeType for ITextBoxStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxStatics",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBoxStatics2,
                    ITextBoxStatics2_Vtbl,
                    0x7592f37d_4e76_4ee4_8e0f_7d6e1a23326b
                );
                impl windows_core::RuntimeType for ITextBoxStatics2 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxStatics2",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxStatics2_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBoxStatics3,
                    ITextBoxStatics3_Vtbl,
                    0x0e1005c0_10b5_40f6_92c2_ce134b0d3457
                );
                impl windows_core::RuntimeType for ITextBoxStatics3 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxStatics3",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxStatics3_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBoxStatics5,
                    ITextBoxStatics5_Vtbl,
                    0x07d04b45_1b2f_4627_82fd_683f197e5a75
                );
                impl windows_core::RuntimeType for ITextBoxStatics5 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxStatics5",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxStatics5_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBoxStatics6,
                    ITextBoxStatics6_Vtbl,
                    0xdc0d97e7_1cb7_433e_aa4f_9c64c98cdee5
                );
                impl windows_core::RuntimeType for ITextBoxStatics6 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxStatics6",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxStatics6_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBoxStatics7,
                    ITextBoxStatics7_Vtbl,
                    0xcd6c6f47_147e_46f8_a4e8_749c49847a3e
                );
                impl windows_core::RuntimeType for ITextBoxStatics7 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxStatics7",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxStatics7_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    ITextBoxStatics8,
                    ITextBoxStatics8_Vtbl,
                    0x7f93d7c4_7d88_5f4d_8955_a5ad3848bcb6
                );
                impl windows_core::RuntimeType for ITextBoxStatics8 {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Controls.ITextBoxStatics8",
                        );
                }
                #[repr(C)]
                pub struct ITextBoxStatics8_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct Panel(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    Panel,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    Panel,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl Panel {
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn Children(&self) -> windows_core::Result<UIElementCollection> {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).Children)(
                                windows_core::Interface::as_raw(self),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn new() -> windows_core::Result<Self> {
                        Self::IPanelFactory(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::ptr::null_mut(),
                                core::ptr::null_mut(),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    pub fn compose<T>(compose: T) -> windows_core::Result<Self>
                    where
                        T: windows_core::Compose,
                    {
                        Self::IPanelFactory(|this| unsafe {
                            let (derived__, base__) = windows_core::Compose::compose(compose);
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(&derived__),
                                base__ as *mut _ as _,
                                &mut result__,
                            )
                            .ok()?;
                            let _ = &derived__;
                            windows_core::imp::Type::from_abi(result__)
                        })
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn IPanelFactory<R, F: FnOnce(&IPanelFactory) -> windows_core::Result<R>>(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Panel, IPanelFactory> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn IPanelStatics<R, F: FnOnce(&IPanelStatics) -> windows_core::Result<R>>(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<Panel, IPanelStatics> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for Panel {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IPanel>();
                }
                unsafe impl windows_core::Interface for Panel {
                    type Vtable = <IPanel as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID = <IPanel as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for Panel {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.Panel";
                }
                unsafe impl Send for Panel {}
                unsafe impl Sync for Panel {}
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct TextBlock(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    TextBlock,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    TextBlock,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl TextBlock {
                    pub fn new() -> windows_core::Result<Self> {
                        Self::IActivationFactory(|f| f.ActivateInstance::<Self>())
                    }
                    fn IActivationFactory<
                        R,
                        F: FnOnce(&windows_core::imp::IGenericFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            TextBlock,
                            windows_core::imp::IGenericFactory,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn SetText(
                        &self,
                        value: &windows_core::HSTRING,
                    ) -> windows_core::Result<()> {
                        unsafe {
                            (windows_core::Interface::vtable(self).SetText)(
                                windows_core::Interface::as_raw(self),
                                core::mem::transmute_copy(value),
                            )
                            .ok()
                        }
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn ITextBlockStatics<
                        R,
                        F: FnOnce(&ITextBlockStatics) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            TextBlock,
                            ITextBlockStatics,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBlockStatics2<
                        R,
                        F: FnOnce(&ITextBlockStatics2) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            TextBlock,
                            ITextBlockStatics2,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBlockStatics3<
                        R,
                        F: FnOnce(&ITextBlockStatics3) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            TextBlock,
                            ITextBlockStatics3,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBlockStatics5<
                        R,
                        F: FnOnce(&ITextBlockStatics5) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            TextBlock,
                            ITextBlockStatics5,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBlockStatics6<
                        R,
                        F: FnOnce(&ITextBlockStatics6) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            TextBlock,
                            ITextBlockStatics6,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBlockStatics7<
                        R,
                        F: FnOnce(&ITextBlockStatics7) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            TextBlock,
                            ITextBlockStatics7,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for TextBlock {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, ITextBlock>();
                }
                unsafe impl windows_core::Interface for TextBlock {
                    type Vtable = <ITextBlock as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID = <ITextBlock as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for TextBlock {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.TextBlock";
                }
                unsafe impl Send for TextBlock {}
                unsafe impl Sync for TextBlock {}
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct TextBox(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    TextBox,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                windows_core::imp::required_hierarchy!(
                    TextBox,
                    Control,
                    super::FrameworkElement,
                    super::UIElement,
                    super::DependencyObject
                );
                impl TextBox {
                    pub fn FindName(
                        &self,
                        name: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        let this =
                            &windows_core::Interface::cast::<super::IFrameworkElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).FindName)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(name),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn MeasureOverride(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).MeasureOverride)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn ArrangeOverride(
                        &self,
                        finalsize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).ArrangeOverride)(
                                windows_core::Interface::as_raw(this),
                                finalsize,
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::IFrameworkElementOverrides,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn Text(&self) -> windows_core::Result<windows_core::HSTRING> {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).Text)(
                                windows_core::Interface::as_raw(self),
                                &mut result__,
                            )
                            .map(|| core::mem::transmute(result__))
                        }
                    }
                    pub fn new() -> windows_core::Result<Self> {
                        Self::ITextBoxFactory(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::ptr::null_mut(),
                                core::ptr::null_mut(),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    pub fn compose<T>(compose: T) -> windows_core::Result<Self>
                    where
                        T: windows_core::Compose,
                    {
                        Self::ITextBoxFactory(|this| unsafe {
                            let (derived__, base__) = windows_core::Compose::compose(compose);
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(&derived__),
                                base__ as *mut _ as _,
                                &mut result__,
                            )
                            .ok()?;
                            let _ = &derived__;
                            windows_core::imp::Type::from_abi(result__)
                        })
                    }
                    pub fn DesiredSize(
                        &self,
                    ) -> windows_core::Result<super::super::super::Foundation::Size>
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).DesiredSize)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Measure(
                        &self,
                        availablesize: super::super::super::Foundation::Size,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Measure)(
                                windows_core::Interface::as_raw(this),
                                availablesize,
                            )
                            .ok()
                        }
                    }
                    pub fn Arrange(
                        &self,
                        finalrect: super::super::super::Foundation::Rect,
                    ) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Arrange)(
                                windows_core::Interface::as_raw(this),
                                finalrect,
                            )
                            .ok()
                        }
                    }
                    pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<super::IUIElement>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn XamlRoot(&self) -> windows_core::Result<super::XamlRoot> {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).XamlRoot)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::XamlRoot>,
                    {
                        let this = &windows_core::Interface::cast::<super::IUIElement10>(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).SetXamlRoot)(
                                windows_core::Interface::as_raw(this),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    fn ITextBoxFactory<
                        R,
                        F: FnOnce(&ITextBoxFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxFactory> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBoxStatics<
                        R,
                        F: FnOnce(&ITextBoxStatics) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxStatics> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBoxStatics2<
                        R,
                        F: FnOnce(&ITextBoxStatics2) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxStatics2> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBoxStatics3<
                        R,
                        F: FnOnce(&ITextBoxStatics3) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxStatics3> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBoxStatics5<
                        R,
                        F: FnOnce(&ITextBoxStatics5) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxStatics5> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBoxStatics6<
                        R,
                        F: FnOnce(&ITextBoxStatics6) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxStatics6> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBoxStatics7<
                        R,
                        F: FnOnce(&ITextBoxStatics7) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxStatics7> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                    fn ITextBoxStatics8<
                        R,
                        F: FnOnce(&ITextBoxStatics8) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<TextBox, ITextBoxStatics8> =
                            windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for TextBox {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, ITextBox>();
                }
                unsafe impl windows_core::Interface for TextBox {
                    type Vtable = <ITextBox as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID = <ITextBox as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for TextBox {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.TextBox";
                }
                unsafe impl Send for TextBox {}
                unsafe impl Sync for TextBox {}
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct UIElementCollection(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    UIElementCollection,
                    windows_core::IUnknown,
                    windows_core::IInspectable,
                    super::super::super::Foundation::Collections::IVector<super::UIElement>
                );
                impl UIElementCollection {
                    pub fn First(
                        &self,
                    ) -> windows_core::Result<windows_collections::IIterator<super::UIElement>>
                    {
                        let this = &windows_core::Interface::cast::<
                            super::super::super::Foundation::Collections::IIterable<
                                super::UIElement,
                            >,
                        >(self)?;
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).First)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn GetAt(&self, index: u32) -> windows_core::Result<super::UIElement> {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).GetAt)(
                                windows_core::Interface::as_raw(self),
                                index,
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn Size(&self) -> windows_core::Result<u32> {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).Size)(
                                windows_core::Interface::as_raw(self),
                                &mut result__,
                            )
                            .map(|| result__)
                        }
                    }
                    pub fn Append<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::UIElement>,
                    {
                        unsafe {
                            (windows_core::Interface::vtable(self).Append)(
                                windows_core::Interface::as_raw(self),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                }
                impl windows_core::RuntimeType for UIElementCollection {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<
                            Self,
                            super::super::super::Foundation::Collections::IVector<super::UIElement>,
                        >();
                }
                unsafe impl windows_core::Interface for UIElementCollection {
                    type Vtable = <super::super::super::Foundation::Collections::IVector<
                        super::UIElement,
                    > as windows_core::Interface>::Vtable;
                    const IID : windows_core::GUID = < super::super::super::Foundation::Collections::IVector < super::UIElement > as windows_core::Interface >::IID ;
                }
                impl windows_core::RuntimeName for UIElementCollection {
                    const NAME: &'static str = "Windows.UI.Xaml.Controls.UIElementCollection";
                }
                unsafe impl Send for UIElementCollection {}
                unsafe impl Sync for UIElementCollection {}
                impl IntoIterator for UIElementCollection {
                    type Item = super::UIElement;
                    type IntoIter = windows_collections::BufferedIterator<Self::Item>;
                    fn into_iter(self) -> Self::IntoIter {
                        IntoIterator::into_iter(&self)
                    }
                }
                impl IntoIterator for &UIElementCollection {
                    type Item = super::UIElement;
                    type IntoIter = windows_collections::BufferedIterator<Self::Item>;
                    fn into_iter(self) -> Self::IntoIter {
                        windows_collections::BufferedIterator::new(self.First().unwrap())
                    }
                }
                pub mod Primitives {
                    #[repr(transparent)]
                    #[derive(Clone, Debug, Eq, PartialEq)]
                    pub struct ButtonBase(windows_core::IUnknown);
                    windows_core::imp::interface_hierarchy!(
                        ButtonBase,
                        windows_core::IUnknown,
                        windows_core::IInspectable
                    );
                    windows_core::imp::required_hierarchy!(
                        ButtonBase,
                        super::ContentControl,
                        super::Control,
                        super::super::FrameworkElement,
                        super::super::UIElement,
                        super::super::DependencyObject
                    );
                    impl ButtonBase {
                        pub fn Click<F>(
                            &self,
                            handler: F,
                        ) -> windows_core::Result<windows_core::EventRevoker>
                        where
                            F: Fn(
                                    windows_core::Ref<windows_core::IInspectable>,
                                    windows_core::Ref<super::super::RoutedEventArgs>,
                                ) + Send
                                + 'static,
                        {
                            let handler = <super::super::RoutedEventHandler>::new(move |a0, a1| {
                                handler(a0, a1);
                                Ok(())
                            });
                            unsafe {
                                let mut result__ = core::mem::zeroed();
                                let token__ = (windows_core::Interface::vtable(self).Click)(
                                    windows_core::Interface::as_raw(self),
                                    windows_core::Interface::as_raw(&handler),
                                    &mut result__,
                                )
                                .map(|| result__)?;
                                Ok(windows_core::EventRevoker::new(
                                    self.clone(),
                                    token__,
                                    windows_core::Interface::vtable(self).RemoveClick,
                                ))
                            }
                        }
                        pub fn FindName(
                            &self,
                            name: &windows_core::HSTRING,
                        ) -> windows_core::Result<windows_core::IInspectable>
                        {
                            let this = &windows_core::Interface::cast::<
                                super::super::IFrameworkElement,
                            >(self)?;
                            unsafe {
                                let mut result__ = core::mem::zeroed();
                                (windows_core::Interface::vtable(this).FindName)(
                                    windows_core::Interface::as_raw(this),
                                    core::mem::transmute_copy(name),
                                    &mut result__,
                                )
                                .and_then(|| windows_core::imp::Type::from_abi(result__))
                            }
                        }
                        pub fn MeasureOverride(
                            &self,
                            availablesize: super::super::super::super::Foundation::Size,
                        ) -> windows_core::Result<super::super::super::super::Foundation::Size>
                        {
                            let this = &windows_core::Interface::cast::<
                                super::super::IFrameworkElementOverrides,
                            >(self)?;
                            unsafe {
                                let mut result__ = core::mem::zeroed();
                                (windows_core::Interface::vtable(this).MeasureOverride)(
                                    windows_core::Interface::as_raw(this),
                                    availablesize,
                                    &mut result__,
                                )
                                .map(|| result__)
                            }
                        }
                        pub fn ArrangeOverride(
                            &self,
                            finalsize: super::super::super::super::Foundation::Size,
                        ) -> windows_core::Result<super::super::super::super::Foundation::Size>
                        {
                            let this = &windows_core::Interface::cast::<
                                super::super::IFrameworkElementOverrides,
                            >(self)?;
                            unsafe {
                                let mut result__ = core::mem::zeroed();
                                (windows_core::Interface::vtable(this).ArrangeOverride)(
                                    windows_core::Interface::as_raw(this),
                                    finalsize,
                                    &mut result__,
                                )
                                .map(|| result__)
                            }
                        }
                        pub fn OnApplyTemplate(&self) -> windows_core::Result<()> {
                            let this = &windows_core::Interface::cast::<
                                super::super::IFrameworkElementOverrides,
                            >(self)?;
                            unsafe {
                                (windows_core::Interface::vtable(this).OnApplyTemplate)(
                                    windows_core::Interface::as_raw(this),
                                )
                                .ok()
                            }
                        }
                        pub fn DesiredSize(
                            &self,
                        ) -> windows_core::Result<super::super::super::super::Foundation::Size>
                        {
                            let this =
                                &windows_core::Interface::cast::<super::super::IUIElement>(self)?;
                            unsafe {
                                let mut result__ = core::mem::zeroed();
                                (windows_core::Interface::vtable(this).DesiredSize)(
                                    windows_core::Interface::as_raw(this),
                                    &mut result__,
                                )
                                .map(|| result__)
                            }
                        }
                        pub fn Measure(
                            &self,
                            availablesize: super::super::super::super::Foundation::Size,
                        ) -> windows_core::Result<()> {
                            let this =
                                &windows_core::Interface::cast::<super::super::IUIElement>(self)?;
                            unsafe {
                                (windows_core::Interface::vtable(this).Measure)(
                                    windows_core::Interface::as_raw(this),
                                    availablesize,
                                )
                                .ok()
                            }
                        }
                        pub fn Arrange(
                            &self,
                            finalrect: super::super::super::super::Foundation::Rect,
                        ) -> windows_core::Result<()> {
                            let this =
                                &windows_core::Interface::cast::<super::super::IUIElement>(self)?;
                            unsafe {
                                (windows_core::Interface::vtable(this).Arrange)(
                                    windows_core::Interface::as_raw(this),
                                    finalrect,
                                )
                                .ok()
                            }
                        }
                        pub fn InvalidateMeasure(&self) -> windows_core::Result<()> {
                            let this =
                                &windows_core::Interface::cast::<super::super::IUIElement>(self)?;
                            unsafe {
                                (windows_core::Interface::vtable(this).InvalidateMeasure)(
                                    windows_core::Interface::as_raw(this),
                                )
                                .ok()
                            }
                        }
                        pub fn XamlRoot(&self) -> windows_core::Result<super::super::XamlRoot> {
                            let this =
                                &windows_core::Interface::cast::<super::super::IUIElement10>(self)?;
                            unsafe {
                                let mut result__ = core::mem::zeroed();
                                (windows_core::Interface::vtable(this).XamlRoot)(
                                    windows_core::Interface::as_raw(this),
                                    &mut result__,
                                )
                                .and_then(|| windows_core::imp::Type::from_abi(result__))
                            }
                        }
                        pub fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                        where
                            P0: windows_core::Param<super::super::XamlRoot>,
                        {
                            let this =
                                &windows_core::Interface::cast::<super::super::IUIElement10>(self)?;
                            unsafe {
                                (windows_core::Interface::vtable(this).SetXamlRoot)(
                                    windows_core::Interface::as_raw(this),
                                    value.param().abi(),
                                )
                                .ok()
                            }
                        }
                        fn IButtonBaseFactory<
                            R,
                            F: FnOnce(&IButtonBaseFactory) -> windows_core::Result<R>,
                        >(
                            callback: F,
                        ) -> windows_core::Result<R> {
                            static SHARED: windows_core::imp::FactoryCache<
                                ButtonBase,
                                IButtonBaseFactory,
                            > = windows_core::imp::FactoryCache::new();
                            SHARED.call(callback)
                        }
                        fn IButtonBaseStatics<
                            R,
                            F: FnOnce(&IButtonBaseStatics) -> windows_core::Result<R>,
                        >(
                            callback: F,
                        ) -> windows_core::Result<R> {
                            static SHARED: windows_core::imp::FactoryCache<
                                ButtonBase,
                                IButtonBaseStatics,
                            > = windows_core::imp::FactoryCache::new();
                            SHARED.call(callback)
                        }
                    }
                    impl windows_core::RuntimeType for ButtonBase {
                        const SIGNATURE: windows_core::imp::ConstBuffer =
                            windows_core::imp::ConstBuffer::for_class::<Self, IButtonBase>();
                    }
                    unsafe impl windows_core::Interface for ButtonBase {
                        type Vtable = <IButtonBase as windows_core::Interface>::Vtable;
                        const IID: windows_core::GUID =
                            <IButtonBase as windows_core::Interface>::IID;
                    }
                    impl windows_core::RuntimeName for ButtonBase {
                        const NAME: &'static str = "Windows.UI.Xaml.Controls.Primitives.ButtonBase";
                    }
                    unsafe impl Send for ButtonBase {}
                    unsafe impl Sync for ButtonBase {}
                    windows_core::imp::define_interface!(
                        IButtonBase,
                        IButtonBase_Vtbl,
                        0xfa002c1a_494e_46cf_91d4_e14a8d798674
                    );
                    impl windows_core::RuntimeType for IButtonBase {
                        const SIGNATURE: windows_core::imp::ConstBuffer =
                            windows_core::imp::ConstBuffer::for_interface::<Self>();
                        const NAME: windows_core::imp::ConstBuffer =
                            windows_core::imp::ConstBuffer::from_slice(
                                b"Windows.UI.Xaml.Controls.Primitives.IButtonBase",
                            );
                    }
                    #[repr(C)]
                    pub struct IButtonBase_Vtbl {
                        pub base__: windows_core::IInspectable_Vtbl,
                        ClickMode: usize,
                        SetClickMode: usize,
                        IsPointerOver: usize,
                        IsPressed: usize,
                        Command: usize,
                        SetCommand: usize,
                        CommandParameter: usize,
                        SetCommandParameter: usize,
                        pub Click: unsafe extern "system" fn(
                            *mut core::ffi::c_void,
                            *mut core::ffi::c_void,
                            *mut i64,
                        )
                            -> windows_core::HRESULT,
                        pub RemoveClick: unsafe extern "system" fn(
                            *mut core::ffi::c_void,
                            i64,
                        )
                            -> windows_core::HRESULT,
                    }
                    windows_core::imp::define_interface!(
                        IButtonBaseFactory,
                        IButtonBaseFactory_Vtbl,
                        0x389b7c71_5220_42b2_9992_2690c1a6702f
                    );
                    impl windows_core::RuntimeType for IButtonBaseFactory {
                        const SIGNATURE: windows_core::imp::ConstBuffer =
                            windows_core::imp::ConstBuffer::for_interface::<Self>();
                        const NAME: windows_core::imp::ConstBuffer =
                            windows_core::imp::ConstBuffer::from_slice(
                                b"Windows.UI.Xaml.Controls.Primitives.IButtonBaseFactory",
                            );
                    }
                    #[repr(C)]
                    pub struct IButtonBaseFactory_Vtbl {
                        pub base__: windows_core::IInspectable_Vtbl,
                    }
                    windows_core::imp::define_interface!(
                        IButtonBaseStatics,
                        IButtonBaseStatics_Vtbl,
                        0x67ef17e1_fe37_474f_9e97_3b5e0b30f2df
                    );
                    impl windows_core::RuntimeType for IButtonBaseStatics {
                        const SIGNATURE: windows_core::imp::ConstBuffer =
                            windows_core::imp::ConstBuffer::for_interface::<Self>();
                        const NAME: windows_core::imp::ConstBuffer =
                            windows_core::imp::ConstBuffer::from_slice(
                                b"Windows.UI.Xaml.Controls.Primitives.IButtonBaseStatics",
                            );
                    }
                    #[repr(C)]
                    pub struct IButtonBaseStatics_Vtbl {
                        pub base__: windows_core::IInspectable_Vtbl,
                    }
                }
            }
            pub mod Hosting {
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct DesktopWindowXamlSource(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    DesktopWindowXamlSource,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                impl DesktopWindowXamlSource {
                    pub fn Close(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::super::super::Foundation::IClosable,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Close)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn Content(&self) -> windows_core::Result<super::UIElement> {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).Content)(
                                windows_core::Interface::as_raw(self),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub fn SetContent<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::UIElement>,
                    {
                        unsafe {
                            (windows_core::Interface::vtable(self).SetContent)(
                                windows_core::Interface::as_raw(self),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    pub fn new() -> windows_core::Result<Self> {
                        Self::IDesktopWindowXamlSourceFactory(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::ptr::null_mut(),
                                core::ptr::null_mut(),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    pub fn compose<T>(compose: T) -> windows_core::Result<Self>
                    where
                        T: windows_core::Compose,
                    {
                        Self::IDesktopWindowXamlSourceFactory(|this| unsafe {
                            let (derived__, base__) = windows_core::Compose::compose(compose);
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(&derived__),
                                base__ as *mut _ as _,
                                &mut result__,
                            )
                            .ok()?;
                            let _ = &derived__;
                            windows_core::imp::Type::from_abi(result__)
                        })
                    }
                    fn IDesktopWindowXamlSourceFactory<
                        R,
                        F: FnOnce(&IDesktopWindowXamlSourceFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            DesktopWindowXamlSource,
                            IDesktopWindowXamlSourceFactory,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for DesktopWindowXamlSource {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IDesktopWindowXamlSource>(
                        );
                }
                unsafe impl windows_core::Interface for DesktopWindowXamlSource {
                    type Vtable = <IDesktopWindowXamlSource as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID =
                        <IDesktopWindowXamlSource as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for DesktopWindowXamlSource {
                    const NAME: &'static str = "Windows.UI.Xaml.Hosting.DesktopWindowXamlSource";
                }
                unsafe impl Send for DesktopWindowXamlSource {}
                unsafe impl Sync for DesktopWindowXamlSource {}
                windows_core::imp::define_interface!(
                    IDesktopWindowXamlSource,
                    IDesktopWindowXamlSource_Vtbl,
                    0xd585bfe1_00ff_51be_ba1d_a1329956ea0a
                );
                impl windows_core::RuntimeType for IDesktopWindowXamlSource {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Hosting.IDesktopWindowXamlSource",
                        );
                }
                #[repr(C)]
                pub struct IDesktopWindowXamlSource_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub Content: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                    pub SetContent: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IDesktopWindowXamlSourceFactory,
                    IDesktopWindowXamlSourceFactory_Vtbl,
                    0x5cd61dc0_2561_56e1_8e75_6e44173805e3
                );
                impl windows_core::RuntimeType for IDesktopWindowXamlSourceFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Hosting.IDesktopWindowXamlSourceFactory",
                        );
                }
                #[repr(C)]
                pub struct IDesktopWindowXamlSourceFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub CreateInstance: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IWindowsXamlManager,
                    IWindowsXamlManager_Vtbl,
                    0x56096c31_1aa0_5288_8818_6e74a2dcaff5
                );
                impl windows_core::RuntimeType for IWindowsXamlManager {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Hosting.IWindowsXamlManager",
                        );
                }
                #[repr(C)]
                pub struct IWindowsXamlManager_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IWindowsXamlManagerStatics,
                    IWindowsXamlManagerStatics_Vtbl,
                    0x28258a12_7d82_505b_b210_712b04a58882
                );
                impl windows_core::RuntimeType for IWindowsXamlManagerStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Hosting.IWindowsXamlManagerStatics",
                        );
                }
                #[repr(C)]
                pub struct IWindowsXamlManagerStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub InitializeForCurrentThread:
                        unsafe extern "system" fn(
                            *mut core::ffi::c_void,
                            *mut *mut core::ffi::c_void,
                        ) -> windows_core::HRESULT,
                }
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct WindowsXamlManager(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    WindowsXamlManager,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                impl WindowsXamlManager {
                    pub fn Close(&self) -> windows_core::Result<()> {
                        let this = &windows_core::Interface::cast::<
                            super::super::super::Foundation::IClosable,
                        >(self)?;
                        unsafe {
                            (windows_core::Interface::vtable(this).Close)(
                                windows_core::Interface::as_raw(this),
                            )
                            .ok()
                        }
                    }
                    pub fn InitializeForCurrentThread() -> windows_core::Result<Self> {
                        Self::IWindowsXamlManagerStatics(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).InitializeForCurrentThread)(
                                windows_core::Interface::as_raw(this),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    fn IWindowsXamlManagerStatics<
                        R,
                        F: FnOnce(&IWindowsXamlManagerStatics) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            WindowsXamlManager,
                            IWindowsXamlManagerStatics,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for WindowsXamlManager {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IWindowsXamlManager>();
                }
                unsafe impl windows_core::Interface for WindowsXamlManager {
                    type Vtable = <IWindowsXamlManager as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID =
                        <IWindowsXamlManager as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for WindowsXamlManager {
                    const NAME: &'static str = "Windows.UI.Xaml.Hosting.WindowsXamlManager";
                }
                unsafe impl Send for WindowsXamlManager {}
                unsafe impl Sync for WindowsXamlManager {}
            }
            pub mod Markup {
                windows_core::imp::define_interface!(
                    IXamlReader,
                    IXamlReader_Vtbl,
                    0x24374cf1_cceb_48bf_a514_41b0186f84c2
                );
                impl windows_core::RuntimeType for IXamlReader {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Markup.IXamlReader",
                        );
                }
                #[repr(C)]
                pub struct IXamlReader_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                }
                windows_core::imp::define_interface!(
                    IXamlReaderStatics,
                    IXamlReaderStatics_Vtbl,
                    0x9891c6bd_534f_4955_b85a_8a8dc0dca602
                );
                impl windows_core::RuntimeType for IXamlReaderStatics {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                    const NAME: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::from_slice(
                            b"Windows.UI.Xaml.Markup.IXamlReaderStatics",
                        );
                }
                #[repr(C)]
                pub struct IXamlReaderStatics_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub Load: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct XamlReader(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    XamlReader,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                impl XamlReader {
                    pub fn Load(
                        xaml: &windows_core::HSTRING,
                    ) -> windows_core::Result<windows_core::IInspectable> {
                        Self::IXamlReaderStatics(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).Load)(
                                windows_core::Interface::as_raw(this),
                                core::mem::transmute_copy(xaml),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    fn IXamlReaderStatics<
                        R,
                        F: FnOnce(&IXamlReaderStatics) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            XamlReader,
                            IXamlReaderStatics,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for XamlReader {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IXamlReader>();
                }
                unsafe impl windows_core::Interface for XamlReader {
                    type Vtable = <IXamlReader as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID = <IXamlReader as windows_core::Interface>::IID;
                }
                impl windows_core::RuntimeName for XamlReader {
                    const NAME: &'static str = "Windows.UI.Xaml.Markup.XamlReader";
                }
                unsafe impl Send for XamlReader {}
                unsafe impl Sync for XamlReader {}
            }
        }
    }
    pub mod Win32 {
        #[inline]
        pub unsafe fn CoInitializeEx(
            pvreserved: Option<*const core::ffi::c_void>,
            dwcoinit: u32,
        ) -> windows_core::HRESULT {
            windows_core::link!("ole32.dll" "system" fn CoInitializeEx(pvreserved : *const core::ffi::c_void, dwcoinit : u32) -> windows_core::HRESULT);
            unsafe { CoInitializeEx(pvreserved.unwrap_or(core::mem::zeroed()) as _, dwcoinit) }
        }
        #[inline]
        pub unsafe fn CreateWindowExW<P1, P2>(
            dwexstyle: u32,
            lpclassname: P1,
            lpwindowname: P2,
            dwstyle: u32,
            x: i32,
            y: i32,
            nwidth: i32,
            nheight: i32,
            hwndparent: Option<HWND>,
            hmenu: Option<HMENU>,
            hinstance: Option<HINSTANCE>,
            lpparam: Option<*const core::ffi::c_void>,
        ) -> HWND
        where
            P1: windows_core::Param<windows_core::PCWSTR>,
            P2: windows_core::Param<windows_core::PCWSTR>,
        {
            windows_core::link!("user32.dll" "system" fn CreateWindowExW(dwexstyle : u32, lpclassname : windows_core::PCWSTR, lpwindowname : windows_core::PCWSTR, dwstyle : u32, x : i32, y : i32, nwidth : i32, nheight : i32, hwndparent : HWND, hmenu : HMENU, hinstance : HINSTANCE, lpparam : *const core::ffi::c_void) -> HWND);
            unsafe {
                CreateWindowExW(
                    dwexstyle,
                    lpclassname.param().abi(),
                    lpwindowname.param().abi(),
                    dwstyle,
                    x,
                    y,
                    nwidth,
                    nheight,
                    hwndparent.unwrap_or(core::mem::zeroed()) as _,
                    hmenu.unwrap_or(core::mem::zeroed()) as _,
                    hinstance.unwrap_or(core::mem::zeroed()) as _,
                    lpparam.unwrap_or(core::mem::zeroed()) as _,
                )
            }
        }
        #[inline]
        pub unsafe fn DefWindowProcW(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            windows_core::link!("user32.dll" "system" fn DefWindowProcW(hwnd : HWND, msg : u32, wparam : WPARAM, lparam : LPARAM) -> LRESULT);
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        #[inline]
        pub unsafe fn DispatchMessageW(lpmsg: *const MSG) -> LRESULT {
            windows_core::link!("user32.dll" "system" fn DispatchMessageW(lpmsg : *const MSG) -> LRESULT);
            unsafe { DispatchMessageW(lpmsg) }
        }
        #[inline]
        pub unsafe fn GetClientRect(hwnd: HWND, lprect: *mut RECT) -> windows_core::BOOL {
            windows_core::link!("user32.dll" "system" fn GetClientRect(hwnd : HWND, lprect : *mut RECT) -> windows_core::BOOL);
            unsafe { GetClientRect(hwnd, lprect as _) }
        }
        #[inline]
        pub unsafe fn GetMessageW(
            lpmsg: *mut MSG,
            hwnd: Option<HWND>,
            wmsgfiltermin: u32,
            wmsgfiltermax: u32,
        ) -> windows_core::BOOL {
            windows_core::link!("user32.dll" "system" fn GetMessageW(lpmsg : *mut MSG, hwnd : HWND, wmsgfiltermin : u32, wmsgfiltermax : u32) -> windows_core::BOOL);
            unsafe {
                GetMessageW(
                    lpmsg as _,
                    hwnd.unwrap_or(core::mem::zeroed()) as _,
                    wmsgfiltermin,
                    wmsgfiltermax,
                )
            }
        }
        #[inline]
        pub unsafe fn GetModuleHandleW<P0>(lpmodulename: P0) -> HMODULE
        where
            P0: windows_core::Param<windows_core::PCWSTR>,
        {
            windows_core::link!("kernel32.dll" "system" fn GetModuleHandleW(lpmodulename : windows_core::PCWSTR) -> HMODULE);
            unsafe { GetModuleHandleW(lpmodulename.param().abi()) }
        }
        #[inline]
        pub unsafe fn LoadCursorW<P1>(hinstance: Option<HINSTANCE>, lpcursorname: P1) -> HCURSOR
        where
            P1: windows_core::Param<windows_core::PCWSTR>,
        {
            windows_core::link!("user32.dll" "system" fn LoadCursorW(hinstance : HINSTANCE, lpcursorname : windows_core::PCWSTR) -> HCURSOR);
            unsafe {
                LoadCursorW(
                    hinstance.unwrap_or(core::mem::zeroed()) as _,
                    lpcursorname.param().abi(),
                )
            }
        }
        #[inline]
        pub unsafe fn PostQuitMessage(nexitcode: i32) {
            windows_core::link!("user32.dll" "system" fn PostQuitMessage(nexitcode : i32));
            unsafe { PostQuitMessage(nexitcode) }
        }
        #[inline]
        pub unsafe fn RegisterClassExW(param0: *const WNDCLASSEXW) -> ATOM {
            windows_core::link!("user32.dll" "system" fn RegisterClassExW(param0 : *const WNDCLASSEXW) -> ATOM);
            unsafe { RegisterClassExW(param0) }
        }
        #[inline]
        pub unsafe fn SetWindowPos(
            hwnd: HWND,
            hwndinsertafter: Option<HWND>,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            uflags: u32,
        ) -> windows_core::BOOL {
            windows_core::link!("user32.dll" "system" fn SetWindowPos(hwnd : HWND, hwndinsertafter : HWND, x : i32, y : i32, cx : i32, cy : i32, uflags : u32) -> windows_core::BOOL);
            unsafe {
                SetWindowPos(
                    hwnd,
                    hwndinsertafter.unwrap_or(core::mem::zeroed()) as _,
                    x,
                    y,
                    cx,
                    cy,
                    uflags,
                )
            }
        }
        #[inline]
        pub unsafe fn ShowWindow(hwnd: HWND, ncmdshow: i32) -> windows_core::BOOL {
            windows_core::link!("user32.dll" "system" fn ShowWindow(hwnd : HWND, ncmdshow : i32) -> windows_core::BOOL);
            unsafe { ShowWindow(hwnd, ncmdshow) }
        }
        #[inline]
        pub unsafe fn TranslateMessage(lpmsg: *const MSG) -> windows_core::BOOL {
            windows_core::link!("user32.dll" "system" fn TranslateMessage(lpmsg : *const MSG) -> windows_core::BOOL);
            unsafe { TranslateMessage(lpmsg) }
        }
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct ATOM(pub u16);
        pub type COINIT = i32;
        pub const COINIT_APARTMENTTHREADED: COINIT = 2;
        pub const CW_USEDEFAULT: i32 = -2147483648;
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct HBRUSH(pub *mut core::ffi::c_void);
        pub type HCURSOR = HICON;
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct HICON(pub *mut core::ffi::c_void);
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct HINSTANCE(pub *mut core::ffi::c_void);
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct HMENU(pub *mut core::ffi::c_void);
        pub type HMODULE = HINSTANCE;
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct HWND(pub *mut core::ffi::c_void);
        pub const IDC_ARROW: windows_core::PCWSTR = windows_core::PCWSTR(32512 as _);
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct LPARAM(pub isize);
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct LRESULT(pub isize);
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub struct MSG {
            pub hwnd: HWND,
            pub message: u32,
            pub wParam: WPARAM,
            pub lParam: LPARAM,
            pub time: u32,
            pub pt: POINT,
        }
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub struct POINT {
            pub x: i32,
            pub y: i32,
        }
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub struct RECT {
            pub left: i32,
            pub top: i32,
            pub right: i32,
            pub bottom: i32,
        }
        pub const SWP_SHOWWINDOW: i32 = 64;
        pub const SW_SHOW: i32 = 5;
        pub const WM_DESTROY: i32 = 2;
        pub const WM_SIZE: i32 = 5;
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default)]
        pub struct WNDCLASSEXW {
            pub cbSize: u32,
            pub style: u32,
            pub lpfnWndProc: WNDPROC,
            pub cbClsExtra: i32,
            pub cbWndExtra: i32,
            pub hInstance: HINSTANCE,
            pub hIcon: HICON,
            pub hCursor: HCURSOR,
            pub hbrBackground: HBRUSH,
            pub lpszMenuName: windows_core::PCWSTR,
            pub lpszClassName: windows_core::PCWSTR,
            pub hIconSm: HICON,
        }
        pub type WNDPROC = Option<
            unsafe extern "system" fn(
                param0: HWND,
                param1: u32,
                param2: WPARAM,
                param3: LPARAM,
            ) -> LRESULT,
        >;
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub struct WPARAM(pub usize);
        pub const WS_CLIPCHILDREN: i32 = 33554432;
        pub const WS_OVERLAPPEDWINDOW: i32 = 13565952;
    }
}
