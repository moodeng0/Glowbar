//! Glowbar's helper. Other programs can't reach the background Windows 11 paints on the taskbar, so this small file
//! runs inside Windows Explorer. When Glowbar asks, it hides that background and puts glass in its place, and it can
//! draw the clock its own way. The same file can run in the programs behind the Start menu, quick settings
//! and the notification centre, to give those glass too. It does nothing else.
//!
//! If Glowbar closes for any reason, even a crash, the normal taskbar comes back by itself.
#![allow(non_snake_case)]

/// The Windows interfaces, written by build.rs.
#[allow(warnings, clippy::all)]
mod windows {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}
mod bar;
mod clock;
mod entry;
mod glass;
mod listen;
mod log;
mod notes;
mod popup;
mod search;
mod shade;
mod xaml;

/// Runs something of ours without ever letting a problem in it reach Explorer.
fn safely<T>(what: &str, work: impl FnOnce() -> windows_core::Result<T>) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            log::write(format_args!("{what}: {:08X}", error.code().0));
            None
        }
        Err(_) => {
            log::write(format_args!("{what}: stopped halfway"));
            None
        }
    }
}
