//! The clipboard is the only intentional plaintext hand-off to another process.
//! Any failure to set Windows' history/sync exclusion markers aborts the copy.
use super::transfer::{EMPTY, FAILED, Lease, Transaction, decode};
use crate::{
    ui::paint::utf16,
    vault::{MAX_VALUE_BYTES, Secret},
};
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT};
use zeroize::Zeroize;

const TEXT: u32 = CF_UNICODETEXT as u32;
const MAX_WIDE: usize = MAX_VALUE_BYTES + 1;
const BUSY: &str = "剪贴板正忙，请稍后重试。";

struct Open(HWND);

impl Open {
    fn acquire(window: HWND) -> Result<Open, &'static str> {
        // SAFETY: the user32 HWND is never dereferenced in Rust.
        if unsafe { OpenClipboard(window) } == 0 { Err(BUSY) } else { Ok(Self(window)) }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the sole constructor acquired the clipboard on this thread.
        unsafe {
            CloseClipboard();
        }
    }
}

fn place(format: u32, bytes: &[u16]) -> Result<(), &'static str> {
    // SAFETY: GlobalAlloc is sized for bytes. A successful SetClipboardData
    // transfers ownership to Windows; all other exits release the allocation.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, size_of_val(bytes));
        if memory.is_null() {
            return Err(FAILED);
        }
        let p = GlobalLock(memory).cast::<u16>();
        if p.is_null() {
            GlobalFree(memory);
            return Err(FAILED);
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        GlobalUnlock(memory);
        if SetClipboardData(format, memory).is_null() {
            let p = GlobalLock(memory).cast::<u16>();
            if !p.is_null() {
                std::slice::from_raw_parts_mut(p, bytes.len()).zeroize();
                GlobalUnlock(memory);
            }
            GlobalFree(memory);
            return Err(FAILED);
        }
    }
    Ok(())
}

pub fn paste(window: HWND) -> Result<Secret, &'static str> {
    let _open = Open::acquire(window)?;
    // SAFETY: CF_UNICODETEXT provides an HGLOBAL. Never read beyond the
    // allocation, even when another local program supplies a malformed block.
    unsafe {
        let data = GetClipboardData(TEXT);
        if data.is_null() {
            return Err(EMPTY);
        }
        let count = GlobalSize(data) / size_of::<u16>();
        if count == 0 {
            return Err(EMPTY);
        }
        let p = GlobalLock(data).cast::<u16>();
        if p.is_null() {
            return Err(EMPTY);
        }
        let units = std::slice::from_raw_parts(p, count.min(MAX_WIDE));
        let result = decode(units);
        GlobalUnlock(data);
        result
    }
}

impl Transaction for Open {
    fn clear(&mut self) -> Result<(), &'static str> {
        if unsafe { EmptyClipboard() } == 0 { Err(BUSY) } else { Ok(()) }
    }

    fn put(&mut self, name: Option<&str>, units: &[u16]) -> Result<(), &'static str> {
        let format = if let Some(name) = name {
            let mut format = utf16(name);
            format.push(0);
            // SAFETY: the registered name has a NUL terminator.
            unsafe { RegisterClipboardFormatW(format.as_ptr()) }
        } else {
            TEXT
        };
        if format == 0 {
            return Err(FAILED);
        }
        place(format, units)
    }

    fn sequence(&self) -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    fn owns(&self) -> bool {
        unsafe { GetClipboardOwner() == self.0 }
    }
}

#[derive(Default)]
pub struct Clipboard(Lease);

impl Clipboard {
    pub fn copy(&mut self, window: HWND, value: &str, seconds: u8, now: u64) -> Result<(), &'static str> {
        self.0.copy(&mut Open::acquire(window)?, value, seconds, now)
    }

    pub fn expire(&mut self, window: HWND, now: u64) -> bool {
        match self.0.due(now) {
            None => true,
            Some(false) => false,
            Some(true) => {
                let Ok(mut open) = Open::acquire(window) else {
                    return false;
                };
                self.0.expire(&mut open, now)
            }
        }
    }

    pub fn purge(&mut self, window: HWND) -> bool {
        self.0.revoke();
        self.expire(window, 0)
    }
}
