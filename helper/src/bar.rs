//! Everything Glowbar changes on one taskbar. All of this runs on the taskbar's own thread.
//! Windows' own pieces stay where they are, only out of sight, so they can always come back.

use crate::{clock::Clock, glass::{self, Glass, Span}, log, notes::{Look, option, side, style}, safely, windows::*, xaml::{self, Changed}};
use std::{cell::RefCell, mem::ManuallyDrop};
use windows_core::*;

struct Bar {
    frame: FrameworkElement,
    /// What Windows' background is in
    holder: Panel,
    fill: FrameworkElement,
    /// The thin line along the top
    line: Option<FrameworkElement>,
    /// What all the icons are in, and the corner too
    icons: Option<FrameworkElement>,
    look: Look,
    glass: Option<Glass>,
    clock: Option<Clock>,
    /// Windows' background, while it's hidden
    background: Vec<Changed>,
    /// The parts of the corner that are hidden for now
    hidden: Vec<Changed>,
    /// Tells us when anything on the taskbar moves
    layout: Option<EventRevoker>,
}

thread_local! {
    /// Windows takes its own pieces apart before this thread ends, so then there's nothing left to give back.
    static BARS: RefCell<ManuallyDrop<Vec<Bar>>> = const { RefCell::new(ManuallyDrop::new(Vec::new())) };
    static SLIDING: RefCell<ManuallyDrop<Option<EventRevoker>>> = const { RefCell::new(ManuallyDrop::new(None)) };
}

pub fn draw(frame: &FrameworkElement, look: Look) -> Result<()> {
    if cfg!(feature = "dev") && look.options & 1024 != 0 {
        xaml::write_down(frame, frame, 0);
    }
    BARS.with(|bars| {
        let mut bars = bars.borrow_mut();
        // A screen you unplugged takes its taskbar with it, so let go of that one.
        for i in (0..bars.len()).rev() {
            if bars[i].frame != *frame && xaml::is_gone(&bars[i].frame) {
                let mut old = bars.swap_remove(i);
                safely("clearing the taskbar of a screen that's gone", || old.undo());
                log!("a taskbar is gone");
            }
        }
        let at = bars.iter().position(|bar| bar.frame == *frame);
        // Windows sometimes makes a new background. Then it's a new taskbar to us.
        let at = match at {
            Some(at) if !bars[at].is_whole() => {
                let mut old = bars.swap_remove(at);
                safely("clearing an old taskbar", || old.undo());
                None
            }
            other => other,
        };
        if look.is_normal() {
            return match at {
                Some(at) => bars.swap_remove(at).undo(),
                None => Ok(()),
            };
        }
        let at = match at {
            Some(at) => at,
            None => {
                bars.push(Bar::new(frame)?);
                bars.len() - 1
            }
        };
        bars[at].draw(look)
    })
}

/// Runs whenever anything on the taskbar moved.
fn moved() {
    let slides = BARS.with(|bars| {
        let Ok(mut bars) = bars.try_borrow_mut() else { return false };
        let mut slides = false;
        for bar in bars.iter_mut() {
            slides |= safely("following the icons", || bar.follow()).unwrap_or(false);
        }
        slides
    });
    if slides {
        SLIDING.with(|sliding| {
            let Ok(mut sliding) = sliding.try_borrow_mut() else { return };
            if sliding.is_none() {
                **sliding = CompositionTarget::Rendering(|_, _| slide()).ok();
            }
        });
    }
}

/// Runs for every frame Windows draws, but only while glass is sliding.
fn slide() {
    let more = BARS.with(|bars| {
        let Ok(mut bars) = bars.try_borrow_mut() else { return true };
        let mut more = false;
        for glass in bars.iter_mut().filter_map(|bar| bar.glass.as_mut()) {
            more |= safely("sliding", || glass.slide()).unwrap_or(false);
        }
        more
    });
    if !more {
        let done = SLIDING.with(|sliding| sliding.try_borrow_mut().ok().and_then(|mut s| s.take()));
        drop(done);
    }
}

impl Bar {
    fn new(frame: &FrameworkElement) -> Result<Self> {
        let missing = || Error::empty();
        let fill = xaml::find_named(frame, 5, "BackgroundFill").ok_or_else(missing)?;
        let holder: Panel = VisualTreeHelper::GetParent(&fill)?.cast()?;
        Ok(Self {
            line: xaml::children(&holder).find(|e| xaml::name(e) == "BackgroundStroke"),
            icons: xaml::find_named(frame, 3, "TaskbarFrameRepeater"),
            frame: frame.clone(),
            holder,
            fill,
            look: Look::default(),
            glass: None,
            clock: None,
            background: Vec::new(),
            hidden: Vec::new(),
            layout: None,
        })
    }

    fn is_whole(&self) -> bool {
        // Walking up from the background has to end at this taskbar.
        let mut up: Option<DependencyObject> = self.fill.cast().ok();
        for _ in 0..6 {
            up = up.and_then(|e| VisualTreeHelper::GetParent(&e).ok());
            if up.as_ref().and_then(|e| e.cast::<FrameworkElement>().ok()).is_some_and(|e| e == self.frame) {
                return true;
            }
        }
        false
    }

    fn draw(&mut self, look: Look) -> Result<()> {
        let before = std::mem::replace(&mut self.look, look);
        if self.layout.is_none() {
            self.layout = Some(self.frame.cast::<IFrameworkElement>()?.LayoutUpdated(|_, _| moved())?);
        }

        if look.style == style::NORMAL {
            self.undo_glass()?;
        } else {
            if self.glass.is_none() {
                self.glass = Some(Glass::new(&self.holder, look)?);
            }
            self.shift()?;
            if self.background.is_empty() {
                for part in [Some(&self.fill), self.line.as_ref()].into_iter().flatten() {
                    self.background.push(Changed::new(part, UIElement::OpacityProperty()?)?);
                    part.cast::<IUIElement>()?.SetOpacity(0.0)?;
                }
            }
        }

        let corner = |l: &Look| (l.clock, l.options, l.side);
        if corner(&before) != corner(&look) {
            safely("the corner", || self.draw_corner());
        }
        self.follow().map(|_| ())
    }

    /// A bigger gap than fits inside the taskbar moves everything away from the side of the screen.
    fn shift(&self) -> Result<()> {
        let away = self.look.gap as f64 - glass::inside(self.look);
        if away <= 0.0 {
            return self.frame.cast::<IDependencyObject>()?.ClearValue(&UIElement::RenderTransformProperty()?);
        }
        let shift = TranslateTransform::new()?;
        match self.look.side {
            side::LEFT => shift.SetX(away)?,
            side::RIGHT => shift.SetX(-away)?,
            side::TOP => shift.SetY(away)?,
            _ => shift.SetY(-away)?,
        }
        self.frame.cast::<IUIElement>()?.SetRenderTransform(&shift.cast::<Transform>()?)
    }

    fn corner(&self) -> Option<FrameworkElement> {
        xaml::children(self.icons.as_ref()?).find_map(|child| {
            let is_corner = xaml::kind(&child) == "Taskbar.TaskbarExtensionElement" || cfg!(feature = "dev") && xaml::name(&child) == "GlowbarCorner";
            if is_corner { xaml::find_named(&child, 4, "SystemTrayFrameGrid") } else { None }
        })
    }

    fn draw_corner(&mut self) -> Result<()> {
        self.undo_corner();
        let wants_clock = self.look.clock != 0 || self.look.options & (option::SECONDS | option::NO_DATE | option::GLOW) != 0;
        let hides = [(option::HIDE_ARROW, "NotifyIconStack"), (option::HIDE_LANGUAGE, "NonActivatableStack")];
        let hides: Vec<_> = hides.iter().filter(|(bit, _)| self.look.options & bit != 0).collect();
        if !wants_clock && hides.is_empty() {
            return Ok(());
        }
        let corner = self.corner().ok_or_else(Error::empty)?;
        for (_, name) in hides {
            if let Some(part) = xaml::children(&corner).find(|e| xaml::name(e) == *name) {
                self.hidden.push(Changed::new(&part, UIElement::VisibilityProperty()?)?);
                part.cast::<IUIElement>()?.SetVisibility(Visibility::Collapsed)?;
            }
        }
        if wants_clock {
            self.clock = Some(Clock::new(&corner, self.look)?);
        }
        Ok(())
    }

    /// Keeps the glass under the icons, and puts our clock back if Windows rebuilt the corner.
    fn follow(&mut self) -> Result<bool> {
        if self.clock.as_ref().is_some_and(|clock| !clock.is_there()) {
            log!("the corner was rebuilt");
            safely("the corner", || self.draw_corner());
        }
        let spans = self.spans()?;
        match &mut self.glass {
            Some(glass) => glass.arrange(&spans, self.look),
            None => Ok(false),
        }
    }

    /// Where the pieces of glass belong.
    fn spans(&self) -> Result<Vec<Span>> {
        let is_upright = self.look.side == side::LEFT || self.look.side == side::RIGHT;
        let holder: FrameworkElement = self.holder.cast()?;
        let length = if is_upright { holder.ActualHeight()? } else { holder.ActualWidth()? };
        let gap = self.look.gap as f64;
        let (first, last) = (gap, (length - gap).max(gap));
        let whole = vec![(first, last)];
        let (true, Some(icons)) = (self.look.split, &self.icons) else { return Ok(whole) };

        // Every button, and the corner. Windows parks the ones it isn't using far outside the taskbar.
        let mut parts: Vec<Span> = xaml::children(icons)
            .filter_map(|part| {
                if part.cast::<IUIElement>().ok()?.Visibility().ok()? != Visibility::Visible {
                    return None;
                }
                let [x, y, w, h] = xaml::place(&part, &holder).ok()?;
                let (at, size) = if is_upright { (y, h) } else { (x, w) };
                (size > 1.0 && at > -100.0 && at < length).then_some((at, at + size))
            })
            .collect();
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));

        /// Room between the last icon and the end of its glass
        const ROOM: f64 = 6.0;
        /// Pieces closer together than this become one
        const APART: f64 = 28.0;
        let mut spans: Vec<Span> = Vec::new();
        for (from, to) in parts {
            match spans.last_mut() {
                Some(before) if from - before.1 < APART => before.1 = before.1.max(to),
                _ => spans.push((from, to)),
            }
        }
        for span in &mut spans {
            *span = ((span.0 - ROOM).max(first), (span.1 + ROOM).min(last));
        }
        Ok(if spans.is_empty() { whole } else { spans })
    }

    fn undo_glass(&mut self) -> Result<()> {
        let Some(glass) = self.glass.take() else { return Ok(()) };
        for part in self.background.drain(..) {
            safely("the normal background", || part.undo());
        }
        self.frame.cast::<IDependencyObject>()?.ClearValue(&UIElement::RenderTransformProperty()?)?;
        glass.remove(&self.holder)
    }

    fn undo_corner(&mut self) {
        if let Some(clock) = self.clock.take() {
            safely("the normal clock", || clock.remove());
        }
        for hidden in self.hidden.drain(..) {
            safely("showing the corner", || hidden.undo());
        }
    }

    fn undo(&mut self) -> Result<()> {
        self.layout = None;
        self.undo_corner();
        self.undo_glass()
    }
}
