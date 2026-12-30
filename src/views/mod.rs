//! What's in each window.

pub mod bar_picture;
pub mod clock_picture;
pub mod color_picker;
pub mod main_view;
pub mod options_view;
pub mod setup_view;
pub mod wallpaper;

use crate::{
    settings::Settings,
    taskbar::styler::is_supported,
    ui::{Ui, paint::*},
};

pub const GREEN: Color = rgb(0x1FD49A);
pub const BLUE: Color = rgb(0x0B8FEA);
/// The dark layer on top of the glass
pub const DARK: Color = rgb(0x131014);

/// The logo, small enough for where it's shown.
pub fn logo(paint: &Painter, area: Rect) {
    let size = (area.w * paint.scale).ceil() as u32;
    if let Some(logo) = paint.keep(("logo", size), || paint.read_picture(include_bytes!("../../assets/logo.png"), size)) {
        paint.picture(&logo, area, 1.0);
    }
}

/// Real blurred glass needs this version of Windows 11. Older ones get the solid look.
pub fn uses_glass(settings: &Settings) -> bool {
    settings.use_glass && is_supported()
}

/// The dark layer on the glass. More transparency makes it thinner.
pub fn dark_layer(ui: &Ui, settings: &Settings) {
    let thickness = if uses_glass(settings) { 0.97 - settings.transparency / 100.0 * 0.52 } else { 1.0 };
    ui.paint.fill(rect(0.0, 0.0, ui.width, ui.height), 0.0, DARK.with(thickness as f32));
}

/// A soft round light.
pub fn light(paint: &Painter, area: Rect, color: Color, strength: f32) {
    paint.oval(
        area,
        Ink::Round {
            stops: vec![(0.0, color.with(strength)), (1.0, color.with(0.0))],
            middle: (area.x + area.w / 2.0, area.y + area.h / 2.0),
            size: (area.w / 2.0, area.h / 2.0),
        },
    );
}
