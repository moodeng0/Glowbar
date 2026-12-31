//! Talks to the small helper that runs inside Windows Explorer (see the "helper" folder). The helper hides the
//! background Windows 11 paints on the taskbar and draws glass in its place.
//! The programs behind quick settings and the notification center can have a helper of their own.

use super::notes::{self, HELPER_ID, Look, Notes, VERSION};
use crate::system::{self, Folder};
use std::{
    fs,
    hash::{DefaultHasher, Hasher},
    path::{Path, PathBuf},
    sync::{OnceLock, atomic::Ordering::SeqCst},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        Storage::FileSystem::*,
        System::{Memory::*, Threading::*},
    },
    core::*,
};

/// Made by build.ps1.
static HELPER: &[u8] = include_bytes!(env!("GLOWBAR_HELPER"));

/// "ALL APPLICATION PACKAGES": the programs Windows keeps in a sandbox. The notification center is one of those.
const SANDBOXED: &str = "S-1-15-2-1";

pub fn folder() -> PathBuf {
    system::folder(Folder::Local).join("Glowbar")
}

/// Explorer needs the helper as a real file, so save it once. The name changes with its contents.
pub fn file() -> Option<&'static Path> {
    static FILE: OnceLock<PathBuf> = OnceLock::new();
    if FILE.get().is_none() {
        let _ = FILE.set(save_file()?); // if it didn't work now, it can the next time
    }
    FILE.get().map(PathBuf::as_path)
}

fn save_file() -> Option<PathBuf> {
    let mut hash = DefaultHasher::new();
    hash.write(HELPER);
    let folder = folder();
    let path = folder.join(format!("helper-{:08x}.dll", hash.finish() as u32));
    fs::create_dir_all(&folder).ok()?;
    if fs::read(&path).ok().as_deref() != Some(HELPER) {
        fs::write(&path, HELPER).ok()?;
    }
    let _ = let_sandboxed_read(&path);
    for old in fs::read_dir(&folder).ok()?.flatten() {
        let name = old.file_name().to_string_lossy().to_string();
        if old.path() != path && name.starts_with("helper-") && name.ends_with(".dll") {
            let _ = fs::remove_file(old.path()); // fails while Explorer still has it open
        }
    }
    Some(path)
}

/// Adds "sandboxed programs may read this" to a file's permissions, and leaves the rest as it is.
fn let_sandboxed_read(path: &Path) -> Result<()> {
    unsafe {
        let path = HSTRING::from(path.as_os_str());
        let (mut old, mut new) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (mut all, mut who) = (PSECURITY_DESCRIPTOR::default(), PSID::default());
        GetNamedSecurityInfoW(&path, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, Some(&mut old), None, &mut all).ok()?;
        ConvertStringSidToSidW(&HSTRING::from(SANDBOXED), &mut who)?;
        let access = EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_GENERIC_READ.0 | FILE_GENERIC_EXECUTE.0,
            grfAccessMode: SET_ACCESS,
            grfInheritance: NO_INHERITANCE,
            Trustee: TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, ptstrName: PWSTR(who.0 as _), ..Default::default() },
        };
        let result = SetEntriesInAclW(Some(&[access]), Some(old), &mut new).ok().and_then(|_| {
            SetNamedSecurityInfoW(&path, SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, Some(new), None).ok()
        });
        for memory in [new as *mut _, all.0, who.0] {
            LocalFree(Some(HLOCAL(memory)));
        }
        result
    }
}

/// The sandbox a program is in, if it is in one.
fn sandbox_of(process: u32) -> Option<String> {
    unsafe {
        let program = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut token = HANDLE::default();
        let opened = OpenProcessToken(program, TOKEN_QUERY, &mut token);
        let _ = CloseHandle(program);
        opened.ok()?;
        let mut room = [0u64; 32];
        let mut size = 0;
        let got = GetTokenInformation(token, TokenAppContainerSid, Some(room.as_mut_ptr() as _), size_of_val(&room) as u32, &mut size);
        let _ = CloseHandle(token);
        got.ok()?;
        let who = (*(room.as_ptr() as *const TOKEN_APPCONTAINER_INFORMATION)).TokenAppContainer;
        if who.is_invalid() {
            return None;
        }
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(who, &mut text).ok()?;
        let result = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.0 as _)));
        result
    }
}

/// The line between Glowbar and the helper in one program. Keep it on the thread that made it.
pub struct Line {
    pub process: u32,
    notes: &'static Notes,
    asked: HANDLE,
    answered: HANDLE,
    here: HANDLE,
    has_here: bool,
}

impl Line {
    pub fn open(process: u32) -> Result<Self> {
        let sandbox = sandbox_of(process);
        let name = |what| {
            let name = notes::name(process, what);
            HSTRING::from(match &sandbox {
                Some(who) => name.replacen("Local", &format!("AppContainerNamedObjects\\{who}"), 1),
                None => name,
            })
        };
        // You, and the sandboxed program if it is one. Nobody else.
        let who = sandbox.as_ref().map(|who| format!("(A;;GA;;;{who})")).unwrap_or_default();
        let rules = HSTRING::from(format!("D:(A;;GA;;;OW){who}S:(ML;;NW;;;LW)"));
        unsafe {
            let mut description = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&rules, SDDL_REVISION_1, &mut description, None)?;
            let security = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: description.0, bInheritHandle: false.into() };
            let made = Self::make(process, &security, name);
            LocalFree(Some(HLOCAL(description.0)));
            made
        }
    }

    unsafe fn make(process: u32, security: &SECURITY_ATTRIBUTES, name: impl Fn(&'static str) -> HSTRING) -> Result<Self> {
        unsafe {
            let size = size_of::<Notes>();
            let memory = CreateFileMappingW(INVALID_HANDLE_VALUE, Some(security), PAGE_READWRITE, 0, size as u32, &name("Notes"))?;
            let view = MapViewOfFile(memory, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, size);
            Ok(Self {
                process,
                notes: (view.Value as *const Notes).as_ref().ok_or_else(Error::from_thread)?,
                asked: CreateEventW(Some(security), false, false, &name("Asked"))?,
                answered: CreateEventW(Some(security), false, false, &name("Answered"))?,
                here: CreateMutexW(Some(security), false, &name("Here"))?,
                has_here: false,
            })
        }
    }

    /// True if a helper is running in that program already.
    pub fn is_there(&self) -> bool {
        self.notes.version.load(SeqCst) == VERSION
    }

    /// Starts the helper if it isn't there yet. This is the way Microsoft made for looking inside a window's layout.
    pub fn start(&self) -> bool {
        if self.is_there() {
            return true;
        }
        let Some(file) = file() else { return false };
        // Every program that connects needs its own number, and Windows allows one try per thread.
        (1..=8).any(|number| {
            let (process, file) = (self.process, HSTRING::from(file.as_os_str()));
            thread::spawn(move || unsafe { InitializeXamlDiagnosticsEx(&HSTRING::from(format!("VisualDiagConnection{number}")), process, None, &file, HELPER_ID, None) })
                .join()
                .is_ok_and(|result| result.is_ok())
        })
    }

    /// Asks for a look and returns the number of the request.
    pub fn ask(&mut self, look: &Look, looks_again: bool) -> i32 {
        if !self.has_here {
            // The helper puts everything back as soon as it can have this. It lets go again right after.
            self.has_here = matches!(unsafe { WaitForSingleObject(self.here, 1000) }, WAIT_OBJECT_0 | WAIT_ABANDONED);
        }
        look.write(self.notes);
        #[cfg(any(debug_assertions, feature = "film"))]
        self.notes.keep_log.store(std::env::var_os("GLOWBAR_LOG").is_some() as i32, SeqCst);
        if looks_again {
            self.notes.look_again.fetch_add(1, SeqCst);
        }
        let request = self.notes.asked.fetch_add(1, SeqCst) + 1;
        let _ = unsafe { SetEvent(self.asked) };
        request
    }

    /// Waits until a request is done. Returns how many taskbars the helper drew on, or nothing if it never answered.
    pub fn wait(&self, request: i32, most: Duration) -> Option<i32> {
        let clock = Instant::now();
        while self.notes.answered.load(SeqCst) < request {
            if clock.elapsed() > most {
                return None;
            }
            unsafe { WaitForSingleObject(self.answered, 250) };
        }
        Some(self.notes.found.load(SeqCst))
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        unsafe {
            if self.has_here {
                let _ = ReleaseMutex(self.here);
            }
            for handle in [self.asked, self.answered, self.here] {
                let _ = CloseHandle(handle);
            }
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.notes as *const _ as _ });
        }
    }
}

#[allow(non_snake_case)]
unsafe fn InitializeXamlDiagnosticsEx(end: &HSTRING, process: u32, diagnostics: Option<&HSTRING>, helper: &HSTRING, id: u128, data: Option<&HSTRING>) -> Result<()> {
    use windows::Win32::System::LibraryLoader::*;
    type Start = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;
    let text = |t: Option<&HSTRING>| t.map_or(PCWSTR::null(), |t| PCWSTR(t.as_ptr()));
    unsafe {
        let library = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let start = GetProcAddress(library, s!("InitializeXamlDiagnosticsEx")).ok_or_else(Error::from_thread)?;
        let start: Start = std::mem::transmute(start);
        start(PCWSTR(end.as_ptr()), process, text(diagnostics), PCWSTR(helper.as_ptr()), GUID::from_u128(id), text(data)).ok()
    }
}
