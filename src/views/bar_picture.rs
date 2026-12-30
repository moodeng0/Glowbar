//! Draws the edge of your desktop with a taskbar on it, in any look. The big one glides from look to look.

use super::{BLUE, GREEN, clock_picture::Clock, wallpaper::{Piece, Wallpaper}};
use crate::{
    taskbar::{
        look::{Corner, Look, Popups, Shape, Style},
        place::{Edge, Place},
    },
    ui::{Ui, id, paint::*},
};
use windows_numerics::Matrix3x2;

/// The real taskbar's sizes
const BAR: f32 = 48.0;
const ICONS: f32 = 40.0;

macro_rules! numbers {
    ($($(#[$about:meta])* $name:ident,)*) => {
        /// Everything about a taskbar that can be halfway to another one.
        #[derive(Clone, Copy, PartialEq)]
        struct Numbers { $($(#[$about])* $name: f32,)* }

        impl Numbers {
            fn toward(&self, to: &Self, amount: f32) -> Self {
                let mix = |a: f32, b: f32| if (b - a).abs() < 0.002 { b } else { a + (b - a) * amount };
                Self { $($name: mix(self.$name, to.$name),)* }
            }
        }
    };
}

numbers! {
    red, green, blue, strength,
    blur, line, gap, round, split,
    center,
    /// 1 when the bar is outside the screen
    away,
    arrow, language,
    clock_size,
    /// 1 when the clock can be seen
    clock,
}

impl Numbers {
    fn of(look: &Look, place: Place, corner: &Corner, clock_size: f32) -> Self {
        let is_normal = look.style == Style::Normal;
        let color = if is_normal { rgb(0x202020) } else { look.color };
        let floats = look.floats();
        let one = |yes: bool| yes as u8 as f32;
        Self {
            red: color.r as f32,
            green: color.g as f32,
            blue: color.b as f32,
            strength: if is_normal { 0.88 } else { look.strength() as f32 },
            blur: one(look.style == Style::Blur || is_normal),
            line: one(is_normal),
            gap: if floats { look.gap as f32 } else { 0.0 },
            round: if floats { look.corner as f32 } else { 0.0 },
            split: one(floats && look.shape == Shape::Split),
            center: one(place.is_centered),
            away: 0.0,
            arrow: one(!corner.hides_arrow),
            language: one(!corner.hides_language),
            clock_size,
            clock: 1.0,
        }
    }

    fn color(&self) -> Color {
        Color { r: self.red as u8, g: self.green as u8, b: self.blue as u8, a: self.strength }
    }
}

/// A piece of desktop with glass on it.
struct Desktop<'a> {
    paint: &'a Painter,
    frame: Rect,
    soft: Option<Picture>,
    look: Numbers,
}

impl<'a> Desktop<'a> {
    fn new(paint: &'a Painter, piece: Option<Piece>, frame: Rect, look: Numbers) -> Self {
        match &piece {
            Some(piece) => paint.picture(&piece.sharp, frame, 1.0),
            None => paint.fill(frame, 0.0, rgb(0x1B2A33)),
        }
        Self { paint, frame, soft: piece.map(|p| p.soft), look }
    }

    fn glass(&self, area: Rect, round: f32, opacity: f32) {
        let (paint, look) = (self.paint, &self.look);
        if area.w < 2.0 || area.h < 2.0 || opacity <= 0.0 {
            return;
        }
        if let (Some(soft), true) = (&self.soft, look.blur > 0.0) {
            paint.inside(area, round, look.blur * opacity, || paint.picture(soft, self.frame, 1.0));
        }
        let color = look.color();
        paint.fill(area, round, color.with(color.a * opacity));
        // The light edge. The real one in the helper has the same three steps.
        let edge = (look.gap / 2.0).clamp(0.0, 1.0) * opacity;
        if edge > 0.0 {
            paint.outline(area, round, 1.0, Ink::down(area, &[(0.0, white(0.42 * edge)), (0.5, white(0.12 * edge)), (1.0, white(0.2 * edge))]));
        }
    }
}

fn frame_line(paint: &Painter, frame: Rect, round: f32) {
    paint.outline(frame, round, 1.0, white(0.19));
}

/// Darker at the bottom, so the name can be read on any wallpaper.
fn name_shade(paint: &Painter, frame: Rect) {
    paint.fill(frame, 0.0, Ink::down(frame, &[(0.5, black(0.0)), (1.0, black(0.82))]));
}

/// For the buttons: the bar at half size with a few dots, and higher up, so there's room for a name.
pub fn small(ui: &Ui, wallpaper: &Wallpaper, frame: Rect, look: &Look) {
    ui.paint.inside(frame, 7.0, ui.strength(), || draw_small(ui.paint, wallpaper.fit(ui.paint, frame), frame, look));
    frame_line(ui.paint, frame, 7.0);
}

/// The same for a look that never changes. It's drawn once and then kept.
pub fn small_and_kept(ui: &Ui, wallpaper: &Wallpaper, frame: Rect, name: &str, look: &Look) {
    let paint = ui.paint;
    let (w, h) = ((frame.w * paint.scale).ceil() as u32, (frame.h * paint.scale).ceil() as u32);
    let Some(piece) = wallpaper.fit(paint, frame) else { return small(ui, wallpaper, frame, look) };
    let picture = paint.keep((wallpaper, w, h, name), || {
        paint.make(w, h, |on| scaled(on, 0.0, 0.0, paint.scale, || draw_small(on, Some(piece), rect(0.0, 0.0, frame.w, frame.h), look)))
    });
    if let Some(picture) = picture {
        paint.inside(frame, 7.0, ui.strength(), || paint.picture(&picture, frame, 1.0));
    }
    frame_line(paint, frame, 7.0);
}

fn draw_small(paint: &Painter, piece: Option<Piece>, frame: Rect, look: &Look) {
    const SCALE: f32 = 0.5;
    const DOT: f32 = 9.0;
    const STEP: f32 = 15.0;
    let is_wide = frame.w > 120.0;
    let count = if is_wide { 4 } else { 3 };
    let numbers = Numbers::of(look, Place { edge: Edge::Bottom, is_centered: true }, &Corner::NORMAL, 0.0);
    let desktop = Desktop::new(paint, piece, frame, numbers);
    let gap = numbers.gap * SCALE * 1.6;
    let inside = gap.min(2.0);
    let row = rect(frame.x, frame.y + 9.0 - (gap - inside), frame.w, BAR * SCALE);
    let bar = row.inset_by(gap, inside);
    let round = numbers.round * SCALE;
    let wide = (count - 1) as f32 * STEP + DOT;
    let dots = rect(row.x + (row.w - wide) / 2.0, row.middle() - DOT / 2.0, wide, DOT);
    let clock = rect(bar.right() - 25.0, row.middle() - 4.5, 17.0, 9.0);
    if numbers.split > 0.0 && is_wide {
        desktop.glass(rect(dots.x - 8.0, bar.y, dots.w + 16.0, bar.h), round, 1.0);
        desktop.glass(rect(clock.x - 8.0, bar.y, clock.w + 16.0, bar.h), round, 1.0);
    } else {
        desktop.glass(bar, round, 1.0);
    }
    for (i, app) in APPS.iter().take(count).enumerate() {
        app.tile(paint, rect(dots.x + i as f32 * STEP, dots.y, DOT, DOT), 2.8);
    }
    if is_wide {
        paint.fill(rect(clock.x + 4.0, clock.y, clock.w - 4.0, 2.5), 1.25, white(0.9));
        paint.fill(rect(clock.x, clock.y + 6.5, clock.w, 2.5), 1.25, white(0.6));
    }
    name_shade(paint, frame);
}

/// For the clock buttons: only the corner of the bar, with one of the clocks.
pub fn small_clock(ui: &Ui, wallpaper: &Wallpaper, frame: Rect, look: &Look, corner: &Corner) {
    let paint = ui.paint;
    let numbers = Numbers::of(look, Place { edge: Edge::Bottom, is_centered: true }, &Corner::NORMAL, 0.0);
    paint.inside(frame, 7.0, ui.strength(), || {
        let desktop = Desktop::new(paint, wallpaper.fit(paint, frame), frame, numbers);
        let clock = Clock::new(paint, corner, false);
        let scale = ((frame.w - 30.0) / clock.width).min(0.9);
        let (wide, middle) = (clock.width * scale, frame.y + 20.5);
        let bar = if look.floats() {
            rect(frame.right() - 8.0 - wide - 18.0, middle - 14.5, wide + 18.0, 29.0)
        } else {
            rect(frame.x, middle - 16.0, frame.w, 32.0)
        };
        desktop.glass(bar, numbers.round * 0.7, 1.0);
        scaled(paint, frame.right() - 17.0 - wide, middle, scale, || clock.draw(paint, 0.0, 0.0, 1.0));
        name_shade(paint, frame);
    });
    frame_line(paint, frame, 7.0);
}

fn scaled(paint: &Painter, x: f32, y: f32, scale: f32, draw: impl FnOnce()) {
    paint.moved(Matrix3x2 { m11: scale, m12: 0.0, m21: 0.0, m22: scale, m31: x, m32: y }, draw);
}

/// The big picture, with apps, the corner and a real clock.
#[derive(Default)]
pub struct BarPicture {
    pub shows_popup: bool,
    shown: Option<(Numbers, Edge, Corner)>,
}

impl BarPicture {
    pub fn draw(&mut self, ui: &mut Ui, wallpaper: &Wallpaper, frame: Rect, look: &Look, place: Place, corner: &Corner) {
        let is_upright = place.edge.is_upright();
        let clock = Clock::new(ui.paint, corner, is_upright);
        let clock_size = if is_upright { clock.height } else { clock.width };
        let goal = Numbers::of(look, place, corner, clock_size);

        let (mut now, edge, old_corner) = self.shown.unwrap_or((goal, place.edge, *corner));
        if edge != place.edge {
            now.away = 1.0; // slides in from the new side
            now.clock_size = clock_size;
        }
        if (old_corner.clock, old_corner.shows_date) != (corner.clock, corner.shows_date) {
            now.clock = 0.0; // the new clock fades in
        }
        if ui.state.is_calm {
            now = goal;
        } else if now != goal {
            now = now.toward(&goal, 1.0 - (-ui.seconds() * 16.0).exp());
            ui.keep_moving();
        }
        self.shown = Some((now, place.edge, *corner));

        let popup = ui.glide(id("the pop-up in the picture"), self.shows_popup as u8 as f32, 14.0);
        let paint = ui.paint;
        paint.inside(frame, 12.0, 1.0, || {
            let desktop = Desktop::new(paint, wallpaper.fit(paint, frame), frame, now);
            // A little smaller than the real one if there isn't much room, so it still looks like a whole taskbar
            let scale = if is_upright { frame.h / 400.0 } else { frame.w / 740.0 }.clamp(0.75, 1.2);
            draw_bar(&desktop, place.edge, scale, &clock);
            if popup > 0.01 {
                draw_popup(&desktop, place.edge, scale, &corner.popups, look.color, popup);
            }
        });
        frame_line(paint, frame, 12.0);
    }
}

fn draw_bar(desktop: &Desktop, edge: Edge, scale: f32, clock: &Clock) {
    const TILE: f32 = 26.0;
    const STEP: f32 = 44.0;
    let (paint, now, frame) = (desktop.paint, &desktop.look, desktop.frame);
    let is_upright = edge.is_upright();

    // From here on, everything is in the real taskbar's pixels. "Along" goes with the bar, "across" goes over it.
    let length = if is_upright { frame.h } else { frame.w } / scale;
    // The same steps as in the helper: a big gap moves everything away from the side of the screen.
    let inside = now.gap.min((BAR - ICONS) / 2.0);
    let away = now.gap - inside - now.away * (BAR + 8.0);
    let place = |along: f32, across: f32, long: f32, wide: f32| {
        let (along, across, long, wide) = (along * scale, across * scale, long * scale, wide * scale);
        match edge {
            Edge::Left => rect(frame.x + away * scale + across, frame.y + along, wide, long),
            Edge::Right => rect(frame.right() - (away + BAR) * scale + across, frame.y + along, wide, long),
            Edge::Top => rect(frame.x + along, frame.y + away * scale + across, long, wide),
            Edge::Bottom => rect(frame.x + along, frame.bottom() - (away + BAR) * scale + across, long, wide),
        }
    };

    // ---- Where everything goes ----
    let end = length - now.gap - if is_upright { 10.0 } else { 14.0 };
    let clock_at = end - now.clock_size;
    let status = if is_upright { 30.0 } else { 64.0 };
    let status_at = clock_at - status - if is_upright { 2.0 } else { 8.0 };
    let language = if is_upright { 30.0 } else { 40.0 };
    let language_at = status_at - language * now.language;
    let arrow_at = language_at - 28.0 * now.arrow;
    let corner_at = arrow_at - 6.0;

    let start = 8.0 + now.gap;
    let count = (((corner_at - start - 30.0) / STEP) as usize).clamp(2, if is_upright { APPS.len() } else { 5 });
    let apps = count as f32 * STEP;
    let middle = ((length - apps) / 2.0).min(corner_at - 30.0 - apps).max(start);
    let apps_at = start + (middle - start) * now.center;

    // ---- The glass ----
    let round = now.round * scale;
    let (first, last) = (now.gap, length - now.gap);
    let mix = |whole: f32, part: f32| whole + (part - whole) * now.split;
    let (from, to) = (mix(first, (apps_at - 4.0).max(first)), mix(last, apps_at + apps + 4.0));
    let across = BAR - 2.0 * inside;
    desktop.glass(place(from, inside, to - from, across), round, 1.0);
    if now.split > 0.0 {
        desktop.glass(place(corner_at, inside, last - corner_at, across), round, now.split * now.split);
    }
    if now.line > 0.0 {
        // The line Windows draws between the taskbar and the desktop
        let at = if matches!(edge, Edge::Left | Edge::Top) { BAR - 1.0 / scale } else { 0.0 };
        paint.fill(place(0.0, at, length, 1.0 / scale), 0.0, white(0.14 * now.line));
    }

    // ---- What's on it ----
    for (i, app) in APPS.iter().take(count).enumerate() {
        let tile = place(apps_at + i as f32 * STEP + (STEP - TILE) / 2.0, 11.0, TILE, TILE);
        app.draw(paint, tile, scale);
        if i == 2.min(count - 1) {
            let mark = place(apps_at + i as f32 * STEP + STEP / 2.0 - 8.0, if edge == Edge::Left { 5.0 } else { 40.0 }, 16.0, 3.0);
            paint.fill(mark, 1.5 * scale, white(1.0));
        }
    }
    let icon = |glyph: &str, along: f32, across: f32, size: f32, opacity: f32| {
        let spot = place(along - 12.0, across - 12.0, 24.0, 24.0);
        paint.text(glyph, spot, Font::icons(size * scale), Align::Center, white(opacity));
    };
    if now.arrow > 0.01 {
        let arrow = match edge {
            Edge::Bottom => "\u{E70E}",
            Edge::Top => "\u{E70D}",
            Edge::Left => "\u{E76C}",
            Edge::Right => "\u{E76B}",
        };
        icon(arrow, arrow_at + 14.0, BAR / 2.0, 11.0, now.arrow);
    }
    if now.language > 0.01 {
        let spot = place(language_at, 0.0, language, BAR);
        let (font, half) = (Font::new(11.0 * scale), 7.5 * scale);
        for (words, up) in [("ENG", -half), ("US", half)] {
            paint.text(words, rect(spot.x, spot.middle() + up - half, spot.w, 2.0 * half), font, Align::Center, white(now.language));
        }
    }
    let (network, sound) = ("\u{E701}", "\u{E767}");
    if is_upright {
        icon(network, status_at + 15.0, 14.0, 13.0, 1.0);
        icon(sound, status_at + 15.0, 34.0, 13.0, 1.0);
    } else {
        icon(network, status_at + 16.0, BAR / 2.0, 15.0, 1.0);
        icon(sound, status_at + 45.0, BAR / 2.0, 15.0, 1.0);
    }
    if is_upright {
        let spot = place(clock_at, 0.0, now.clock_size, BAR);
        let scale = scale * ((across - 3.0) / clock.width).min(1.0);
        scaled(paint, spot.x + (spot.w - clock.width * scale) / 2.0, spot.middle(), scale, || clock.draw(paint, 0.0, 0.0, now.clock));
    } else {
        let spot = place(end, 0.0, 0.0, BAR);
        scaled(paint, spot.x - clock.width * scale, spot.middle(), scale, || clock.draw(paint, 0.0, 0.0, now.clock));
    }
}

/// Quick settings, a bit smaller than the real one. `shown` goes from 0 to 1 while it opens.
fn draw_popup(desktop: &Desktop, edge: Edge, scale: f32, popups: &Popups, color: Color, shown: f32) {
    let (paint, frame) = (desktop.paint, desktop.frame);
    let (w, h) = (206.0 * scale, 158.0 * scale);
    let bar = (BAR + desktop.look.gap + 9.0) * scale;
    let (side, slide) = (12.0 * scale, (1.0 - shown) * 16.0 * scale);
    let area = match edge {
        Edge::Bottom => rect(frame.right() - side - w, frame.bottom() - bar - h + slide, w, h),
        Edge::Top => rect(frame.right() - side - w, frame.y + bar - slide, w, h),
        Edge::Left => rect(frame.x + bar - slide, frame.bottom() - side - h, w, h),
        Edge::Right => rect(frame.right() - bar - w + slide, frame.bottom() - side - h, w, h),
    };
    let round = 9.0 * scale;
    paint.shadow(area, round);
    paint.inside(area, round, shown, || {
        if let (Some(soft), true) = (&desktop.soft, popups.has_glass) {
            paint.picture(soft, frame, 1.0);
        }
        // About the same as what the helper does
        let (tint, cover) = (popups.tint as f32, popups.cover() as f32);
        if popups.has_glass {
            let see = (1.0 - (0.1 + cover * 0.85)) * (1.0 - (0.1 + cover * 0.4 + tint * 0.4));
            paint.fill(area, 0.0, rgb(0x0E1016).with(1.0 - see));
            let strong = 1.0 - (color.r as f32 * 0.21 + color.g as f32 * 0.72 + color.b as f32 * 0.07) / 255.0 * tint * 0.6;
            let calm = |part: u8| (part as f32 * strong) as u8;
            paint.fill(area, 0.0, Color { r: calm(color.r), g: calm(color.g), b: calm(color.b), a: tint * 0.62 });
            paint.fill(area, 0.0, Ink::down(area, &[(0.0, white(0.09)), (0.4, white(0.02)), (1.0, white(0.0))]));
        } else {
            paint.fill(area, 0.0, rgb(0x242424));
        }

        // ---- What's on it ----
        let (edge, gap) = (13.0 * scale, 8.0 * scale);
        let (wide, high) = ((w - 2.0 * edge - 2.0 * gap) / 3.0, 34.0 * scale);
        for (i, icon) in ["\u{E701}", "\u{E702}", "\u{E709}", "\u{E708}", "\u{E793}", "\u{E7F4}"].into_iter().enumerate() {
            let tile = rect(area.x + edge + (i % 3) as f32 * (wide + gap), area.y + edge + (i / 3) as f32 * (high + gap), wide, high);
            let is_on = i < 2;
            if is_on {
                paint.fill(tile, 5.0 * scale, Ink::corner_to_corner(tile, &[(0.0, GREEN), (1.0, BLUE)]));
            } else {
                paint.fill(tile, 5.0 * scale, white(0.1));
                paint.outline(tile, 5.0 * scale, 1.0, white(0.08));
            }
            paint.text(icon, tile, Font::icons(14.0 * scale), Align::Center, white(1.0));
        }
        let y = area.bottom() - 30.0 * scale;
        paint.text("\u{E767}", rect(area.x + edge, y - 10.0 * scale, 18.0 * scale, 20.0 * scale), Font::icons(13.0 * scale), Align::Center, white(1.0));
        let (from, to) = (area.x + edge + 28.0 * scale, area.right() - edge - 4.0 * scale);
        let at = from + (to - from) * 0.62;
        paint.fill(rect(from, y - 2.0 * scale, to - from, 4.0 * scale), 2.0 * scale, white(0.25));
        paint.fill(rect(from, y - 2.0 * scale, at - from, 4.0 * scale), 2.0 * scale, GREEN);
        paint.dot(at, y, 14.0 * scale, white(1.0));
    });

    // ---- The edge ----
    let glow = |alpha: f32| Ink::corner_to_corner(area, &[(0.0, rgb(0xD4F542).with(alpha)), (0.45, GREEN.with(alpha)), (1.0, BLUE.with(alpha))]);
    if popups.has_glass && popups.glows {
        for (width, alpha) in [(2.0, 0.34), (4.0, 0.16), (7.0, 0.09), (11.0, 0.05)] {
            paint.outline(area, round, width * scale, glow(alpha * shown));
        }
        paint.outline(area, round, 1.0, glow(0.95 * shown));
    } else {
        paint.outline(area, round, 1.0, white(0.2 * shown));
    }
}

// ---- Made-up apps, no real brands ----

struct App {
    light: Color,
    dark: Color,
    shape: &'static str,
}

impl App {
    fn tile(&self, paint: &Painter, area: Rect, round: f32) {
        // A little to the right on the way down
        let ink = Ink::Line { stops: vec![(0.0, self.light), (1.0, self.dark)], from: (area.x, area.y), to: (area.x + area.w * 0.34, area.bottom()) };
        paint.fill(area, round, ink);
    }

    fn draw(&self, paint: &Painter, area: Rect, scale: f32) {
        self.tile(paint, area, 7.0 * scale);
        paint.shape(self.shape, area.x + 5.0 * scale, area.y + 5.0 * scale, scale * 16.0 / 24.0, white(1.0));
    }
}

const APPS: [App; 6] = [
    app(0xFFD75A, 0xF59A16, "M 2.5,6.6 A 2,2 0 0 1 4.5,4.6 H 8.8 L 11,7 H 19.5 A 2,2 0 0 1 21.5,9 V 17.6 A 2,2 0 0 1 19.5,19.6 H 4.5 A 2,2 0 0 1 2.5,17.6 Z"),
    app(0x7DF08A, 0x17B26A, "M 4.6,4 H 19.4 A 2.6,2.6 0 0 1 22,6.6 V 14.4 A 2.6,2.6 0 0 1 19.4,17 H 12.4 L 7,21.2 V 17 H 4.6 A 2.6,2.6 0 0 1 2,14.4 V 6.6 A 2.6,2.6 0 0 1 4.6,4 Z"),
    app(0xFF8A7A, 0xEE2F6C, "M 9,5.2 L 20,3 V 15.6 A 3.3,3.3 0 1 1 17.6,12.43 V 7.6 L 11.4,8.9 V 18 A 3.3,3.3 0 1 1 9,14.83 Z"),
    app(0xC79BFF, 0x7A3CF0, "M 4,3 L 21,12 L 4,21 Z"),
    app(0x58E0C0, 0x0F9F8C, "M 1.8,19.4 L 8.6,8.2 L 13.6,16 L 16,12.8 L 22.2,19.6 Z M 14.2,7 A 2.6,2.6 0 1 1 19.4,7 A 2.6,2.6 0 1 1 14.2,7 Z"),
    app(0x7F9BFF, 0x4A55E8, "M 2.5,7.4 A 2.2,2.2 0 0 1 4.7,5.2 H 19.3 A 2.2,2.2 0 0 1 21.5,7.4 L 12,13.2 Z M 2.5,9.8 L 12,15.6 L 21.5,9.8 V 16.8 A 2.2,2.2 0 0 1 19.3,19 H 4.7 A 2.2,2.2 0 0 1 2.5,16.8 Z"),
];

const fn app(light: u32, dark: u32, shape: &'static str) -> App {
    App { light: rgb(light), dark: rgb(dark), shape }
}
