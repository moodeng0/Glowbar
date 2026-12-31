//! Starts everything up, and shuts it all down again.

use crate::{
    settings::{STARTED_BY_WINDOWS, Settings},
    setup,
    taskbar::styler::{News, Styler, popup_behind},
    tray::Tray,
    updates::Updater,
    ui::window::{Kind, Window},
    views::{main_view::MainView, options_view::OptionsView, setup_view::SetupView},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc::{Receiver, channel},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Threading::*},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// Something a view wants from the window or from the app. It happens after drawing is done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Minimize,
    Maximize,
    Close,
    /// Close to the tray
    Hide,
    /// Show the settings
    OpenOptions,
    /// The glass or its color changed
    Refresh,
    Quit,
    /// A window is gone
    Closed(isize),
}

/// The thread for the taskbar has news.
pub const NEWS: u32 = WM_APP + 1;
/// "Use the normal taskbar" in the tray menu
pub const USE_NORMAL: u32 = WM_APP + 2;

pub type Shared<T> = Rc<RefCell<T>>;

pub struct App {
    settings: Shared<Settings>,
    styler: Rc<Styler>,
    news: Receiver<News>,
    main: Rc<Window>,
    options: RefCell<Option<Rc<Window>>>,
    tray: Tray,
    pub updater: Updater,
    is_quitting: Cell<bool>,
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

pub fn current() -> Option<Rc<App>> {
    APP.with(|app| app.borrow().clone())
}

pub fn run(words: &[String]) {
    unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let is_removing = words.iter().any(|word| word == setup::REMOVE);
    if is_removing || setup::is_setup_copy() {
        run_setup(is_removing);
    } else {
        run_app(words);
    }
}

fn run_setup(is_removing: bool) {
    let Some(open) = Signal::listen(setup::SETUP_SIGNAL) else { return };
    let title = if is_removing { w!("Remove Glowbar") } else { w!("Glowbar Setup") };
    let kind = Kind { title, width: 800.0, height: 480.0, least: None, owner: None };
    let Ok(window) = Window::open(kind, Box::new(SetupView::new(is_removing))) else { return complain() };
    window.show();
    wait_for_messages(&[(&open, &|| window.show())]);
}

fn run_app(words: &[String]) {
    let has = |word: &str| words.iter().any(|w| w == word);
    if has(setup::UPDATED) && !setup::take_over() {
        return; // the old one is still there, and carries on
    }
    let Some(open) = Signal::listen(setup::OPEN_SIGNAL) else { return };
    let Some(close) = Signal::listen(setup::CLOSE_SIGNAL) else { return };
    let settings = Rc::new(RefCell::new(Settings::load()));
    let Ok(tray) = Tray::new() else { return complain() };
    let (sender, news) = channel();
    let inbox = tray.window().0 as isize;
    let styler = Rc::new(Styler::start(move |news| {
        let _ = sender.send(news);
        unsafe { _ = PostMessageW(Some(HWND(inbox as _)), NEWS, WPARAM(0), LPARAM(0)) };
    }));
    let kind = Kind { title: w!("Glowbar"), width: 1000.0, height: 760.0, least: Some((940.0, 560.0)), owner: None };
    let view = MainView::new(settings.clone(), styler.clone());
    let Ok(main) = Window::open(kind, Box::new(view)) else { return complain() };
    styler.apply(settings.borrow().look(), settings.borrow().corner(), None);

    let starts_hidden = has(setup::HIDDEN) || has(STARTED_BY_WINDOWS) && settings.borrow().start_hidden;
    let app = Rc::new(App { settings, styler, news, main, options: RefCell::new(None), updater: Updater::start(tray.window()), tray, is_quitting: Cell::new(false) });
    APP.with(|current| *current.borrow_mut() = Some(app.clone()));
    let watch = watch_for_popups();
    setup::clear_leftovers();
    if !starts_hidden {
        app.open();
    }
    if has(setup::UPDATED) {
        app.tray.say(concat!("Glowbar is now ", env!("CARGO_PKG_VERSION")), "Your settings are the same as before.");
    }
    wait_for_messages(&[(&close, &|| app.quit()), (&open, &|| app.open())]);

    unsafe { _ = UnhookWinEvent(watch) };
    APP.with(|current| current.borrow_mut().take());
}

fn complain() {
    let words = w!("Glowbar couldn't open its window. Restarting your PC usually helps.");
    unsafe { MessageBoxW(None, words, w!("Glowbar"), MB_ICONERROR) };
}

impl App {
    pub fn open(&self) {
        if !self.is_quitting.get() {
            self.main.show();
        }
    }

    pub fn settings(&self) -> &Shared<Settings> {
        &self.settings
    }

    pub fn is_open(&self) -> bool {
        unsafe { IsWindowVisible(self.main.handle()) }.as_bool()
    }

    /// An automatic update waits until you're done.
    pub fn is_in_use(&self) -> bool {
        self.is_open()
    }

    pub fn tray(&self) -> &Tray {
        &self.tray
    }

    pub fn use_normal_taskbar(&self) {
        self.main.tell(USE_NORMAL, 0, 0);
    }

    pub fn hear_news(&self) {
        while let Ok(news) = self.news.try_recv() {
            let code = match news {
                News::State(state) => state as usize,
                News::Moved(could) => 10 + could as usize,
            };
            self.main.tell(NEWS, code, 0);
        }
    }

    /// The screens changed, or Windows has a new taskbar.
    pub fn check(&self, is_new: bool) {
        self.styler.check(is_new);
    }

    pub fn quit(&self) {
        if self.is_quitting.replace(true) {
            return;
        }
        if let Some(options) = self.options.take() {
            options.hide();
        }
        self.main.hide();
        self.tray.remove();
        self.styler.stop();
        unsafe { PostQuitMessage(0) };
    }

    fn open_options(&self) {
        if self.options.borrow().is_some() {
            return;
        }
        let kind = Kind { title: w!("Glowbar settings"), width: 460.0, height: OptionsView::HEIGHT, least: None, owner: Some(self.main.handle()) };
        if let Ok(window) = Window::open(kind, Box::new(OptionsView::new(self.settings.clone()))) {
            window.show();
            *self.options.borrow_mut() = Some(window);
        }
    }

    fn hide(&self) {
        self.main.hide();
        let Ok(mut settings) = self.settings.try_borrow_mut() else { return };
        if !std::mem::replace(&mut settings.has_shown_tray_tip, true) {
            settings.save();
            drop(settings);
            self.tray.tip(w!("Glowbar is still running"), w!("It keeps your taskbar's look. Right-click this icon to exit."));
        }
    }
}

pub fn grant(wish: Wish) {
    let Some(app) = current() else {
        // Only setup runs without the app.
        if matches!(wish, Wish::Closed(_)) {
            unsafe { PostQuitMessage(0) };
        }
        return;
    };
    match wish {
        Wish::Hide => app.hide(),
        Wish::OpenOptions => app.open_options(),
        Wish::Quit => app.quit(),
        Wish::Refresh => {
            let options = app.options.borrow().clone();
            for window in [Some(app.main.clone()), options].into_iter().flatten() {
                window.refresh_glass();
                window.redraw();
            }
        }
        Wish::Closed(which) => {
            let is_options = app.options.borrow().as_ref().is_some_and(|o| o.handle().0 as isize == which);
            if is_options {
                app.options.take();
            }
        }
        Wish::Minimize | Wish::Maximize | Wish::Close => {}
    }
}

// ---- Pop-ups ----

/// Tells us when another window comes to the front, because some pop-ups can only be reached while they're open.
fn watch_for_popups() -> HWINEVENTHOOK {
    unsafe extern "system" fn came_to_front(_: HWINEVENTHOOK, _: u32, window: HWND, _: i32, _: i32, _: u32, _: u32) {
        let Some(app) = current() else { return };
        let Ok(popups) = app.settings.try_borrow().map(|s| s.corner().popups) else { return };
        if popups.is_on()
            && let Some(process) = popup_behind(window.0 as isize, &popups)
        {
            app.styler.popup_opened(process);
        }
    }
    unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(came_to_front), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }
}

// ---- Signals from other copies of Glowbar ----

struct Signal(HANDLE);

impl Signal {
    /// Waits for a signal from another copy. If another copy is already waiting for the same one, this sends it the
    /// signal instead (so it shows its window) and returns nothing.
    fn listen(name: PCWSTR) -> Option<Self> {
        unsafe {
            let Ok(signal) = CreateEventW(None, false, false, name) else {
                let words = w!("Glowbar is already open, but it was started as administrator. Look for its icon near the clock.");
                MessageBoxW(None, words, w!("Glowbar"), MB_ICONINFORMATION);
                return None;
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = SetEvent(signal);
                let _ = CloseHandle(signal);
                return None;
            }
            Some(Self(signal))
        }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        unsafe { _ = CloseHandle(self.0) };
    }
}

/// Runs until the app closes.
fn wait_for_messages(signals: &[(&Signal, &dyn Fn())]) {
    let handles: Vec<HANDLE> = signals.iter().map(|(signal, _)| signal.0).collect();
    let mut message = MSG::default();
    unsafe {
        loop {
            let first = MsgWaitForMultipleObjectsEx(Some(&handles), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE).0 as usize;
            if let Some((_, act)) = signals.get(first) {
                act();
            }
            // One at a time, so signals get their turn while something on the window is moving.
            if PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    return;
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}
