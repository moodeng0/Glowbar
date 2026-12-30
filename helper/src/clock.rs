//! Our own clock, drawn inside Windows' clock button. The button itself stays, so a click still opens the calendar.

use crate::{glass, notes::{Look, clock, option, side}, safely, windows::*, xaml};
use windows_collections::IVector;
use windows_core::*;

const SEMIBOLD: u16 = 600;
const BOLD: u16 = 700;

/// The gradient from Glowbar's logo.
const GLOW: [(f64, u32); 3] = [(0.0, 0xFFD4F542), (0.5, 0xFF1FD49A), (1.0, 0xFF27A5FF)];

pub struct Clock {
    /// What both clocks are in
    holder: Panel,
    /// Windows' own clock
    windows: FrameworkElement,
    ours: StackPanel,
    shown: Vec<(TextBlock, Shows)>,
    watch: Option<(IDependencyObject2, i64)>,
    ticking: Option<(DispatcherTimer, EventRevoker)>,
}

/// What one line of text shows.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Time { seconds: bool, marker: bool },
    Hours,
    Minutes,
    Seconds,
    Date(&'static str),
}

impl Clock {
    pub fn new(corner: &FrameworkElement, look: Look) -> Result<Self> {
        let windows = xaml::find_named(corner, 16, "DateTimeStackPanel").ok_or_else(Error::empty)?;
        let holder: Panel = VisualTreeHelper::GetParent(&windows)?.cast()?;
        let time = xaml::find_named(&windows, 2, "TimeInnerTextBlock").ok_or_else(Error::empty)?;

        let mut clock = Self { holder, windows, ours: StackPanel::new()?, shown: Vec::new(), watch: None, ticking: None };
        clock.fill(look, &time.cast()?)?;
        clock.refresh();

        let ours: FrameworkElement = clock.ours.cast()?;
        ours.SetName("GlowbarClock")?;
        ours.SetVerticalAlignment(VerticalAlignment::Center)?;
        ours.SetHorizontalAlignment(HorizontalAlignment::Center)?;
        clock.holder.Children()?.cast::<IVector<UIElement>>()?.Append(&ours.cast::<UIElement>()?)?;
        clock.windows.cast::<IUIElement>()?.SetVisibility(Visibility::Collapsed)?;

        // Windows changes its own text at the right moment, also after sleep or a new time zone. That's our sign too.
        let texts: Vec<_> = clock.shown.iter().map(|(text, shows)| (text.clone(), *shows)).collect();
        let update = move || texts.iter().for_each(|(text, shows)| show(text, *shows));
        let seconds = look.options & option::SECONDS != 0;
        let watched: IDependencyObject2 = time.cast()?;
        let changed = update.clone();
        let token = watched.RegisterPropertyChangedCallback(&TextBlock::TextProperty()?, &DependencyPropertyChangedCallback::new(move |_, _| changed()))?;
        clock.watch = Some((watched, token));

        if seconds {
            let timer = DispatcherTimer::new()?;
            timer.SetInterval(until_next_second())?;
            let again = timer.clone();
            let tick = timer.Tick(move |_, _| {
                update();
                safely("the next second", || again.SetInterval(until_next_second()));
            })?;
            timer.Start()?;
            clock.ticking = Some((timer, tick));
        }
        Ok(clock)
    }

    fn fill(&mut self, look: Look, windows_text: &TextBlock) -> Result<()> {
        let has = |bit| look.options & bit != 0;
        let (seconds, date, glow) = (has(option::SECONDS), !has(option::NO_DATE), has(option::GLOW));
        let is_upright = look.side == side::LEFT || look.side == side::RIGHT;
        let normal = windows_text.Foreground()?;
        let bright = if glow {
            glass::gradient(&GLOW.map(|(at, argb)| (at, glass::color(argb, 1.0))), Point { x: 1.0, y: 0.35 })?
        } else {
            normal.clone()
        };
        let mut add = |to: &StackPanel, shows: Shows, size: f64, weight: u16, is_time: bool| -> Result<TextBlock> {
            let text = TextBlock::new()?;
            text.SetFontSize(size)?;
            text.SetFontWeight(FontWeight { weight })?;
            text.SetForeground(if is_time { &bright } else { &normal })?;
            text.cast::<IUIElement>()?.SetOpacity(if is_time { 1.0 } else { 0.82 })?;
            text.cast::<IFrameworkElement>()?.SetVerticalAlignment(VerticalAlignment::Center)?;
            to.cast::<IPanel>()?.Children()?.cast::<IVector<UIElement>>()?.Append(&text.cast::<UIElement>()?)?;
            self.shown.push((text.clone(), shows));
            Ok(text)
        };
        let ours = self.ours.clone();
        let margin = |left, right| Thickness { left, top: 0.0, right, bottom: 0.0 };
        let frame: IFrameworkElement = ours.cast()?;
        frame.SetMargin(margin(4.0, 4.0))?;
        let time = Shows::Time { seconds, marker: true };

        match look.clock {
            // Hours above minutes on a taskbar at the side, because it's too narrow for both
            clock::BIG if is_upright => {
                for shows in [Shows::Hours, Shows::Minutes] {
                    add(&ours, shows, 20.0, SEMIBOLD, true)?.SetTextAlignment(TextAlignment::Center)?;
                }
                if seconds {
                    add(&ours, Shows::Seconds, 13.0, SEMIBOLD, true)?.SetTextAlignment(TextAlignment::Center)?;
                }
                if date {
                    add(&ours, Shows::Date("ddd d"), 10.5, SEMIBOLD, false)?.SetTextAlignment(TextAlignment::Center)?;
                }
                frame.SetMargin(margin(0.0, 0.0))
            }
            clock::BIG => {
                ours.SetOrientation(Orientation::Horizontal)?;
                ours.cast::<IStackPanel4>()?.SetSpacing(9.0)?;
                add(&ours, Shows::Time { seconds, marker: false }, 24.0, SEMIBOLD, true)?;
                if date {
                    let lines = StackPanel::new()?;
                    lines.cast::<IFrameworkElement>()?.SetVerticalAlignment(VerticalAlignment::Center)?;
                    ours.cast::<IPanel>()?.Children()?.cast::<IVector<UIElement>>()?.Append(&lines.cast::<UIElement>()?)?;
                    add(&lines, Shows::Date("dddd"), 11.0, SEMIBOLD, false)?;
                    add(&lines, Shows::Date("d MMM"), 11.0, SEMIBOLD, false)?;
                }
                Ok(())
            }
            clock::ONE_LINE if !is_upright => {
                ours.SetOrientation(Orientation::Horizontal)?;
                ours.cast::<IStackPanel4>()?.SetSpacing(8.0)?;
                if date {
                    add(&ours, Shows::Date("ddd d MMM"), 13.0, 400, false)?;
                }
                add(&ours, time, 13.0, SEMIBOLD, true)?;
                Ok(())
            }
            clock::WINDOWS => {
                let side = if is_upright { TextAlignment::Center } else { TextAlignment::Right };
                add(&ours, time, 12.0, 400, true)?.SetTextAlignment(side)?;
                if date {
                    add(&ours, Shows::Date(""), 12.0, 400, false)?.cast::<IUIElement>()?.SetOpacity(1.0)?;
                }
                Ok(())
            }
            // Bold, and one line on a narrow taskbar
            _ => {
                let side = if is_upright { TextAlignment::Center } else { TextAlignment::Right };
                add(&ours, time, if is_upright && seconds { 11.0 } else { 14.0 }, BOLD, true)?.SetTextAlignment(side)?;
                if date {
                    add(&ours, Shows::Date(if is_upright { "d MMM" } else { "ddd d MMM" }), 11.5, 400, false)?.SetTextAlignment(side)?;
                }
                Ok(())
            }
        }
    }

    fn refresh(&self) {
        self.shown.iter().for_each(|(text, shows)| show(text, *shows));
    }

    /// False once Windows has thrown away the button our clock was in.
    pub fn is_there(&self) -> bool {
        VisualTreeHelper::GetParent(&self.ours).is_ok()
            && xaml::children(&self.holder).any(|e| e.cast::<StackPanel>().is_ok_and(|e| e == self.ours))
            && VisualTreeHelper::GetParent(&self.holder).is_ok()
    }

    pub fn remove(mut self) -> Result<()> {
        if let Some((timer, tick)) = self.ticking.take() {
            let _ = timer.Stop();
            drop(tick);
        }
        if let Some((watched, token)) = self.watch.take() {
            let _ = watched.UnregisterPropertyChangedCallback(&TextBlock::TextProperty()?, token);
        }
        let children: IVector<UIElement> = self.holder.Children()?.cast()?;
        let mut at = 0;
        if children.IndexOf(&self.ours.cast::<UIElement>()?, &mut at)? {
            children.RemoveAt(at)?;
        }
        self.windows.cast::<IDependencyObject>()?.ClearValue(&UIElement::VisibilityProperty()?)
    }
}

fn show(text: &TextBlock, shows: Shows) {
    let new = write(shows);
    if text.Text().is_ok_and(|old| old != new) {
        let _ = text.SetText(&new);
    }
}

fn until_next_second() -> windows_time::TimeSpan {
    let mut now = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut now) };
    windows_time::TimeSpan { duration: (1005 - now.wMilliseconds as i64) * 10_000 }
}

/// Writes the time or date the way Windows is set up to: 24 hours or AM and PM, and in the user's language.
fn write(shows: Shows) -> String {
    const NO_SECONDS: u32 = 2;
    const NO_MARKER: u32 = 4;
    const SHORT_DATE: u32 = 1;
    let time = |options: u32| {
        let mut text = [0u16; 80];
        let length = unsafe { GetTimeFormatEx(PCWSTR::null(), options, core::ptr::null(), PCWSTR::null(), PWSTR(text.as_mut_ptr()), 80) };
        String::from_utf16_lossy(&text[..(length.max(1) - 1) as usize])
    };
    let part = |at: usize| time(NO_MARKER).split(|c: char| !c.is_ascii_digit()).nth(at).unwrap_or_default().to_string();
    match shows {
        Shows::Time { seconds, marker } => time(if seconds { 0 } else { NO_SECONDS } | if marker { 0 } else { NO_MARKER }).trim().to_string(),
        Shows::Hours => part(0),
        Shows::Minutes => part(1),
        Shows::Seconds => part(2),
        Shows::Date(format) => {
            let mut text = [0u16; 80];
            let wide = HSTRING::from(format);
            let (options, format) = if format.is_empty() { (SHORT_DATE, PCWSTR::null()) } else { (0, PCWSTR(wide.as_ptr())) };
            let length = unsafe { GetDateFormatEx(PCWSTR::null(), options, core::ptr::null(), format, PWSTR(text.as_mut_ptr()), 80, PCWSTR::null()) };
            String::from_utf16_lossy(&text[..(length.max(1) - 1) as usize])
        }
    }
}
