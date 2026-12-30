//! How the taskbar should look.

use super::notes::{self, clock, option};
use crate::ui::paint::{Color, rgb};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// The way Windows draws it
    #[serde(rename = "Windows")]
    Normal,
    Clear,
    Blur,
    Solid,
}

impl Style {
    pub const ALL: [(Style, &str); 4] = [(Style::Normal, "Normal"), (Style::Clear, "Clear"), (Style::Blur, "Blur"), (Style::Solid, "Solid")];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Full,
    /// One bar with space around it and round corners
    Floating,
    /// The apps and the clock on their own pieces of glass
    Split,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ClockStyle {
    #[default]
    Windows,
    Bold,
    OneLine,
    Big,
}

impl ClockStyle {
    pub const ALL: [(ClockStyle, &str); 4] =
        [(ClockStyle::Windows, "Windows"), (ClockStyle::Bold, "Bold"), (ClockStyle::OneLine, "One line"), (ClockStyle::Big, "Big")];
}

/// The background of the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub style: Style,
    pub color: Color,
    /// How much of the color to mix in, from 0 to 1. Solid always uses all of it.
    pub tint: f64,
    pub shape: Shape,
    /// The space around a floating bar
    pub gap: f64,
    /// How round a floating bar is
    pub corner: f64,
}

pub const GAP: (f64, f64) = (2.0, 8.0);
pub const CORNER: (f64, f64) = (0.0, 20.0);

pub fn to_byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Look {
    pub const NORMAL: Look = Look { style: Style::Normal, color: rgb(0x1FD49A), tint: 0.3, shape: Shape::Full, gap: 6.0, corner: 14.0 };

    pub fn floats(&self) -> bool {
        self.style != Style::Normal && self.shape != Shape::Full
    }

    /// How much of the color you see, with the style taken into account.
    pub fn strength(&self) -> f64 {
        if self.style == Style::Solid { 1.0 } else { self.tint }
    }

    /// True if both give the same taskbar. Settings that don't matter for the style are ignored.
    pub fn looks_like(&self, other: &Look) -> bool {
        if self.style != other.style {
            return false;
        }
        if self.style == Style::Normal {
            return true;
        }
        let (mine, its) = (to_byte(self.strength()), to_byte(other.strength()));
        let same_color = mine == its && (mine == 0 || self.color == other.color);
        let same_size = self.gap.round() == other.gap.round() && self.corner.round() == other.corner.round();
        same_color && self.shape == other.shape && (self.shape == Shape::Full || same_size)
    }
}

/// The clock, and everything around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub clock: ClockStyle,
    pub shows_seconds: bool,
    pub shows_date: bool,
    /// The time in the logo's colors
    pub glows: bool,
    pub hides_arrow: bool,
    pub hides_language: bool,
    pub popups: Popups,
}

/// Everything that pops up from the taskbar: Start, quick settings, notifications, the calendar and the hidden icons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Popups {
    pub has_glass: bool,
    /// The logo's colors along the edges
    pub glows: bool,
    /// How strong the taskbar's color is on them
    pub tint: f64,
    pub see_through: f64,
}

impl Popups {
    pub const NORMAL: Popups = Popups { has_glass: false, glows: true, tint: 0.2, see_through: 0.6 };

    /// How much they hide what's behind them. Never nothing, or you couldn't read what's on them.
    pub fn cover(&self) -> f64 {
        1.0 - self.see_through * 0.85
    }
}

impl Corner {
    pub const NORMAL: Corner = Corner {
        clock: ClockStyle::Windows,
        shows_seconds: false,
        shows_date: true,
        glows: false,
        hides_arrow: false,
        hides_language: false,
        popups: Popups::NORMAL,
    };
}

/// A finished look you can pick with one click. To add one, copy a line and change it.
pub const READY: [(&str, Look); 6] = [
    ("Crystal", ready(Style::Clear, 0xFFFFFF, 0.0, Shape::Full, 6.0, 14.0)),
    ("Frost", ready(Style::Blur, 0xFFFFFF, 0.14, Shape::Floating, 6.0, 14.0)),
    ("Smoke", ready(Style::Blur, 0x000000, 0.55, Shape::Split, 6.0, 14.0)),
    ("Ocean", ready(Style::Blur, 0x0060FF, 0.4, Shape::Split, 8.0, 20.0)),
    ("Sunset", ready(Style::Blur, 0xFF4A1F, 0.4, Shape::Floating, 8.0, 20.0)),
    ("Mint", ready(Style::Clear, 0x1FD49A, 0.35, Shape::Split, 4.0, 10.0)),
];

const fn ready(style: Style, color: u32, tint: f64, shape: Shape, gap: f64, corner: f64) -> Look {
    Look { style, color: rgb(color), tint, shape, gap, corner }
}

/// Everything the helper needs to know, in the way it wants to hear it.
pub fn for_helper(look: &Look, corner: &Corner, side: i32) -> notes::Look {
    let floats = look.floats();
    let mut options = 0;
    for (is_on, bit) in [
        (corner.shows_seconds, option::SECONDS),
        (!corner.shows_date, option::NO_DATE),
        (corner.glows, option::GLOW),
        (corner.hides_arrow, option::HIDE_ARROW),
        (corner.hides_language, option::HIDE_LANGUAGE),
        (corner.popups.has_glass, option::GLASS_POPUPS),
        (corner.popups.has_glass && corner.popups.glows, option::GLOWING_EDGE),
    ] {
        options |= if is_on { bit } else { 0 };
    }
    notes::Look {
        style: match look.style {
            Style::Normal => notes::style::NORMAL,
            Style::Clear => notes::style::CLEAR,
            Style::Blur => notes::style::BLUR,
            Style::Solid => notes::style::SOLID,
        },
        color: (to_byte(look.strength()) as u32) << 24 | (look.color.r as u32) << 16 | (look.color.g as u32) << 8 | look.color.b as u32,
        gap: if floats { look.gap.round() as i32 } else { 0 },
        corner: if floats { look.corner.round() as i32 } else { 0 },
        light: floats,
        split: floats && look.shape == Shape::Split,
        side,
        clock: match corner.clock {
            ClockStyle::Windows => clock::WINDOWS,
            ClockStyle::Bold => clock::BOLD,
            ClockStyle::OneLine => clock::ONE_LINE,
            ClockStyle::Big => clock::BIG,
        },
        options,
        popup_tint: (corner.popups.tint * 100.0).round() as i32,
        popup_cover: (corner.popups.cover() * 100.0).round() as i32,
    }
}

/// Hue is 0 to 360. Strength and brightness are 0 to 1.
pub fn from_hsv(hue: f64, strength: f64, brightness: f64) -> Color {
    let channel = |offset: f64| {
        let k = (offset + hue.rem_euclid(360.0) / 60.0) % 6.0;
        to_byte(brightness - brightness * strength * k.min(4.0 - k).clamp(0.0, 1.0))
    };
    Color { r: channel(5.0), g: channel(3.0), b: channel(1.0), a: 1.0 }
}

pub fn to_hsv(c: Color) -> (f64, f64, f64) {
    let (r, g, b) = (c.r as f64, c.g as f64, c.b as f64);
    let most = r.max(g).max(b);
    let range = most - r.min(g).min(b);
    let hue = if range == 0.0 {
        0.0
    } else if most == r {
        (g - b) / range
    } else if most == g {
        (b - r) / range + 2.0
    } else {
        (r - g) / range + 4.0
    };
    ((hue * 60.0).rem_euclid(360.0), if most == 0.0 { 0.0 } else { range / most }, most / 255.0)
}

pub fn read_hex(text: &str) -> Option<Color> {
    let text = text.trim().trim_start_matches('#');
    if text.len() == 6 && text.is_ascii() { u32::from_str_radix(text, 16).ok().map(rgb) } else { None }
}

pub fn to_hex(c: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_the_round_trip() {
        for value in [0xFF0000, 0x00FF3C, 0x1FD49A, 0x0060FF, 0x123456, 0xFFFFFF, 0x000000, 0x808080] {
            let (h, s, v) = to_hsv(rgb(value));
            assert_eq!(from_hsv(h, s, v), rgb(value), "{value:06X}");
            assert_eq!(read_hex(&to_hex(rgb(value))), Some(rgb(value)));
        }
        assert_eq!(read_hex("#12345"), None);
        assert_eq!(read_hex("12345é"), None);
    }

    #[test]
    fn looks_ignore_what_you_cannot_see() {
        let clear = Look { style: Style::Clear, tint: 0.0, ..Look::NORMAL };
        assert!(clear.looks_like(&Look { color: rgb(0x123456), gap: 3.0, ..clear }));
        assert!(!clear.looks_like(&Look { shape: Shape::Split, ..clear }));
        assert!(Look::NORMAL.looks_like(&Look { tint: 0.9, ..Look::NORMAL }));
        for (i, (_, a)) in READY.iter().enumerate() {
            for (j, (_, b)) in READY.iter().enumerate() {
                assert_eq!(a.looks_like(b), i == j);
            }
        }
    }
}
