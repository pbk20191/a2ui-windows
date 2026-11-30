//! Stand-ins for `Microsoft.UI.Xaml.Controls.RecyclePool` and `RecyclingElementFactory`.
//!
//! Windows App SDK documents both, but as experimental: they are not in the stable metadata
//! this crate binds. The code using them goes through the same operations, so that it moves to
//! the real types by changing what it constructs:
//!
//! | here | Windows App SDK |
//! |---|---|
//! | `RecyclingElementFactory::get_element` / `recycle_element` | its `IElementFactory` |
//! | its `select_template_key` | its `SelectTemplateKey` event |
//! | `RecyclePool` (a template per key) | `RecyclePool` with `Templates` |
//!
//! Underneath is a `DataTemplateSelector` (stable), which is itself an element factory: it picks
//! a `DataTemplate` per item, and gives an element back to the template that made it. Each
//! template keeps the elements given back to it, as hidden children of their owner (as
//! `RecyclePool` does), so showing one again raises no `Loaded`/`Unloaded`.
//!
//! The templates and the selector are held for the renderer (`tracker::Tracked`): the elements a
//! template keeps are the renderer's, in XAML's eyes too.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::tracker::{Owner, Tracked};
use crate::backend::bindings::Windows::Win32::{IReferenceTrackerExtension, IReferenceTrackerExtension_Impl};

use windows_core::{IInspectable, Interface, Ref, Result, HSTRING};

use crate::backend::xaml::Controls::{DataTemplateSelector, IDataTemplateSelectorOverrides, IDataTemplateSelectorOverrides_Impl};
use crate::backend::xaml::Markup::XamlReader;
use crate::backend::xaml::{DataTemplate, DependencyObject, ElementFactoryGetArgs, ElementFactoryRecycleArgs, IElementFactory, UIElement};

/// The templates elements are made from and given back to, one per reuse key, all of the same
/// markup (see the module docs).
pub struct RecyclePool {
    template: &'static str,
    templates: RefCell<HashMap<String, Tracked<DataTemplate>>>,
    owner: Option<Arc<Owner>>,
}

impl RecyclePool {
    pub fn new(template: &'static str, owner: Option<Arc<Owner>>) -> Self {
        Self { template, templates: RefCell::new(HashMap::new()), owner }
    }

    /// The template of `key`, made on first use.
    fn template(&self, key: &str) -> Result<DataTemplate> {
        if let Some(template) = self.templates.borrow().get(key) {
            return template.get();
        }
        let template: DataTemplate = XamlReader::Load(&HSTRING::from(self.template))?.cast()?;
        self.templates.borrow_mut().insert(key.to_string(), Tracked::new(self.owner.as_ref(), &template)?);
        Ok(template)
    }
}

/// The template key of an item (`SelectTemplateKey`), from its data.
pub type SelectTemplateKey = Box<dyn Fn(&IInspectable) -> String>;

/// An element factory that hands out elements by template key, reusing the elements given back
/// under the same key (see the module docs).
pub struct RecyclingElementFactory {
    selector: Tracked<IElementFactory>,
}

impl RecyclingElementFactory {
    pub fn new(pool: RecyclePool, select_template_key: SelectTemplateKey, owner: Option<Arc<Owner>>) -> Result<Self> {
        let selector = DataTemplateSelector::compose(KeySelector { pool, select_template_key })?;
        Ok(Self { selector: Tracked::new(owner.as_ref(), &selector.cast()?)? })
    }

    pub fn get_element(&self, args: &ElementFactoryGetArgs) -> Result<UIElement> {
        self.selector.get()?.GetElement(args)
    }

    pub fn recycle_element(&self, args: &ElementFactoryRecycleArgs) -> Result<()> {
        self.selector.get()?.RecycleElement(args)
    }
}

/// Picks an item's template by its key. Composes a XAML `DataTemplateSelector`, with
/// `IReferenceTrackerExtension` (see `FlexPanel`).
#[a2ui_implement::implement(IDataTemplateSelectorOverrides, IReferenceTrackerExtension)]
struct KeySelector {
    pool: RecyclePool,
    select_template_key: SelectTemplateKey,
}

impl IReferenceTrackerExtension_Impl for KeySelector_Impl {}

impl KeySelector_Impl {
    fn select(&self, item: Ref<IInspectable>) -> Result<DataTemplate> {
        let key = item.as_ref().map(|item| (self.select_template_key)(item)).unwrap_or_default();
        self.pool.template(&key)
    }
}

impl IDataTemplateSelectorOverrides_Impl for KeySelector_Impl {
    fn SelectTemplateCore(&self, item: Ref<IInspectable>, _container: Ref<DependencyObject>) -> Result<DataTemplate> {
        self.select(item)
    }

    fn SelectTemplateForItemCore(&self, item: Ref<IInspectable>) -> Result<DataTemplate> {
        self.select(item)
    }
}
