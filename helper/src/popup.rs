//! Gives quick settings, the notification centre and the calendar the same glass. They run in programs of their own,
//! so each of those has its own helper. All of this runs on the pop-up's own thread.

use crate::{glass::color, log, notes::{Look, style}, safely, windows::*, xaml};
use std::cell::RefCell;
use windows_core::*;

/// The panels, by the names Windows gave them.
pub const PANELS: [&str; 4] = ["ControlCenterRegion", "MediaTransportControlsRegion", "NotificationCenterGrid", "CalendarCenterGrid"];

/// A panel with our glass on it.
struct Glassed {
    panel: Weak<FrameworkElement>,
    look: Look,
    glass: Brush,
    /// What Windows had there
    before: Option<IInspectable>,
    watching: i64,
    /// How often Windows put its own background back
    argued: u32,
}

const MOST_ARGUING: u32 = 200;

thread_local! {
    static GLASSED: RefCell<Vec<Glassed>> = const { RefCell::new(Vec::new()) };
}

/// Windows reacts to a new background straight away, and calls `changed`. So the list is never kept open while setting one.
fn with<T>(panel: &FrameworkElement, work: impl FnOnce(&mut Glassed) -> T) -> Option<T> {
    GLASSED.with_borrow_mut(|all| all.iter_mut().find(|g| g.panel.upgrade().as_ref() == Some(panel)).map(work))
}

pub fn draw(panel: &FrameworkElement, look: Look) -> Result<()> {
    let object: IDependencyObject = panel.cast()?;
    let property = Panel::BackgroundProperty()?;
    if look.style == style::NORMAL {
        let ours = GLASSED.with_borrow_mut(|all| {
            let at = all.iter().position(|g| g.panel.upgrade().as_ref() == Some(panel))?;
            Some(all.swap_remove(at))
        });
        let Some(ours) = ours else { return Ok(()) };
        object.cast::<IDependencyObject2>()?.UnregisterPropertyChangedCallback(&property, ours.watching)?;
        return xaml::set_local(&object, &property, ours.before.as_ref());
    }

    let holder: IPanel = panel.cast()?;
    let shown = holder.Background().ok();
    if with(panel, |ours| ours.look == look && shown.is_some_and(|shown| is_same(&shown, &ours.glass))) == Some(true) {
        return Ok(()); // it's still there
    }
    let glass = background(look)?;
    if with(panel, |ours| (ours.look, ours.glass, ours.argued) = (look, glass.clone(), 0)).is_none() {
        let before = xaml::local(&object, &property);
        // Windows gives a panel its background while it opens, which can be after we did.
        let on_change = DependencyPropertyChangedCallback::new(|panel, _| {
            safely("keeping the glass", || changed(&panel.ok()?.cast()?));
        });
        let watching = object.cast::<IDependencyObject2>()?.RegisterPropertyChangedCallback(&property, &on_change)?;
        GLASSED.with_borrow_mut(|all| {
            all.retain(|g| g.panel.upgrade().is_some());
            all.push(Glassed { panel: panel.downgrade()?, look, glass: glass.clone(), before, watching, argued: 0 });
            Ok::<_, Error>(())
        })?;
    }
    holder.SetBackground(&glass)
}

fn is_same(one: &impl Interface, other: &impl Interface) -> bool {
    matches!((one.cast::<IUnknown>(), other.cast::<IUnknown>()), (Ok(one), Ok(other)) if one == other)
}

fn changed(panel: &FrameworkElement) -> Result<()> {
    let now = xaml::local(panel, &Panel::BackgroundProperty()?);
    let glass = with(panel, |ours| {
        if now.as_ref().is_some_and(|now| is_same(now, &ours.glass)) || ours.argued >= MOST_ARGUING {
            return None;
        }
        ours.argued += 1;
        ours.before = now;
        Some(ours.glass.clone())
    });
    let Some(Some(glass)) = glass else { return Ok(()) };
    log!("Windows changed {}, so the glass goes back on", xaml::name(panel));
    panel.cast::<IPanel>()?.SetBackground(&glass)
}

/// There's text on these, so they're never as clear as the taskbar can be.
fn background(look: Look) -> Result<Brush> {
    let strength = (look.color >> 24) as f64 / 255.0;
    let brush = AcrylicBrush::new()?;
    let settings: IAcrylicBrush = brush.cast()?;
    settings.SetBackgroundSource(AcrylicBackgroundSource::HostBackdrop)?;
    // Darker than the taskbar's color, so white text stays easy to read
    let mix = |shift: u32, dark: f64| (((look.color >> shift) & 255) as f64 * strength * 0.8 + dark * (1.0 - strength * 0.8)) as u32;
    let argb = 0xFF000000 | mix(16, 19.0) << 16 | mix(8, 16.0) << 8 | mix(0, 20.0);
    settings.SetTintColor(color(argb, 1.0))?;
    settings.SetTintOpacity(0.45 + strength * 0.35)?;
    settings.cast::<IAcrylicBrush2>()?.SetTintLuminosityOpacity(Some(if look.style == style::CLEAR { 0.35 } else { 0.55 + strength * 0.3 }))?;
    brush.cast::<IXamlCompositionBrushBase>()?.SetFallbackColor(color(argb, 1.0))?;
    brush.cast()
}
