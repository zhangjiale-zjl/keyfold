//! The interactive desktop and one-shot Native Messaging mode share one local executable.
mod clipboard;
mod geometry;
mod host;
mod input;
mod native;
pub mod transfer;
pub mod tray;

use crate::{
    ui::{
        paint::{Graphics, utf16},
        state::App,
    },
    vault::{Error, Vault},
};
use host::{Host, now};
use std::{
    cell::RefCell,
    process::ExitCode,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::UpdateWindow},
        System::{LibraryLoader::*, RemoteDesktop::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub const CLASS: *const u16 = w!("Keyfold.LocalVault.1");
const TITLE: *const u16 = w!("Keyfold");
const ICON_ID: usize = 101;
const TICK: usize = 1;
const TICK_MS: u32 = 250;
const UI_ERROR: &str = "无法初始化本地窗口，请检查桌面环境。";

thread_local! {
    static CLIENT: RefCell<Option<Host>> = const {RefCell::new(None)};
}

unsafe extern "system" fn proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: these pointer parameters are supplied by Windows for the matching
    // synchronous messages. No references to them survive message dispatch.
    unsafe {
        match message {
            tray::SHOW_MENU => {
                tray::menu(window);
                return 0;
            }
            WM_NCCALCSIZE => return 0,
            WM_ERASEBKGND => return 1,
            WM_GETMINMAXINFO if l != 0 => {
                geometry::limits(window, &mut *(l as *mut MINMAXINFO));
                return 0;
            }
            WM_DPICHANGED if l != 0 => {
                let area = *(l as *const RECT);
                SetWindowPos(
                    window,
                    null_mut(),
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        // Some user32 calls synchronously re-enter the window procedure.
        // Never alias the mutable host during a nested dispatch.
        let handled = CLIENT.with(|cell| {
            let mut state = cell.try_borrow_mut().ok()?;
            let host = state.as_mut()?;
            let result = host.dispatch(message, w, l);
            host.sync_protection();
            result
        });
        if let Some(value) = handled {
            return value;
        }
        DefWindowProcW(window, message, w, l)
    }
}

fn create() -> Option<HWND> {
    // SAFETY: class and title have static storage; callback has Win32 ABI.
    unsafe {
        let instance = GetModuleHandleW(null());
        let icon = LoadIconW(instance, ICON_ID as *const u16);
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return None;
        }
        let r = geometry::first_window();
        let window = CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            TITLE,
            WS_OVERLAPPEDWINDOW,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return None;
        }
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            size_of_val(&corner) as u32,
        );
        Some(window)
    }
}

fn activate_existing() -> bool {
    // SAFETY: a second launch asks the original process to restore itself.
    // It owns both the HWND and the tray icon, even while hidden.
    unsafe {
        let window = FindWindowW(CLASS, TITLE);
        if window.is_null() {
            return false;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(window, &mut pid) == 0 {
            return false;
        }
        AllowSetForegroundWindow(pid);
        PostMessageW(window, tray::RESTORE, 0, 0) != 0
    }
}

fn start() -> Result<(), &'static str> {
    let vault = match Vault::local() {
        Ok(vault) => vault,
        Err(Error::Busy) if activate_existing() => return Ok(()),
        Err(e) => return Err(e.message()),
    };
    let app = App::new(vault, now()).map_err(Error::message)?;
    let _graphics = Graphics::start().ok_or(UI_ERROR)?;
    let window = create().ok_or(UI_ERROR)?;
    // SAFETY: the window, graphics context and message loop share one thread.
    // The host is dropped before GDI+ shuts down and the HWND is destroyed.
    unsafe {
        if SetTimer(window, TICK, TICK_MS, None) == 0 {
            DestroyWindow(window);
            return Err(UI_ERROR);
        }
        let registered = WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) != 0;
        let host = Host::new(window, app, registered);
        CLIENT.with(|cell| {
            *cell.borrow_mut() = Some(host);
        });
        ShowWindow(window, SW_SHOWNORMAL);
        UpdateWindow(window);
        let mut msg = MSG::default();
        let result = loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => break Err(UI_ERROR),
                0 if msg.wParam != 0 => break Err(UI_ERROR),
                0 => break Ok(()),
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        };
        KillTimer(window, TICK);
        if registered {
            WTSUnRegisterSessionNotification(window);
        }
        let client = CLIENT.with(|cell| cell.borrow_mut().take());
        if let Some(mut host) = client {
            host.quit();
        }
        DestroyWindow(window);
        result
    }
}

pub fn run() -> ExitCode {
    // SAFETY: configure the current process before creating any windows.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if let Some(code) = native::entry() {
        return code;
    }
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let mut text = utf16(message);
            text.push(0);
            // SAFETY: only fixed, non-secret error messages reach this path.
            unsafe {
                MessageBoxW(null_mut(), text.as_ptr(), TITLE, MB_OK | MB_ICONERROR);
            }
            ExitCode::FAILURE
        }
    }
}
