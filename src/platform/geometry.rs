use crate::ui::view::{DEFAULT_HEIGHT, DEFAULT_WIDTH, MIN_HEIGHT, MIN_WIDTH};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::*,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

const STANDARD_DPI: f32 = 96.;
const WINDOW_GAP: i32 = 32;
const GRIP: f32 = 6.;

fn monitor(window: HWND) -> MONITORINFO {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let flags = if window.is_null() { MONITOR_DEFAULTTOPRIMARY } else { MONITOR_DEFAULTTONEAREST };
    // SAFETY: MONITORINFO is initialized, including cbSize.
    unsafe {
        if GetMonitorInfoW(MonitorFromWindow(window, flags), &mut info) == 0 {
            info.rcWork = RECT { right: DEFAULT_WIDTH, bottom: DEFAULT_HEIGHT, ..Default::default() };
        }
    }
    info
}

fn fit(dpi: u32, work: RECT) -> f32 {
    let ratio = dpi as f32 / STANDARD_DPI;
    let w = (work.right - work.left - WINDOW_GAP).max(1) as f32;
    let h = (work.bottom - work.top - WINDOW_GAP).max(1) as f32;
    ratio.min(w / MIN_WIDTH as f32).min(h / MIN_HEIGHT as f32)
}

pub fn first_window() -> RECT {
    let work = monitor(null_mut()).rcWork;
    let scale = fit(unsafe { GetDpiForSystem() }, work);
    let w = work.right - work.left;
    let h = work.bottom - work.top;
    let width = ((DEFAULT_WIDTH as f32 * scale).round() as i32).min(w - WINDOW_GAP);
    let height = ((DEFAULT_HEIGHT as f32 * scale).round() as i32).min(h - WINDOW_GAP);
    let x = work.left + ((w - width) >> 1);
    let y = work.top + ((h - height) >> 1);
    RECT { left: x, top: y, right: x + width, bottom: y + height }
}

pub fn scale(window: HWND) -> f32 {
    fit(unsafe { GetDpiForWindow(window) }, monitor(window).rcWork)
}

pub fn limits(window: HWND, info: &mut MINMAXINFO) {
    let monitor = monitor(window);
    let work = monitor.rcWork;
    let factor = fit(unsafe { GetDpiForWindow(window) }, work);
    info.ptMinTrackSize =
        POINT { x: (MIN_WIDTH as f32 * factor).ceil() as i32, y: (MIN_HEIGHT as f32 * factor).ceil() as i32 };
    info.ptMaxPosition = POINT { x: work.left - monitor.rcMonitor.left, y: work.top - monitor.rcMonitor.top };
    info.ptMaxSize = POINT { x: work.right - work.left, y: work.bottom - work.top };
}

pub fn grip(window: HWND, point: POINT, scale: f32) -> Option<u32> {
    let mut client = RECT::default();
    if unsafe { IsZoomed(window) != 0 || GetClientRect(window, &mut client) == 0 } {
        return None;
    }
    let grip = (GRIP * scale).ceil() as i32;
    let left = point.x < grip;
    let right = point.x >= client.right - grip;
    let top = point.y < grip;
    let bottom = point.y >= client.bottom - grip;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(HTTOPLEFT),
        (_, true, true, _) => Some(HTTOPRIGHT),
        (true, _, _, true) => Some(HTBOTTOMLEFT),
        (_, true, _, true) => Some(HTBOTTOMRIGHT),
        (true, _, _, _) => Some(HTLEFT),
        (_, true, _, _) => Some(HTRIGHT),
        (_, _, true, _) => Some(HTTOP),
        (_, _, _, true) => Some(HTBOTTOM),
        _ => None,
    }
}
