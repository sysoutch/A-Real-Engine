//! A small card with the logo, which is there while the window gets ready.
//!
//! Until the graphics card has drawn the first picture, a window is black and
//! white. So the window stays unseen that long, and this card floats on the
//! screen. It has a thread of its own, because starting keeps the other one
//! busy. Only on Windows. Elsewhere the window just comes a little later.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use image::{Rgba, RgbaImage};

use crate::theme::{ACCENT, BAR, LINE, TEXT};

/// In points.
const SIZE: (f32, f32) = (380.0, 236.0);
const RADIUS: f32 = 16.0;
const GEM: f32 = 96.0;
const GEM_TOP: f32 = 34.0;
const NAME: f32 = 178.0;
const NAME_TOP: f32 = 150.0;
/// The bar at the bottom, and the part that wanders through it.
const TRACK: (f32, f32) = (178.0, 3.0);
const TRACK_TOP: f32 = 198.0;
const WANDERS: f32 = 0.34;
/// Seconds that it takes from one end to the other.
const WAY: f32 = 1.1;
/// The name of the engine. `tools/wordmark.py` writes it.
const WORDS: &[u8] = include_bytes!("wordmark.png");
/// Something went wrong if the window is not there by then.
const LONGEST: Duration = Duration::from_secs(30);

pub struct Splash(Arc<AtomicBool>);

impl Splash {
    /// `hue` is the color that the user gave the logo.
    pub fn show(hue: u16) -> Self {
        let over = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        {
            let over = over.clone();
            let run = move || windows::run(&over, hue);
            if let Err(error) = std::thread::Builder::new().spawn(run) {
                log::warn!("no picture while starting: {error}");
            }
        }
        #[cfg(not(windows))]
        let _ = hue;
        Self(over)
    }
}

impl Drop for Splash {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// How much of a pixel lies inside a box with round corners.
fn inside(x: f32, y: f32, (width, height): (f32, f32), radius: f32) -> f32 {
    let from = |at: f32, size: f32| (at - size * 0.5).abs() - size * 0.5 + radius;
    let (x, y) = (from(x, width), from(y, height));
    let outside = x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - radius;
    (0.5 - outside).clamp(0.0, 1.0)
}

fn blend(under: &mut Rgba<u8>, color: [u8; 3], share: f32) {
    for (under, color) in under.0.iter_mut().zip(color) {
        *under = (*under as f32 + (color as f32 - *under as f32) * share).round() as u8;
    }
}

fn rgb(color: egui::Color32) -> [u8; 3] {
    [color.r(), color.g(), color.b()]
}

/// The card without what moves. `scale` is pixels per point.
pub fn card(scale: f32, hue: u16) -> RgbaImage {
    let size = (SIZE.0 * scale, SIZE.1 * scale);
    let (width, height) = (size.0.round() as u32, size.1.round() as u32);
    let mut card = RgbaImage::from_fn(width, height, |x, y| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let whole = inside(x, y, size, RADIUS * scale);
        let less = (size.0 - 2.0 * scale, size.1 - 2.0 * scale);
        let inner = inside(x - scale, y - scale, less, (RADIUS - 1.0) * scale);
        let [r, g, b] = rgb(BAR);
        let mut color = Rgba([r, g, b, (whole * 255.0).round() as u8]);
        // A little light behind the gem.
        let far = (x - size.0 * 0.5).hypot(y - (GEM_TOP + GEM * 0.5) * scale) / (130.0 * scale);
        blend(&mut color, rgb(LINE), (1.0 - far).max(0.0).powi(2) * 0.55);
        blend(&mut color, rgb(LINE), 1.0 - inner);
        color
    });
    let side = (GEM * scale).round() as u32;
    let mut gem = crate::hub::logo_picture(side);
    crate::logo::dye(&mut gem, hue);
    let left = i64::from((width - side) / 2);
    image::imageops::overlay(&mut card, &gem, left, (GEM_TOP * scale) as i64);

    let words = image::load_from_memory(WORDS).expect("it is a picture");
    let wide = (NAME * scale).round() as u32;
    let filter = image::imageops::FilterType::Lanczos3;
    let words = words.resize(wide, height, filter).to_luma8();
    let corner = ((width - words.width()) / 2, (NAME_TOP * scale) as u32);
    for (x, y, share) in words.enumerate_pixels() {
        let under = card.get_pixel_mut(corner.0 + x, corner.1 + y);
        blend(under, rgb(TEXT), share.0[0] as f32 / 255.0);
    }
    card
}

/// Draws the bar as it is after so many seconds.
pub fn draw_bar(card: &mut RgbaImage, scale: f32, seconds: f32) {
    let track = (TRACK.0 * scale, TRACK.1 * scale);
    let corner = (
        ((card.width() as f32 - track.0) * 0.5).floor(),
        (TRACK_TOP * scale).floor(),
    );
    // There and back, slower at the ends.
    let way = 0.5 - 0.5 * (seconds / WAY * std::f32::consts::PI).cos();
    let part = (track.0 * WANDERS, track.1);
    let start = (track.0 - part.0) * way;
    let round = track.1 * 0.5;
    for y in 0..track.1.ceil() as u32 {
        for x in 0..track.0.ceil() as u32 {
            let (at_x, at_y) = (x as f32 + 0.5, y as f32 + 0.5);
            let pixel = card.get_pixel_mut(corner.0 as u32 + x, corner.1 as u32 + y);
            blend(pixel, rgb(LINE), inside(at_x, at_y, track, round));
            blend(pixel, rgb(ACCENT), inside(at_x - start, at_y, part, round));
        }
    }
}

#[cfg(windows)]
mod windows {
    //! A window whose picture has see-through corners, straight from Windows.

    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use image::RgbaImage;

    type Handle = *mut c_void;

    #[repr(C)]
    struct Pair(i32, i32);

    /// `BITMAPINFO` without colors of its own.
    #[repr(C)]
    #[derive(Default)]
    struct BitmapInfo {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bits: u16,
        rest: [u32; 7],
    }

    /// `MSG`, and room to spare.
    #[repr(C)]
    struct Message([usize; 8]);

    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowExW(
            more: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Handle,
            menu: Handle,
            instance: Handle,
            data: *mut c_void,
        ) -> Handle;
        fn DestroyWindow(window: Handle) -> i32;
        fn ShowWindow(window: Handle, how: i32) -> i32;
        fn PeekMessageW(m: *mut Message, window: Handle, from: u32, to: u32, how: u32) -> i32;
        fn DispatchMessageW(message: *const Message) -> isize;
        fn GetSystemMetrics(what: i32) -> i32;
        fn GetDpiForSystem() -> u32;
        fn UpdateLayeredWindow(
            window: Handle,
            screen: Handle,
            place: *const Pair,
            size: *const Pair,
            picture: Handle,
            from: *const Pair,
            key: u32,
            blend: *const [u8; 4],
            how: u32,
        ) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(screen: Handle) -> Handle;
        fn DeleteDC(context: Handle) -> i32;
        fn SelectObject(context: Handle, object: Handle) -> Handle;
        fn DeleteObject(object: Handle) -> i32;
        fn CreateDIBSection(
            context: Handle,
            info: *const BitmapInfo,
            colors: u32,
            bits: *mut *mut u8,
            section: Handle,
            offset: u32,
        ) -> Handle;
    }

    const LAYERED: u32 = 0x0008_0000;
    /// Not in the bar of Windows.
    const TOOL: u32 = 0x80;
    /// Otherwise it lands behind the window that is in front.
    const TOPMOST: u32 = 8;
    const NEVER_ACTIVE: u32 = 0x0800_0000;
    const POPUP: u32 = 0x8000_0000;
    const SHOW_ONLY: i32 = 4;
    const BY_ALPHA: u32 = 2;
    const REMOVE: u32 = 1;
    const WIDTH_OF_SCREEN: i32 = 0;
    const HEIGHT_OF_SCREEN: i32 = 1;
    /// Seconds to come and to go.
    const COMES: f32 = 0.16;
    const GOES: f32 = 0.14;
    const STEP: Duration = Duration::from_millis(16);

    /// Shows the card until `over`.
    pub fn run(over: &AtomicBool, hue: u16) {
        // SAFETY: takes nothing and only gives a number.
        let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
        let card = super::card(scale.clamp(1.0, 4.0), hue);
        let (width, height) = (card.width() as i32, card.height() as i32);
        let info = BitmapInfo {
            size: 40,
            width,
            // From the top down.
            height: -height,
            planes: 1,
            bits: 32,
            ..Default::default()
        };
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let mut bits = null_mut();
        // SAFETY: all handles are made here and used on this thread only, and
        // what they are given lives until the calls return.
        unsafe {
            let place = Pair(
                (GetSystemMetrics(WIDTH_OF_SCREEN) - width) / 2,
                (GetSystemMetrics(HEIGHT_OF_SCREEN) - height) / 2,
            );
            let more = LAYERED | TOOL | TOPMOST | NEVER_ACTIVE;
            let window = CreateWindowExW(
                more,
                class.as_ptr(),
                null(),
                POPUP,
                place.0,
                place.1,
                width,
                height,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            let context = CreateCompatibleDC(null_mut());
            let picture = CreateDIBSection(context, &info, 0, &mut bits, null_mut(), 0);
            if !window.is_null() && !picture.is_null() && !bits.is_null() {
                let before = SelectObject(context, picture);
                let length = (width * height * 4) as usize;
                let pixels = std::slice::from_raw_parts_mut(bits, length);
                show(over, window, context, &place, (&card, scale), pixels);
                SelectObject(context, before);
            }
            DeleteObject(picture);
            DeleteDC(context);
            if !window.is_null() {
                DestroyWindow(window);
            }
        }
    }

    /// # Safety
    /// The handles have to be alive, and `pixels` has to be the picture that is
    /// chosen in `context`, as large as the card.
    unsafe fn show(
        over: &AtomicBool,
        window: Handle,
        context: Handle,
        place: &Pair,
        (card, scale): (&RgbaImage, f32),
        pixels: &mut [u8],
    ) {
        let size = Pair(card.width() as i32, card.height() as i32);
        let start = Instant::now();
        let mut going: Option<Instant> = None;
        let mut message = Message([0; 8]);
        loop {
            let seconds = start.elapsed().as_secs_f32();
            if over.load(Ordering::Relaxed) || start.elapsed() > super::LONGEST {
                going.get_or_insert_with(Instant::now);
            }
            let left = going.map_or(1.0, |since| 1.0 - since.elapsed().as_secs_f32() / GOES);
            if left <= 0.0 {
                return;
            }
            let mut now = card.clone();
            super::draw_bar(&mut now, scale, seconds);
            for (to, from) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(now.pixels()) {
                // Windows wants blue first, and colors that went through alpha.
                let [r, g, b, a] = from.0;
                let through = |part: u8| ((part as u32 * a as u32 + 127) / 255) as u8;
                *to = [through(b), through(g), through(r), a];
            }
            let shown = (seconds / COMES).min(1.0) * left;
            let blend = [0, 0, (shown * 255.0) as u8, 1];
            let (from, no_screen) = (Pair(0, 0), null_mut());
            UpdateLayeredWindow(
                window, no_screen, place, &size, context, &from, 0, &blend, BY_ALPHA,
            );
            ShowWindow(window, SHOW_ONLY);
            while PeekMessageW(&mut message, null_mut(), 0, 0, REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            std::thread::sleep(STEP);
        }
    }
}

/// Hides what a window shows, while it already is where it belongs and can be
/// drawn into. `false` shows it.
pub fn cloak(window: &winit::window::Window, hide: bool) {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(window: isize, what: u32, value: *const i32, size: u32)
                -> i32;
        }
        const CLOAK: u32 = 13;
        let Ok(handle) = window.window_handle() else {
            return;
        };
        if let RawWindowHandle::Win32(handle) = handle.as_raw() {
            let value = hide as i32;
            // SAFETY: the window is alive, and the value as large as it says.
            unsafe { DwmSetWindowAttribute(handle.hwnd.get(), CLOAK, &value, 4) };
        }
    }
    #[cfg(not(windows))]
    window.set_visible(!hide);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_has_round_corners_and_a_bar_that_wanders() {
        for scale in [1.0, 1.25, 2.0] {
            let card = card(scale, 200);
            assert_eq!(card.get_pixel(0, 0).0[3], 0);
            assert_eq!(card.get_pixel(card.width() / 2, 2).0[3], 255);
            let bars = [0.0, WAY * 0.5, WAY, WAY * 1.7].map(|seconds| {
                let mut now = card.clone();
                draw_bar(&mut now, scale, seconds);
                now
            });
            assert_ne!(bars[0], bars[1]);
            assert_ne!(bars[1], bars[2]);
        }
    }
}
