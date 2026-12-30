//! Draws the clocks you can pick, the same way the helper puts them on the real taskbar.

use crate::{
    system::time,
    taskbar::look::{ClockStyle, Corner},
    ui::paint::*,
};

const SEMIBOLD: i32 = 600;
const BOLD: i32 = 700;
/// The gradient from the logo, a little brighter at the end so it's easy to read
const GLOW: [(f32, Color); 3] = [(0.0, rgb(0xD4F542)), (0.5, rgb(0x1FD49A)), (1.0, rgb(0x27A5FF))];

struct Words {
    text: String,
    area: Rect,
    font: Font,
    is_time: bool,
}

/// Every word on a clock, and where it is.
pub struct Clock {
    pub width: f32,
    pub height: f32,
    words: Vec<Words>,
    glows: bool,
}

#[derive(Clone, Copy)]
enum Side {
    Middle,
    Right,
}

impl Clock {
    pub fn new(paint: &Painter, corner: &Corner, is_upright: bool) -> Self {
        let mut clock = Self { width: 0.0, height: 0.0, words: Vec::new(), glows: corner.glows };
        let (seconds, date) = (corner.shows_seconds, corner.shows_date);
        let font = |size, weight| Font { size, weight, letters: Letters::Text };
        let time = (time::now(seconds, true), true);
        let day = |format| (time::date(format), false);
        let side = if is_upright { Side::Middle } else { Side::Right };

        match corner.clock {
            ClockStyle::Big if is_upright => {
                let mut lines = vec![(time::part(0), true, font(20.0, SEMIBOLD)), (time::part(1), true, font(20.0, SEMIBOLD))];
                if seconds {
                    lines.push((time::part(2), true, font(13.0, SEMIBOLD)));
                }
                if date {
                    lines.push((time::date("ddd d"), false, font(10.5, SEMIBOLD)));
                }
                clock.column(paint, 0.0, lines, side);
            }
            ClockStyle::Big => {
                clock.column(paint, 0.0, vec![(time::now(seconds, false), true, font(24.0, SEMIBOLD))], side);
                if date {
                    let next = clock.width + 9.0;
                    let lines = ["dddd", "d MMM"].map(|format| (time::date(format), false, font(11.0, SEMIBOLD)));
                    clock.column_from_left(paint, next, lines.into());
                }
            }
            ClockStyle::OneLine if !is_upright => {
                if date {
                    let (text, is_time) = day("ddd d MMM");
                    clock.column(paint, 0.0, vec![(text, is_time, font(13.0, 400))], side);
                }
                let next = if date { clock.width + 8.0 } else { 0.0 };
                clock.column(paint, next, vec![(time.0, time.1, font(13.0, SEMIBOLD))], side);
            }
            ClockStyle::Windows => {
                let mut lines = vec![(time.0, time.1, font(12.0, 400))];
                if date {
                    lines.push((time::date(""), false, font(12.0, 400)));
                }
                clock.column(paint, 0.0, lines, side);
            }
            _ => {
                let mut lines = vec![(time.0, time.1, font(if is_upright && seconds { 11.0 } else { 14.0 }, BOLD))];
                if date {
                    lines.push((time::date(if is_upright { "d MMM" } else { "ddd d MMM" }), false, font(11.5, 400)));
                }
                clock.column(paint, 0.0, lines, side);
            }
        }
        // Every column is in the middle from top to bottom.
        clock.height = clock.words.iter().map(|w| w.area.bottom()).fold(0.0, f32::max) - clock.words.iter().map(|w| w.area.y).fold(0.0, f32::min);
        clock
    }

    fn column(&mut self, paint: &Painter, x: f32, lines: Vec<(String, bool, Font)>, side: Side) {
        let sizes: Vec<_> = lines.iter().map(|(text, _, font)| paint.measure(text, *font)).collect();
        let wide = sizes.iter().map(|s| s.0).fold(0.0, f32::max);
        let mut y = -sizes.iter().map(|s| s.1).sum::<f32>() / 2.0;
        for ((text, is_time, font), (w, h)) in lines.into_iter().zip(sizes) {
            let left = match side {
                Side::Middle => (wide - w) / 2.0,
                Side::Right => wide - w,
            };
            self.words.push(Words { text, area: rect(x + left, y, w, h), font, is_time });
            y += h;
        }
        self.width = x + wide;
    }

    fn column_from_left(&mut self, paint: &Painter, x: f32, lines: Vec<(String, bool, Font)>) {
        let first = self.words.len();
        self.column(paint, x, lines, Side::Right);
        self.words[first..].iter_mut().for_each(|w| w.area.x = x);
    }

    /// Draws it with its left side at `x`, around a line at `middle`.
    pub fn draw(&self, paint: &Painter, x: f32, middle: f32, opacity: f32) {
        for w in &self.words {
            // A little wider, so nothing is cut off by rounding
            let area = rect(x + w.area.x, middle + w.area.y, w.area.w + 2.0, w.area.h);
            let ink = match (w.is_time, self.glows) {
                (true, true) => {
                    let stops = GLOW.map(|(at, color)| (at, color.with(opacity))).to_vec();
                    Ink::Line { stops, from: (area.x, area.y), to: (area.right(), area.y + area.h * 0.35) }
                }
                (true, false) => white(opacity).into(),
                _ => white(opacity * if w.font.weight == 400 && w.font.size == 12.0 { 1.0 } else { 0.82 }).into(),
            };
            paint.text(&w.text, area, w.font, Align::Left, ink);
        }
    }
}
