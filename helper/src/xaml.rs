//! Small shortcuts for finding pieces inside a window's layout.

use crate::{log, windows::*};
use windows_core::*;

pub fn kind(element: &impl Interface) -> String {
    element.cast::<IInspectable>().and_then(|e| e.GetRuntimeClassName()).map(|n| n.to_string_lossy()).unwrap_or_default()
}

pub fn name(element: &FrameworkElement) -> String {
    element.Name().unwrap_or_default()
}

pub fn children<T: Interface>(of: &T) -> impl Iterator<Item = FrameworkElement> + use<T> {
    let parent = of.cast::<DependencyObject>().ok();
    let count = parent.as_ref().and_then(|p| VisualTreeHelper::GetChildrenCount(p).ok()).unwrap_or(0);
    (0..count).filter_map(move |i| VisualTreeHelper::GetChild(parent.as_ref()?, i).ok()?.cast().ok())
}

/// The first piece that fits, looking through everything inside. Never looks more than `depth` levels down.
pub fn find(from: &impl Interface, depth: usize, fits: &dyn Fn(&FrameworkElement) -> bool) -> Option<FrameworkElement> {
    if depth == 0 {
        return None;
    }
    children(from).find_map(|child| if fits(&child) { Some(child) } else { find(&child, depth - 1, fits) })
}

pub fn find_named(from: &impl Interface, depth: usize, wanted: &str) -> Option<FrameworkElement> {
    find(from, depth, &|e| name(e) == wanted)
}

/// What was set on this piece itself, and not by a style.
pub fn local(element: &impl Interface, property: &DependencyProperty) -> Option<IInspectable> {
    let value = element.cast::<IDependencyObject>().ok()?.ReadLocalValue(property).ok()?;
    (DependencyProperty::UnsetValue().ok()? != value).then_some(value)
}

pub fn set_local(element: &IDependencyObject, property: &DependencyProperty, value: Option<&IInspectable>) -> Result<()> {
    match value {
        Some(value) => element.SetValue(property, value),
        None => element.ClearValue(property),
    }
}

/// Something of Windows' that we changed, and what it was before.
pub struct Changed {
    element: IDependencyObject,
    property: DependencyProperty,
    before: Option<IInspectable>,
}

impl Changed {
    /// Call this before changing it.
    pub fn new(element: &impl Interface, property: DependencyProperty) -> Result<Self> {
        let element: IDependencyObject = element.cast()?;
        let before = local(&element, &property);
        Ok(Self { element, property, before })
    }

    pub fn undo(self) -> Result<()> {
        set_local(&self.element, &self.property, self.before.as_ref())
    }
}

/// True if Windows doesn't show this piece anywhere anymore.
pub fn is_gone(element: &FrameworkElement) -> bool {
    element.cast::<IFrameworkElement7>().and_then(|e| e.IsLoaded()).is_ok_and(|is_loaded| !is_loaded)
}

/// Where a piece is, seen from another one: left, top, width, height.
pub fn place(of: &FrameworkElement, seen_from: &FrameworkElement) -> Result<[f64; 4]> {
    let at = of.cast::<IUIElement>()?.TransformToVisual(&seen_from.cast::<UIElement>()?)?.TransformPoint(Point { x: 0.0, y: 0.0 })?;
    Ok([at.x as f64, at.y as f64, of.ActualWidth()?, of.ActualHeight()?])
}

pub fn write_down(from: &FrameworkElement, root: &FrameworkElement, depth: usize) {
    let [x, y, w, h] = place(from, root).unwrap_or_default();
    let seen = from.cast::<IUIElement>().and_then(|e| Ok((e.Opacity()?, e.Visibility()?.0))).unwrap_or_default();
    let text = from.cast::<TextBlock>().and_then(|t| Ok(format!(" \"{}\" size {}", t.Text()?, t.FontSize()?))).unwrap_or_default();
    log!("{:indent$}{} #{} at {x:.0},{y:.0} {w:.0}x{h:.0} opacity {:.2}{}{text}", "", kind(from), name(from), seen.0, if seen.1 == 0 { "" } else { " HIDDEN" }, indent = depth * 2);
    if depth < 22 {
        children(from).for_each(|child| write_down(&child, root, depth + 1));
    }
}
