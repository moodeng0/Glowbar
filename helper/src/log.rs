//! A log in the temp folder, for finding problems. Glowbar has to ask for it.

use crate::windows::GetLocalTime;
use std::{fmt::Arguments, fs::OpenOptions, io::Write, sync::atomic::{AtomicBool, Ordering::Relaxed}};

pub static KEEP: AtomicBool = AtomicBool::new(false);

pub fn write(line: Arguments) {
    if !KEEP.load(Relaxed) {
        return;
    }
    let mut now = Default::default();
    unsafe { GetLocalTime(&mut now) };
    let path = std::env::temp_dir().join("Glowbar helper.log");
    if let Ok(mut file) = OpenOptions::new().append(true).create(true).open(path) {
        let _ = writeln!(file, "{:02}:{:02}:{:02}.{:03} {line}", now.wHour, now.wMinute, now.wSecond, now.wMilliseconds);
    }
}

#[macro_export]
macro_rules! log {
    ($($part:tt)*) => { $crate::log::write(format_args!($($part)*)) };
}
