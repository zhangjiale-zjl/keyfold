//! Expiring, owner-scoped clipboard transfers. All operations inside a
//! transaction run under a single clipboard lock, including ownership checks.
use crate::{
    ui::{paint::utf16, state::MS_PER_SECOND},
    vault::Secret,
};

pub const EXCLUSIONS: [&str; 3] = [
    "ExcludeClipboardContentFromMonitorProcessing",
    "CanIncludeInClipboardHistory",
    "CanUploadToCloudClipboard",
];
const UTF8_PER_UNIT: usize = 3;
const DWORD_UNITS: usize = size_of::<u32>() / size_of::<u16>();
pub(super) const EMPTY: &str = "剪贴板没有可粘贴的文本。";
pub(super) const FAILED: &str = "无法安全写入剪贴板，请重试。";
const OVERSIZE: &str = "剪贴板文本过长，无法粘贴。";

pub fn decode(units: &[u16]) -> Result<Secret, &'static str> {
    let end = units.iter().position(|u| *u == 0).ok_or(OVERSIZE)?;
    let mut text = Secret::new(String::with_capacity(end * UTF8_PER_UNIT));
    for ch in char::decode_utf16(units[..end].iter().copied()) {
        text.push(ch.map_err(|_| "剪贴板中的 Unicode 文本无效。")?);
    }
    if text.is_empty() {
        return Err(EMPTY);
    }
    Ok(text)
}

pub trait Transaction {
    fn clear(&mut self) -> Result<(), &'static str>;

    fn put(&mut self, name: Option<&str>, units: &[u16]) -> Result<(), &'static str>;

    fn sequence(&self) -> u32;

    fn owns(&self) -> bool;
}

#[derive(Default)]
pub struct Lease {
    owned: Option<(u32, u64)>,
}

impl Lease {
    pub fn copy(
        &mut self,
        writer: &mut impl Transaction,
        value: &str,
        seconds: u8,
        now: u64,
    ) -> Result<(), &'static str> {
        if value.is_empty() || value.contains('\0') {
            return Err(FAILED);
        }
        let mut wide = utf16(value);
        wide.push(0);
        writer.clear()?;
        self.owned = None;
        for name in EXCLUSIONS {
            writer.put(Some(name), &[0; DWORD_UNITS])?;
        }
        writer.put(None, &wide)?;
        let sequence = writer.sequence();
        if sequence == 0 || !writer.owns() {
            writer.clear()?;
            return Err(FAILED);
        }
        self.owned = Some((sequence, now + u64::from(seconds) * MS_PER_SECOND));
        Ok(())
    }

    pub fn due(&self, now: u64) -> Option<bool> {
        self.owned.map(|(_, deadline)| now >= deadline)
    }

    pub fn expire(&mut self, writer: &mut impl Transaction, now: u64) -> bool {
        let Some((sequence, deadline)) = self.owned else {
            return true;
        };
        if now < deadline {
            return false;
        }
        if writer.owns() && writer.sequence() == sequence && writer.clear().is_err() {
            return false;
        }
        self.owned = None;
        true
    }

    pub fn revoke(&mut self) {
        if let Some((_, deadline)) = &mut self.owned {
            *deadline = 0;
        }
    }
}
