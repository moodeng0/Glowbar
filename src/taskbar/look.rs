//! How the taskbar should look.

use super::notes::{self, clock, edge, option, which};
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
    pub edge: Rim,
    /// How strong a glowing edge is, from 0 to 1
    pub glow: f64,
}

pub const GAP: (f64, f64) = (2.0, 8.0);
pub const CORNER: (f64, f64) = (0.0, 20.0);

pub fn to_byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Look {
    pub const NORMAL: Look = Look { style: Style::Normal, color: rgb(0x1FD49A), tint: 0.3, shape: Shape::Full, gap: 6.0, corner: 14.0, edge: Rim::Line, glow: 0.5 };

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
        // A glow in your own color can be seen without any tint too.
        let same_edge = self.edge == other.edge
            && (!self.edge.glows() || to_byte(self.glow) == to_byte(other.glow))
            && (self.edge != Rim::Color || self.color == other.color);
        same_color && same_edge && self.shape == other.shape && (self.shape == Shape::Full || same_size)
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
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Popups {
    pub style: Style,
    // Which ones
    pub start: bool,
    pub quick_settings: bool,
    pub notifications: bool,
    pub hidden_icons: bool,

    pub edge: Rim,
    /// How strong a glowing edge is, from 0 to 1
    pub glow: f64,
    /// How round the corners are
    pub corner: f64,
    /// False for the same color as the taskbar
    pub has_own_color: bool,
    #[serde(with = "as_hex")]
    pub color: Color,
    /// How much of the color to mix in, from 0 to 1
    pub tint: f64,
    pub see_through: f64,
}

/// The edge of the glass, on the taskbar and on the pop-ups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rim {
    None,
    Line,
    /// Glows in the logo's colors
    Glowbar,
    /// Glows in the color you picked
    Color,
    Rainbow,
}

impl Rim {
    pub const ALL: [(Rim, &str); 5] = [
        (Rim::None, "None"),
        (Rim::Line, "Line"),
        (Rim::Glowbar, "Glowbar"),
        (Rim::Color, "Color"),
        (Rim::Rainbow, "Rainbow"),
    ];

    pub fn glows(self) -> bool {
        !matches!(self, Rim::None | Rim::Line)
    }

    fn note(self) -> i32 {
        match self {
            Rim::None => edge::NONE,
            Rim::Line => edge::LINE,
            Rim::Glowbar => edge::GLOWBAR,
            Rim::Color => edge::COLOR,
            Rim::Rainbow => edge::RAINBOW,
        }
    }
}

pub const POPUP_CORNER: (f64, f64) = (0.0, 24.0);

impl Popups {
    pub const NORMAL: Popups = Popups {
        style: Style::Normal,
        start: true,
        quick_settings: true,
        notifications: true,
        hidden_icons: true,
        edge: Rim::Glowbar,
        glow: 0.5,
        corner: 8.0, // like Windows
        has_own_color: false,
        color: rgb(0x1FD49A),
        tint: 0.2,
        see_through: 0.6,
    };

    pub fn is_on(&self) -> bool {
        self.style != Style::Normal && (self.start || self.quick_settings || self.notifications || self.hidden_icons)
    }

    /// The file with your settings can have anything in it.
    pub fn within_limits(self) -> Self {
        let part = |value: f64| value.clamp(0.0, 1.0);
        Self {
            glow: part(self.glow),
            corner: self.corner.clamp(POPUP_CORNER.0, POPUP_CORNER.1),
            tint: part(self.tint),
            see_through: part(self.see_through),
            ..self
        }
    }
}

impl Default for Popups {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// Saves a color as #RRGGBB.
mod as_hex {
    use super::{Color, Popups, read_hex, to_hex};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(color: &Color, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&to_hex(*color))
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Color, D::Error> {
        Ok(read_hex(&String::deserialize(from)?).unwrap_or(Popups::NORMAL.color))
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
pub const READY: [(&str, Look); 8] = [
    ("Aurora", glowing(Rim::Glowbar, 0.55, ready(Style::Blur, 0x06121A, 0.55, Shape::Split, 6.0, 16.0))),
    ("Crystal", Look { edge: Rim::None, ..ready(Style::Clear, 0xFFFFFF, 0.0, Shape::Full, 6.0, 14.0) }),
    ("Frost", ready(Style::Blur, 0xFFFFFF, 0.14, Shape::Floating, 6.0, 14.0)),
    ("Smoke", ready(Style::Blur, 0x000000, 0.55, Shape::Split, 6.0, 14.0)),
    ("Neon", glowing(Rim::Rainbow, 0.7, ready(Style::Blur, 0x0A0614, 0.6, Shape::Floating, 6.0, 20.0))),
    ("Ocean", ready(Style::Blur, 0x0060FF, 0.4, Shape::Split, 8.0, 20.0)),
    ("Sunset", ready(Style::Blur, 0xFF4A1F, 0.4, Shape::Floating, 8.0, 20.0)),
    ("Mint", ready(Style::Clear, 0x1FD49A, 0.35, Shape::Split, 4.0, 10.0)),
];

const fn ready(style: Style, color: u32, tint: f64, shape: Shape, gap: f64, corner: f64) -> Look {
    Look { style, color: rgb(color), tint, shape, gap, corner, ..Look::NORMAL }
}

const fn glowing(edge: Rim, glow: f64, look: Look) -> Look {
    Look { edge, glow, ..look }
}

/// Everything the helper in Explorer needs to know, in the way it wants to hear it.
pub fn for_helper(look: &Look, corner: &Corner, side: i32) -> notes::Look {
    let floats = look.floats();
    let mut options = 0;
    for (is_on, bit) in [
        (corner.shows_seconds, option::SECONDS),
        (!corner.shows_date, option::NO_DATE),
        (corner.glows, option::GLOW),
        (corner.hides_arrow, option::HIDE_ARROW),
        (corner.hides_language, option::HIDE_LANGUAGE),
    ] {
        options |= if is_on { bit } else { 0 };
    }
    notes::Look {
        style: note_style(look.style),
        color: note_color(look.color, look.strength()),
        gap: if floats { look.gap.round() as i32 } else { 0 },
        corner: if floats { look.corner.round() as i32 } else { 0 },
        edge: look.edge.note(),
        glow: of_a_hundred(look.glow),
        split: floats && look.shape == Shape::Split,
        side,
        clock: match corner.clock {
            ClockStyle::Windows => clock::WINDOWS,
            ClockStyle::Bold => clock::BOLD,
            ClockStyle::OneLine => clock::ONE_LINE,
            ClockStyle::Big => clock::BIG,
        },
        options,
        popup: if corner.popups.hidden_icons { for_popups(&corner.popups, look) } else { Default::default() },
    }
}

/// The same for the helpers in the programs behind the pop-ups.
pub fn for_popups(popups: &Popups, look: &Look) -> notes::Popup {
    if !popups.is_on() {
        return Default::default();
    }
    let which = [
        (popups.start, which::START),
        (popups.quick_settings, which::QUICK_SETTINGS),
        (popups.notifications, which::NOTIFICATIONS),
        (popups.hidden_icons, which::HIDDEN_ICONS),
    ];
    notes::Popup {
        style: note_style(popups.style),
        which: which.into_iter().filter(|(is_on, _)| *is_on).map(|(_, bit)| bit).sum(),
        color: note_color(if popups.has_own_color { popups.color } else { look.color }, popups.tint),
        // Never nothing, or you couldn't read what's on them.
        cover: of_a_hundred(1.0 - popups.see_through * 0.85),
        corner: popups.corner.round() as i32,
        edge: popups.edge.note(),
        glow: of_a_hundred(popups.glow),
    }
}

fn of_a_hundred(part: f64) -> i32 {
    (part * 100.0).round() as i32
}

fn note_style(style: Style) -> i32 {
    match style {
        Style::Normal => notes::style::NORMAL,
        Style::Clear => notes::style::CLEAR,
        Style::Blur => notes::style::BLUR,
        Style::Solid => notes::style::SOLID,
    }
}

fn note_color(color: Color, strength: f64) -> u32 {
    (to_byte(strength) as u32) << 24 | (color.r as u32) << 16 | (color.g as u32) << 8 | color.b as u32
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
        // The strength of a glow only matters if it glows, and its color only if it's yours.
        assert!(clear.looks_like(&Look { glow: 0.9, ..clear }));
        assert!(!clear.looks_like(&Look { edge: Rim::None, ..clear }));
        let glowing = Look { edge: Rim::Color, ..clear };
        assert!(!glowing.looks_like(&Look { glow: 0.9, ..glowing }));
        assert!(!glowing.looks_like(&Look { color: rgb(0x123456), ..glowing }));
        for (i, (_, a)) in READY.iter().enumerate() {
            for (j, (_, b)) in READY.iter().enumerate() {
                assert_eq!(a.looks_like(b), i == j);
            }
        }
    }
}
