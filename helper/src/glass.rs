//! The glass itself.

use crate::{notes::{Look, edge, side, style}, shade::{self, Rgb}, windows::*};
use std::time::{Duration, Instant};
use windows_collections::IVector;
use windows_core::*;

pub fn color(argb: u32, alpha: f64) -> Color {
    Color { a: ((argb >> 24) as f64 * alpha) as u8, r: (argb >> 16) as u8, g: (argb >> 8) as u8, b: argb as u8 }
}

pub fn pack([r, g, b]: Rgb, alpha: f64) -> Color {
    Color { a: (alpha * 255.0) as u8, r: r as u8, g: g as u8, b: b as u8 }
}

pub fn solid(argb: u32) -> Result<Brush> {
    SolidColorBrush::CreateInstanceWithColor(color(argb, 1.0))?.cast()
}

/// Blurs what's behind it, without adding any color.
fn blur() -> Result<Brush> {
    let blur = AcrylicBrush::new()?;
    let settings: IAcrylicBrush = blur.cast()?;
    // "Backdrop" blurs what's behind the taskbar and, unlike "HostBackdrop", keeps working when another window is in front.
    settings.SetBackgroundSource(AcrylicBackgroundSource::Backdrop)?;
    settings.SetTintColor(color(0xFF000000, 1.0))?;
    settings.SetTintOpacity(0.0)?;
    settings.cast::<IAcrylicBrush2>()?.SetTintLuminosityOpacity(Some(0.0))?;
    // Used when transparency is switched off in Windows
    blur.cast::<IXamlCompositionBrushBase>()?.SetFallbackColor(color(0xFF202020, 1.0))?;
    blur.cast()
}

pub fn gradient(stops: &[(f64, Color)], end: Point) -> Result<Brush> {
    let brush = LinearGradientBrush::new()?;
    brush.SetStartPoint(Point { x: 0.0, y: 0.0 })?;
    brush.SetEndPoint(end)?;
    let list = brush.cast::<IGradientBrush>()?.GradientStops()?;
    for &(offset, color) in stops {
        let stop = GradientStop::new()?;
        stop.SetOffset(offset)?;
        stop.SetColor(color)?;
        list.cast::<IVector<GradientStop>>()?.Append(&stop)?;
    }
    brush.cast()
}

/// White light that isn't the same strength everywhere.
pub fn white(stops: &[(f64, f64)], end: Point) -> Result<Brush> {
    let stops: Vec<_> = stops.iter().map(|&(at, alpha)| (at, color(0xFFFFFFFF, alpha))).collect();
    gradient(&stops, end)
}

/// A thin light edge.
pub fn edge() -> Result<Brush> {
    white(&shade::LINE, DOWN)
}

/// The colors from `shade::glow`.
pub fn glowing(colors: &[(f64, Rgb)], alpha: f64, end: Point) -> Result<Brush> {
    let stops: Vec<_> = colors.iter().map(|&(at, color)| (at, pack(color, alpha))).collect();
    gradient(&stops, end)
}

const DOWN: Point = Point { x: 0.0, y: 1.0 };
const ACROSS: Point = Point { x: 1.0, y: 0.0 };

/// From one end of a piece of glass to the other, along the taskbar.
pub type Span = (f64, f64);

/// One piece of glass. It slides when it has to be somewhere else, like Windows' own icons do.
struct Piece {
    grid: Grid,
    before: Span,
    now: Span,
    after: Span,
    started: Option<Instant>,
}

/// All the glass on one taskbar.
pub struct Glass {
    all: Grid,
    pieces: Vec<Piece>,
    look: Look,
}

const NAME: &str = "GlowbarGlass";
const SLIDE: Duration = Duration::from_millis(220);

impl Glass {
    /// Puts an empty layer behind everything else in `holder`.
    pub fn new(holder: &Panel, look: Look) -> Result<Self> {
        let all = Grid::new()?;
        all.cast::<IFrameworkElement>()?.SetName(NAME)?;
        all.cast::<IUIElement>()?.SetIsHitTestVisible(false)?;
        let children: IVector<UIElement> = holder.Children()?.cast()?;
        // An older helper may have left one.
        for i in (0..children.Size()?).rev() {
            if children.GetAt(i)?.cast::<IFrameworkElement>()?.Name()? == NAME {
                children.RemoveAt(i)?;
            }
        }
        children.InsertAt(0, &all.cast::<UIElement>()?)?;
        Ok(Self { all, pieces: Vec::new(), look })
    }

    pub fn remove(self, holder: &Panel) -> Result<()> {
        let children: IVector<UIElement> = holder.Children()?.cast()?;
        let mut at = 0;
        if children.IndexOf(&self.all.cast::<UIElement>()?, &mut at)? {
            children.RemoveAt(at)?;
        }
        Ok(())
    }

    fn is_upright(&self) -> bool {
        self.look.side == side::LEFT || self.look.side == side::RIGHT
    }

    /// Moves the pieces to new places. Returns true if something has to slide there.
    pub fn arrange(&mut self, spans: &[Span], look: Look) -> Result<bool> {
        if spans.len() != self.pieces.len() || look != self.look {
            self.look = look;
            let children: IVector<UIElement> = self.all.cast::<IPanel>()?.Children()?.cast()?;
            children.Clear()?;
            self.pieces.clear();
            for &span in spans {
                let grid = self.make_piece()?;
                self.put(&grid, span)?;
                children.Append(&grid.cast::<UIElement>()?)?;
                self.pieces.push(Piece { grid, before: span, now: span, after: span, started: None });
            }
            return Ok(false);
        }
        let mut slides = false;
        for (piece, &span) in self.pieces.iter_mut().zip(spans) {
            let differs = |a: f64, b: f64| (a - b).abs() > 0.5;
            if differs(piece.after.0, span.0) || differs(piece.after.1, span.1) {
                piece.before = piece.now;
                piece.after = span;
                piece.started = Some(Instant::now());
            }
            slides |= piece.started.is_some();
        }
        Ok(slides)
    }

    /// The next step of a slide. Returns true if there's more to come.
    pub fn slide(&mut self) -> Result<bool> {
        let mut more = false;
        for i in 0..self.pieces.len() {
            let piece = &mut self.pieces[i];
            let Some(started) = piece.started else { continue };
            let time = (started.elapsed().as_secs_f64() / SLIDE.as_secs_f64()).min(1.0);
            let part = 1.0 - (1.0 - time).powi(3);
            let mix = |a: f64, b: f64| a + (b - a) * part;
            piece.now = (mix(piece.before.0, piece.after.0), mix(piece.before.1, piece.after.1));
            if time >= 1.0 {
                piece.started = None;
            }
            more |= time < 1.0;
            let (grid, now) = (piece.grid.clone(), piece.now);
            self.put(&grid, now)?;
        }
        Ok(more)
    }

    fn put(&self, grid: &Grid, (from, to): Span) -> Result<()> {
        // The icons need 40 of the taskbar's 48 pixels, so there's never more room than this above and below the glass.
        let inside = inside(self.look);
        let piece: IFrameworkElement = grid.cast()?;
        if self.is_upright() {
            piece.SetVerticalAlignment(VerticalAlignment::Top)?;
            piece.SetMargin(Thickness { left: inside, top: from, right: inside, bottom: 0.0 })?;
            piece.SetHeight((to - from).max(0.0))
        } else {
            piece.SetHorizontalAlignment(HorizontalAlignment::Left)?;
            piece.SetMargin(Thickness { left: from, top: inside, right: 0.0, bottom: inside })?;
            piece.SetWidth((to - from).max(0.0))
        }
    }

    /// The color is a separate layer. The blur's own tint keeps the brightness of what's behind it,
    /// so on a dark desktop you'd hardly see it.
    fn make_piece(&self) -> Result<Grid> {
        let look = self.look;
        let grid = Grid::new()?;
        let layers: IVector<UIElement> = grid.cast::<IPanel>()?.Children()?.cast()?;
        let add = |layer: Rectangle| layers.Append(&layer.cast::<UIElement>()?);
        let fill = |brush: Brush| {
            let layer = rounded(look.corner as f64)?;
            layer.cast::<IShape>()?.SetFill(&brush)?;
            add(layer)
        };
        if look.style == style::BLUR {
            fill(blur()?)?;
        }
        fill(solid(look.color)?)?;
        if look.edge == edge::NONE {
            return Ok(grid);
        }
        let (along, over) = if self.is_upright() { (DOWN, ACROSS) } else { (ACROSS, DOWN) };
        if look.style != style::SOLID {
            fill(white(&shade::SHINE, over)?)?;
        }

        // A taskbar as wide as the screen only has an edge on the side of the desktop.
        let is_whole = look.gap == 0;
        let line = |brush: Brush, width: f64, out: f64| {
            let layer = if is_whole { self.strip(width)? } else { rounded(look.corner as f64 + out)? };
            let shape: IShape = layer.cast()?;
            if is_whole {
                shape.SetFill(&brush)?;
            } else {
                shape.SetStroke(&brush)?;
                shape.SetStrokeThickness(width)?;
                layer.cast::<IFrameworkElement>()?.SetMargin(Thickness { left: -out, top: -out, right: -out, bottom: -out })?;
            }
            add(layer)
        };
        let Some(colors) = shade::glow(look.edge, look.color) else {
            return line(if is_whole { solid_white(shade::LONG_LINE)? } else { edge()? }, 1.0, 0.0).map(|_| grid);
        };
        for (width, alpha) in shade::glow_lines(look.glow, shade::ON_TASKBAR).into_iter().filter(|(_, alpha)| *alpha > 0.0) {
            line(glowing(&colors, alpha, along)?, width, 0.0)?;
        }
        if !is_whole {
            for (out, alpha) in shade::light_around(look.glow, inside(look)) {
                line(glowing(&colors, alpha, along)?, 1.0, out)?;
            }
        }
        Ok(grid)
    }

    /// Lies along the side of the desktop.
    fn strip(&self, width: f64) -> Result<Rectangle> {
        let layer = Rectangle::new()?;
        let element: IFrameworkElement = layer.cast()?;
        if self.is_upright() {
            element.SetWidth(width)?;
            element.SetHorizontalAlignment(if self.look.side == side::LEFT { HorizontalAlignment::Right } else { HorizontalAlignment::Left })?;
        } else {
            element.SetHeight(width)?;
            element.SetVerticalAlignment(if self.look.side == side::TOP { VerticalAlignment::Bottom } else { VerticalAlignment::Top })?;
        }
        Ok(layer)
    }
}

fn rounded(corner: f64) -> Result<Rectangle> {
    let layer = Rectangle::new()?;
    layer.SetRadiusX(corner)?;
    layer.SetRadiusY(corner)?;
    Ok(layer)
}

fn solid_white(alpha: f64) -> Result<Brush> {
    SolidColorBrush::CreateInstanceWithColor(color(0xFFFFFFFF, alpha))?.cast()
}

/// The part of the gap that fits inside the taskbar. The rest moves the whole bar away from the side of the screen.
pub fn inside(look: Look) -> f64 {
    (look.gap as f64).min(4.0)
}
