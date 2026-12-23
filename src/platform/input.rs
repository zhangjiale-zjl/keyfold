use crate::ui::{keys::Modifiers, paint::Point};
use crate::vault::Secret;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::Input::{Ime::*, KeyboardAndMouse::*},
};
use zeroize::Zeroizing;

const MAX_IME_BYTES: i32 = 4096;
const TRAILING: u16 = 0xdc00;
const HIGH_START: u16 = 0xd800;
const LOW_END: u16 = 0xdfff;
const FIRST_SUPPLEMENTARY: u32 = 0x10000;
const SURROGATE_SHIFT: u32 = 10;
const UTF8_UNIT_LIMIT: usize = 3;

fn held(code: u16) -> bool {
    // SAFETY: the input queue belongs to this desktop window's thread.
    unsafe { GetKeyState(i32::from(code)) < 0 }
}

pub fn caps() -> bool {
    unsafe { GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0 }
}

pub fn modifiers() -> Modifiers {
    Modifiers { control: held(VK_CONTROL) && !held(VK_MENU), shift: held(VK_SHIFT) }
}

#[derive(Default)]
pub struct Input {
    high: Option<u16>,
    ime_allowed: Option<bool>,
}

impl Input {
    pub fn reset(&mut self) {
        self.high = None;
    }

    pub fn character(&mut self, unit: u16) -> Option<char> {
        let high = self.high.take();
        if (HIGH_START..TRAILING).contains(&unit) {
            self.high = Some(unit);
            return None;
        }
        if (TRAILING..=LOW_END).contains(&unit) {
            let upper = u32::from(high? - HIGH_START) << SURROGATE_SHIFT;
            return char::from_u32(FIRST_SUPPLEMENTARY + upper + u32::from(unit - TRAILING));
        }
        char::from_u32(unit.into()).filter(|ch| !ch.is_control())
    }

    pub fn associate(&mut self, window: HWND, allow: bool) {
        if self.ime_allowed == Some(allow) {
            return;
        }
        self.reset();
        // SAFETY: restore only the window thread's own default input context.
        unsafe {
            if allow {
                ImmAssociateContextEx(window, null_mut(), IACE_DEFAULT);
            } else {
                ImmAssociateContext(window, null_mut());
            }
        }
        self.ime_allowed = Some(allow);
    }

    pub fn position(&self, window: HWND, logical: Point, scale: f32) {
        if self.ime_allowed != Some(true) {
            return;
        }
        let point = POINT { x: (logical.0 * scale).round() as i32, y: (logical.1 * scale).round() as i32 };
        // SAFETY: all IME access stays within the lifetime of the borrowed context.
        unsafe {
            let context = ImmGetContext(window);
            if context.is_null() {
                return;
            }
            let composition =
                COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: point, ..Default::default() };
            let candidate =
                CANDIDATEFORM { dwStyle: CFS_CANDIDATEPOS, ptCurrentPos: point, ..Default::default() };
            ImmSetCompositionWindow(context, &composition);
            ImmSetCandidateWindow(context, &candidate);
            ImmReleaseContext(window, context);
        }
    }

    pub fn composition(&self, window: HWND) -> Option<Secret> {
        if self.ime_allowed != Some(true) {
            return None;
        }
        // SAFETY: query size in bytes, bound the allocation and supply that exact
        // capacity. Never read a partial or malformed result.
        unsafe {
            let context = ImmGetContext(window);
            if context.is_null() {
                return None;
            }
            let size = ImmGetCompositionStringW(context, GCS_RESULTSTR, null_mut(), 0);
            if size <= 0 || size > MAX_IME_BYTES || !(size as usize).is_multiple_of(size_of::<u16>()) {
                ImmReleaseContext(window, context);
                return None;
            }
            let mut units = Zeroizing::new(vec![0u16; size as usize / size_of::<u16>()]);
            let n = ImmGetCompositionStringW(context, GCS_RESULTSTR, units.as_mut_ptr().cast(), size as u32);
            ImmReleaseContext(window, context);
            if n != size {
                return None;
            }
            let mut result = Secret::new(String::with_capacity(units.len() * UTF8_UNIT_LIMIT));
            for c in char::decode_utf16(units.iter().copied()) {
                result.push(c.ok()?);
            }
            Some(result)
        }
    }
}
