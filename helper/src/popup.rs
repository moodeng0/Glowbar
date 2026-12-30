//! Gives the Start menu, quick settings, the notification centre, the calendar and the box with hidden icons glass of
//! their own. Most of them run in programs of their own, so each of those has its own helper. All of this runs on the
//! pop-up's own thread.

use crate::{glass, log, notes::{Popup, edge, style, which}, safely, shade::{self, Rgb, Shade}, windows::*, xaml};
use std::cell::RefCell;
use windows_collections::IVector;
use windows_core::*;

/// Both halves of the Start menu
const START: &str = "AcrylicBorder";
/// The hidden icons. This one is inside Explorer.
pub const BOX: &str = "OverflowFlyoutBackgroundBorder";

/// The panels in the other programs, by the names Windows gave them.
pub const PANELS: [(&str, i32); 5] = [
    (START, which::START),
    ("ControlCenterRegion", which::QUICK_SETTINGS),
    ("MediaTransportControlsRegion", which::QUICK_SETTINGS),
    ("NotificationCenterGrid", which::NOTIFICATIONS),
    ("CalendarCenterGrid", which::NOTIFICATIONS),
];

/// A panel with our glass on it.
struct Glassed {
    panel: Weak<FrameworkElement>,
    look: Popup,
    is_light: bool,
    glass: Brush,
    before: Before,
    watching: i64,
    /// How often Windows put its own background back
    argued: u32,
}

/// What Windows had there.
struct Before {
    background: Option<IInspectable>,
    line: Option<IInspectable>,
    corner: Option<IInspectable>,
    /// In Start, the panel is behind the rest. What's in front has to get the same corners, or it sticks out.
    around: Option<(Weak<FrameworkElement>, Option<IInspectable>)>,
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

struct Properties {
    background: DependencyProperty,
    line: DependencyProperty,
    corner: DependencyProperty,
}

/// Windows has these separately for every kind of panel.
fn properties(panel: &FrameworkElement) -> Result<Properties> {
    Ok(if panel.cast::<IBorder>().is_ok() {
        Properties { background: Border::BackgroundProperty()?, line: Border::BorderBrushProperty()?, corner: Border::CornerRadiusProperty()? }
    } else {
        Properties { background: Panel::BackgroundProperty()?, line: Grid::BorderBrushProperty()?, corner: Grid::CornerRadiusProperty()? }
    })
}

fn is_wanted(panel: &FrameworkElement, look: &Popup) -> bool {
    let name = xaml::name(panel);
    let bit = PANELS.iter().find(|(panel, _)| *panel == name).map_or(which::HIDDEN_ICONS, |(_, bit)| *bit);
    look.style != style::NORMAL && look.which & bit != 0
}

pub fn draw(panel: &FrameworkElement, look: Popup) -> Result<()> {
    let object: IDependencyObject = panel.cast()?;
    let properties = properties(panel)?;
    if !is_wanted(panel, &look) {
        let ours = GLASSED.with_borrow_mut(|all| {
            let at = all.iter().position(|g| g.panel.upgrade().as_ref() == Some(panel))?;
            Some(all.swap_remove(at))
        });
        let Some(Glassed { before, watching, .. }) = ours else { return Ok(()) };
        object.cast::<IDependencyObject2>()?.UnregisterPropertyChangedCallback(&properties.background, watching)?;
        safely("taking the light off", || put_light(panel, None));
        safely("putting the corners back", || {
            if let Some((around, corner)) = &before.around
                && let Some(around) = around.upgrade()
            {
                xaml::set_local(&around.cast()?, &Grid::CornerRadiusProperty()?, corner.as_ref())?;
            }
            xaml::set_local(&object, &properties.corner, before.corner.as_ref())
        });
        xaml::set_local(&object, &properties.line, before.line.as_ref())?;
        return xaml::set_local(&object, &properties.background, before.background.as_ref());
    }

    // Windows writes in black when it's set to light.
    let is_light = panel.cast::<IFrameworkElement6>().and_then(|p| p.ActualTheme()).is_ok_and(|theme| theme == ElementTheme::Light);
    let shown = object.GetValue(&properties.background).ok();
    if with(panel, |ours| ours.look == look && ours.is_light == is_light && shown.is_some_and(|shown| is_same(&shown, &ours.glass))) == Some(true) {
        return Ok(()); // it's still there
    }
    let shade = shade::shade(&look, is_light);
    let glass = brush(&shade)?;
    if with(panel, |ours| (ours.look, ours.is_light, ours.glass, ours.argued) = (look, is_light, glass.clone(), 0)).is_none() {
        let before = Before {
            background: xaml::local(&object, &properties.background),
            line: xaml::local(&object, &properties.line),
            corner: xaml::local(&object, &properties.corner),
            around: None,
        };
        // Windows gives a panel its background while it opens, which can be after we did.
        let on_change = DependencyPropertyChangedCallback::new(|panel, _| {
            safely("keeping the glass", || changed(&panel.ok()?.cast()?));
        });
        let watching = object.cast::<IDependencyObject2>()?.RegisterPropertyChangedCallback(&properties.background, &on_change)?;
        GLASSED.with_borrow_mut(|all| {
            all.retain(|g| g.panel.upgrade().is_some());
            all.push(Glassed { panel: panel.downgrade()?, look, is_light, glass: glass.clone(), before, watching, argued: 0 });
            Ok::<_, Error>(())
        })?;
    }
    object.SetValue(&properties.background, &glass)?;
    // The rest only makes it nicer, so a pop-up that doesn't want it still gets the glass.
    safely("drawing the line", || {
        let line = match (look.edge, glow(&look, shade::glow_lines(&look)[0].1)?) {
            (_, Some(glow)) => glow,
            (edge::NONE, _) => glass::solid(0)?,
            _ => glass::edge()?,
        };
        object.SetValue(&properties.line, &line)
    });
    safely("rounding the corners", || round(panel, look.corner));
    safely("putting the light on", || put_light(panel, Some(make_light(&look, &shade)?)));
    Ok(())
}

fn round(panel: &FrameworkElement, corner: i32) -> Result<()> {
    let corner = corner.clamp(0, 40) as f64;
    let corner = CornerRadius { top_left: corner, top_right: corner, bottom_right: corner, bottom_left: corner };
    match panel.cast::<Border>() {
        Ok(border) => border.SetCornerRadius(corner)?,
        Err(_) => panel.cast::<IGrid2>()?.SetCornerRadius(corner)?,
    }
    if xaml::name(panel) != START {
        return Ok(());
    }
    let around: Grid = VisualTreeHelper::GetParent(&panel.cast::<DependencyObject>()?)?.cast()?;
    let before = (around.cast::<FrameworkElement>()?.downgrade()?, xaml::local(&around, &Grid::CornerRadiusProperty()?));
    with(panel, |ours| ours.before.around.get_or_insert(before).0.clone());
    around.cast::<IGrid2>()?.SetCornerRadius(corner)
}

fn is_same(one: &impl Interface, other: &impl Interface) -> bool {
    matches!((one.cast::<IUnknown>(), other.cast::<IUnknown>()), (Ok(one), Ok(other)) if one == other)
}

fn changed(panel: &FrameworkElement) -> Result<()> {
    let background = properties(panel)?.background;
    let now = xaml::local(panel, &background);
    let glass = with(panel, |ours| {
        if now.as_ref().is_some_and(|now| is_same(now, &ours.glass)) || ours.argued >= MOST_ARGUING {
            return None;
        }
        ours.argued += 1;
        ours.before.background = now;
        Some(ours.glass.clone())
    });
    let Some(Some(glass)) = glass else { return Ok(()) };
    log!("Windows changed {}, so the glass goes back on", xaml::name(panel));
    panel.cast::<IDependencyObject>()?.SetValue(&background, &glass)
}

fn pack([r, g, b]: Rgb, alpha: f64) -> Color {
    Color { a: (alpha * 255.0) as u8, r: r as u8, g: g as u8, b: b as u8 }
}

fn brush(shade: &Shade) -> Result<Brush> {
    if !shade.blurs {
        return SolidColorBrush::CreateInstanceWithColor(pack(shade.color, shade.alpha))?.cast();
    }
    let color = pack(shade.color, 1.0);
    let brush = AcrylicBrush::new()?;
    let settings: IAcrylicBrush = brush.cast()?;
    settings.SetBackgroundSource(AcrylicBackgroundSource::Backdrop)?;
    settings.SetTintColor(color)?;
    settings.SetTintOpacity(shade.alpha)?;
    settings.cast::<IAcrylicBrush2>()?.SetTintLuminosityOpacity(Some(shade.calm))?;
    // Used when transparency is switched off in Windows
    brush.cast::<IXamlCompositionBrushBase>()?.SetFallbackColor(color)?;
    brush.cast()
}

fn glow(look: &Popup, alpha: f64) -> Result<Option<Brush>> {
    let Some(colors) = shade::glow(look) else { return Ok(None) };
    let stops: Vec<_> = colors.into_iter().map(|(at, color)| (at, pack(color, alpha))).collect();
    glass::gradient(&stops, Point { x: 1.0, y: 1.0 }).map(Some)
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

fn make_light(look: &Popup, shade: &Shade) -> Result<UIElement> {
    let all = Grid::new()?;
    let element: FrameworkElement = all.cast()?;
    element.cast::<IFrameworkElement>()?.SetName(NAME)?;
    all.cast::<IUIElement>()?.SetIsHitTestVisible(false)?;
    // Some panels have rows and columns. This goes behind all of them.
    Grid::SetRowSpan(&element, 99)?;
    Grid::SetColumnSpan(&element, 99)?;

    let layers: IVector<UIElement> = all.cast::<IPanel>()?.Children()?.cast()?;
    // The panel has a line of one pixel, and this is inside it.
    let round = (look.corner.clamp(0, 40) as f64 - 1.0).max(0.0);
    let add = |fill: Option<Brush>, line: Option<(Brush, f64)>| -> Result<()> {
        let layer = Rectangle::new()?;
        layer.SetRadiusX(round)?;
        layer.SetRadiusY(round)?;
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
    let (color, alpha) = shade.layer;
    if alpha > 0.0 {
        add(Some(SolidColorBrush::CreateInstanceWithColor(pack(color, alpha))?.cast()?), None)?;
    }
    if look.style != style::SOLID {
        let white = |alpha| glass::color(0xFFFFFFFF, alpha);
        add(Some(glass::gradient(&[(0.0, white(0.09)), (0.4, white(0.02)), (1.0, white(0.0))], Point { x: 0.25, y: 1.0 })?), None)?;
    }
    for (width, alpha) in shade::glow_lines(look).into_iter().skip(1).filter(|(_, alpha)| *alpha > 0.0) {
        if let Some(glow) = glow(look, alpha)? {
            add(None, Some((glow, width)))?;
        }
    }
    element.cast()
}
