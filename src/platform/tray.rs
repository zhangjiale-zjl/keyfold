//! The notification icon exists only while the main window is in the tray.
//! No titles, usernames or vault contents are sent to Explorer.
use super::ICON_ID;
use std::ptr::null;
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub const RESTORE: u32 = WM_APP + 42;
pub const CALLBACK: u32 = WM_APP + 43;
pub const SHOW_MENU: u32 = WM_APP + 44;
pub const OPEN_ID: usize = 0x5100;
pub const LOCK_ID: usize = 0x5110;
pub const EXIT_ID: usize = 0x5120;
const ICON: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

pub(super) struct Tray {
    window: HWND,
    taskbar_created: u32,
    visible: bool,
    modern: bool,
}

impl Tray {
    pub fn new(window: HWND) -> Self {
        // SAFETY: the system owns this menu for the lifetime of our HWND.
        unsafe {
            let menu = GetSystemMenu(window, 0);
            if !menu.is_null() {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, EXIT_ID, w!("退出 Keyfold(&Q)\tCtrl+Q"));
            }
            Self {
                window,
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                visible: false,
                modern: false,
            }
        }
    }

    fn descriptor(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: ICON,
            ..Default::default()
        }
    }

    pub fn add(&mut self) -> bool {
        if self.visible {
            return true;
        }
        // SAFETY: LoadIconW returns a shared application resource. The
        // notification data lives until each synchronous Shell call returns.
        unsafe {
            if FindWindowW(w!("Shell_TrayWnd"), null()).is_null() {
                return false;
            }
            let mut data = self.descriptor();
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
            data.uCallbackMessage = CALLBACK;
            data.hIcon = LoadIconW(GetModuleHandleW(null()), ICON_ID as *const u16);
            for (slot, part) in data.szTip.iter_mut().zip("Keyfold · 单击打开，右键管理".encode_utf16())
            {
                *slot = part;
            }
            if data.hIcon.is_null() || Shell_NotifyIconW(NIM_ADD, &data) == 0 {
                return false;
            }
            self.visible = true;
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            self.modern = Shell_NotifyIconW(NIM_SETVERSION, &data) != 0;
            true
        }
    }

    pub fn remove(&mut self) {
        if self.visible {
            self.visible = false;
            // SAFETY: delete only the icon identified by our own HWND and ID.
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.descriptor());
            }
        }
    }

    pub fn restarted(&self, msg: u32) -> bool {
        self.visible && msg != 0 && msg == self.taskbar_created
    }

    pub fn reattach(&mut self) -> bool {
        self.visible = false;
        self.add()
    }

    pub fn event(&self, wparam: WPARAM, lparam: LPARAM) -> Option<u32> {
        if !self.visible {
            return None;
        }
        let (id, event) = if self.modern {
            ((lparam as u32) >> u16::BITS, u32::from(lparam as u16))
        } else {
            (wparam as u32, lparam as u32)
        };
        if id != ICON {
            return None;
        }
        match event {
            NIN_SELECT | NIN_KEYSELECT | WM_LBUTTONUP | WM_LBUTTONDBLCLK => Some(RESTORE),
            WM_CONTEXTMENU if self.modern => Some(SHOW_MENU),
            WM_RBUTTONUP if !self.modern => Some(SHOW_MENU),
            _ => None,
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
    }
}

/// TrackPopupMenu runs a nested message loop. Call it without holding the UI
/// state borrow so idle locking and session change notifications stay live.
pub(super) fn menu(window: HWND) {
    // SAFETY: all strings are static, the menu is local and destroyed after
    // tracking. Dispatch the chosen command back to the window's normal loop.
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt) == 0 || IsWindowVisible(window) != 0 {
            return;
        }
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(menu, MF_STRING, OPEN_ID, w!("打开 Keyfold(&O)"));
        AppendMenuW(menu, MF_STRING, LOCK_ID, w!("锁定密钥库(&L)"));
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, EXIT_ID, w!("退出 Keyfold(&Q)"));
        SetMenuDefaultItem(menu, OPEN_ID as u32, 0);
        SetForegroundWindow(window);
        let flags = TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_WORKAREA | TPM_BOTTOMALIGN;
        let choice = TrackPopupMenu(menu, flags, pt.x, pt.y, 0, window, null()) as usize;
        DestroyMenu(menu);
        PostMessageW(window, WM_NULL, 0, 0);
        if matches!(choice, OPEN_ID | LOCK_ID | EXIT_ID) {
            PostMessageW(window, WM_COMMAND, choice, 0);
        }
    }
}
