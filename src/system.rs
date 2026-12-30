//! Small things Windows does for us: settings in the registry, the clipboard, folders.

use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HGLOBAL},
        System::{Com::CoTaskMemFree, DataExchange::*, Memory::*, Registry::*, Threading::*},
        UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
    },
    core::*,
};

// ---- Folders ----

#[derive(Clone, Copy)]
pub enum Folder {
    /// Settings that belong to the person
    Roaming,
    /// Files that belong to this PC
    Local,
    StartMenu,
    Desktop,
}

pub fn folder(which: Folder) -> PathBuf {
    // Test copies keep everything in a folder of their own.
    #[cfg(feature = "film")]
    if let Some(folder) = std::env::var_os("GLOWBAR_TEST_FOLDER") {
        let folder = PathBuf::from(folder).join(["Roaming", "Local", "Start menu", "Desktop"][which as usize]);
        let _ = std::fs::create_dir_all(&folder);
        return folder;
    }
    let id = match which {
        Folder::Roaming => FOLDERID_RoamingAppData,
        Folder::Local => FOLDERID_LocalAppData,
        Folder::StartMenu => FOLDERID_Programs,
        Folder::Desktop => FOLDERID_Desktop,
    };
    unsafe {
        let Ok(path) = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) else { return PathBuf::new() };
        let text = path.to_string().unwrap_or_default();
        CoTaskMemFree(Some(path.0 as _));
        text.into()
    }
}

/// Windows 11 has a number for every version, such as 22621.
pub fn windows_version() -> u32 {
    match read_from(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber") {
        Some(Value::Text(number)) => number.parse().unwrap_or(0),
        _ => 0,
    }
}

/// For example "explorer.exe".
pub fn program_name(process: u32) -> Option<String> {
    unsafe {
        let program = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let (mut path, mut length) = ([0u16; 1024], 1024);
        let got = QueryFullProcessImageNameW(program, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        let _ = CloseHandle(program);
        got.ok()?;
        Some(String::from_utf16_lossy(&path[..length as usize]).rsplit('\\').next()?.to_string())
    }
}

// ---- The registry, only the part that belongs to this person ----

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(u32),
}

/// Where Windows keeps its settings for this person
pub const WINDOWS: &str = if cfg!(feature = "film") { r"Software\GlowbarTest" } else { r"Software\Microsoft\Windows\CurrentVersion" };

pub fn read(key: &str, name: &str) -> Option<Value> {
    read_from(HKEY_CURRENT_USER, key, name)
}

fn read_from(root: HKEY, key: &str, name: &str) -> Option<Value> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    unsafe {
        let mut kind = REG_VALUE_TYPE::default();
        let mut size = 0;
        if RegGetValueW(root, &key, &name, RRF_RT_REG_SZ | RRF_RT_REG_DWORD, Some(&mut kind), None, Some(&mut size)) != ERROR_SUCCESS {
            return None;
        }
        let mut bytes = vec![0u8; size as usize];
        if RegGetValueW(root, &key, &name, RRF_RT_REG_SZ | RRF_RT_REG_DWORD, Some(&mut kind), Some(bytes.as_mut_ptr() as _), Some(&mut size)) != ERROR_SUCCESS {
            return None;
        }
        if kind == REG_DWORD {
            return Some(Value::Number(u32::from_ne_bytes(bytes.get(..4)?.try_into().ok()?)));
        }
        let wide: Vec<u16> = bytes[..size as usize].as_chunks::<2>().0.iter().map(|b| u16::from_ne_bytes(*b)).collect();
        Some(Value::Text(String::from_utf16_lossy(&wide).trim_end_matches('\0').to_string()))
    }
}

pub fn write(key: &str, name: &str, value: Value) {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let (kind, bytes) = match value {
        Value::Number(n) => (REG_DWORD, n.to_ne_bytes().to_vec()),
        Value::Text(text) => (REG_SZ, text.encode_utf16().chain([0]).flat_map(u16::to_ne_bytes).collect()),
    };
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, kind.0, Some(bytes.as_ptr() as _), bytes.len() as u32);
    }
}

pub fn remove(key: &str, name: &str) {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name);
    }
}

pub fn remove_all(key: &str) {
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key));
    }
}

// ---- The time ----

pub mod time {
    use super::*;
    use windows::Win32::{Foundation::SYSTEMTIME, Globalization::*, System::SystemInformation::GetLocalTime};

    /// Now. In videos the clock can stand still, with GLOWBAR_CLOCK="2026 12 30 10 24 0".
    fn moment() -> SYSTEMTIME {
        #[cfg(feature = "film")]
        if let Ok(text) = std::env::var("GLOWBAR_CLOCK") {
            let mut n = text.split(' ').map(|n| n.parse().unwrap_or(0));
            let mut next = || n.next().unwrap_or(0);
            return SYSTEMTIME { wYear: next(), wMonth: next(), wDay: next(), wHour: next(), wMinute: next(), wSecond: next(), ..Default::default() };
        }
        unsafe { GetLocalTime() }
    }

    fn read(options: TIME_FORMAT_FLAGS) -> String {
        let mut text = [0u16; 80];
        let length = unsafe { GetTimeFormatEx(PCWSTR::null(), options, Some(&moment()), None, Some(&mut text)) };
        String::from_utf16_lossy(&text[..(length.max(1) - 1) as usize]).trim().to_string()
    }

    /// The time the way Windows is set up to write it. The marker is AM or PM, if you use those.
    pub fn now(seconds: bool, marker: bool) -> String {
        let mut options = TIME_FORMAT_FLAGS(0);
        if !seconds {
            options |= TIME_NOSECONDS;
        }
        if !marker {
            options |= TIME_NOTIMEMARKER;
        }
        read(options)
    }

    /// Hours, minutes and seconds.
    pub fn part(at: usize) -> String {
        read(TIME_NOTIMEMARKER).split(|c: char| !c.is_ascii_digit()).nth(at).unwrap_or_default().to_string()
    }

    /// The date in the user's language, for example "ddd d MMM". Without a format it's the short one, all numbers.
    pub fn date(format: &str) -> String {
        let (mut text, wide) = ([0u16; 80], HSTRING::from(format));
        let (options, format) = if format.is_empty() { (DATE_SHORTDATE, PCWSTR::null()) } else { (ENUM_DATE_FORMATS_FLAGS(0), PCWSTR(wide.as_ptr())) };
        let length = unsafe { GetDateFormatEx(PCWSTR::null(), options, Some(&moment()), format, Some(&mut text), PCWSTR::null()) };
        String::from_utf16_lossy(&text[..(length.max(1) - 1) as usize])
    }
}

// ---- The clipboard ----

const TEXT: u32 = 13;

pub fn copy(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let place = GlobalLock(memory) as *mut u16;
            if !place.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), place, wide.len());
                let _ = GlobalUnlock(memory);
                let _ = SetClipboardData(TEXT, Some(HANDLE(memory.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn paste() -> String {
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let mut text = String::new();
        if let Ok(data) = GetClipboardData(TEXT) {
            let memory = HGLOBAL(data.0);
            let place = GlobalLock(memory) as *const u16;
            if !place.is_null() {
                let most = GlobalSize(memory) / 2;
                let wide = std::slice::from_raw_parts(place, most);
                let end = wide.iter().position(|&c| c == 0).unwrap_or(most);
                text = String::from_utf16_lossy(&wide[..end]);
                let _ = GlobalUnlock(memory);
            }
        }
        let _ = CloseClipboard();
        text
    }
}
