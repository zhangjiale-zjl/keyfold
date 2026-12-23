use super::{
    clipboard::{self, Clipboard},
    geometry,
    input::{self, Input},
    tray,
};
use crate::ui::{
    keys,
    paint::{Canvas, Point},
    state::{Action, App, Effect},
    view::{Frame, Renderer, TITLE_HEIGHT},
};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::SystemInformation::GetTickCount64,
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::{Ime::GCS_RESULTSTR, KeyboardAndMouse::*},
        WindowsAndMessaging::*,
    },
};
use zeroize::Zeroizing;

const UTF8_MAX: usize = 4;
const WORD_BITS: u32 = u16::BITS;
const HINT_WAIT: u64 = 600;
const WHEEL_ROWS: i32 = 3;
const REPEAT_MASK: isize = 1 << 30;
const SURFACE_IDLE_MS: u64 = 1750;
const QUICK_CLIPBOARD: u8 = 15;
const LONG_CLIPBOARD: u8 = 60;
const COPY_ERROR: &str = "剪贴板正忙，清理后自动退出。再次关闭可直接退出。";

pub fn now() -> u64 {
    // SAFETY: this monotonic Windows clock includes time in sleep.
    unsafe { GetTickCount64() }
}

fn message_point(l: LPARAM) -> POINT {
    POINT { x: l as i16 as i32, y: (l >> WORD_BITS) as i16 as i32 }
}

pub struct Host {
    window: HWND,
    app: App,
    renderer: Renderer,
    frame: Frame,
    canvas: Option<Canvas>,
    scale: f32,
    clipboard: Clipboard,
    input: Input,
    wheel: i32,
    hover_since: u64,
    painted_at: u64,
    registered: bool,
    consume_space: bool,
    waiting_to_exit: bool,
    capture_excluded: bool,
    tray: tray::Tray,
}

impl Host {
    pub fn new(window: HWND, app: App, registered: bool) -> Self {
        let mut host = Self {
            window,
            app,
            renderer: Renderer::default(),
            frame: Frame::default(),
            canvas: None,
            scale: geometry::scale(window),
            clipboard: Clipboard::default(),
            input: Input::default(),
            wheel: 0,
            hover_since: 0,
            painted_at: 0,
            registered,
            consume_space: false,
            waiting_to_exit: false,
            capture_excluded: false,
            tray: tray::Tray::new(window),
        };
        host.sync_protection();
        host.sync_input();
        host
    }

    /// Apply the stored preference before first show, then only on transitions.
    /// The preview uses the same path, including timeout and lock rollback.
    pub(super) fn sync_protection(&mut self) {
        let requested = self.app.screen_protected();
        if requested == self.capture_excluded {
            return;
        }
        let affinity = if requested { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        // SAFETY: the HWND is the current process's own top-level window.
        if unsafe { SetWindowDisplayAffinity(self.window, affinity) } != 0 {
            self.capture_excluded = requested;
        } else {
            self.app.protection_failed(self.capture_excluded, now());
        }
        self.invalidate();
    }

    fn invalidate(&self) {
        // SAFETY: invalidation is deferred to the owning message loop.
        unsafe {
            InvalidateRect(self.window, null(), 0);
        }
    }

    fn sync_input(&mut self) {
        let allowed = self.app.field().is_some_and(|field| !field.sensitive());
        self.input.associate(self.window, allowed);
        self.app.caps = input::caps();
    }

    fn paint(&mut self) {
        let mut paint = PAINTSTRUCT::default();
        let mut r = RECT::default();
        // SAFETY: each BeginPaint is paired with exactly one EndPaint.
        unsafe {
            let dc = BeginPaint(self.window, &mut paint);
            GetClientRect(self.window, &mut r);
            if r.right > 0 && r.bottom > 0 && !dc.is_null() {
                if self
                    .canvas
                    .as_ref()
                    .is_none_or(|c| c.width != r.right || c.height != r.bottom || c.scale != self.scale)
                {
                    self.canvas = Canvas::new(r.right, r.bottom, self.scale);
                }
                if let Some(canvas) = &self.canvas {
                    self.frame = self.renderer.draw(canvas, &mut self.app);
                    canvas.present(dc);
                    self.painted_at = now();
                    if let Some(point) = self.frame.caret {
                        self.input.position(self.window, point, self.scale);
                    }
                } else {
                    FillRect(dc, &r, GetSysColorBrush(COLOR_WINDOW));
                    self.app.lock(now());
                    self.clipboard.purge(self.window);
                    PostQuitMessage(1);
                }
            }
            EndPaint(self.window, &paint);
        }
    }

    fn logical(&self, p: POINT) -> Point {
        (p.x as f32 / self.scale, p.y as f32 / self.scale)
    }

    fn local_point(&self, l: LPARAM) -> POINT {
        let mut point = message_point(l);
        unsafe {
            ScreenToClient(self.window, &mut point);
        }
        point
    }

    fn non_client(&self, l: LPARAM) -> LRESULT {
        let p = self.local_point(l);
        if let Some(code) = geometry::grip(self.window, p, self.scale) {
            return code as LRESULT;
        }
        let pt = self.logical(p);
        if pt.1 < TITLE_HEIGHT && self.frame.at(pt).is_none() {
            HTCAPTION as LRESULT
        } else {
            HTCLIENT as LRESULT
        }
    }

    fn cursor(&self) {
        let mut p = POINT::default();
        // SAFETY: modifying a cursor in response to WM_SETCURSOR affects
        // only the pointer over this application's client area.
        unsafe {
            GetCursorPos(&mut p);
            ScreenToClient(self.window, &mut p);
            let id = match self.frame.at(self.logical(p)) {
                Some(Action::Focus(_)) => IDC_IBEAM,
                Some(Action::Minimize | Action::Maximize | Action::Close) | None => IDC_ARROW,
                _ => IDC_HAND,
            };
            SetCursor(LoadCursorW(null_mut(), id));
        }
    }

    fn hover(&mut self, pt: Point, time: u64) {
        let mut tracking = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.window,
            dwHoverTime: 0,
        };
        unsafe {
            TrackMouseEvent(&mut tracking);
        }
        let current = self.frame.at(pt);
        if current != self.app.hover {
            self.app.hover = current;
            self.hover_since = time;
            self.app.show_hint = false;
            self.invalidate();
        }
        if let Some(Action::Focus(field)) = self.app.pressed
            && let Some(track) = self.frame.inputs.iter().find(|track| track.field == field)
        {
            let offset = track.position(pt);
            self.app.editor_mut(field).place(offset, true);
            self.app.touch(time);
            self.invalidate();
        }
    }

    fn down(&mut self, pt: Point, double: bool, time: u64) {
        self.app.touch(time);
        self.app.keyboard_focus = false;
        self.app.show_hint = false;
        self.input.reset();
        let hit = self.frame.at(pt);
        if hit.is_none() && self.app.popup.take().is_some() {
            self.invalidate();
            return;
        }
        self.app.pressed = hit;
        if hit.is_some() {
            unsafe {
                SetCapture(self.window);
            }
        }
        match hit {
            Some(Action::Focus(field)) => {
                if self.app.field() != Some(field) {
                    self.app.hide();
                }
                self.app.focus_field(field);
                if let Some(track) = self.frame.inputs.iter().find(|track| track.field == field) {
                    let offset = track.position(pt);
                    let editor = self.app.editor_mut(field);
                    if double {
                        editor.select_all();
                    } else {
                        editor.place(offset, input::modifiers().shift);
                    }
                }
            }
            Some(Action::Select(id)) if double && self.app.selected == Some(id) => {
                self.app.pressed = None;
                self.act(Action::CopyValue, time);
            }
            None => {
                self.app.focus = None;
            }
            _ => {}
        }
        self.sync_input();
        self.invalidate();
    }

    fn up(&mut self, pt: Point, time: u64) {
        let pressed = self.app.pressed.take();
        unsafe {
            ReleaseCapture();
        }
        if let Some(action) = pressed
            && self.frame.at(pt) == Some(action)
            && !matches!(action, Action::Focus(_))
        {
            self.act(action, time);
        }
        self.invalidate();
    }

    fn act(&mut self, action: Action, time: u64) {
        let effect = self.app.act(action, time);
        self.effect(effect, time);
    }

    fn background(&mut self, time: u64) {
        self.input.reset();
        self.frame = Frame::default();
        self.renderer = Renderer::default();
        self.canvas = None;
        if !self.registered {
            self.secure(time);
        }
        if self.tray.add() {
            // SAFETY: the icon has a working restore path before we hide.
            unsafe {
                ShowWindow(self.window, SW_HIDE);
            }
        } else {
            self.fallback_minimize(time);
        }
    }

    fn fallback_minimize(&mut self, time: u64) {
        // Never leave an inaccessible background process when Explorer is
        // unavailable. The taskbar remains a restore path when it returns.
        self.secure(time);
        unsafe {
            ShowWindow(self.window, SW_SHOWMINNOACTIVE);
        }
    }

    fn restore(&mut self, time: u64) {
        self.tick(time);
        if self.waiting_to_exit {
            return;
        }
        self.tray.remove();
        // SAFETY: restore on our window's UI thread, including a hidden
        // maximized window. A restore never serves as an unlock operation.
        unsafe {
            if IsIconic(self.window) != 0 {
                ShowWindow(self.window, SW_RESTORE);
            } else if IsWindowVisible(self.window) == 0 {
                ShowWindow(self.window, SW_SHOW);
            }
            self.app.maximized = IsZoomed(self.window) != 0;
            SetForegroundWindow(self.window);
            self.app.active = GetForegroundWindow() == self.window;
        }
        self.scale = geometry::scale(self.window);
        self.sync_input();
        self.invalidate();
    }

    fn effect(&mut self, effect: Effect, time: u64) {
        self.app.show_hint = false;
        self.hover_since = time;
        let cut = matches!(effect, Effect::Cut(_));
        match effect {
            Effect::None => {}
            Effect::Purge => {
                self.input.reset();
                self.clipboard.purge(self.window);
                if !self.app.vault().is_open() {
                    self.frame = Frame::default();
                    self.canvas = None;
                }
            }
            Effect::Background => self.background(time),
            Effect::Close => {
                self.secure(time);
                if self.clipboard.purge(self.window) || self.waiting_to_exit {
                    unsafe {
                        PostQuitMessage(0);
                    }
                } else {
                    self.waiting_to_exit = true;
                    self.app.notify(COPY_ERROR, true, time);
                }
            }
            Effect::Minimize | Effect::Maximize => {
                let command = if matches!(effect, Effect::Minimize) {
                    SC_MINIMIZE
                } else if self.app.maximized {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                };
                unsafe {
                    PostMessageW(self.window, WM_SYSCOMMAND, command as WPARAM, 0);
                }
            }
            Effect::Paste => self.paste(time),
            Effect::Copy(value) | Effect::Cut(value) => {
                let seconds = self.app.vault().settings().clipboard_seconds;
                match self.clipboard.copy(self.window, &value, seconds, time) {
                    Ok(()) => {
                        if cut {
                            self.app.erase(false, false, time);
                        }
                        let text = match seconds {
                            QUICK_CLIPBOARD => "已复制，将在 15 秒后清理",
                            LONG_CLIPBOARD => "已复制，将在 60 秒后清理",
                            _ => "已复制，将在 30 秒后清理",
                        };
                        self.app.notify(text, false, time);
                    }
                    Err(error) => self.app.notify(error, true, time),
                }
            }
        }
        self.sync_input();
        self.invalidate();
    }

    pub fn quit(&mut self) {
        self.tray.remove();
        self.clipboard.purge(self.window);
    }

    fn paste(&mut self, time: u64) {
        if self.app.field().is_none() {
            return;
        }
        match clipboard::paste(self.window) {
            Ok(text) => self.app.insert(&text, time),
            Err(e) => self.app.notify(e, true, time),
        }
        self.invalidate();
    }

    fn key(&mut self, vk: u16, l: LPARAM, time: u64) {
        let mods = input::modifiers();
        self.consume_space = vk == VK_SPACE && self.app.field().is_none();
        if (mods.control && vk == VK_V) || (mods.shift && vk == VK_INSERT) {
            self.paste(time);
            return;
        }
        if l & REPEAT_MASK != 0 && matches!(vk, VK_RETURN | VK_ESCAPE | VK_SPACE) {
            return;
        }
        let effect = keys::key(&mut self.app, &self.frame, vk, mods, time);
        self.effect(effect, time);
    }

    fn character(&mut self, ch: char, time: u64) {
        if ch == ' ' && std::mem::take(&mut self.consume_space) {
            return;
        }
        if self.app.field().is_some() && !ch.is_control() {
            let mut buffer = Zeroizing::new([0; UTF8_MAX]);
            self.app.insert(ch.encode_utf8(&mut *buffer), time);
            self.invalidate();
        }
    }

    fn tick(&mut self, time: u64) {
        let (mut changed, locked) = self.app.tick(time);
        if locked {
            self.input.reset();
            self.frame = Frame::default();
            self.canvas = None;
            self.sync_input();
            self.clipboard.purge(self.window);
        } else if self.clipboard.expire(self.window, time) && self.waiting_to_exit {
            unsafe {
                PostQuitMessage(0);
            }
        } else if self.waiting_to_exit && self.app.toast.is_none() {
            self.app.notify(COPY_ERROR, true, time);
            changed = true;
        }
        if self.app.hover.is_some()
            && self.app.pressed.is_none()
            && !self.app.show_hint
            && time.saturating_sub(self.hover_since) >= HINT_WAIT
            && self.frame.hits.iter().any(|h| Some(h.action) == self.app.hover && !h.hint.is_empty())
        {
            self.app.show_hint = true;
            changed = true;
        }
        if changed {
            self.invalidate();
        } else if self.canvas.is_some() && time.saturating_sub(self.painted_at) >= SURFACE_IDLE_MS {
            // Windows retains the presented surface. Release our pixel buffers
            // and font handles until another input or expose needs a new frame.
            self.canvas = None;
            self.renderer = Renderer::default();
        }
    }

    fn secure(&mut self, time: u64) {
        self.input.reset();
        self.app.lock(time);
        self.clipboard.purge(self.window);
        self.canvas = None;
        self.frame = Frame::default();
        self.sync_input();
        self.invalidate();
    }

    pub fn dispatch(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let time = now();
        let resume = matches!(msg, WM_KEYDOWN | WM_CHAR | WM_CONTEXTMENU | WM_PASTE)
            || (msg == WM_LBUTTONDOWN
                && self.frame.at(self.logical(message_point(l))) != Some(Action::Close));
        if self.waiting_to_exit && resume {
            self.waiting_to_exit = false;
            self.app.toast = None;
        }
        match msg {
            tray::CALLBACK => {
                if let Some(event) = self.tray.event(w, l) {
                    unsafe {
                        PostMessageW(self.window, event, 0, 0);
                    }
                }
            }
            tray::RESTORE => self.restore(time),
            WM_COMMAND if l == 0 && w == tray::OPEN_ID => self.restore(time),
            WM_COMMAND if l == 0 && w == tray::LOCK_ID => self.secure(time),
            WM_COMMAND | WM_SYSCOMMAND if w == tray::EXIT_ID => self.act(Action::Quit, time),
            msg if self.tray.restarted(msg) => {
                if !self.tray.reattach() {
                    self.fallback_minimize(time);
                }
            }
            super::native::WM_BROWSER => {
                self.tick(time);
                if !self.waiting_to_exit
                    && super::native::answer(w as u32, l as u64, |request| {
                        self.app.browser_request(request, now())
                    })
                {
                    self.restore(time);
                }
            }
            WM_PAINT => self.paint(),
            WM_NCHITTEST => return Some(self.non_client(l)),
            WM_SETCURSOR if l as u16 as u32 == HTCLIENT => {
                self.cursor();
                return Some(1);
            }
            WM_SIZE => {
                if w as u32 == SIZE_MINIMIZED {
                    self.secure(time);
                }
                self.app.maximized = w as u32 == SIZE_MAXIMIZED;
                self.scale = geometry::scale(self.window);
                self.invalidate();
            }
            WM_TIMER => self.tick(time),
            WM_MOUSEMOVE => self.hover(self.logical(message_point(l)), time),
            WM_MOUSELEAVE => {
                self.app.hover = None;
                self.app.show_hint = false;
                self.invalidate();
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.down(self.logical(message_point(l)), msg == WM_LBUTTONDBLCLK, time)
            }
            WM_LBUTTONUP => self.up(self.logical(message_point(l)), time),
            WM_CONTEXTMENU => {
                let point = if l == -1 {
                    self.app.focus.and_then(|a| self.frame.area(a)).map(|r| (r.cx(), r.cy()))
                } else {
                    Some(self.logical(self.local_point(l)))
                };
                if let Some(point) = point {
                    self.app.popup_at(&self.frame, point, time);
                    self.sync_input();
                    self.invalidate();
                }
            }
            WM_CAPTURECHANGED => {
                self.app.pressed = None;
                self.invalidate();
            }
            WM_MOUSEWHEEL => {
                self.app.popup = None;
                let point = self.logical(self.local_point(l));
                let detail = self.frame.detail.contains(point)
                    && (self.app.revealed.is_some() || self.frame.card_capacity > 0);
                self.wheel -= (w >> WORD_BITS) as i16 as i32;
                let n = self.wheel / WHEEL_DELTA as i32;
                self.wheel %= WHEEL_DELTA as i32;
                self.app.touch(time);
                if let Some(t) =
                    self.frame.inputs.iter().find(|t| t.area.contains(point) && t.field.multiline())
                {
                    let offset = t
                        .offset
                        .saturating_add_signed(n as isize)
                        .min(t.lines.len().saturating_sub(t.capacity));
                    self.app.editor_mut(t.field).scroll = Some(offset);
                } else {
                    self.app.scroll(if detail { n } else { n * WHEEL_ROWS }, detail);
                }
                self.invalidate();
            }
            WM_KEYDOWN => self.key(w as u16, l, time),
            WM_CHAR => {
                if let Some(ch) = self.input.character(w as u16) {
                    self.character(ch, time);
                }
            }
            WM_UNICHAR => {
                if w as u32 == UNICODE_NOCHAR {
                    return Some(1);
                }
                if let Some(ch) = char::from_u32(w as u32) {
                    self.character(ch, time);
                }
            }
            WM_IME_COMPOSITION if l as u32 & GCS_RESULTSTR != 0 => {
                if let Some(text) = self.input.composition(self.window) {
                    self.app.insert(&text, time);
                    self.invalidate();
                }
            }
            WM_PASTE => self.paste(time),
            WM_ACTIVATEAPP if w == 0 => {
                self.app.deactivate();
                self.input.reset();
                if !self.registered {
                    self.secure(time);
                }
                self.invalidate();
            }
            WM_SETFOCUS | WM_ACTIVATEAPP => {
                self.tick(time);
                self.app.active = true;
                self.sync_input();
                self.invalidate();
            }
            WM_KILLFOCUS => {
                self.app.deactivate();
                self.input.reset();
                self.invalidate();
            }
            WM_WTSSESSION_CHANGE
                if matches!(
                    w as u32,
                    WTS_SESSION_LOCK | WTS_SESSION_LOGOFF | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT
                ) =>
            {
                self.secure(time)
            }
            WM_POWERBROADCAST if w as u32 == PBT_APMSUSPEND => {
                self.secure(time);
                return Some(1);
            }
            WM_QUERYENDSESSION => {
                self.secure(time);
                return Some(1);
            }
            WM_CLOSE if self.waiting_to_exit => self.act(Action::Quit, time),
            WM_CLOSE if unsafe { IsWindowVisible(self.window) } != 0 => self.act(Action::Close, time),
            WM_CLOSE => {}
            _ => return None,
        }
        Some(0)
    }
}
