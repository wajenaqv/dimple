//! What the desktop looks like behind the icons, as a small picture, for
//! picking an accent colour from it. It asks Windows to draw the desktop
//! itself, so a live wallpaper (AfterGlow, Wallpaper Engine) counts as much as
//! a picture does. Nothing is saved or sent anywhere.

use std::ptr::null;

type Handle = isize;

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    x_per_metre: i32,
    y_per_metre: i32,
    used: u32,
    important: u32,
    colours: [u32; 1],
}

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
    fn GetWindowRect(window: Handle, out: *mut Rect) -> i32;
    fn PrintWindow(window: Handle, dc: Handle, flags: u32) -> i32;
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateCompatibleBitmap(dc: Handle, width: i32, height: i32) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
    fn SetStretchBltMode(dc: Handle, mode: i32) -> i32;
    fn StretchBlt(to: Handle, x: i32, y: i32, w: i32, h: i32, from: Handle, fx: i32, fy: i32, fw: i32, fh: i32, how: u32) -> i32;
    fn GetDIBits(dc: Handle, bitmap: Handle, start: u32, lines: u32, bits: *mut u8, info: *mut BitmapInfo, usage: u32) -> i32;
}

const WIDE: i32 = 96;
const HIGH: i32 = 54;

/// A bitmap to draw on, let go of when it goes out of scope.
struct Canvas {
    dc: Handle,
    bitmap: Handle,
    before: Handle,
}

impl Canvas {
    fn new(like: Handle, width: i32, height: i32) -> Option<Canvas> {
        unsafe {
            let dc = CreateCompatibleDC(like);
            let bitmap = CreateCompatibleBitmap(like, width, height);
            if dc == 0 || bitmap == 0 {
                if dc != 0 {
                    DeleteDC(dc);
                }
                if bitmap != 0 {
                    DeleteObject(bitmap);
                }
                return None;
            }
            Some(Canvas { dc, bitmap, before: SelectObject(dc, bitmap) })
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// The desktop, 96 × 54, as red, green, blue, red, … or None if Windows
/// wouldn't draw it.
pub fn pixels() -> Option<Vec<u8>> {
    let class: Vec<u16> = "Progman\0".encode_utf16().collect();
    let desktop = unsafe { FindWindowW(class.as_ptr(), null()) };
    let mut rect = Rect::default();
    if desktop == 0 || unsafe { GetWindowRect(desktop, &mut rect) } == 0 {
        return None;
    }
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if width <= 0 || height <= 0 {
        return None;
    }
    let screen = unsafe { GetDC(0) };
    let found = shrink(screen, desktop, width, height);
    unsafe { ReleaseDC(0, screen) };
    found
}

fn shrink(screen: Handle, desktop: Handle, width: i32, height: i32) -> Option<Vec<u8>> {
    const WITH_LIVE_CONTENT: u32 = 2;
    const AVERAGE: i32 = 4;
    const COPY: u32 = 0x00CC_0020;

    let whole = Canvas::new(screen, width, height)?;
    let small = Canvas::new(screen, WIDE, HIGH)?;
    unsafe {
        if PrintWindow(desktop, whole.dc, WITH_LIVE_CONTENT) == 0 {
            return None;
        }
        SetStretchBltMode(small.dc, AVERAGE);
        if StretchBlt(small.dc, 0, 0, WIDE, HIGH, whole.dc, 0, 0, width, height, COPY) == 0 {
            return None;
        }
    }
    let mut info = BitmapInfo {
        size: 40,
        width: WIDE,
        height: -HIGH, // top row first
        planes: 1,
        bits: 32,
        compression: 0,
        image_size: 0,
        x_per_metre: 0,
        y_per_metre: 0,
        used: 0,
        important: 0,
        colours: [0],
    };
    let mut bits = vec![0u8; (WIDE * HIGH * 4) as usize];
    // GetDIBits wants the bitmap out of its canvas while it reads
    unsafe { SelectObject(small.dc, small.before) };
    if unsafe { GetDIBits(screen, small.bitmap, 0, HIGH as u32, bits.as_mut_ptr(), &mut info, 0) } == 0 {
        return None;
    }
    Some(bits.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect())
}
