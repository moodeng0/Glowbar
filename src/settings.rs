//! Your choices, saved in %AppData%\Glowbar\settings.json. Nothing leaves this PC.

use crate::{
    system::{self, Folder, Value},
    taskbar::look::{CORNER, ClockStyle, Corner, GAP, Look, Rim, Popups, Shape, Style, read_hex, to_hex},
    updates::Updates,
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
    pub updates: Updates,
    /// The new version you already got a message about
    pub told_about: String,

    // The look you applied last
    style: String,
    color: String,
    tint: f64,
    is_floating: bool,
    is_split: bool,
    gap: f64,
    corner: f64,
    /// Nothing in files from before version 0.5
    edge: Option<Rim>,
    glow: f64,

    // The clock and the corner
    clock: ClockStyle,
    clock_seconds: bool,
    clock_date: bool,
    clock_glow: bool,
    hide_arrow: bool,
    hide_language: bool,
    popups: Option<Popups>,

    // The pop-ups in versions 0.2 and 0.3
    #[serde(skip_serializing)]
    glass_popups: bool,
    #[serde(skip_serializing)]
    popups_glow: bool,
    #[serde(skip_serializing)]
    popups_tint: f64,
    #[serde(skip_serializing)]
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
            updates: Updates::Ask,
            told_about: String::new(),
            style: String::new(),
            color: String::new(),
            tint: 0.0,
            is_floating: false,
            is_split: false,
            gap: 0.0,
            corner: 0.0,
            edge: None,
            glow: 0.0,
            clock: ClockStyle::Windows,
            clock_seconds: false,
            clock_date: true,
            clock_glow: false,
            hide_arrow: false,
            hide_language: false,
            popups: None,
            glass_popups: false,
            popups_glow: true,
            popups_tint: Popups::NORMAL.tint,
            popups_see_through: Popups::NORMAL.see_through,
        };
        settings.set_look(&Look::NORMAL);
        settings.edge = None;
        settings
    }
}

impl Settings {
    pub fn look(&self) -> Look {
        let style: Option<Style> = serde_json::from_value(self.style.clone().into()).ok();
        // The color is saved as #AARRGGBB.
        let color = self.color.trim().strip_prefix('#').and_then(|c| read_hex(c.get(c.len().checked_sub(6)?..)?));
        match (style, color) {
            (Some(style), Some(color)) => {
                let shape = match (self.is_floating, self.is_split) {
                    (true, true) => Shape::Split,
                    (true, false) => Shape::Floating,
                    _ => Shape::Full,
                };
                // Before version 0.5, glass as wide as the screen never had an edge.
                let had_none = shape == Shape::Full && style != Style::Normal;
                Look {
                    style,
                    color,
                    tint: self.tint.clamp(0.0, 1.0),
                    shape,
                    gap: self.gap.clamp(GAP.0, GAP.1),
                    corner: self.corner.clamp(CORNER.0, CORNER.1),
                    edge: self.edge.unwrap_or(if had_none { Rim::None } else { Rim::Line }),
                    glow: self.glow.clamp(0.0, 1.0),
                }
            }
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
        self.edge = Some(look.edge);
        self.glow = look.glow;
    }

    pub fn corner(&self) -> Corner {
        Corner {
            clock: self.clock,
            shows_seconds: self.clock_seconds,
            shows_date: self.clock_date,
            glows: self.clock_glow,
            hides_arrow: self.hide_arrow,
            hides_language: self.hide_language,
            popups: self.popups.unwrap_or_else(|| self.old_popups()).within_limits(),
        }
    }

    fn old_popups(&self) -> Popups {
        Popups {
            style: if self.glass_popups { Style::Blur } else { Style::Normal },
            edge: if self.popups_glow { Rim::Glowbar } else { Rim::Line },
            tint: self.popups_tint,
            see_through: self.popups_see_through,
            ..Popups::NORMAL
        }
    }

    pub fn set_corner(&mut self, corner: &Corner) {
        self.clock = corner.clock;
        self.clock_seconds = corner.shows_seconds;
        self.clock_date = corner.shows_date;
        self.clock_glow = corner.glows;
        self.hide_arrow = corner.hides_arrow;
        self.hide_language = corner.hides_language;
        self.popups = Some(corner.popups);
    }

    /// Puts the options for the window back to how they came. Your taskbar's look is kept.
    pub fn reset(&mut self) {
        let fresh = Self::default();
        self.start_hidden = fresh.start_hidden;
        self.keep_running_when_closed = fresh.keep_running_when_closed;
        self.use_glass = fresh.use_glass;
        self.transparency = fresh.transparency;
        self.ambient_glow = fresh.ambient_glow;
        self.updates = fresh.updates;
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
            // To a spare file first, so a PC that switches off halfway never leaves half a file behind.
            let spare = path.with_extension("json.new");
            if fs::write(&spare, &text).and_then(|_| fs::rename(&spare, &path)).is_err() {
                let _ = fs::remove_file(&spare);
                let _ = fs::write(&path, text);
            }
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
        assert_eq!((look.edge, look.glow), (Rim::Line, 0.5));
        assert_eq!(settings.corner(), Corner::NORMAL);
        // The same glass, but as wide as the screen
        let wide: Settings = serde_json::from_str(&old.replace(r#""IsFloating": true"#, r#""IsFloating": false"#)).unwrap();
        assert_eq!((wide.look().shape, wide.look().edge), (Shape::Full, Rim::None));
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
        let popups = Popups {
            style: Style::Clear,
            start: false,
            edge: Rim::Rainbow,
            corner: 20.0,
            has_own_color: true,
            color: crate::ui::paint::rgb(0x9000FF),
            see_through: 0.9,
            ..Popups::NORMAL
        };
        let corner = Corner { clock: ClockStyle::Big, shows_seconds: true, shows_date: false, glows: true, hides_arrow: true, hides_language: true, popups };
        let mut settings = Settings::default();
        settings.set_corner(&corner);
        let again: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(again.corner(), corner);
    }

    #[test]
    fn reads_the_pop_ups_from_version_0_3() {
        let old = r##"{ "Style": "Clear", "Color": "#FF04FFAF", "GlassPopups": true, "PopupsGlow": false, "PopupsTint": 0.0, "PopupsSeeThrough": 1.0 }"##;
        let mut settings: Settings = serde_json::from_str(old).unwrap();
        let popups = settings.corner().popups;
        assert_eq!(popups, Popups { style: Style::Blur, edge: Rim::Line, tint: 0.0, see_through: 1.0, ..Popups::NORMAL });
        settings.set_corner(&settings.corner());
        let again: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(again.corner().popups, popups);
    }

    #[test]
    fn keeps_strange_pop_ups_within_limits() {
        let strange = r##"{ "Popups": { "Style": "Blur", "Corner": 900, "Glow": -3, "Color": "pink" } }"##;
        let settings: Settings = serde_json::from_str(strange).unwrap();
        assert_eq!(settings.corner().popups, Popups { style: Style::Blur, corner: 24.0, glow: 0.0, ..Popups::NORMAL });
    }
}
