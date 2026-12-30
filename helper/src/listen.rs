//! Waits for Glowbar to ask for something, and does it.

use crate::{entry::Site, log, notes::{self, Look, Notes}, safely, search::{self, Search}, windows::*};
use std::{sync::atomic::{AtomicBool, Ordering::{Relaxed, SeqCst}}, thread};
use windows_core::*;

const READ_WRITE: u32 = 4;
const READ_AND_WRITE_VIEW: u32 = 6;
const FOREVER: u32 = u32::MAX;

static STARTED: AtomicBool = AtomicBool::new(false);

/// Listening happens on another thread, because Windows waits until this returns.
pub fn start(site: Site) {
    if !STARTED.swap(true, SeqCst) {
        thread::spawn(move || safely("helper stopped", move || listen(site)));
    }
}

struct Line {
    notes: &'static Notes,
    asked: HANDLE,
    answered: HANDLE,
    here: HANDLE,
}

fn open() -> Option<Line> {
    unsafe {
        let name = |what| HSTRING::from(notes::name(GetCurrentProcessId(), what));
        let (file, asked, answered, here) = (name("Notes"), name("Asked"), name("Answered"), name("Here"));
        let none = core::ptr::null_mut();
        let memory = CreateFileMappingW(-1_isize as HANDLE, none, READ_WRITE, 0, size_of::<Notes>() as u32, PCWSTR(file.as_ptr()));
        let view = MapViewOfFile(memory, READ_AND_WRITE_VIEW, 0, 0, size_of::<Notes>());
        let line = Line {
            notes: (view as *const Notes).as_ref()?,
            asked: CreateEventW(none, false.into(), false.into(), PCWSTR(asked.as_ptr())),
            answered: CreateEventW(none, false.into(), false.into(), PCWSTR(answered.as_ptr())),
            here: CreateMutexW(none, false.into(), PCWSTR(here.as_ptr())),
        };
        (!line.asked.is_null() && !line.answered.is_null() && !line.here.is_null()).then_some(line)
    }
}

fn listen(site: Site) -> Result<()> {
    let Some(Line { notes, asked, answered, here }) = open() else { return Ok(()) };
    let _apartment = init_mta();
    log::KEEP.store(notes.keep_log.load(SeqCst) != 0, Relaxed);
    // Staying connected can upset Explorer in some Windows versions, so there we look once and stop.
    // The panels of the pop-ups are new every time they open, so there we keep watching while Glowbar needs it.
    let mut watching = Some(Search::start(&site)?);
    let mut looked = notes.look_again.load(SeqCst);
    notes.version.store(notes::VERSION, SeqCst);

    loop {
        let request = notes.asked.load(SeqCst);
        log::KEEP.store(notes.keep_log.load(SeqCst) != 0, Relaxed);
        let look = Look::read(notes);
        let again = notes.look_again.load(SeqCst);
        if watching.is_none() && (again != looked || !*search::IS_EXPLORER && !look.is_normal()) {
            watching = safely("looking again", || Search::start(&site));
        }
        looked = again;
        if let Some(search) = &watching {
            search.wait();
        }
        if *search::IS_EXPLORER || look.is_normal() {
            watching = None;
        }
        notes.found.store(search::draw(look), SeqCst);
        notes.answered.store(request, SeqCst);
        unsafe { _ = SetEvent(answered) };

        // Nothing is different, so there's nothing to undo when Glowbar closes.
        let waits = [asked, here];
        let count = if look.is_normal() { 1 } else { 2 };
        if unsafe { WaitForMultipleObjects(count, waits.as_ptr(), false.into(), FOREVER) } != 0 {
            unsafe { _ = ReleaseMutex(here) };
            log!("Glowbar has closed");
            Look::default().write(notes);
        }
    }
}
