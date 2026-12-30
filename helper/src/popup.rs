//! Gives the Start menu, quick settings, the notification centre, the calendar and the box with hidden icons the same
//! glass. Most of them run in programs of their own, so each of those has its own helper. All of this runs on the
//! pop-up's own thread.

use crate::{glass::{self, color}, log, notes::{Look, option}, safely, windows::*, xaml};
use std::cell::RefCell;
use windows_collections::IVector;
use windows_core::*;

/// The panels, by the names Windows gave them. The first is both halves of the Start menu.
pub const PANELS: [&str; 5] =
    ["AcrylicBorder", "ControlCenterRegion", "MediaTransportControlsRegion", "NotificationCenterGrid", "CalendarCenterGrid"];
/// The hidden icons. This one is inside Explorer.
pub const BOX: &str = "OverflowFlyoutBackgroundBorder";

/// A panel with our glass on it.
struct Glassed {
    panel: Weak<FrameworkElement>,
    look: Look,
    is_light: bool,
    glass: Brush,
    /// What Windows had there
    before: Option<IInspectable>,
    /// The same for the line around it
    line_before: Option<IInspectable>,
    watching: i64,
    /// How often Windows put its own background back
    argued: u32,
}

const MOST_ARGUING: u32 = 200;
const NAME: &str = "GlowbarGlass";

thread_local! {
    static GLASSED: RefCell<Vec<Glassed>> = const { RefCell::new(Vec::new()) };
}

/// Windows reacts to a new background straight away, and calls `changed`. So the list is never kept open while setting one.
fn with<T>(panel: &FrameworkElement, work: impl FnOnce(&mut Glassed) -> T) -> Option<T> {
    GLASSED.with_borrow_mut(|all| all.iter_mut().find(|g| g.panel.upgrade().as_ref() == Some(panel)).map(work))
}

/// The background of a panel, and the line around it. Windows has these separately for every kind of panel.
fn properties(panel: &FrameworkElement) -> Result<(DependencyProperty, DependencyProperty)> {
    if panel.cast::<IBorder>().is_ok() {
        return Ok((Border::BackgroundProperty()?, Border::BorderBrushProperty()?));
    }
    Ok((Panel::BackgroundProperty()?, Grid::BorderBrushProperty()?))
}

pub fn draw(panel: &FrameworkElement, look: Look) -> Result<()> {
    let object: IDependencyObject = panel.cast()?;
    let (background, line) = properties(panel)?;
    if look.options & option::GLASS_POPUPS == 0 {
        let ours = GLASSED.with_borrow_mut(|all| {
            let at = all.iter().position(|g| g.panel.upgrade().as_ref() == Some(panel))?;
            Some(all.swap_remove(at))
        });
        let Some(ours) = ours else { return Ok(()) };
        object.cast::<IDependencyObject2>()?.UnregisterPropertyChangedCallback(&background, ours.watching)?;
        safely("taking the light off", || put_light(panel, None));
        xaml::set_local(&object, &line, ours.line_before.as_ref())?;
        return xaml::set_local(&object, &background, ours.before.as_ref());
    }

    // Windows writes in black when it's set to light.
    let is_light = panel.cast::<IFrameworkElement6>().and_then(|p| p.ActualTheme()).is_ok_and(|theme| theme == ElementTheme::Light);
    let shown = object.GetValue(&background).ok();
    if with(panel, |ours| ours.look == look && ours.is_light == is_light && shown.is_some_and(|shown| is_same(&shown, &ours.glass))) == Some(true) {
        return Ok(()); // it's still there
    }
    let glass = blur(look, is_light)?;
    if with(panel, |ours| (ours.look, ours.is_light, ours.glass, ours.argued) = (look, is_light, glass.clone(), 0)).is_none() {
        let before = xaml::local(&object, &background);
        let line_before = xaml::local(&object, &line);
        // Windows gives a panel its background while it opens, which can be after we did.
        let on_change = DependencyPropertyChangedCallback::new(|panel, _| {
            safely("keeping the glass", || changed(&panel.ok()?.cast()?));
        });
        let watching = object.cast::<IDependencyObject2>()?.RegisterPropertyChangedCallback(&background, &on_change)?;
        GLASSED.with_borrow_mut(|all| {
            all.retain(|g| g.panel.upgrade().is_some());
            all.push(Glassed { panel: panel.downgrade()?, look, is_light, glass: glass.clone(), before, line_before, watching, argued: 0 });
            Ok::<_, Error>(())
        })?;
    }
    object.SetValue(&background, &glass)?;
    // The rest only makes it nicer, so a pop-up that doesn't want it still gets the glass.
    safely("drawing the line", || object.SetValue(&line, &if glows(look) { glow(0.95)? } else { glass::edge()? }));
    safely("putting the light on", || put_light(panel, Some(make_light(look, is_light)?)));
    Ok(())
}

fn is_same(one: &impl Interface, other: &impl Interface) -> bool {
    matches!((one.cast::<IUnknown>(), other.cast::<IUnknown>()), (Ok(one), Ok(other)) if one == other)
}

fn changed(panel: &FrameworkElement) -> Result<()> {
    let (background, _) = properties(panel)?;
    let now = xaml::local(panel, &background);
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
    panel.cast::<IDependencyObject>()?.SetValue(&background, &glass)
}

fn glows(look: Look) -> bool {
    look.options & option::GLOWING_EDGE != 0
}

fn strength(look: Look) -> f64 {
    look.popup_tint.clamp(0, 100) as f64 / 100.0
}

/// Your color as red, green and blue. A strong one gets a bit closer to the usual background, so you can still read the
/// words on it.
fn tint(look: Look, usual: [f64; 3]) -> [f64; 3] {
    let yours = [16, 8, 0].map(|shift| ((look.color >> shift) & 255) as f64);
    let brightness = |[r, g, b]: [f64; 3]| (r * 0.21 + g * 0.72 + b * 0.07) / 255.0;
    let too_close = (brightness(yours) - brightness(usual)).abs() * strength(look) * 0.6;
    mix(yours, usual, too_close)
}

fn mix(one: [f64; 3], other: [f64; 3], amount: f64) -> [f64; 3] {
    std::array::from_fn(|i| one[i] + (other[i] - one[i]) * amount)
}

fn pack([r, g, b]: [f64; 3], alpha: f64) -> Color {
    Color { a: (alpha * 255.0) as u8, r: r as u8, g: g as u8, b: b as u8 }
}

const DARK: [f64; 3] = [14.0, 16.0, 22.0];
const LIGHT: [f64; 3] = [243.0, 244.0, 247.0];

fn usual(is_light: bool) -> [f64; 3] {
    if is_light { LIGHT } else { DARK }
}

/// Blurs what's behind the pop-up, and makes that darker (or lighter) so the words stay easy to read.
fn blur(look: Look, is_light: bool) -> Result<Brush> {
    let (strength, cover) = (strength(look), look.popup_cover.clamp(0, 100) as f64 / 100.0);
    let color = pack(mix(usual(is_light), tint(look, usual(is_light)), strength * 0.6), 1.0);
    let brush = AcrylicBrush::new()?;
    let settings: IAcrylicBrush = brush.cast()?;
    settings.SetBackgroundSource(AcrylicBackgroundSource::Backdrop)?;
    settings.SetTintColor(color)?;
    settings.SetTintOpacity(0.1 + cover * 0.4 + strength * 0.4)?;
    settings.cast::<IAcrylicBrush2>()?.SetTintLuminosityOpacity(Some(0.1 + cover * 0.85))?;
    // Used when transparency is switched off in Windows
    brush.cast::<IXamlCompositionBrushBase>()?.SetFallbackColor(color)?;
    brush.cast()
}

/// Glowbar's own colors, from one corner to the other
fn glow(alpha: f64) -> Result<Brush> {
    let stop = |rgb: u32| color(0xFF000000 | rgb, alpha);
    glass::gradient(&[(0.0, stop(0xD4F542)), (0.45, stop(0x1FD49A)), (1.0, stop(0x0B8FEA))], Point { x: 1.0, y: 1.0 })
}

/// Your color, the shine at the top and the glow along the edges, behind everything else on the panel.
fn put_light(panel: &FrameworkElement, light: Option<UIElement>) -> Result<()> {
    if let Ok(border) = panel.cast::<IBorder>() {
        // There's only room for one thing in these. Leave it alone if that's something of Windows'.
        let there = border.Child().ok();
        if there.is_none_or(|e| e.cast().is_ok_and(|e| xaml::name(&e) == NAME)) {
            border.SetChild(light.as_ref())?;
        }
        return Ok(());
    }
    let children: IVector<UIElement> = panel.cast::<IPanel>()?.Children()?.cast()?;
    for i in (0..children.Size()?).rev() {
        if xaml::name(&children.GetAt(i)?.cast()?) == NAME {
            children.RemoveAt(i)?;
        }
    }
    match light {
        Some(light) => children.InsertAt(0, &light),
        None => Ok(()),
    }
}

fn make_light(look: Look, is_light: bool) -> Result<UIElement> {
    let all = Grid::new()?;
    let element: FrameworkElement = all.cast()?;
    element.cast::<IFrameworkElement>()?.SetName(NAME)?;
    all.cast::<IUIElement>()?.SetIsHitTestVisible(false)?;
    // Some panels have rows and columns. This goes behind all of them.
    Grid::SetRowSpan(&element, 99)?;
    Grid::SetColumnSpan(&element, 99)?;

    let layers: IVector<UIElement> = all.cast::<IPanel>()?.Children()?.cast()?;
    let add = |fill: Option<Brush>, line: Option<(Brush, f64)>| -> Result<()> {
        let layer = Rectangle::new()?;
        layer.SetRadiusX(ROUND)?;
        layer.SetRadiusY(ROUND)?;
        let shape: IShape = layer.cast()?;
        if let Some(fill) = fill {
            shape.SetFill(&fill)?;
        }
        if let Some((line, width)) = line {
            shape.SetStroke(&line)?;
            shape.SetStrokeThickness(width)?;
        }
        layers.Append(&layer.cast::<UIElement>()?)
    };
    if strength(look) > 0.0 {
        let color = pack(tint(look, usual(is_light)), strength(look) * 0.4);
        add(Some(SolidColorBrush::CreateInstanceWithColor(color)?.cast()?), None)?;
    }
    let white = |alpha| color(0xFFFFFFFF, alpha);
    add(Some(glass::gradient(&[(0.0, white(0.09)), (0.4, white(0.02)), (1.0, white(0.0))], Point { x: 0.25, y: 1.0 })?), None)?;
    if glows(look) {
        // A few lines on top of each other fade out towards the middle.
        for (width, alpha) in [(2.0, 0.34), (4.0, 0.16), (7.0, 0.09), (11.0, 0.05)] {
            add(None, Some((glow(alpha)?, width)))?;
        }
    }
    element.cast()
}

/// How round Windows' own pop-ups are, inside their line
const ROUND: f64 = 7.0;
