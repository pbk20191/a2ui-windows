//! A small flexbox-like panel for Row, Column and wrapping chip lists.
//!
//! WinUI has no panel whose children shrink to fit (Grid `Auto` tracks measure children at
//! infinite size, so wrapping text overflows) or wrap. `FlexPanel` derives from `Panel` by COM
//! composition and overrides measure and arrange:
//!
//! - single line: children get their natural size; when that overflows, shrinkable children
//!   shrink in proportion to their natural size (CSS `flex-shrink: 1`). Weighted children share
//!   the remaining space (`flex-grow`). Leftover space is distributed by `justify`.
//! - wrap: children are placed left to right and start a new line when the line is full.
//!
//! Cross-axis alignment is left to each child's own alignment properties.

use std::sync::{Arc, Mutex};

use windows_core::{Interface, Result, HSTRING};
use crate::backend::xaml::Controls::{Panel, TextBlock};
use crate::backend::xaml::{IFrameworkElementOverrides, IFrameworkElementOverrides_Impl, UIElement};
use crate::backend::bindings::Windows::Foundation::{Rect, Size};
use crate::backend::bindings::Windows::Win32::{IReferenceTrackerExtension, IReferenceTrackerExtension_Impl};

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Item {
    /// Share of the free space (`weight`); `None` keeps the natural size.
    pub weight: Option<f64>,
    /// May shrink below the natural size when the line overflows.
    pub shrink: bool,
}

#[derive(Clone, Default, PartialEq)]
pub struct Flex {
    pub horizontal: bool,
    pub wrap: bool,
    pub justify: String,
    pub spacing: f32,
    /// One entry per child, in `Children` order.
    pub items: Vec<Item>,
}

#[derive(Default)]
struct Shared {
    flex: Flex,
    /// Natural main-axis sizes from the last measure pass, used again by arrange.
    natural: Vec<f32>,
    /// Minimum main-axis sizes (longest word of text children) from the last measure pass.
    min: Vec<f32>,
}

/// Handle used by the view to change the layout parameters.
#[derive(Clone)]
pub struct FlexHandle(Arc<Mutex<Shared>>);

impl FlexHandle {
    /// Sets the parameters; returns true when they changed (the caller then sets the children,
    /// which invalidates the layout, or calls `InvalidateMeasure`).
    pub fn set(&self, flex: Flex) -> bool {
        let mut shared = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if shared.flex == flex {
            return false;
        }
        shared.flex = flex;
        true
    }
}

/// Composes a XAML `Panel`; `IReferenceTrackerExtension` tells XAML its reference count is the
/// real one, without which XAML takes the panel, and so all it holds, as held natively.
#[a2ui_implement::implement(IFrameworkElementOverrides, IReferenceTrackerExtension)]
struct FlexPanel {
    shared: Arc<Mutex<Shared>>,
}

impl IReferenceTrackerExtension_Impl for FlexPanel_Impl {}

pub fn new_panel() -> Result<(Panel, FlexHandle)> {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let panel = Panel::compose(FlexPanel { shared: shared.clone() })?;
    Ok((panel, FlexHandle(shared)))
}

fn main_of(size: Size, horizontal: bool) -> f32 {
    if horizontal { size.Width } else { size.Height }
}

fn cross_of(size: Size, horizontal: bool) -> f32 {
    if horizontal { size.Height } else { size.Width }
}

fn size_of(main: f32, cross: f32, horizontal: bool) -> Size {
    if horizontal { Size { Width: main, Height: cross } } else { Size { Width: cross, Height: main } }
}

/// Main-axis size of each child on a single line of length `available` (may be infinite).
///
/// On overflow, shrinkable children are capped at a common width, widest first, but never below
/// their minimum (`min`, the longest word of a text): `sum(clamp(natural, min, cap))` fits.
fn allocate(flex: &Flex, natural: &[f32], min: &[f32], available: f32) -> Vec<f32> {
    let n = natural.len();
    let stretch_all = flex.justify == "stretch" && !flex.items.iter().any(|i| i.weight.is_some());
    let item = |i: usize| flex.items.get(i).copied().unwrap_or(Item { weight: None, shrink: true });
    let weight = |i: usize| item(i).weight.or(stretch_all.then_some(1.0)).filter(|w| *w > 0.0);
    let mut sizes = natural.to_vec();
    if !available.is_finite() {
        return sizes;
    }
    let gaps = flex.spacing * n.saturating_sub(1) as f32;
    let fixed: f32 = (0..n).filter(|&i| weight(i).is_none()).map(|i| natural[i]).sum();
    let overflow = fixed + gaps - available;
    // Only along a line of text: content does not get shorter by being squeezed vertically.
    if overflow > 0.0 && flex.horizontal {
        let shrinkable: f32 = (0..n).filter(|&i| weight(i).is_none() && item(i).shrink).map(|i| natural[i]).sum();
        if shrinkable > 0.0 {
            let target = shrinkable - overflow;
            let shrinking: Vec<usize> = (0..n).filter(|&i| weight(i).is_none() && item(i).shrink).collect();
            let floor = |i: usize| min.get(i).copied().unwrap_or(0.0).min(natural[i]);
            let fitted = |cap: f32| shrinking.iter().map(|&i| natural[i].min(cap).max(floor(i))).sum::<f32>();
            // fitted() grows with cap; bisect for the largest cap that fits.
            let (mut low, mut high) = (0.0f32, shrinking.iter().map(|&i| natural[i]).fold(0.0, f32::max));
            for _ in 0..24 {
                let mid = (low + high) / 2.0;
                if fitted(mid) <= target { low = mid } else { high = mid }
            }
            let cap = low;
            for i in (0..n).filter(|&i| weight(i).is_none() && item(i).shrink) {
                sizes[i] = natural[i].min(cap).max(floor(i));
            }
        }
    }
    let used: f32 = (0..n).filter(|&i| weight(i).is_none()).map(|i| sizes[i]).sum();
    let free = (available - gaps - used).max(0.0);
    let total: f64 = (0..n).filter_map(weight).sum();
    for (i, size) in sizes.iter_mut().enumerate() {
        if let Some(w) = weight(i) {
            *size = (free as f64 * w / total) as f32;
        }
    }
    sizes
}

/// Splits children into lines of at most `available` main-axis length: (first, end) ranges.
fn lines(natural: &[f32], spacing: f32, available: f32) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut length = 0.0;
    for (i, size) in natural.iter().enumerate() {
        if i > start && length + spacing + size > available {
            lines.push((start, i));
            start = i;
            length = 0.0;
        }
        length += if i > start { spacing + size } else { *size };
    }
    if start < natural.len() {
        lines.push((start, natural.len()));
    }
    lines
}

/// Width of the longest word of a text child: text wraps at spaces, so it should not be made
/// narrower than that (CSS min-content).
fn longest_word(child: &UIElement) -> Option<f32> {
    let text = child.cast::<TextBlock>().ok()?;
    let content = text.Text().ok()?.to_string_lossy();
    let word = content.split_whitespace().max_by_key(|w| w.chars().count())?;
    let probe = TextBlock::new().ok()?;
    if let Ok(style) = text.Style() {
        probe.SetStyle(&style).ok()?;
    }
    probe.SetText(&HSTRING::from(word)).ok()?;
    probe.Measure(Size { Width: f32::INFINITY, Height: f32::INFINITY }).ok()?;
    probe.DesiredSize().ok().map(|s| s.Width.ceil())
}

impl FlexPanel_Impl {
    fn children(&self) -> Result<Vec<UIElement>> {
        let inner = self.base.as_option().as_ref().ok_or_else(|| windows_core::Error::from_hresult(windows_core::HRESULT(0x80004003u32 as i32)))?;
        let children = inner.cast::<Panel>()?.Children()?;
        (0..children.Size()?).map(|i| children.GetAt(i)).collect()
    }

    fn base_overrides(&self) -> Result<IFrameworkElementOverrides> {
        let inner = self.base.as_option().as_ref().ok_or_else(|| windows_core::Error::from_hresult(windows_core::HRESULT(0x80004003u32 as i32)))?;
        inner.cast()
    }
}

impl IFrameworkElementOverrides_Impl for FlexPanel_Impl {
    fn MeasureOverride(&self, available: &Size) -> Result<Size> {
        let children = self.children()?;
        let mut shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let flex = shared.flex.clone();
        let h = flex.horizontal;
        let (avail_main, avail_cross) = (main_of(*available, h), cross_of(*available, h));

        // Natural sizes: unconstrained on the main axis (bounded by the line when wrapping).
        let natural_limit = if flex.wrap { avail_main } else { f32::INFINITY };
        let mut natural = Vec::with_capacity(children.len());
        for child in &children {
            child.Measure(size_of(natural_limit, avail_cross, h))?;
            natural.push(main_of(child.DesiredSize()?, h));
        }

        let desired = if flex.wrap {
            let mut main: f32 = 0.0;
            let mut cross = 0.0;
            for (index, (first, end)) in lines(&natural, flex.spacing, avail_main).into_iter().enumerate() {
                let length: f32 = natural[first..end].iter().sum::<f32>() + flex.spacing * (end - first - 1) as f32;
                let height = children[first..end].iter().filter_map(|c| c.DesiredSize().ok()).map(|s| cross_of(s, h)).fold(0.0, f32::max);
                main = main.max(length);
                cross += height + if index > 0 { flex.spacing } else { 0.0 };
            }
            size_of(main, cross, h)
        } else {
            let overflows = avail_main.is_finite()
                && natural.iter().sum::<f32>() + flex.spacing * children.len().saturating_sub(1) as f32 > avail_main;
            let min: Vec<f32> = if overflows && h {
                children.iter().map(|c| longest_word(c).unwrap_or(0.0)).collect()
            } else {
                Vec::new()
            };
            let sizes = allocate(&flex, &natural, &min, avail_main);
            shared.min = min;
            let mut cross: f32 = 0.0;
            for (i, child) in children.iter().enumerate() {
                if sizes[i] != natural[i] {
                    child.Measure(size_of(sizes[i], avail_cross, h))?;
                }
                cross = cross.max(cross_of(child.DesiredSize()?, h));
            }
            let main: f32 = sizes.iter().sum::<f32>() + flex.spacing * children.len().saturating_sub(1) as f32;
            size_of(if avail_main.is_finite() { main.min(avail_main) } else { main }, cross, h)
        };
        shared.natural = natural;
        Ok(desired)
    }

    fn ArrangeOverride(&self, final_size: &Size) -> Result<Size> {
        let children = self.children()?;
        let shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let flex = &shared.flex;
        let h = flex.horizontal;
        let (final_main, final_cross) = (main_of(*final_size, h), cross_of(*final_size, h));
        let mut natural = shared.natural.clone();
        natural.resize(children.len(), 0.0);
        let place = |child: &UIElement, main: f32, cross: f32, length: f32, thickness: f32| {
            let (x, y) = if h { (main, cross) } else { (cross, main) };
            let size = size_of(length.max(0.0), thickness.max(0.0), h);
            child.Arrange(Rect { X: x, Y: y, Width: size.Width, Height: size.Height })
        };

        if flex.wrap {
            let mut cross = 0.0;
            for (first, end) in lines(&natural, flex.spacing, final_main) {
                let thickness = children[first..end].iter().filter_map(|c| c.DesiredSize().ok()).map(|s| cross_of(s, h)).fold(0.0, f32::max);
                let mut main = 0.0;
                for i in first..end {
                    place(&children[i], main, cross, natural[i].min(final_main), thickness)?;
                    main += natural[i] + flex.spacing;
                }
                cross += thickness + flex.spacing;
            }
            return Ok(*final_size);
        }

        let sizes = allocate(flex, &natural, &shared.min, final_main);
        let n = children.len();
        let used: f32 = sizes.iter().sum::<f32>() + flex.spacing * n.saturating_sub(1) as f32;
        let free = (final_main - used).max(0.0);
        let (lead, extra) = match flex.justify.as_str() {
            "center" => (free / 2.0, 0.0),
            "end" => (free, 0.0),
            "spaceBetween" if n > 1 => (0.0, free / (n - 1) as f32),
            "spaceAround" if n > 0 => (free / n as f32 / 2.0, free / n as f32),
            "spaceEvenly" => (free / (n + 1) as f32, free / (n + 1) as f32),
            _ => (0.0, 0.0),
        };
        let mut main = lead;
        for (i, child) in children.iter().enumerate() {
            place(child, main, 0.0, sizes[i], final_cross)?;
            main += sizes[i] + flex.spacing + extra;
        }
        Ok(*final_size)
    }

    // The base implementation is reached through the inner object's own interface (its
    // non-delegating QueryInterface); casting any other interface would come back here.
    fn OnApplyTemplate(&self) -> Result<()> {
        let base = self.base_overrides()?;
        unsafe { (Interface::vtable(&base).OnApplyTemplate)(Interface::as_raw(&base)).ok() }
    }

    fn GoToElementStateCore(&self, state: &HSTRING, transitions: bool) -> Result<bool> {
        let base = self.base_overrides()?;
        let mut result = false;
        unsafe {
            (Interface::vtable(&base).GoToElementStateCore)(
                Interface::as_raw(&base),
                std::mem::transmute_copy(state),
                transitions,
                &mut result,
            )
            .map(|| result)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flex(justify: &str, items: &[(Option<f64>, bool)]) -> Flex {
        Flex {
            horizontal: true,
            wrap: false,
            justify: justify.into(),
            spacing: 10.0,
            items: items.iter().map(|&(weight, shrink)| Item { weight, shrink }).collect(),
        }
    }

    #[test]
    fn overflow_shrinks_only_shrinkable_children() {
        let f = flex("start", &[(None, false), (None, true)]);
        // 40 + 10 + 200 = 250 on a 150 line: the text gives up the 100 overflow.
        assert_eq!(allocate(&f, &[40.0, 200.0], &[], 150.0), vec![40.0, 100.0]);
    }

    #[test]
    fn overflow_shrinks_the_widest_child_first() {
        let f = flex("start", &[(None, true), (None, true)]);
        assert_eq!(allocate(&f, &[100.0, 300.0], &[], 300.0).iter().map(|v| v.round()).collect::<Vec<_>>(), vec![100.0, 190.0]);
    }

    #[test]
    fn shrinking_stops_at_the_longest_word() {
        let f = flex("start", &[(None, true), (None, true)]);
        let sizes = allocate(&f, &[90.0, 110.0], &[90.0, 50.0], 190.0);
        assert_eq!(sizes.iter().map(|v| v.round()).collect::<Vec<_>>(), vec![90.0, 90.0]);
    }

    #[test]
    fn weights_share_the_free_space() {
        let f = flex("start", &[(Some(1.0), true), (Some(3.0), true), (None, true)]);
        assert_eq!(allocate(&f, &[5.0, 5.0, 20.0], &[], 120.0), vec![20.0, 60.0, 20.0]);
    }

    #[test]
    fn wrap_breaks_full_lines() {
        assert_eq!(lines(&[50.0, 50.0, 50.0], 10.0, 120.0), vec![(0, 2), (2, 3)]);
    }
}
