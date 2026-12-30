//! Finds the taskbars inside Explorer, or the panels inside the programs behind the pop-ups.

use crate::{bar, entry::Site, log, notes::Look, popup, safely, windows::*, xaml};
use std::{sync::{LazyLock, Mutex, MutexGuard, atomic::{AtomicI32, Ordering::SeqCst}, mpsc}, thread::sleep, time::{Duration, Instant}};
use windows_core::*;

/// True in Explorer. False in the programs behind quick settings and the notification centre.
pub static IS_EXPLORER: LazyLock<bool> = LazyLock::new(|| {
    let program = std::env::current_exe().unwrap_or_default();
    let name = program.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    name == "explorer.exe" || cfg!(feature = "dev") && name == "host.exe"
});

/// Something to draw on: a whole taskbar, icons included, or one panel. It may only be touched on its own thread.
#[derive(Clone)]
struct Target {
    /// The box with hidden icons, which is a pop-up inside Explorer
    is_box: bool,
    element: WeakElement,
    dispatcher: CoreDispatcher,
}

#[derive(Clone)]
struct WeakElement(Weak<FrameworkElement>);
unsafe impl Send for WeakElement {}
unsafe impl Sync for WeakElement {}

static FOUND: Mutex<Vec<Target>> = Mutex::new(Vec::new());
/// For panels that show up later
static LOOK: Mutex<Option<Look>> = Mutex::new(None);

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}

fn found() -> Vec<Target> {
    let mut found = lock(&FOUND);
    found.retain(|t| t.element.0.upgrade().is_some());
    found.clone()
}

/// Windows reads the whole layout out to this, piece by piece.
#[implement(IVisualTreeServiceCallback2, Agile = false)]
struct Finder {
    diagnostics: Diagnostics,
    seen: AtomicI32,
}
struct Diagnostics(IXamlDiagnostics);
unsafe impl Send for Diagnostics {}
unsafe impl Sync for Diagnostics {}

const ADDED: VisualMutationType = 0;

fn is_wanted(element: &VisualElement) -> bool {
    let (kind, name) = (&*element.Type, &*element.Name);
    if *IS_EXPLORER {
        *kind == "Taskbar.TaskbarFrame" || *name == popup::BOX || cfg!(feature = "dev") && *name == "GlowbarTest"
    } else {
        popup::PANELS.iter().any(|(panel, _)| *name == *panel) || cfg!(feature = "dev") && *name == popup::BOX
    }
}

impl IVisualTreeServiceCallback_Impl for Finder_Impl {
    fn OnVisualTreeChange(&self, _: &ParentChildRelation, element: &VisualElement, change: VisualMutationType) -> HRESULT {
        self.seen.fetch_add(1, SeqCst);
        if change == ADDED && is_wanted(element) {
            safely("looking", || {
                let found: FrameworkElement = unsafe { self.diagnostics.0.GetIInspectableFromHandle(element.Handle)? }.cast()?;
                let dispatcher = found.cast::<IDependencyObject>()?.Dispatcher()?;
                log!("found {} {}", xaml::kind(&found), xaml::name(&found));
                {
                    let mut all = lock(&FOUND);
                    all.retain(|t| t.element.0.upgrade().is_some_and(|e| e != found));
                    all.push(Target { is_box: xaml::name(&found) == popup::BOX, element: WeakElement(found.downgrade()?), dispatcher });
                }
                // A panel that just opened has to look right straight away.
                let look = *lock(&LOOK);
                match look {
                    Some(look) if !*IS_EXPLORER => popup::draw(&found, look.popup),
                    _ => Ok(()),
                }
            });
        }
        HRESULT(0) // never let a problem of ours reach Windows
    }
}
impl IVisualTreeServiceCallback2_Impl for Finder_Impl {
    fn OnElementStateChanged(&self, _: InstanceHandle, _: VisualElementState, _: &PCWSTR) -> HRESULT {
        HRESULT(0)
    }
}

/// Watches for new pieces until it's dropped.
pub struct Search {
    service: IVisualTreeService,
    callback: IVisualTreeServiceCallback,
    seen: ComObject<Finder>,
}

impl Search {
    pub fn start(site: &Site) -> Result<Self> {
        let service: IVisualTreeService = site.0.cast()?;
        let seen = ComObject::new(Finder { diagnostics: Diagnostics(site.0.cast()?), seen: AtomicI32::new(0) });
        let callback: IVisualTreeServiceCallback = seen.to_interface::<IVisualTreeServiceCallback2>().cast()?;
        unsafe { service.AdviseVisualTreeChange(&callback).ok()? };
        Ok(Self { service, callback, seen })
    }

    /// Waits until the last piece came in. The other threads in the program read out their parts too.
    pub fn wait(&self) {
        let clock = Instant::now();
        let mut before = -1;
        while clock.elapsed() < Duration::from_millis(1500) {
            let now = self.seen.seen.load(SeqCst);
            if now == before && (found().iter().any(|t| !t.is_box) || !*IS_EXPLORER) {
                break;
            }
            before = now;
            sleep(Duration::from_millis(60));
        }
        log!("looked at {} pieces", self.seen.seen.load(SeqCst));
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        unsafe { _ = self.service.UnadviseVisualTreeChange(&self.callback) };
    }
}

/// Draws a look on everything that was found, and returns how many taskbars or panels it reached.
pub fn draw(look: Look) -> i32 {
    *lock(&LOOK) = Some(look);
    let targets = found();
    let reached = targets.iter().filter(|target| {
        let (done, wait) = mpsc::channel();
        let element = target.element.clone();
        let is_box = target.is_box;
        let sent = safely("reaching a taskbar", || {
            let handler = DispatchedHandler::new(move || {
                let element = &element;
                let drawn = safely("drawing", || match element.0.upgrade() {
                    Some(element) if is_box => popup::draw(&element, look.popup),
                    Some(element) if *IS_EXPLORER => bar::draw(&element, Look { popup: Default::default(), ..look }),
                    Some(element) => popup::draw(&element, look.popup),
                    None => Err(Error::empty()),
                });
                let _ = done.send(drawn.is_some());
            });
            target.dispatcher.cast::<ICoreDispatcher>()?.RunAsync(CoreDispatcherPriority::High, &handler)
        });
        sent.is_some() && wait.recv_timeout(Duration::from_secs(2)).unwrap_or(false) && !is_box
    });
    let reached = reached.count() as i32;
    log!("{look:X?} on {reached} of {}", targets.len());
    reached
}
