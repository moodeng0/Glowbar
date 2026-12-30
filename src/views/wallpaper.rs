//! Your desktop background, for the pictures in the window. It never leaves this PC.

use crate::{
    system::{self, Folder},
    ui::paint::*,
};
use std::{path::PathBuf, time::SystemTime};
use windows::Win32::{Graphics::Direct2D::D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, UI::WindowsAndMessaging::*};
use windows_numerics::Matrix3x2;

/// Shown if you use a plain color, or your picture can't be read.
static WAVES: &[u8] = include_bytes!("../../assets/waves.jpg");
/// A little closer than your real desktop, so the taskbar stands out
const ZOOM: f32 = 1.25;

/// The bottom of the desktop at one size, sharp and as seen through frosted glass.
pub struct Piece {
    pub sharp: Picture,
    pub soft: Picture,
}

#[derive(Clone, Default, PartialEq, Hash)]
pub struct Wallpaper {
    path: Option<PathBuf>,
    changed: Option<SystemTime>,
}

impl Wallpaper {
    /// Looks up which picture you're using now.
    pub fn now() -> Self {
        let path = find();
        Self { changed: path.as_ref().and_then(|p| p.metadata().ok()?.modified().ok()), path }
    }

    /// Shrinking and blurring takes a moment, so that's done once for every size and then kept.
    pub fn fit(&self, paint: &Painter, area: Rect) -> Option<Piece> {
        let (w, h) = ((area.w * paint.scale).ceil() as u32, (area.h * paint.scale).ceil() as u32);
        let whole = paint.keep(self, || {
            let yours = self.path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|bytes| paint.read_picture(&bytes, 1600).ok());
            yours.map_or_else(|| paint.read_picture(WAVES, 1600), Ok)
        })?;
        let size = unsafe { whole.GetSize() };
        let (wide, high) = (w as f32, h as f32);
        let zoom = (wide / size.width).max(high / size.height) * ZOOM;
        let place = rect((wide - size.width * zoom) / 2.0, high - size.height * zoom, size.width * zoom, size.height * zoom);
        let draw = |on: &Painter, place: Rect| unsafe {
            on.dc.DrawBitmap(&whole, Some(&place.native()), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
        };
        let sharp = paint.keep((self, w, h, "sharp"), || paint.make(w, h, |on| draw(on, place)))?;
        let soft = paint.keep((self, w, h, "soft"), || {
            // A bigger picture is behind more glass, so blur it more.
            let blur = (high / 27.0).max(3.0 * paint.scale);
            // Mirrored a little below the edge, or the blur mixes in nothing there and turns dark.
            let more = (blur * 3.0).ceil();
            let tall = paint.make(w, h + more as u32, |on| {
                on.moved(Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: -1.0, m31: 0.0, m32: 2.0 * high }, || draw(on, place));
                draw(on, place);
            })?;
            paint.make(w, h, |on| on.blurred(&tall, blur))
        })?;
        Some(Piece { sharp, soft })
    }
}

/// Nothing if you use a plain color.
fn find() -> Option<PathBuf> {
    #[cfg(feature = "film")]
    if std::env::var_os("GLOWBAR_WAVES").is_some() {
        return None;
    }
    let mut text = [0u16; 1024];
    unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, text.len() as u32, Some(text.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()? };
    let length = text.iter().position(|&c| c == 0)?;
    if length == 0 {
        return None;
    }
    let path = PathBuf::from(String::from_utf16_lossy(&text[..length]));
    // If the original was moved or deleted, Windows still has its own copy.
    let copy = system::folder(Folder::Roaming).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    [path, copy].into_iter().find(|p| p.exists())
}
