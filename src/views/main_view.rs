//! The main window. Everything you pick only changes the pictures, until you click Apply.

use super::{BLUE, GREEN, bar_picture::{self, BarPicture}, color_picker::ColorPicker, dark_layer, light, logo, uses_glass, wallpaper::Wallpaper};
use crate::{
    app::{NEWS, Shared, USE_NORMAL, Wish},
    settings::Settings,
    taskbar::{
        look::{CORNER, ClockStyle, Corner, GAP, Look, POPUP_CORNER, Rim, Popups, READY, Shape, Style},
        place::{Edge, Place},
        styler::{State, Styler, is_supported},
    },
    ui::{Ui, id, paint::*, widgets::*, window::View},
};
use std::rc::Rc;

/// Everything about the taskbar you can change.
#[derive(Clone, Copy, PartialEq)]
struct Draft {
    look: Look,
    place: Place,
    corner: Corner,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Glass,
    Shape,
    Clock,
    Popups,
}

pub struct MainView {
    settings: Shared<Settings>,
    styler: Rc<Styler>,
    /// What the window shows
    draft: Draft,
    /// What the real taskbar has
    applied: Draft,
    state: State,
    is_moving: bool,
    could_not_move: bool,
    tab: Tab,
    wallpaper: Wallpaper,
    picture: BarPicture,
    picker: ColorPicker,
    popup_picker: ColorPicker,
    /// How far the right side is scrolled down
    scroll: f32,
}

const TITLE: f32 = 52.0;
const FOOTER: f32 = 62.0;
const EDGE: f32 = 28.0;
const RIGHT_SIDE: f32 = 316.0;
const GOOD: Color = GREEN;
const WAITING: Color = rgb(0xF5C842);
const BAD: Color = rgb(0xFF6B5E);
const QUIET: Color = rgb(0x8A8389);

// Things that glide
const SCROLLED: u64 = id("right side");
const OPENED: u64 = id("the tab that just opened");

impl MainView {
    pub fn new(settings: Shared<Settings>, styler: Rc<Styler>) -> Self {
        let applied = {
            let settings = settings.borrow();
            Draft { look: settings.look(), place: Place::now(), corner: settings.corner() }
        };
        Self {
            settings,
            styler,
            draft: applied,
            applied,
            state: State::Normal,
            is_moving: false,
            could_not_move: false,
            tab: Tab::Glass,
            wallpaper: Wallpaper::default(),
            picture: BarPicture::default(),
            picker: ColorPicker::new(applied.look.color),
            popup_picker: ColorPicker::new(applied.corner.popups.color),
            scroll: 0.0,
        }
    }

    fn is_changed(&self) -> bool {
        !self.draft.look.looks_like(&self.applied.look) || self.draft.place != self.applied.place || self.draft.corner != self.applied.corner
    }

    fn has_failed(&self) -> bool {
        matches!(self.state, State::Failed | State::StoppedToBeSafe)
    }

    /// Puts the draft on the real taskbar and remembers it.
    fn apply(&mut self) {
        if self.is_moving {
            return;
        }
        {
            let mut settings = self.settings.borrow_mut();
            settings.set_look(&self.draft.look);
            settings.set_corner(&self.draft.corner);
            settings.save();
        }
        let place = (self.draft.place != self.applied.place).then_some(self.draft.place);
        self.is_moving = place.is_some();
        self.applied = Draft { place: self.applied.place, ..self.draft };
        self.styler.apply(self.draft.look, self.draft.corner, place);
    }

    fn undo(&mut self) {
        self.draft = self.applied;
    }

    /// Windows Settings can move the taskbar too.
    fn refresh_place(&mut self) {
        let now = Place::now();
        if !self.is_moving && now != self.applied.place {
            if self.draft.place == self.applied.place {
                self.draft.place = now;
            }
            self.applied.place = now;
        }
    }

    // Picking a color or shape should always do something you can see.
    fn use_a_style(&mut self) {
        if self.draft.look.style == Style::Normal {
            self.draft.look.style = Style::Blur;
        }
    }

    fn set_color(&mut self, color: Color) {
        self.use_a_style();
        let look = &mut self.draft.look;
        look.color = color;
        if look.style != Style::Solid && look.tint < 0.05 {
            look.tint = 0.3;
        }
    }

    // ---- Drawing ----

    /// The color of the light at the top of the window, and at the bottom. It goes with your taskbar.
    fn light_colors(&self) -> (Color, Color) {
        let look = &self.draft.look;
        match look.edge {
            _ if look.style == Style::Normal => return (GREEN, BLUE),
            Rim::Glowbar => return (GREEN, BLUE),
            Rim::Rainbow => return (rgb(0xE0407F), rgb(0x3F6BFF)),
            Rim::Color => return (look.color, look.color),
            Rim::None | Rim::Line => {}
        }
        // Black doesn't give any light.
        let is_dark = look.color.r.max(look.color.g).max(look.color.b) < 60;
        let has_own = look.style == Style::Solid || look.tint >= 0.05;
        if has_own && !is_dark { (look.color, look.color) } else { (GREEN, BLUE) }
    }

    /// Soft light on the glass. It has the logo's colors, unless you've mixed in one of your own.
    fn draw_light(&self, ui: &mut Ui) {
        if !self.settings.borrow().ambient_glow {
            return;
        }
        let (top, bottom) = self.light_colors();
        let mut glide = |name: &str, to: Color| {
            let mut part = |n: u64, to: u8| ui.glide(id(name) ^ (n << 8), to as f32, 14.0) as u8;
            Color { r: part(1, to.r), g: part(2, to.g), b: part(3, to.b), a: 1.0 }
        };
        let (top, bottom) = (glide("light at the top", top), glide("light at the bottom", bottom));
        light(ui.paint, rect(-320.0, -330.0, 900.0, 620.0), top, 0x48 as f32 / 255.0);
        light(ui.paint, rect(ui.width - 480.0, ui.height - 260.0, 820.0, 560.0), bottom, 0x38 as f32 / 255.0);
    }

    fn draw_title(&self, ui: &mut Ui) {
        logo(ui.paint, rect(24.0, 10.0, 32.0, 32.0));
        ui.paint.text("Glowbar", rect(64.0, 0.0, 200.0, TITLE), TITLE_FONT, Align::Left, TEXT);
        let button = |i: f32| rect(ui.width - 46.0 * i, 0.0, 46.0, 36.0);
        let (settings, minimize, maximize, close) = (button(4.0), button(3.0), button(2.0), button(1.0));
        if ui.window_button("Settings", settings, |paint, area, color| {
            let (x, y) = (area.x + 15.0, area.y + 10.0);
            for (row, knob) in [(2.5, 11.0), (8.0, 5.0), (13.5, 9.0)] {
                paint.line(&[(x, y + row), (x + 16.0, y + row)], 1.5, color);
                paint.line(&[(x + knob, y + row - 2.5), (x + knob, y + row + 2.5)], 1.5, color);
            }
        }) {
            ui.wish(Wish::OpenOptions);
        }
        if ui.icon_button("Minimize", minimize, "\u{E921}") {
            ui.wish(Wish::Minimize);
        }
        let (name, icon) = if ui.state.is_maximized { ("Restore", "\u{E923}") } else { ("Maximize", "\u{E922}") };
        if ui.icon_button(name, maximize, icon) {
            ui.wish(Wish::Maximize);
        }
        if ui.icon_button("Close", close, "\u{E8BB}") {
            ui.wish(Wish::Close);
        }
    }

    fn draw_left(&mut self, ui: &mut Ui, area: Rect) {
        const LOOK_HEIGHT: f32 = 64.0;
        let looks = area.bottom() - 2.0 * LOOK_HEIGHT - 10.0;
        let looks_title = looks - 31.0;
        let position = looks_title - 16.0 - 32.0;
        let picture = rect(area.x, area.y + 31.0, area.w, position - 16.0 - area.y - 31.0);

        ui.heading("Your taskbar", "Try anything. The real one waits for Apply.", area.x, area.y, area.w);
        ui.paint.shadow(picture, 12.0);
        self.picture.shows_popup = self.tab == Tab::Popups;
        self.picture.draw(ui, &self.wallpaper, picture, &self.draft.look, self.draft.place, &self.draft.corner);

        // Position
        let words = Edge::ALL.map(|(_, name)| name);
        let (wide, _) = ui.paint.measure("Position", HEADING);
        ui.paint.text("Position", rect(area.x, position, wide + 2.0, 32.0), HEADING, Align::Left, TEXT);
        let row = rect(area.x + wide + 12.0, position, ui.choices_width(&words), 32.0);
        if let Some(i) = ui.choices("Position", row, &words, self.draft.place.edge as usize) {
            self.draft.place.edge = Edge::ALL[i].0;
            self.could_not_move = false;
        }
        let words = [if self.draft.place.edge.is_upright() { "Top" } else { "Left" }, "Center"];
        let row = rect(area.right() - ui.choices_width(&words), position, ui.choices_width(&words), 32.0);
        let (wide, _) = ui.paint.measure("Icons", NORMAL);
        ui.label("Icons", rect(row.x - wide - 11.0, position, wide + 2.0, 32.0), TEXT);
        if let Some(i) = ui.choices("Icons", row, &words, self.draft.place.is_centered as usize) {
            self.draft.place.is_centered = i == 1;
            self.could_not_move = false;
        }

        // Finished looks
        ui.heading("Looks", "A finished look in one click", area.x, looks_title, area.w);
        let row = READY.len() / 2;
        let wide = (area.w - 10.0 * (row - 1) as f32) / row as f32;
        for (i, (name, look)) in READY.iter().enumerate() {
            let place = rect(area.x + (i % row) as f32 * (wide + 10.0), looks + (i / row) as f32 * (LOOK_HEIGHT + 10.0), wide, LOOK_HEIGHT);
            if ui.picture_choice(name, place, look.looks_like(&self.draft.look), |ui, at| bar_picture::small_and_kept(ui, &self.wallpaper, at, name, look)) {
                self.draft.look = *look;
            }
        }
    }

    fn draw_right(&mut self, ui: &mut Ui, area: Rect) {
        let tab = ui.choices("Part", rect(area.x, area.y, area.w, 34.0), &["Glass", "Shape", "Clock", "Pop-ups"], self.tab as usize);
        if let Some(i) = tab {
            self.tab = [Tab::Glass, Tab::Shape, Tab::Clock, Tab::Popups][i];
            self.scroll = 0.0;
            ui.glide_from(SCROLLED, 0.0);
            ui.glide_from(OPENED, 0.0);
        }

        // The rest can scroll, if the window is small. A little wider, for knobs and outlines at the edges.
        let view = rect(area.x - 12.0, area.y + 44.0, area.w + 28.0, area.h - 44.0 + 12.0);
        let height = match self.tab {
            Tab::Glass => 171.0 + ColorPicker::HEIGHT,
            Tab::Shape => 297.0,
            Tab::Clock => 304.0,
            Tab::Popups if self.draft.corner.popups.has_own_color => 466.0 + ColorPicker::HEIGHT,
            Tab::Popups => 452.0,
        };
        let most = (height + 6.0 - (view.h - 12.0)).max(0.0);
        if let Some(crate::ui::Event::Wheel(turns)) = ui.event()
            && view.has(ui.mouse())
        {
            self.scroll -= turns * 56.0;
        }
        self.scroll = self.scroll.clamp(0.0, most);
        let down = ui.glide(SCROLLED, self.scroll, 24.0);
        // The next one fades in, and slides up a little.
        let shown = ui.glide(OPENED, 1.0, 15.0);
        let inside = rect(area.x, view.y + 6.0 - down + (1.0 - shown) * 10.0, area.w, height);
        let mut draw = |ui: &mut Ui| {
            ui.inside(view, |ui| match self.tab {
                Tab::Glass => self.draw_glass(ui, inside),
                Tab::Shape => self.draw_shape(ui, inside),
                Tab::Clock => self.draw_clock(ui, inside),
                Tab::Popups => self.draw_popups(ui, inside),
            });
        };
        if shown < 1.0 {
            let paint = ui.paint;
            paint.inside(view, 0.0, shown, || draw(ui));
        } else {
            draw(ui);
        }
        // The Tab key can go to something that's scrolled away.
        if let Some(place) = ui.new_focus().filter(|place| place.x >= view.x && place.y > area.y + 34.0) {
            const ROOM: f32 = 14.0;
            let top = place.y - inside.y - ROOM;
            let scroll = self.scroll.min(top).max(top + place.h + 2.0 * ROOM - view.h + 12.0).clamp(0.0, most);
            if scroll != self.scroll {
                self.scroll = scroll;
                ui.keep_moving();
            }
        }
        if most > 0.0 {
            let part = view.h / (view.h + most);
            let bar = rect(view.right() - 5.0, view.y + down / most * view.h * (1.0 - part), 3.0, view.h * part);
            ui.paint.fill(bar, 1.5, white(0.28));
        }
    }

    /// A name, a slider, and the value after it. The value is only shown if you can change it.
    fn slider(ui: &mut Ui, name: &str, area: Rect, value: &mut f64, range: (f64, f64), step: f64, write: impl Fn(f64) -> String) {
        let words = if matches!(name, "Strength" | "See-through" | "Glow" | "Roundness") { 82.0 } else { 60.0 };
        ui.label(name, rect(area.x, area.y, words, area.h), TEXT);
        ui.slider(name, rect(area.x + words, area.y, area.w - words - 44.0, area.h), value, range, step);
        if ui.is_enabled() {
            ui.paint.text(&write(*value), rect(area.right() - 44.0, area.y, 44.0, area.h), NORMAL, Align::Right, TEXT);
        }
    }

    fn draw_glass(&mut self, ui: &mut Ui, area: Rect) {
        let (x, w, mut y) = (area.x, area.w, area.y);
        ui.heading("Style", "", x, y, w);
        y += 29.0;
        let wide = (w - 30.0) / 4.0;
        for (i, (style, name)) in Style::ALL.into_iter().enumerate() {
            let look = Look { style, shape: if self.draft.look.shape == Shape::Split { Shape::Floating } else { self.draft.look.shape }, ..self.draft.look };
            let place = rect(x + i as f32 * (wide + 10.0), y, wide, 64.0);
            if ui.picture_choice(name, place, style == self.draft.look.style, |ui, at| bar_picture::small(ui, &self.wallpaper, at, &look)) {
                self.draft.look.style = style;
            }
        }

        y += 64.0 + 16.0;
        let uses_tint = matches!(self.draft.look.style, Style::Clear | Style::Blur);
        ui.heading("Color", if uses_tint && self.draft.look.tint < 0.005 { "Move Tint to see it" } else { "" }, x, y, w);
        y += 28.0;
        ui.enabled(uses_tint, |ui| {
            Self::slider(ui, "Tint", rect(x, y, w, 24.0), &mut self.draft.look.tint, (0.0, 1.0), 0.02, |tint| format!("{:.0}%", tint * 100.0));
        });
        y += 34.0;
        self.picker.set(self.draft.look.color);
        if let Some(color) = self.picker.draw(ui, x, y, w) {
            self.set_color(color);
        }
    }

    fn draw_shape(&mut self, ui: &mut Ui, area: Rect) {
        let (x, w, mut y) = (area.x, area.w, area.y);
        ui.heading("Shape", "", x, y, w);
        y += 29.0;
        let floats = self.draft.look.floats();
        let chosen = if floats { self.draft.look.shape } else { Shape::Full };
        let wide = (w - 20.0) / 3.0;
        for (i, (shape, name)) in [(Shape::Full, "Full width"), (Shape::Floating, "Floating"), (Shape::Split, "Split")].into_iter().enumerate() {
            let style = if self.draft.look.style == Style::Normal { Style::Blur } else { self.draft.look.style };
            let look = Look { style, shape, ..self.draft.look };
            let place = rect(x + i as f32 * (wide + 10.0), y, wide, 64.0);
            if ui.picture_choice(name, place, shape == chosen, |ui, at| bar_picture::small(ui, &self.wallpaper, at, &look)) {
                self.use_a_style();
                self.draft.look.shape = shape;
            }
        }
        y += 64.0 + 12.0;
        ui.enabled(floats, |ui| {
            let look = &mut self.draft.look;
            let whole = |value: f64| format!("{value:.0}");
            Self::slider(ui, "Corners", rect(x, y, w, 24.0), &mut look.corner, CORNER, 1.0, whole);
            Self::slider(ui, "Gap", rect(x, y + 28.0, w, 24.0), &mut look.gap, GAP, 1.0, whole);
        });

        y += 52.0 + 16.0;
        ui.heading("Edge", "Make it glow", x, y, w);
        y += 30.0;
        let is_normal = self.draft.look.style == Style::Normal;
        if let Some(edge) = Self::edges(ui, "Taskbar edge", rect(x, y, w, 32.0), if is_normal { Rim::None } else { self.draft.look.edge }) {
            self.use_a_style();
            self.draft.look.edge = edge;
        }
        y += 32.0 + 10.0;
        ui.enabled(!is_normal && self.draft.look.edge.glows(), |ui| {
            Self::slider(ui, "Glow", rect(x, y, w, 24.0), &mut self.draft.look.glow, (0.0, 1.0), 0.02, |value| format!("{:.0}%", value * 100.0));
        });
        y += 24.0 + 4.0;
        let hint = match self.draft.look.edge {
            _ if is_normal => "",
            Rim::Color => "It glows in the color from the Glass tab.",
            _ => "",
        };
        ui.paint.text(hint, rect(x, y, w, 18.0), Font::new(12.0), Align::Left, SOFT);
    }

    /// The five edges, for the taskbar and for the pop-ups. Returns the one that was just picked.
    fn edges(ui: &mut Ui, name: &str, area: Rect, now: Rim) -> Option<Rim> {
        let chosen = Rim::ALL.iter().position(|(edge, _)| *edge == now).unwrap_or(0);
        ui.choices(name, area, &Rim::ALL.map(|(_, name)| name), chosen).map(|i| Rim::ALL[i].0)
    }

    fn draw_clock(&mut self, ui: &mut Ui, area: Rect) {
        const ROW: f32 = 28.0;
        let (x, w, mut y) = (area.x, area.w, area.y);
        ui.heading("Clock", "", x, y, w);
        y += 29.0;
        let wide = (w - 10.0) / 2.0;
        for (i, (clock, name)) in ClockStyle::ALL.into_iter().enumerate() {
            let place = rect(x + (i % 2) as f32 * (wide + 10.0), y + (i / 2) as f32 * 74.0, wide, 64.0);
            let corner = Corner { clock, ..self.draft.corner };
            let look = self.draft.look;
            if ui.picture_choice(name, place, clock == self.draft.corner.clock, |ui, at| bar_picture::small_clock(ui, &self.wallpaper, at, &look, &corner)) {
                self.draft.corner.clock = clock;
            }
        }
        y += 138.0 + 14.0;
        let corner = &mut self.draft.corner;
        ui.check("Show the date", x, y, &mut corner.shows_date);
        ui.check("Show seconds", x + wide + 10.0, y, &mut corner.shows_seconds);
        y += ROW;
        ui.check("Glowing time", x, y, &mut corner.glows);

        y += ROW + 8.0;
        ui.heading("Corner", "", x, y, w);
        y += 31.0;
        ui.check("Hide the arrow", x, y, &mut corner.hides_arrow);
        ui.check("Hide the language", x + wide + 10.0, y, &mut corner.hides_language);
        y += ROW - 4.0;
        ui.paint.text("Without the arrow, open Glowbar from Start.", rect(x, y, w, 18.0), Font::new(12.0), Align::Left, SOFT);
    }

    fn draw_popups(&mut self, ui: &mut Ui, area: Rect) {
        let (x, w, mut y) = (area.x, area.w, area.y);
        let look = self.draft.look;
        let popups = &mut self.draft.corner.popups;
        ui.heading("Style", "Start, quick settings and more", x, y, w);
        y += 29.0;
        let wide = (w - 30.0) / 4.0;
        for (i, (style, name)) in Style::ALL.into_iter().enumerate() {
            let shown = Popups { style, ..*popups };
            let place = rect(x + i as f32 * (wide + 10.0), y, wide, 64.0);
            if ui.picture_choice(name, place, style == popups.style, |ui, at| bar_picture::small_popup(ui, &self.wallpaper, at, &shown, &look)) {
                popups.style = style;
            }
        }
        y += 64.0 + 16.0;

        let is_on = popups.style != Style::Normal;
        let part = |value: f64| format!("{:.0}%", value * 100.0);
        ui.enabled(is_on, |ui| {
            ui.heading("Use it on", "", x, y, w);
            y += 31.0;
            let second = x + (w - 10.0) / 2.0 + 10.0;
            ui.check("Start menu", x, y, &mut popups.start);
            ui.check("Quick settings", second, y, &mut popups.quick_settings);
            y += 28.0;
            ui.check("Notifications", x, y, &mut popups.notifications);
            ui.check("Hidden icons", second, y, &mut popups.hidden_icons);
            y += 20.0 + 14.0;

            ui.heading("Edge", "", x, y, w);
            y += 30.0;
            if let Some(edge) = Self::edges(ui, "Edge", rect(x, y, w, 32.0), popups.edge) {
                popups.edge = edge;
            }
            y += 32.0 + 8.0;
        });
        ui.enabled(is_on && popups.edge.glows(), |ui| Self::slider(ui, "Glow", rect(x, y, w, 24.0), &mut popups.glow, (0.0, 1.0), 0.02, part));
        y += 28.0;
        ui.enabled(is_on, |ui| {
            Self::slider(ui, "Roundness", rect(x, y, w, 24.0), &mut popups.corner, POPUP_CORNER, 1.0, |value| format!("{value:.0}"));
            y += 24.0 + 14.0;

            ui.heading("Color", "", x, y, w);
            y += 30.0;
            if let Some(i) = ui.choices("Color", rect(x, y, w, 32.0), &["Same as taskbar", "Its own"], popups.has_own_color as usize) {
                popups.has_own_color = i == 1;
            }
            y += 32.0 + 8.0;
            Self::slider(ui, "Strength", rect(x, y, w, 24.0), &mut popups.tint, (0.0, 1.0), 0.02, part);
            y += 28.0;
        });
        ui.enabled(is_on && popups.style != Style::Solid, |ui| {
            Self::slider(ui, "See-through", rect(x, y, w, 24.0), &mut popups.see_through, (0.0, 1.0), 0.02, part);
        });
        y += 24.0 + 14.0;
        if popups.has_own_color {
            self.popup_picker.set(popups.color);
            ui.enabled(is_on, |ui| {
                if let Some(color) = self.popup_picker.draw(ui, x, y, w) {
                    popups.color = color;
                    // Picking a color should always do something you can see.
                    if popups.tint < 0.05 {
                        popups.tint = 0.3;
                    }
                }
            });
        }
    }

    fn status(&self) -> (&'static str, Color) {
        if self.is_moving {
            return ("Moving your taskbar…", WAITING);
        }
        if self.could_not_move {
            return ("This version of Windows can't move the taskbar yet. Try Windows Update.", BAD);
        }
        if self.is_changed() {
            return ("Not applied yet", WAITING);
        }
        match self.state {
            State::Normal => ("Normal taskbar", QUIET),
            State::Working => ("Changing your taskbar…", WAITING),
            State::On => ("Your look is on", GOOD),
            State::Failed if !is_supported() => ("Glowbar needs Windows 11, version 22H2 or newer", BAD),
            State::Failed => ("Windows didn't let Glowbar change the taskbar", BAD),
            State::StoppedToBeSafe => ("Windows Explorer kept restarting, so Glowbar stopped", BAD),
        }
    }

    /// Nothing changes on the real taskbar until you click Apply.
    fn draw_footer(&mut self, ui: &mut Ui, area: Rect) {
        ui.paint.fill(area, 0.0, black(0.15));
        ui.paint.fill(rect(area.x, area.y, area.w, 1.0), 0.0, HAIRLINE);
        let (is_changed, tries_again) = (self.is_changed(), !self.is_changed() && self.has_failed());
        let name = if tries_again { "Try again" } else { "Apply" };
        let apply = rect(area.right() - EDGE - 104.0, area.middle() - 17.0, 104.0, 34.0);
        ui.enabled(!self.is_moving && (is_changed || tries_again), |ui| {
            if ui.main_button(name, apply) {
                self.apply();
            }
        });
        let mut end = apply.x;
        if is_changed && !self.is_moving {
            let wide = ui.button_width("Undo changes");
            let undo = rect(apply.x - 10.0 - wide, apply.y, wide, 34.0);
            if ui.button("Undo changes", undo) {
                self.undo();
            }
            end = undo.x;
        }
        let (words, dot) = self.status();
        ui.state.status = words.to_string();
        let (x, y) = (area.x + EDGE + 4.0, area.middle());
        if dot != QUIET {
            light(ui.paint, rect(x - 13.0, y - 13.0, 26.0, 26.0), dot, 0.42);
        }
        ui.paint.dot(x, y, 8.0, dot);
        ui.paint.text(words, rect(area.x + EDGE + 17.0, area.y, end - area.x - EDGE - 29.0, area.h), NORMAL, Align::Left, TEXT);
    }
}

impl View for MainView {
    fn draw(&mut self, ui: &mut Ui) {
        let before = (self.draft, self.tab);
        dark_layer(ui, &self.settings.borrow());
        self.draw_light(ui);
        self.draw_title(ui);
        let middle = rect(EDGE, TITLE + 8.0, ui.width - 2.0 * EDGE, ui.height - TITLE - FOOTER - 26.0);
        self.draw_left(ui, rect(middle.x, middle.y, middle.w - RIGHT_SIDE - EDGE, middle.h));
        self.draw_right(ui, rect(middle.right() - RIGHT_SIDE, middle.y, RIGHT_SIDE, middle.h));
        self.draw_footer(ui, rect(0.0, ui.height - FOOTER, ui.width, FOOTER));
        if before != (self.draft, self.tab) {
            ui.again();
        }
    }

    fn uses_glass(&self) -> bool {
        uses_glass(&self.settings.borrow())
    }

    fn has_clock(&self) -> bool {
        true
    }

    fn came_to_front(&mut self) {
        // You may have changed your wallpaper or moved the taskbar.
        self.wallpaper = Wallpaper::now();
        self.refresh_place();
    }

    fn message(&mut self, message: u32, w: usize, _: isize) {
        match (message, w) {
            (NEWS, 10 | 11) => {
                self.is_moving = false;
                self.could_not_move = w == 10;
                self.applied.place = Place::now();
                self.draft.place = self.applied.place;
            }
            (NEWS, _) => {
                self.state = [State::Normal, State::Working, State::On, State::Failed, State::StoppedToBeSafe].into_iter().find(|&s| s as usize == w).unwrap_or(State::Normal);
            }
            (USE_NORMAL, _) => {
                self.draft = self.applied;
                self.draft.look.style = Style::Normal;
                self.draft.corner = Corner { popups: Popups { style: Style::Normal, ..self.draft.corner.popups }, ..Corner::NORMAL };
                self.apply();
            }
            _ => {}
        }
    }

    fn closing(&mut self) -> Option<Wish> {
        Some(if self.settings.borrow().keep_running_when_closed { Wish::Hide } else { Wish::Quit })
    }
}
