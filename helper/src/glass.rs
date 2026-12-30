//! The glass itself.

use crate::{notes::{Look, side, style}, windows::*};
use std::time::{Duration, Instant};
use windows_collections::IVector;
use windows_core::*;

pub fn color(argb: u32, alpha: f64) -> Color {
    Color { a: ((argb >> 24) as f64 * alpha) as u8, r: (argb >> 16) as u8, g: (argb >> 8) as u8, b: argb as u8 }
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

/// A thin light edge, brighter at the top, like light on real glass.
pub fn edge() -> Result<Brush> {
    let light = |alpha| color(0xFFFFFFFF, alpha);
    gradient(&[(0.0, light(0.42)), (0.5, light(0.12)), (1.0, light(0.20))], Point { x: 0.0, y: 1.0 })
}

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
        let grid = Grid::new()?;
        let layers: IVector<UIElement> = grid.cast::<IPanel>()?.Children()?.cast()?;
        let add = |brush: Brush, edge: Option<Brush>| -> Result<()> {
            let layer = Rectangle::new()?;
            layer.SetRadiusX(self.look.corner as f64)?;
            layer.SetRadiusY(self.look.corner as f64)?;
            let shape: IShape = layer.cast()?;
            shape.SetFill(&brush)?;
            if let Some(edge) = edge {
                shape.SetStroke(&edge)?;
                shape.SetStrokeThickness(1.0)?;
            }
            layers.Append(&layer.cast::<UIElement>()?)
        };
        if self.look.style == style::BLUR {
            add(blur()?, None)?;
        }
        add(solid(self.look.color)?, if self.look.light { Some(edge()?) } else { None })?;
        Ok(grid)
    }
}

/// The part of the gap that fits inside the taskbar. The rest moves the whole bar away from the side of the screen.
pub fn inside(look: Look) -> f64 {
    (look.gap as f64).min(4.0)
}
