//! Where the taskbar is. Windows does the moving and remembers it, the same as when you change it in Windows Settings.

use crate::system::{self, Value};
use std::{thread::sleep, time::Duration};
use windows::Win32::UI::Shell::{ABM_GETTASKBARPOS, APPBARDATA, SHAppBarMessage};

/// A side of the screen. These are Windows' own numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

impl Edge {
    pub const ALL: [(Edge, &str); 4] = [(Edge::Left, "Left"), (Edge::Top, "Top"), (Edge::Right, "Right"), (Edge::Bottom, "Bottom")];

    pub fn is_upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }

    /// Where the taskbar really is, not just where the setting says it should be.
    pub fn now() -> Self {
        let mut bar = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        match unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut bar) } {
            0 => Edge::Bottom,
            _ => Edge::ALL.get(bar.uEdge as usize).map_or(Edge::Bottom, |e| e.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub edge: Edge,
    /// True for icons in the middle, false for icons at the start
    pub is_centered: bool,
}

const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const EDGE: &str = "TaskbarLocation";
const CENTER: &str = "TaskbarAl";

impl Place {
    pub fn now() -> Self {
        let is_centered = !matches!(system::read(SETTINGS, CENTER), Some(Value::Number(0)));
        Self { edge: Edge::now(), is_centered }
    }

    /// Moves the taskbar, which takes a moment. Returns false if this version of Windows can't put it there.
    pub fn apply(self) -> bool {
        // The taskbar watches these settings, so it moves as soon as they change.
        let has_moved = self.edge == Edge::now() || self.move_to_edge();
        // Always the icons last, and not right away. If both change at once, Windows can leave the buttons drawn sideways.
        if self.is_centered != Place::now().is_centered {
            system::write(SETTINGS, CENTER, Value::Number(self.is_centered as u32));
        }
        has_moved
    }

    fn move_to_edge(self) -> bool {
        let before = system::read(SETTINGS, EDGE);
        system::write(SETTINGS, EDGE, Value::Number(self.edge as u32));
        for _ in 0..40 {
            sleep(Duration::from_millis(50));
            if self.edge == Edge::now() {
                sleep(Duration::from_millis(500)); // let the buttons settle
                return true;
            }
        }
        match before {
            Some(value) => system::write(SETTINGS, EDGE, value),
            None => system::remove(SETTINGS, EDGE),
        }
        false
    }
}
