//! Draws the edge of your desktop with a taskbar on it, in any look. The big one glides from look to look.

use super::{BLUE, GREEN, clock_picture::Clock, wallpaper::{Piece, Wallpaper}};
use crate::{
    taskbar::{
        look::{Corner, Look, Popups, Rim, Shape, Style, for_helper, for_popups},
        notes::{self, edge as edges, style, which},
        place::{Edge, Place},
        shade::{self, Rgb},
    },
    ui::{Ui, id, paint::*},
};
use windows_numerics::Matrix3x2;

/// The real taskbar's sizes
const BAR: f32 = 48.0;
const ICONS: f32 = 40.0;
/// The space above and below the icons
const ROOM: f32 = (BAR - ICONS) / 2.0;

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
    /// How much you see of the white edge, the glowing edge and the shine
    rim, lit, shine,
    /// How strong the glow is
    glow,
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
            rim: one(!is_normal && look.edge == Rim::Line),
            lit: one(!is_normal && look.edge.glows()),
            shine: one(!is_normal && look.edge != Rim::None && look.style != Style::Solid),
            glow: look.glow as f32,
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
    side: Edge,
    /// How much smaller than the real one everything is
    scale: f32,
    /// The colors of a glowing edge
    glow: Colors,
}

type Colors = Vec<(f64, Rgb)>;

fn colors_of(look: &Look) -> Option<Colors> {
    let look = for_helper(look, &Corner::NORMAL, 0);
    shade::glow(look.edge, look.color)
}

fn ink([r, g, b]: Rgb, alpha: f64) -> Color {
    Color { r: r as u8, g: g as u8, b: b as u8, a: alpha as f32 }
}

impl<'a> Desktop<'a> {
    /// For the small pictures
    fn small(paint: &'a Painter, piece: Option<Piece>, frame: Rect, look: &Look, scale: f32) -> Self {
        let place = Place { edge: Edge::Bottom, is_centered: true };
        Self::new(paint, piece, frame, Numbers::of(look, place, &Corner::NORMAL, 0.0), place.edge, scale, colors_of(look).unwrap_or_default())
    }

    fn new(paint: &'a Painter, piece: Option<Piece>, frame: Rect, look: Numbers, side: Edge, scale: f32, glow: Colors) -> Self {
        match &piece {
            Some(piece) => paint.picture(&piece.sharp, frame, 1.0),
            None => paint.fill(frame, 0.0, rgb(0x1B2A33)),
        }
        Self { paint, frame, soft: piece.map(|p| p.soft), look, side, scale, glow }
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

        // The light on it. The helper does the same on the real one, with the same numbers.
        let is_upright = self.side.is_upright();
        type Fade = fn(Rect, &[(f32, Color)]) -> Ink;
        let (along, over): (Fade, Fade) = if is_upright { (Ink::down, Ink::across) } else { (Ink::across, Ink::down) };
        if look.shine > 0.0 {
            paint.fill(area, round, over(area, &whites(&shade::SHINE, look.shine * opacity)));
        }
        // Glass as wide as the screen only has an edge on the side of the desktop.
        let floats = (look.gap / 2.0).clamp(0.0, 1.0);
        let strip = |width: f32| match self.side {
            Edge::Bottom => Rect { h: width, ..area },
            Edge::Top => rect(area.x, area.bottom() - width, area.w, width),
            Edge::Left => rect(area.right() - width, area.y, width, area.h),
            Edge::Right => Rect { w: width, ..area },
        };
        let rim = look.rim * opacity;
        if rim > 0.0 {
            paint.outline(area, round, 1.0, Ink::down(area, &whites(&shade::LINE, rim * floats)));
            paint.fill(strip(1.0), 0.0, white(shade::LONG_LINE as f32 * rim * (1.0 - floats)));
        }
        let lit = look.lit * opacity;
        if lit > 0.0 {
            let glow = (look.glow * 100.0).round() as i32;
            let colors = |alpha: f64, part: f32| {
                let stops: Vec<_> = self.glow.iter().map(|&(at, color)| (at as f32, ink(color, alpha * (lit * part) as f64))).collect();
                along(area, &stops)
            };
            for (width, alpha) in shade::glow_lines(glow, shade::ON_TASKBAR) {
                let width = (width as f32 * self.scale).max(0.8);
                if floats > 0.0 {
                    paint.outline(area, round, width, colors(alpha, floats));
                }
                if floats < 1.0 {
                    paint.fill(strip(width), 0.0, colors(alpha, 1.0 - floats));
                }
            }
            for (out, alpha) in shade::light_around(glow, look.gap.min(ROOM) as f64) {
                let out = out as f32 * self.scale;
                paint.outline(area.inset(-out), round + out, self.scale, colors(alpha, floats));
            }
        }
    }
}

fn whites(stops: &[(f64, f64)], strength: f32) -> Vec<(f32, Color)> {
    stops.iter().map(|&(at, alpha)| (at as f32, white(alpha as f32 * strength))).collect()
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
    let desktop = Desktop::small(paint, piece, frame, look, SCALE);
    let numbers = desktop.look;
    let (is_wide, is_split) = (frame.w > 120.0, numbers.split > 0.0);
    // In a narrow one, two pieces only fit with smaller dots.
    let (count, dot, step) = if is_wide { (4, 9.0, 15.0) } else if is_split { (3, 7.0, 11.0) } else { (3, 9.0, 15.0) };
    let gap = numbers.gap * SCALE * 1.6;
    let inside = gap.min(2.0);
    let row = rect(frame.x, frame.y + 9.0 - (gap - inside), frame.w, BAR * SCALE);
    let bar = row.inset_by(gap, inside);
    let round = numbers.round * SCALE;
    let wide = (count - 1) as f32 * step + dot;
    let clock = rect(bar.right() - 25.0, row.middle() - 4.5, 17.0, 9.0);
    // The two pieces never touch.
    let dots_at = (row.x + (row.w - wide) / 2.0).min(if is_split { clock.x - 8.0 - 7.0 - 8.0 - wide } else { f32::MAX });
    let dots = rect(dots_at, row.middle() - dot / 2.0, wide, dot);
    if is_split {
        desktop.glass(rect(dots.x - 8.0, bar.y, dots.w + 16.0, bar.h), round, 1.0);
        desktop.glass(rect(clock.x - 8.0, bar.y, clock.w + 16.0, bar.h), round, 1.0);
    } else {
        desktop.glass(bar, round, 1.0);
    }
    for (i, app) in APPS.iter().take(count).enumerate() {
        app.tile(paint, rect(dots.x + i as f32 * step, dots.y, dot, dot), dot * 0.31);
    }
    if is_wide || is_split {
        paint.fill(rect(clock.x + 4.0, clock.y, clock.w - 4.0, 2.5), 1.25, white(0.9));
        paint.fill(rect(clock.x, clock.y + 6.5, clock.w, 2.5), 1.25, white(0.6));
    }
    name_shade(paint, frame);
}

/// For the clock buttons: only the corner of the bar, with one of the clocks.
pub fn small_clock(ui: &Ui, wallpaper: &Wallpaper, frame: Rect, look: &Look, corner: &Corner) {
    let paint = ui.paint;
    paint.inside(frame, 7.0, ui.strength(), || {
        let desktop = Desktop::small(paint, wallpaper.fit(paint, frame), frame, look, 0.65);
        let clock = Clock::new(paint, corner, false);
        let scale = ((frame.w - 30.0) / clock.width).min(0.9);
        let (wide, middle) = (clock.width * scale, frame.y + 20.5);
        let bar = if look.floats() {
            rect(frame.right() - 8.0 - wide - 18.0, middle - 14.5, wide + 18.0, 29.0)
        } else {
            rect(frame.x, middle - 16.0, frame.w, 32.0)
        };
        desktop.glass(bar, desktop.look.round * 0.7, 1.0);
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
    /// The last colors that glowed, so they can fade out
    glow: Colors,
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
        if let Some(colors) = colors_of(look) {
            self.glow = colors;
        }

        let popup = ui.glide(id("the pop-up in the picture"), self.shows_popup as u8 as f32, 14.0);
        let paint = ui.paint;
        paint.inside(frame, 12.0, 1.0, || {
            // A little smaller than the real one if there isn't much room, so it still looks like a whole taskbar
            let scale = if is_upright { frame.h / 400.0 } else { frame.w / 740.0 }.clamp(0.75, 1.2);
            let desktop = Desktop::new(paint, wallpaper.fit(paint, frame), frame, now, place.edge, scale, self.glow.clone());
            draw_bar(&desktop, place.edge, scale, &clock);
            if popup > 0.01 {
                draw_popups(&desktop, place.edge, scale, &for_popups(&corner.popups, look), popup);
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
    let inside = now.gap.min(ROOM);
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

/// The Start menu and quick settings, a bit smaller than the real ones. `shown` goes from 0 to 1 while they open.
fn draw_popups(desktop: &Desktop, edge: Edge, scale: f32, look: &notes::Popup, shown: f32) {
    const START: (f32, f32) = (250.0, 212.0);
    let frame = desktop.frame;
    let bar = (BAR + desktop.look.gap + 9.0) * scale;
    let (side, slide) = (12.0 * scale, (1.0 - shown) * 16.0 * scale);
    // In a low window, there isn't room for the usual size.
    let room = if edge.is_upright() { frame.h * 0.5 } else { frame.h - bar - side };
    let quick_scale = scale.min(room / 158.0);
    let (w, h) = (206.0 * quick_scale, 158.0 * quick_scale);
    let quick = match edge {
        Edge::Bottom => rect(frame.right() - side - w, frame.bottom() - bar - h + slide, w, h),
        Edge::Top => rect(frame.right() - side - w, frame.y + bar - slide, w, h),
        Edge::Left => rect(frame.x + bar - slide, frame.bottom() - side - h, w, h),
        Edge::Right => rect(frame.right() - bar - w + slide, frame.bottom() - side - h, w, h),
    };

    // Start gets the room that's left, and is a bit smaller if that isn't enough.
    let (wide, high) = if edge.is_upright() {
        (frame.w - bar - side, quick.y - frame.y - 2.0 * side)
    } else {
        (quick.x - frame.x - 2.0 * side, frame.h - bar - side)
    };
    let start_scale = (wide / START.0).min(high / START.1).min(scale);
    let (w, h) = (START.0 * start_scale, START.1 * start_scale);
    let middle = (frame.x + (frame.w - w) / 2.0).min(quick.x - side - w);
    let along = frame.x + side + (middle - frame.x - side).max(0.0) * desktop.look.center;
    let start = match edge {
        Edge::Bottom => rect(along, frame.bottom() - bar - h + slide, w, h),
        Edge::Top => rect(along, frame.y + bar - slide, w, h),
        Edge::Left => rect(frame.x + bar - slide, frame.y + side, w, h),
        Edge::Right => rect(frame.right() - bar - w + slide, frame.y + side, w, h),
    };

    // The ones you don't use it on look like Windows' own.
    let look_of = |bit: i32| if look.which & bit != 0 { *look } else { notes::Popup::default() };
    draw_start(desktop, start, start_scale, &look_of(which::START), shown);
    draw_quick_settings(desktop, quick, quick_scale, &look_of(which::QUICK_SETTINGS), shown);
}

fn draw_start(desktop: &Desktop, area: Rect, scale: f32, look: &notes::Popup, shown: f32) {
    let paint = desktop.paint;
    let at = |x: f32, y: f32, w: f32, h: f32| rect(area.x + x * scale, area.y + y * scale, w * scale, h * scale);
    paint.shadow(area, 9.0 * scale);
    popup_glass(desktop, area, scale, look, shown, || {
        let words = |words: &str, place: Rect, size: f32, opacity: f32| paint.text(words, place, Font::semibold(size * scale), Align::Left, white(opacity));
        let line = |x: f32, y: f32, w: f32, opacity: f32| paint.fill(at(x, y, w, 2.5), 1.25 * scale, white(opacity));

        let search = at(12.0, 11.0, 226.0, 19.0);
        paint.fill(search, 9.5 * scale, black(0.22));
        paint.outline(search, 9.5 * scale, 1.0, white(0.12));
        paint.text("\u{E721}", at(18.0, 11.0, 14.0, 19.0), Font::icons(8.5 * scale), Align::Center, white(0.9));
        words("Search", at(36.0, 11.0, 120.0, 19.0), 8.5, 0.6);

        words("Pinned", at(18.0, 37.0, 120.0, 14.0), 9.0, 1.0);
        for i in 0..12 {
            // The second row has the same made-up apps in another order.
            let app = &APPS[if i < 6 { i } else { (i * 5 + 3) % 6 }];
            let (x, y) = (19.0 + (i % 6) as f32 * 38.4, 55.0 + (i / 6) as f32 * 33.0);
            app.draw(paint, at(x, y, 20.0, 20.0), scale * 20.0 / 26.0);
            line(x + 3.0, y + 23.5, 14.0, 0.45);
        }

        words("All", at(18.0, 122.0, 120.0, 14.0), 9.0, 1.0);
        for i in 0..4 {
            let (x, y) = (18.0 + (i % 2) as f32 * 112.0, 140.0 + (i / 2) as f32 * 20.0);
            APPS[(i * 5 + 1) % 6].tile(paint, at(x, y, 14.0, 14.0), 4.0 * scale);
            line(x + 20.0, y + 3.0, [52.0, 38.0, 44.0, 58.0][i], 0.7);
            line(x + 20.0, y + 8.5, 30.0, 0.35);
        }

        paint.fill(at(0.0, 186.0, 250.0, 26.0), 0.0, black(0.14));
        paint.fill(at(18.0, 192.0, 14.0, 14.0), 7.0 * scale, Ink::corner_to_corner(at(18.0, 192.0, 14.0, 14.0), &[(0.0, GREEN), (1.0, BLUE)]));
        line(38.0, 197.5, 34.0, 0.7);
        paint.text("\u{E7E8}", at(214.0, 189.0, 20.0, 20.0), Font::icons(10.0 * scale), Align::Center, white(1.0));
    });
}

fn draw_quick_settings(desktop: &Desktop, area: Rect, scale: f32, look: &notes::Popup, shown: f32) {
    let (paint, w) = (desktop.paint, area.w);
    paint.shadow(area, 9.0 * scale);
    popup_glass(desktop, area, scale, look, shown, || {
        let (edge, gap) = (13.0 * scale, 8.0 * scale);
        let (wide, high) = ((w - 2.0 * edge - 2.0 * gap) / 3.0, 34.0 * scale);
        for (i, icon) in ["\u{E701}", "\u{E702}", "\u{E709}", "\u{E708}", "\u{E793}", "\u{E7F4}"].into_iter().enumerate() {
            let tile = rect(area.x + edge + (i % 3) as f32 * (wide + gap), area.y + edge + (i / 3) as f32 * (high + gap), wide, high);
            if i < 2 {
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
}

/// For the style buttons: a tiny pop-up on your wallpaper.
pub fn small_popup(ui: &Ui, wallpaper: &Wallpaper, frame: Rect, popups: &Popups, look: &Look) {
    let paint = ui.paint;
    paint.inside(frame, 7.0, ui.strength(), || {
        let desktop = Desktop::small(paint, wallpaper.fit(paint, frame), frame, look, 0.5);
        name_shade(paint, frame);
        let area = rect(frame.x + 9.0, frame.y + 7.0, frame.w - 18.0, 30.0);
        popup_glass(&desktop, area, 0.5, &for_popups(&Popups { quick_settings: true, ..*popups }, look), 1.0, || {
            let wide = (area.w - 16.0) / 3.0;
            for i in 0..3 {
                let tile = rect(area.x + 5.0 + i as f32 * (wide + 3.0), area.y + 6.0, wide, 8.0);
                paint.fill(tile, 2.0, if i == 0 { GREEN } else { white(0.3) });
            }
            paint.fill(rect(area.x + 5.0, area.y + 20.0, area.w - 10.0, 2.5), 1.25, white(0.4));
        });
    });
    frame_line(paint, frame, 7.0);
}

/// The glass of a pop-up, with something on it. The colors are the same ones the helper uses.
fn popup_glass(desktop: &Desktop, area: Rect, scale: f32, look: &notes::Popup, shown: f32, on_it: impl FnOnce()) {
    let paint = desktop.paint;
    let is_normal = look.style == style::NORMAL;
    let round = if is_normal { 8.0 } else { look.corner as f32 } * scale;
    paint.inside(area, round, shown, || {
        if is_normal {
            paint.fill(area, 0.0, rgb(0x242424));
        } else {
            let shade = shade::shade(look, false);
            if let (Some(soft), true) = (&desktop.soft, shade.blurs) {
                paint.picture(soft, desktop.frame, 1.0);
            }
            paint.fill(area, 0.0, ink(shade.color, 1.0 - (1.0 - shade.calm) * (1.0 - shade.alpha)));
            paint.fill(area, 0.0, ink(shade.layer.0, shade.layer.1));
            if look.style != style::SOLID {
                paint.fill(area, 0.0, Ink::down(area, &whites(&shade::SHINE, 1.0)));
            }
        }
        on_it();
    });
    if let Some(colors) = shade::glow(look.edge, look.color) {
        for (width, alpha) in shade::glow_lines(look.glow, shade::ON_POPUPS) {
            let stops: Vec<_> = colors.iter().map(|&(at, color)| (at as f32, ink(color, alpha * shown as f64))).collect();
            paint.outline(area, round, (width as f32 * scale).max(0.8), Ink::corner_to_corner(area, &stops));
        }
    } else if is_normal || look.edge != edges::NONE {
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
