//! The notes Glowbar and its helper leave for each other, in memory they both can see.
//! Both programs use this same file, so they always agree.

#![allow(dead_code)] // each of the two uses its own part

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::SeqCst};

/// Windows starts the helper by this id: {5B0A3D52-6C0B-4B0E-9C57-0F6E2A7D41B8}
pub const HELPER_ID: u128 = 0x5B0A3D52_6C0B_4B0E_9C57_0F6E2A7D41B8;

/// Explorer keeps an old helper until it restarts, so raise this after any change to the helper.
/// Each version has its own notes, so an old one just sleeps.
pub const VERSION: i32 = 10;

/// The full name of one of the shared things:
/// - "Notes": the memory itself
/// - "Asked" and "Answered": wake the other one up
/// - "Here": Glowbar holds on to it while it runs. When the helper can take it, Glowbar is gone.
pub fn name(process: u32, what: &str) -> String {
    let version = option_env!("GLOWBAR_DEV").unwrap_or("10");
    format!("Local\\Glowbar.{version}.{process}.{what}")
}

macro_rules! notes {
    ($($(#[$doc:meta])* $field:ident: $kind:ty,)*) => {
        #[repr(C)]
        pub struct Notes { $($(#[$doc])* pub $field: $kind,)* }
    };
}

notes! {
    /// helper: which version is running
    version: AtomicI32,
    /// helper: how many taskbars or panels it drew on
    found: AtomicI32,
    /// helper: the last request it finished
    answered: AtomicI32,
    /// Glowbar: goes up with every request
    asked: AtomicI32,
    /// Glowbar: goes up when the helper should look for the taskbars again
    look_again: AtomicI32,
    /// Glowbar: 1 to write a log in the temp folder, for finding problems
    keep_log: AtomicI32,

    /// Glowbar: one of the styles below
    style: AtomicI32,
    /// Glowbar: how strong, red, green, blue
    color: AtomicU32,
    /// Glowbar: space around the bar. 0 fills the whole taskbar
    gap: AtomicI32,
    /// Glowbar: how round the corners are
    corner: AtomicI32,
    /// Glowbar: one of the edges below
    edge: AtomicI32,
    /// Glowbar: how strong a glowing edge is, up to 100
    glow: AtomicI32,
    /// Glowbar: 1 to put the apps and the clock on their own pieces of glass
    split: AtomicI32,
    /// Glowbar: the side of the screen the taskbar is on
    side: AtomicI32,
    /// Glowbar: one of the clocks below
    clock: AtomicI32,
    /// Glowbar: what the clock shows and what's hidden, added up from the list below
    corner_options: AtomicI32,

    /// Glowbar: one of the styles, for the pop-ups
    popup_style: AtomicI32,
    /// Glowbar: which pop-ups get it, added up from the list below
    popup_which: AtomicI32,
    /// Glowbar: how strong, red, green, blue
    popup_color: AtomicU32,
    /// Glowbar: how much they hide what's behind them, up to 100
    popup_cover: AtomicI32,
    /// Glowbar: how round their corners are
    popup_corner: AtomicI32,
    /// Glowbar: one of the edges below
    popup_edge: AtomicI32,
    /// Glowbar: the same as for the taskbar
    popup_glow: AtomicI32,
}

pub mod style {
    pub const NORMAL: i32 = 0;
    pub const CLEAR: i32 = 1;
    pub const BLUR: i32 = 2;
    pub const SOLID: i32 = 3;
}

pub mod side {
    pub const LEFT: i32 = 0;
    pub const TOP: i32 = 1;
    pub const RIGHT: i32 = 2;
    pub const BOTTOM: i32 = 3;
}

pub mod clock {
    pub const WINDOWS: i32 = 0;
    pub const BOLD: i32 = 1;
    pub const ONE_LINE: i32 = 2;
    pub const BIG: i32 = 3;
}

pub mod option {
    pub const SECONDS: i32 = 1;
    pub const NO_DATE: i32 = 2;
    pub const GLOW: i32 = 4;
    pub const HIDE_ARROW: i32 = 8;
    pub const HIDE_LANGUAGE: i32 = 16;
}

pub mod which {
    pub const START: i32 = 1;
    pub const QUICK_SETTINGS: i32 = 2;
    /// And the calendar
    pub const NOTIFICATIONS: i32 = 4;
    pub const HIDDEN_ICONS: i32 = 8;
}

pub mod edge {
    pub const NONE: i32 = 0;
    pub const LINE: i32 = 1;
    /// A glow in the logo's colors
    pub const GLOWBAR: i32 = 2;
    /// A glow in the color you picked
    pub const COLOR: i32 = 3;
    pub const RAINBOW: i32 = 4;
}

/// One look, read out of the notes in one go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub style: i32,
    pub color: u32,
    pub gap: i32,
    pub corner: i32,
    pub edge: i32,
    pub glow: i32,
    pub split: bool,
    pub side: i32,
    pub clock: i32,
    pub options: i32,
    pub popup: Popup,
}

/// How the pop-ups look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Popup {
    pub style: i32,
    pub which: i32,
    pub color: u32,
    pub cover: i32,
    pub corner: i32,
    pub edge: i32,
    pub glow: i32,
}

impl Look {
    pub fn read(notes: &Notes) -> Self {
        Self {
            style: notes.style.load(SeqCst),
            color: notes.color.load(SeqCst),
            gap: notes.gap.load(SeqCst),
            corner: notes.corner.load(SeqCst),
            edge: notes.edge.load(SeqCst),
            glow: notes.glow.load(SeqCst),
            split: notes.split.load(SeqCst) != 0,
            side: notes.side.load(SeqCst),
            clock: notes.clock.load(SeqCst),
            options: notes.corner_options.load(SeqCst),
            popup: Popup {
                style: notes.popup_style.load(SeqCst),
                which: notes.popup_which.load(SeqCst),
                color: notes.popup_color.load(SeqCst),
                cover: notes.popup_cover.load(SeqCst),
                corner: notes.popup_corner.load(SeqCst),
                edge: notes.popup_edge.load(SeqCst),
                glow: notes.popup_glow.load(SeqCst),
            },
        }
    }

    pub fn write(&self, notes: &Notes) {
        notes.style.store(self.style, SeqCst);
        notes.color.store(self.color, SeqCst);
        notes.gap.store(self.gap, SeqCst);
        notes.corner.store(self.corner, SeqCst);
        notes.edge.store(self.edge, SeqCst);
        notes.glow.store(self.glow, SeqCst);
        notes.split.store(self.split as i32, SeqCst);
        notes.side.store(self.side, SeqCst);
        notes.clock.store(self.clock, SeqCst);
        notes.corner_options.store(self.options, SeqCst);
        notes.popup_style.store(self.popup.style, SeqCst);
        notes.popup_which.store(self.popup.which, SeqCst);
        notes.popup_color.store(self.popup.color, SeqCst);
        notes.popup_cover.store(self.popup.cover, SeqCst);
        notes.popup_corner.store(self.popup.corner, SeqCst);
        notes.popup_edge.store(self.popup.edge, SeqCst);
        notes.popup_glow.store(self.popup.glow, SeqCst);
    }

    /// True if there's nothing to draw at all.
    pub fn is_normal(&self) -> bool {
        self.style == style::NORMAL && self.clock == clock::WINDOWS && self.options == 0 && self.popup.style == style::NORMAL
    }
}
