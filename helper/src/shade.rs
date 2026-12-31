//! The colors and light on the glass. Glowbar's picture and the helper both use these, so what you see is what you get.

#![allow(dead_code)] // each of the two uses its own part

use super::notes::{Popup, edge, style};

/// Red, green and blue, up to 255
pub type Rgb = [f64; 3];

const DARK: Rgb = [14.0, 16.0, 22.0];
const LIGHT: Rgb = [243.0, 244.0, 247.0];

/// What goes over whatever is behind a pop-up.
pub struct Shade {
    pub blurs: bool,
    pub color: Rgb,
    /// How much you see of the color. For blurred glass, `calm` does a part of the work too.
    pub alpha: f64,
    /// How much brighter or darker the blurred part gets, so the words stay easy to read
    pub calm: f64,
    /// A thin layer of the color on top of that
    pub layer: (Rgb, f64),
}

pub fn mix(one: Rgb, other: Rgb, amount: f64) -> Rgb {
    std::array::from_fn(|i| one[i] + (other[i] - one[i]) * amount)
}

pub fn read(color: u32) -> Rgb {
    [16, 8, 0].map(|shift| ((color >> shift) & 255) as f64)
}

fn strength(look: &Popup) -> f64 {
    (look.color >> 24) as f64 / 255.0
}

/// `is_light` is true if Windows writes in black.
pub fn shade(look: &Popup, is_light: bool) -> Shade {
    let usual = if is_light { LIGHT } else { DARK };
    let (strength, cover) = (strength(look), part(look.cover));
    // A strong color gets a bit closer to the usual one, or you couldn't read the words on it.
    let brightness = |[r, g, b]: Rgb| (r * 0.21 + g * 0.72 + b * 0.07) / 255.0;
    let yours = read(look.color);
    let too_close = (brightness(yours) - brightness(usual)).abs() * strength * 0.6;
    let yours = mix(yours, usual, too_close);
    match look.style {
        style::SOLID => Shade { blurs: false, color: mix(usual, yours, strength), alpha: 1.0, calm: 0.0, layer: (yours, 0.0) },
        style::CLEAR => {
            let alpha = (0.08 + cover * 0.8 + strength * 0.2).min(1.0);
            Shade { blurs: false, color: mix(usual, yours, strength), alpha, calm: 0.0, layer: (yours, 0.0) }
        }
        _ => Shade {
            blurs: true,
            color: mix(usual, yours, strength * 0.6),
            alpha: 0.1 + cover * 0.4 + strength * 0.4,
            calm: 0.1 + cover * 0.85,
            layer: (yours, strength * 0.4),
        },
    }
}

/// White that shines on the glass from the top down: where, and how much of it
pub const SHINE: [(f64, f64); 3] = [(0.0, 0.09), (0.4, 0.02), (1.0, 0.0)];
/// A thin white line around the glass, brighter at the top, like light on real glass
pub const LINE: [(f64, f64); 3] = [(0.0, 0.42), (0.5, 0.12), (1.0, 0.20)];
/// The same for a taskbar as wide as the screen, which only has a line on one side
pub const LONG_LINE: f64 = 0.2;

/// The colors of a glowing edge, from one end to the other. Nothing if it doesn't glow.
pub fn glow(edge: i32, color: u32) -> Option<Vec<(f64, Rgb)>> {
    let colors: &[u32] = match edge {
        edge::GLOWBAR => return Some(vec![(0.0, read(0xD4F542)), (0.45, read(0x1FD49A)), (1.0, read(0x0B8FEA))]),
        edge::RAINBOW => &[0xFF4D6D, 0xFFA23A, 0xF5E142, 0x2FE07A, 0x1FA8FF, 0xA05CFF],
        edge::COLOR => {
            let yours = read(color);
            return Some(vec![(0.0, mix(yours, [255.0; 3], 0.45)), (0.5, yours), (1.0, mix(yours, [0.0; 3], 0.2))]);
        }
        _ => return None,
    };
    Some(colors.iter().enumerate().map(|(i, &color)| (i as f64 / (colors.len() - 1) as f64, read(color))).collect())
}

const SOFT_LINES: usize = 14;

/// Lines on top of each other that fade out towards the middle: how wide, and how much you see of them. The first one is
/// the sharp edge. `reach` is how far the light gets: at least, and how much further when it's strong.
pub fn glow_lines(glow: i32, reach: (f64, f64)) -> [(f64, f64); 1 + SOFT_LINES] {
    let glow = part(glow);
    std::array::from_fn(|i| match i {
        0 => (1.0, (0.35 + glow * 1.2).min(1.0) * 0.95),
        // Closer together near the edge, so it's brightest there
        i => ((reach.0 + glow * reach.1) * (i as f64 / SOFT_LINES as f64).powf(1.6), glow * 0.1),
    })
}

pub const ON_POPUPS: (f64, f64) = (6.0, 12.0);
pub const ON_TASKBAR: (f64, f64) = (4.0, 9.0);

/// Lines around the outside of the glass, for as far as there's room: how far away, and how much you see of them.
pub fn light_around(glow: i32, room: f64) -> impl Iterator<Item = (f64, f64)> {
    let strength = 0.12 + part(glow) * 0.5;
    (1..=room as i32).map(move |out| (out as f64, strength * (1.0 - (out as f64 - 0.4) / (room + 0.6)).powi(2)))
}

fn part(of_a_hundred: i32) -> f64 {
    of_a_hundred.clamp(0, 100) as f64 / 100.0
}
