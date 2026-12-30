//! Your choices, saved in %AppData%\Glowbar\settings.json. Nothing leaves this PC.

use crate::{
    system::{self, Folder, Value},
    taskbar::look::{CORNER, ClockStyle, Corner, GAP, Look, Popups, Shape, Style, read_hex, to_hex},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

/// The names in the file are the same as in version 0.1, so your look is still there after an update.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub start_hidden: bool,
    pub keep_running_when_closed: bool,
    pub use_glass: bool,
    pub transparency: f64,
    pub ambient_glow: bool,
    pub has_shown_tray_tip: bool,

    // The look you applied last
    style: String,
    color: String,
    tint: f64,
    is_floating: bool,
    is_split: bool,
    gap: f64,
    corner: f64,

    // The clock and the corner
    clock: ClockStyle,
    clock_seconds: bool,
    clock_date: bool,
    clock_glow: bool,
    hide_arrow: bool,
    hide_language: bool,
    glass_popups: bool,
    popups_glow: bool,
    popups_tint: f64,
    popups_see_through: f64,
}

impl Default for Settings {
    fn default() -> Self {
        let mut settings = Self {
            start_hidden: true,
            keep_running_when_closed: true,
            use_glass: true,
            transparency: 50.0,
            ambient_glow: true,
            has_shown_tray_tip: false,
            style: String::new(),
            color: String::new(),
            tint: 0.0,
            is_floating: false,
            is_split: false,
            gap: 0.0,
            corner: 0.0,
            clock: ClockStyle::Windows,
            clock_seconds: false,
            clock_date: true,
            clock_glow: false,
            hide_arrow: false,
            hide_language: false,
            glass_popups: Popups::NORMAL.has_glass,
            popups_glow: Popups::NORMAL.glows,
            popups_tint: Popups::NORMAL.tint,
            popups_see_through: Popups::NORMAL.see_through,
        };
        settings.set_look(&Look::NORMAL);
        settings
    }
}

impl Settings {
    pub fn look(&self) -> Look {
        let style: Option<Style> = serde_json::from_value(self.style.clone().into()).ok();
        // The color is saved as #AARRGGBB.
        let color = self.color.trim().strip_prefix('#').and_then(|c| read_hex(c.get(c.len().checked_sub(6)?..)?));
        match (style, color) {
            (Some(style), Some(color)) => Look {
                style,
                color,
                tint: self.tint.clamp(0.0, 1.0),
                shape: match (self.is_floating, self.is_split) {
                    (true, true) => Shape::Split,
                    (true, false) => Shape::Floating,
                    _ => Shape::Full,
                },
                gap: self.gap.clamp(GAP.0, GAP.1),
                corner: self.corner.clamp(CORNER.0, CORNER.1),
            },
            _ => Look::NORMAL, // the file was changed into something that isn't a look
        }
    }

    pub fn set_look(&mut self, look: &Look) {
        self.style = serde_json::to_value(look.style).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        self.color = format!("#FF{}", to_hex(look.color).trim_start_matches('#'));
        self.tint = look.tint;
        self.is_floating = look.shape != Shape::Full;
        self.is_split = look.shape == Shape::Split;
        self.gap = look.gap;
        self.corner = look.corner;
    }

    pub fn corner(&self) -> Corner {
        Corner {
            clock: self.clock,
            shows_seconds: self.clock_seconds,
            shows_date: self.clock_date,
            glows: self.clock_glow,
            hides_arrow: self.hide_arrow,
            hides_language: self.hide_language,
            popups: Popups {
                has_glass: self.glass_popups,
                glows: self.popups_glow,
                tint: self.popups_tint.clamp(0.0, 1.0),
                see_through: self.popups_see_through.clamp(0.0, 1.0),
            },
        }
    }

    pub fn set_corner(&mut self, corner: &Corner) {
        self.clock = corner.clock;
        self.clock_seconds = corner.shows_seconds;
        self.clock_date = corner.shows_date;
        self.clock_glow = corner.glows;
        self.hide_arrow = corner.hides_arrow;
        self.hide_language = corner.hides_language;
        self.glass_popups = corner.popups.has_glass;
        self.popups_glow = corner.popups.glows;
        self.popups_tint = corner.popups.tint;
        self.popups_see_through = corner.popups.see_through;
    }

    /// Puts the options for the window back to how they came. Your taskbar's look is kept.
    pub fn reset(&mut self) {
        let fresh = Self::default();
        self.start_hidden = fresh.start_hidden;
        self.keep_running_when_closed = fresh.keep_running_when_closed;
        self.use_glass = fresh.use_glass;
        self.transparency = fresh.transparency;
        self.ambient_glow = fresh.ambient_glow;
    }

    // ---- Saving and loading ----

    fn path() -> PathBuf {
        system::folder(Folder::Roaming).join("Glowbar").join("settings.json")
    }

    pub fn load() -> Self {
        // On the first run there's no file, and a damaged one is no use to anyone.
        fs::read_to_string(Self::path()).ok().and_then(|text| serde_json::from_str(text.trim_start_matches('\u{FEFF}')).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        // Not being able to save shouldn't stop the taskbar from working.
        if let (Some(folder), Ok(text)) = (path.parent(), serde_json::to_string_pretty(self)) {
            let _ = fs::create_dir_all(folder);
            let _ = fs::write(&path, text);
        }
    }

    /// Forgets everything. Only used when Glowbar is being removed.
    pub fn delete_all() {
        let path = Self::path();
        let _ = fs::remove_file(&path); // the only file Glowbar keeps there
        if let Some(folder) = path.parent() {
            let _ = fs::remove_dir(folder); // only works if it's empty
        }
    }
}

// ---- Start with Windows. Windows keeps this list, so we ask it instead of saving our own copy. ----

fn startup_list() -> String {
    format!(r"{}\Run", system::WINDOWS)
}

/// Passed by Windows at sign-in, so we know we weren't opened by hand.
pub const STARTED_BY_WINDOWS: &str = "--startup";

pub fn starts_with_windows() -> bool {
    matches!(system::read(&startup_list(), "Glowbar"), Some(Value::Text(_)))
}

pub fn set_starts_with_windows(on: bool, app: &std::path::Path) {
    if on {
        system::write(&startup_list(), "Glowbar", Value::Text(format!("\"{}\" {STARTED_BY_WINDOWS}", app.display())));
    } else {
        system::remove(&startup_list(), "Glowbar");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_file_from_version_0_1() {
        let old = r##"{ "StartHidden": false, "KeepRunningWhenClosed": true, "UseGlass": true, "Transparency": 42.5, "AmbientGlow": true,
            "HasShownTrayTip": true, "Style": "Blur", "Color": "#FF0060FF", "Tint": 0.4, "IsFloating": true, "Gap": 8, "Corner": 20 }"##;
        let settings: Settings = serde_json::from_str(old).unwrap();
        let look = settings.look();
        assert!(!settings.start_hidden && settings.transparency == 42.5);
        assert_eq!((look.style, to_hex(look.color).as_str(), look.shape, look.gap, look.corner), (Style::Blur, "#0060FF", Shape::Floating, 8.0, 20.0));
        assert_eq!(settings.corner(), Corner::NORMAL);
    }

    #[test]
    fn survives_nonsense() {
        for text in [r##"{ "Style": "Windowz" }"##, r##"{ "Color": "blue" }"##, r##"{ "Color": "é" }"##, r##"{ "Color": null }"##] {
            let settings: Settings = serde_json::from_str(text).unwrap_or_default();
            assert_eq!(settings.look(), Look::NORMAL);
        }
    }

    #[test]
    fn keeps_every_look() {
        let mut settings = Settings::default();
        for (_, look) in crate::taskbar::look::READY {
            settings.set_look(&look);
            let again: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(again.look(), look);
        }
    }

    #[test]
    fn keeps_the_clock_and_pop_ups() {
        let popups = Popups { has_glass: true, glows: false, tint: 0.35, see_through: 0.9 };
        let corner = Corner { clock: ClockStyle::Big, shows_seconds: true, shows_date: false, glows: true, hides_arrow: true, hides_language: true, popups };
        let mut settings = Settings::default();
        settings.set_corner(&corner);
        let again: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(again.corner(), corner);
    }
}
