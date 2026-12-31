//! Puts Glowbar on this PC, and takes it off again. The installer and the app are the same file:
//! a downloaded copy shows the installer, and the installed copy runs the app.

use crate::{
    settings::{Settings, set_starts_with_windows},
    system::{self, Folder, Value},
    taskbar::helper,
};
use std::{
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::channel,
    thread::{self, sleep},
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ACCESS_DENIED},
        System::{Com::*, Threading::*},
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::*,
};

/// Windows starts Glowbar with this word when you click Uninstall.
pub const REMOVE: &str = "--uninstall";

// ---- Signals between copies of Glowbar. Version 0.1 uses the same names, so it can be updated. ----

/// Test copies have names of their own, so they never disturb the real one.
const fn signal(name: PCWSTR, for_tests: PCWSTR) -> PCWSTR {
    if cfg!(feature = "film") { for_tests } else { name }
}

/// The app exits when it hears this.
pub const CLOSE_SIGNAL: PCWSTR = signal(w!("Glowbar.Close"), w!("GlowbarTest.Close"));
/// The app shows its window.
pub const OPEN_SIGNAL: PCWSTR = signal(w!("Glowbar.Open"), w!("GlowbarTest.Open"));
/// Setup shows its window.
pub const SETUP_SIGNAL: PCWSTR = signal(w!("Glowbar.Setup"), w!("GlowbarTest.Setup"));

/// Windows shows everything listed here under Settings > Apps.
fn apps_list() -> String {
    format!(r"{}\Uninstall\Glowbar", system::WINDOWS)
}

/// Windows runs everything listed here once, the next time you sign in. Up to version 0.4 there could be something of
/// Glowbar's in it.
fn next_sign_in() -> String {
    format!(r"{}\RunOnce", system::WINDOWS)
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Your own user folder, so Glowbar doesn't need administrator permission.
fn folder() -> PathBuf {
    system::folder(Folder::Local).join("Programs").join("Glowbar")
}

fn app() -> PathBuf {
    folder().join("Glowbar.exe")
}

fn shortcut_in(place: Folder) -> PathBuf {
    system::folder(place).join("Glowbar.lnk")
}

fn this_file() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// True for a finished copy that isn't the installed one, such as a download.
/// While you're building Glowbar, cargo has a file of its own next to it, and then it just runs as the app.
pub fn is_setup_copy() -> bool {
    !is_installed_copy() && !this_file().with_file_name(".cargo-lock").exists()
}

pub fn is_installed_copy() -> bool {
    // The same file can be written in more than one way, so let Windows look it up.
    matches!((this_file().canonicalize(), app().canonicalize()), (Ok(this), Ok(app)) if this == app)
}

pub fn size() -> u64 {
    this_file().metadata().map_or(0, |m| m.len())
}

pub fn is_installed() -> bool {
    app().exists()
}

pub fn installed_version() -> Option<String> {
    match system::read(&apps_list(), "DisplayVersion") {
        Some(Value::Text(version)) => Some(version),
        _ => None,
    }
}

pub fn has_desktop_shortcut() -> bool {
    shortcut_in(Folder::Desktop).exists()
}

/// Says which step went wrong, and what Windows says about it.
fn explain(step: &str) -> impl FnOnce(io::Error) -> String {
    move |problem| {
        let words = problem.to_string();
        format!("{step}: {}", words.split(" (os error").next().unwrap_or_default())
    }
}

// ---- Installing ----

/// Stops with a few words about what's wrong if it can't. `say` hears what it's doing.
pub fn install(starts_with_windows: bool, on_desktop: bool, say: &dyn Fn(&'static str)) -> std::result::Result<(), String> {
    say("Getting ready…");
    close_running_copy()?;
    say("Copying Glowbar…");
    clear_leftovers();
    fs::create_dir_all(folder()).map_err(explain("Couldn't make a folder for Glowbar"))?;
    // Copy to a spare name first, so stopping halfway never leaves a broken app behind.
    let spare = app().with_extension("exe.new");
    // Reading and writing it ourselves leaves out the "this came from the internet" mark.
    let bytes = fs::read(this_file()).map_err(explain("Couldn't read the setup file"))?;
    let done = fs::write(&spare, bytes).map_err(explain("Couldn't save Glowbar on this PC"));
    let done = done.and_then(|_| replace(&app(), &spare).map_err(explain("Couldn't put the new Glowbar in place")));
    if done.is_err() {
        let _ = fs::remove_file(&spare);
    }
    done?;

    say("Adding Glowbar to Windows…");
    system::remove(&next_sign_in(), "Glowbar"); // it was removed before, and is wanted again
    set_starts_with_windows(starts_with_windows, &app());
    add_to_apps_list();
    delete_old_files();
    // Some antivirus apps hold a new shortcut up until you answer a question.
    let (tell, result) = channel();
    thread::spawn(move || _ = tell.send(add_shortcuts(on_desktop)));
    result.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| {
        Err("Glowbar is installed, but adding its shortcuts got stuck. An antivirus app may be waiting for an answer.".into())
    })
}

/// Glowbar works without any of these, so it tries both.
fn add_shortcuts(on_desktop: bool) -> std::result::Result<(), String> {
    unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let menu = make_shortcut(&shortcut_in(Folder::StartMenu));
    let desktop = if on_desktop {
        make_shortcut(&shortcut_in(Folder::Desktop))
    } else {
        let _ = fs::remove_file(shortcut_in(Folder::Desktop));
        Ok(())
    };
    menu.map_err(|e| explain("Glowbar is installed, but it couldn't be added to the Start menu")(e.into()))?;
    desktop.map_err(|e| explain("Glowbar is installed, but its desktop shortcut couldn't be made")(e.into()))
}

/// Puts the new copy where the old one is.
fn replace(app: &Path, new: &Path) -> io::Result<()> {
    // The old file stays locked for a moment after the app closes.
    for _ in 0..10 {
        if fs::rename(new, app).is_ok() {
            return Ok(());
        }
        sleep(Duration::from_millis(250));
    }
    fs::metadata(new)?; // if something took the new one away, keep the old one
    // Windows never replaces a program that's still running, such as a copy that got stuck. But it can be moved.
    let old = move_away(app)?;
    fs::rename(new, app).inspect_err(|_| _ = fs::rename(&old, app))
}

/// Where files go that can't be deleted yet, because something still uses them. Windows cleans this folder up too.
fn leftovers() -> PathBuf {
    system::folder(Folder::Local).join("Temp").join("Glowbar")
}

fn move_away(file: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(leftovers())?;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let free = (1..).map(|number| leftovers().join(format!("Old {number} {name}"))).find(|path| !path.exists()).unwrap_or_default();
    fs::rename(file, &free)?;
    Ok(free)
}

/// Deletes what isn't used anymore.
pub fn clear_leftovers() {
    for old in fs::read_dir(leftovers()).into_iter().flatten().flatten() {
        let _ = fs::remove_file(old.path());
    }
    let _ = fs::remove_dir(leftovers());
}

fn make_shortcut(path: &Path) -> Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(app().as_os_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(folder().as_os_str()))?;
        link.SetDescription(w!("Change how your taskbar looks"))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(path.as_os_str()), true)
    }
}

fn add_to_apps_list() {
    let text = |words: String| Value::Text(words);
    let app = app();
    for (name, value) in [
        ("DisplayName", text("Glowbar".into())),
        ("DisplayVersion", text(VERSION.into())),
        ("DisplayIcon", text(app.display().to_string())),
        ("Publisher", text("Glowware".into())),
        ("InstallLocation", text(folder().display().to_string())),
        ("UninstallString", text(format!("\"{}\" {REMOVE}", app.display()))),
        ("EstimatedSize", Value::Number((size() / 1024) as u32)), // in KB
        ("NoModify", Value::Number(1)),
        ("NoRepair", Value::Number(1)),
    ] {
        system::write(&apps_list(), name, value);
    }
}

/// Version 0.1 was made with .NET, which unpacked a few files into the temp folder.
fn delete_old_files() {
    if cfg!(feature = "film") {
        return; // a test copy leaves the real one alone
    }
    for name in ["Glowbar", "GlowbarSetup"] {
        let _ = fs::remove_dir_all(std::env::temp_dir().join(".net").join(name));
    }
}

/// Opens the installed app the way clicking its shortcut would, even if setup is running as administrator.
pub fn open_app() {
    let _ = Command::new("explorer.exe").raw_arg(format!("\"{}\"", app().display())).spawn();
}

// ---- Updating from inside the app ----

/// Passed to a new version when it takes the place of an old one.
pub const UPDATED: &str = "--updated";
/// Then it stays in the tray, because the old one was there too.
pub const HIDDEN: &str = "--hidden";

/// Where a new version waits before it takes the place of the old one.
pub fn new_app() -> PathBuf {
    app().with_extension("exe.new")
}

/// Puts the new version where this one is and starts it. Windows lets a program move while it's running, so this one
/// carries on until the new one closes it. If that doesn't happen, everything goes back to how it was, and this says
/// what went wrong.
pub fn switch_to_new(is_hidden: bool) -> String {
    const FAILED: &str = "Windows didn't let it put the new version in place. You still have the old one.";
    let app = app();
    let Ok(old) = move_away(&app) else { return FAILED.into() };
    let go_back = || {
        let _ = fs::remove_file(&app);
        let _ = fs::rename(&old, &app);
    };
    if fs::rename(new_app(), &app).is_err() {
        go_back();
        return FAILED.into();
    }
    let started = Command::new(&app).args([UPDATED, HIDDEN].into_iter().take(1 + is_hidden as usize)).spawn();
    if let Ok(mut new) = started {
        for _ in 0..120 {
            if !matches!(new.try_wait(), Ok(None)) {
                break; // it stopped by itself, so something is wrong with it
            }
            sleep(Duration::from_millis(250));
        }
        let _ = new.kill();
        let _ = new.wait();
    }
    go_back();
    "The new version didn't start, so you still have the old one.".into()
}

/// The first thing a new version does: close the old one and take its place in Windows' list of apps. False if the old
/// one is still there.
pub fn take_over() -> bool {
    let is_alone = close_running_copy().is_ok();
    if is_alone {
        add_to_apps_list();
    }
    is_alone
}

// ---- Removing ----

pub fn remove(also_settings: bool, say: &dyn Fn(&'static str)) -> std::result::Result<(), String> {
    say("Putting the normal taskbar back…");
    close_running_copy()?;
    say("Removing Glowbar…");
    clear_leftovers();
    // This is the program that's running now. It can't delete itself, but it can move out of the way.
    if app().exists() {
        move_away(&app()).map_err(explain("Couldn't remove Glowbar"))?;
    }
    let _ = fs::remove_dir(folder()); // stays if there's something of yours in it
    set_starts_with_windows(false, &app());
    let _ = fs::remove_file(shortcut_in(Folder::StartMenu));
    let _ = fs::remove_file(shortcut_in(Folder::Desktop));
    if also_settings {
        Settings::delete_all();
    }
    delete_old_files();
    // Windows Explorer keeps the helper open until it closes.
    for file in fs::read_dir(helper::folder()).into_iter().flatten().flatten().map(|file| file.path()) {
        if fs::remove_file(&file).is_err() {
            let _ = move_away(&file);
        }
    }
    let _ = fs::remove_dir(helper::folder());
    system::remove_all(&apps_list());
    Ok(())
}

// ---- Closing the copy that's running now ----

fn close_running_copy() -> std::result::Result<(), String> {
    /// True if a copy is listening for it, or nothing if we're not allowed to know.
    fn has(signal: PCWSTR, sends: bool) -> Option<bool> {
        unsafe {
            match OpenEventW(EVENT_MODIFY_STATE, false, signal) {
                Ok(event) => {
                    if sends {
                        let _ = SetEvent(event);
                    }
                    let _ = CloseHandle(event);
                    Some(true)
                }
                Err(problem) if problem.code() == ERROR_ACCESS_DENIED.to_hresult() => None, // it was started as administrator
                Err(_) => Some(false),
            }
        }
    }
    if has(CLOSE_SIGNAL, true).is_some() {
        // It waits for Windows Explorer to put the normal taskbar back, and that can be busy.
        for _ in 0..80 {
            if has(OPEN_SIGNAL, false) == Some(false) {
                return Ok(());
            }
            sleep(Duration::from_millis(200));
        }
    }
    Err("Glowbar is still open. Right-click its icon near the clock, click Exit, then try again.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_copy_replaces_the_old_one() {
        let here = std::env::temp_dir().join(format!("glowbar-replace-{}", std::process::id()));
        fs::create_dir_all(&here).unwrap();
        let (app, new) = (here.join("app"), here.join("new"));
        fs::write(&app, "old").unwrap();
        assert!(replace(&app, &new).is_err());
        assert_eq!(fs::read_to_string(&app).unwrap(), "old", "without a new one, the old one stays");
        fs::write(&new, "new").unwrap();
        replace(&app, &new).unwrap();
        assert_eq!((fs::read_to_string(&app).unwrap().as_str(), new.exists()), ("new", false));
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn problems_say_which_step_it_was() {
        let words = explain("Couldn't save Glowbar on this PC")(io::Error::from_raw_os_error(5));
        assert!(words.starts_with("Couldn't save Glowbar on this PC: ") && !words.contains("os error"), "{words}");
    }
}
