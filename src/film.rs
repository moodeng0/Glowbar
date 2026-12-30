//! Draws the windows into pictures, without showing them or touching the real taskbar. For tests and videos.
//!
//! Glowbar.exe --film script.txt, with one step on each line:
//!   window main 1000 760 1.5     which one, how big, and the screen's scale
//!   move 100 200                 the mouse. A place can also be the name of a control, such as "click Ocean".
//!   press / release / click / wheel -1 / key Tab / type #FF0000
//!   news 2                       what the taskbar's thread would say
//!   wait 0.5                     time passes, 60 frames for every second
//!   record folder                from now on, saves every frame
//!   shot file.png
//!   list                         writes down every control

use crate::{
    app::NEWS,
    settings::Settings,
    taskbar::styler::Styler,
    ui::{Event, Key, State, paint::*, window::{View, draw_on}},
    views::{main_view::MainView, options_view::OptionsView, setup_view::SetupView},
};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc};
use windows::{
    Win32::{
        Graphics::{Direct2D::{Common::*, *}, Dxgi::Common::*, Imaging::*},
        System::Com::*,
    },
    core::*,
};

struct Film {
    view: Box<dyn View>,
    state: State,
    paint: Painter,
    picture: Picture,
    size: (u32, u32),
    mouse: (f32, f32),
    folder: Option<PathBuf>,
    frames: u32,
}

const STEP: f32 = 1.0 / 60.0;

pub fn run(words: &[String]) {
    unsafe { _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let script = std::fs::read_to_string(&words[0]).expect("no script");
    let mut film: Option<Film> = None;
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let rest = line.split_once(' ').map_or("", |(_, rest)| rest);
        if parts[0] == "window" {
            let number = |i: usize, usual: f32| parts.get(i).and_then(|n| n.parse().ok()).unwrap_or(usual);
            film = Some(Film::open(parts[1], number(2, 1000.0), number(3, 760.0), number(4, 1.0)));
            continue;
        }
        film.as_mut().expect("start with: window main").step(parts[0], rest).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

impl Film {
    fn open(which: &str, w: f32, h: f32, scale: f32) -> Self {
        let settings = Rc::new(RefCell::new(Settings::load()));
        let view: Box<dyn View> = match which {
            "main" => Box::new(MainView::new(settings, Rc::new(Styler::pretend()))),
            "options" => Box::new(OptionsView::new(settings)),
            other => Box::new(SetupView::new(other == "remove")),
        };
        let gpu = Gpu::new().expect("no graphics");
        let paint = Painter::new(gpu, scale).expect("no painter");
        let size = ((w * scale) as u32, (h * scale) as u32);
        let picture = paint.blank(size.0, size.1).expect("no picture");
        let mut state = State::default();
        (state.step, state.is_in_front) = (Some(STEP), true);
        let mut film = Self { view, state, paint, picture, size, mouse: (-1e6, -1e6), folder: None, frames: 0 };
        film.view.came_to_front();
        film.draw(None).expect("can't draw");
        film
    }

    /// Time only passes in "wait", so what the mouse does takes no time.
    fn draw(&mut self, event: Option<Event>) -> Result<()> {
        self.state.step = Some(if event.is_some() { 0.0 } else { STEP });
        draw_on(&self.paint, &self.picture, &mut *self.view, &mut self.state, &mut event.clone(), self.size)?;
        for wish in std::mem::take(&mut self.state.wishes) {
            println!("wish {wish:?}");
        }
        Ok(())
    }

    /// Numbers, or the name of a control.
    fn place(&self, text: &str) -> (f32, f32) {
        if let Some((x, y)) = text.split_once(' ').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
            return (x, y);
        }
        let node = self.state.nodes.iter().find(|n| n.name == text).unwrap_or_else(|| panic!("there's no {text}"));
        (node.area.x + node.area.w / 2.0, node.area.middle())
    }

    fn step(&mut self, what: &str, rest: &str) -> Result<()> {
        match what {
            "move" => {
                self.mouse = self.place(rest);
                self.draw(Some(Event::Move(self.mouse.0, self.mouse.1)))
            }
            "leave" => self.draw(Some(Event::Leave)),
            "press" => self.draw(Some(Event::Press(self.mouse.0, self.mouse.1))),
            "release" => self.draw(Some(Event::Release(self.mouse.0, self.mouse.1))),
            "click" => {
                self.step("move", rest)?;
                self.step("press", "")?;
                self.step("release", "")
            }
            "wheel" => self.draw(Some(Event::Wheel(rest.parse().unwrap_or(0.0)))),
            "type" => rest.chars().try_for_each(|c| self.draw(Some(Event::Letter(c)))),
            "key" => {
                let (key, shift) = rest.strip_prefix("Shift+").map_or((rest, false), |key| (key, true));
                let all = [Key::Tab, Key::Enter, Key::Space, Key::Escape, Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Backspace, Key::Delete];
                let key = all.into_iter().find(|k| format!("{k:?}") == key).unwrap_or_else(|| Key::Command(key.chars().last().unwrap_or('A')));
                self.draw(Some(Event::Key(key, shift)))
            }
            "news" => {
                self.view.message(NEWS, rest.parse().unwrap_or(0), 0);
                self.draw(None)
            }
            "wait" => {
                let frames = (rest.parse::<f32>().unwrap_or(0.0) / STEP).round() as u32;
                (0..frames).try_for_each(|_| {
                    self.draw(None)?;
                    self.frames += 1;
                    match &self.folder {
                        Some(folder) => self.save(&folder.join(format!("{:05}.png", self.frames))),
                        None => Ok(()),
                    }
                })
            }
            "record" => {
                self.folder = (!rest.is_empty()).then(|| rest.into());
                self.frames = 0;
                Ok(())
            }
            "shot" => self.save(Path::new(rest)),
            "speed" => {
                let clock = std::time::Instant::now();
                (0..200).try_for_each(|_| self.draw(None))?;
                println!("{:.2} ms for a frame", clock.elapsed().as_secs_f64() * 5.0);
                Ok(())
            }
            "list" => {
                for n in &self.state.nodes {
                    println!("{:?} {:?} {:?} on={} enabled={} {:.0},{:.0} {:.0}x{:.0}", n.role, n.name, n.value, n.is_on, n.is_enabled, n.area.x, n.area.y, n.area.w, n.area.h);
                }
                Ok(())
            }
            _ => panic!("I don't know {what}"),
        }
    }

    fn save(&self, path: &Path) -> Result<()> {
        let (w, h) = self.size;
        unsafe {
            // The graphics card's own memory can't be read, so copy it to a picture that can.
            let kind = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let copy = self.paint.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &kind)?;
            copy.CopyFromBitmap(None, &self.picture, None)?;
            let map = copy.Map(D2D1_MAP_OPTIONS_READ)?;
            let bytes = std::slice::from_raw_parts(map.bits, (map.pitch * h) as usize);

            let wic = &self.paint.gpu.wic;
            let stream = wic.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(path.as_os_str()), 0x40000000)?;
            let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(Error::empty)?;
            frame.Initialize(None)?;
            frame.SetSize(w, h)?;
            let source = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, map.pitch, bytes)?;
            let mut format = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut format)?;
            frame.WriteSource(&source, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()?;
            copy.Unmap()
        }
    }
}
