use super::crypto::{self, Key, NONCE_SIZE, Nonce, TAG_SIZE};
use super::{Error, Login, Result};
use std::time::{SystemTime, UNIX_EPOCH};
use zeroize::{Zeroize, Zeroizing};

pub const MIN_PASSWORD_CHARS: usize = 12;
pub const MAX_PASSWORD_BYTES: usize = 1024;
pub const MAX_NAME_BYTES: usize = 256;
pub const MAX_VALUE_BYTES: usize = 64 * 1024;
pub const MAX_NOTE_BYTES: usize = 2048;
pub const MAX_ENTRIES: usize = 4096;
pub const IDLE_MINUTES: [u8; 4] = [1, 3, 5, 15];
pub const CLIPBOARD_SECONDS: [u8; 3] = [15, 30, 60];
pub const GENERATED_LENGTH: usize = 24;
const DEFAULT_IDLE: u8 = 5;
const DEFAULT_CLIPBOARD: u8 = 30;
const ALPHABET: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!@#$%&*-_+=?";
const RANDOM_BATCH: usize = 64;
const RANDOM_RANGE: usize = u8::MAX as usize + 1;
const ACCEPT_BELOW: usize = RANDOM_RANGE - RANDOM_RANGE % ALPHABET.len();

pub type Secret = Zeroizing<String>;
pub type EntryId = u64;

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Password,
    ApiKey,
    Token,
    Text,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Self::Password, Self::ApiKey, Self::Token, Self::Text];

    pub fn name(self) -> &'static str {
        match self {
            Self::Password => "密码",
            Self::ApiKey => "API 密钥",
            Self::Token => "访问令牌",
            Self::Text => "私密文本",
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Settings {
    pub idle_minutes: u8,
    pub clipboard_seconds: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self { idle_minutes: DEFAULT_IDLE, clipboard_seconds: DEFAULT_CLIPBOARD }
    }
}

impl Settings {
    pub(super) fn validate(self) -> Result<()> {
        if !IDLE_MINUTES.contains(&self.idle_minutes) || !CLIPBOARD_SECONDS.contains(&self.clipboard_seconds)
        {
            return Err(Error::Format);
        }
        Ok(())
    }
}

pub struct Draft<'a> {
    pub key: &'a str,
    pub value: &'a str,
    pub note: &'a str,
    pub kind: Kind,
    pub favorite: bool,
    pub username: &'a str,
    pub websites: &'a str,
}

#[derive(Clone)]
pub struct Entry {
    pub id: EntryId,
    pub key: String,
    pub note: String,
    pub kind: Kind,
    pub favorite: bool,
    pub login: Option<Login>,
    pub created: u64,
    pub modified: u64,
    pub(super) nonce: Nonce,
    pub(super) ciphertext: Vec<u8>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.key.zeroize();
        self.note.zeroize();
    }
}

impl Entry {
    pub(super) fn from_draft(draft: Draft<'_>, previous: Option<&Self>, key: &Key) -> Result<Self> {
        let name = draft.key.trim();
        validate_metadata(name, draft.note)?;
        let login = Login::from_fields(draft.kind, draft.username, draft.websites)?;
        if login.is_some() {
            super::validate_web_password(draft.value)?;
        }
        if draft.value.is_empty() || draft.value.len() > MAX_VALUE_BYTES || draft.value.contains('\0') {
            return Err(Error::Value);
        }
        let now = now();
        let (id, created) = match previous {
            Some(entry) => (entry.id, entry.created),
            None => (u64::from_le_bytes(crypto::random()?), now),
        };
        let nonce = crypto::random::<NONCE_SIZE>()?;
        let mut buf = Zeroizing::new(Vec::with_capacity(draft.value.len() + TAG_SIZE));
        buf.extend_from_slice(draft.value.as_bytes());
        crypto::seal(key, &nonce, &id.to_le_bytes(), &mut buf)?;
        Ok(Self {
            id,
            key: name.to_owned(),
            note: draft.note.to_owned(),
            kind: draft.kind,
            favorite: draft.favorite,
            login,
            created,
            modified: now,
            nonce,
            ciphertext: std::mem::take(&mut *buf),
        })
    }

    pub(super) fn reveal(&self, key: &Key) -> Result<Secret> {
        let bytes = crypto::open(key, &self.nonce, &self.id.to_le_bytes(), &self.ciphertext)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| Error::Format)?;
        if text.is_empty() || text.contains('\0') {
            return Err(Error::Format);
        }
        Ok(Secret::new(text.to_owned()))
    }
}

pub(super) fn validate_metadata(name: &str, note: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > MAX_NAME_BYTES
        || name.chars().any(char::is_control)
        || name.trim() != name
    {
        return Err(Error::Name);
    }
    if note.len() > MAX_NOTE_BYTES || note.contains('\0') {
        return Err(Error::Note);
    }
    Ok(())
}

pub(super) fn validate_new_password(password: &str) -> Result<()> {
    if password.trim().chars().count() < MIN_PASSWORD_CHARS
        || password.len() > MAX_PASSWORD_BYTES
        || password.contains(['\0', '\r', '\n'])
    {
        return Err(Error::Weak);
    }
    Ok(())
}

pub(super) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

/// Uniform independent draws with rejection sampling, including the group check.
pub fn generate_password() -> Result<Secret> {
    let mut result = Secret::new(String::with_capacity(GENERATED_LENGTH));
    loop {
        let mut batch = Zeroizing::new([0; RANDOM_BATCH]);
        getrandom::fill(&mut *batch).map_err(|_| Error::Random)?;
        for &byte in batch.iter() {
            let index = usize::from(byte);
            if index >= ACCEPT_BELOW {
                continue;
            }
            result.push(char::from(ALPHABET[index % ALPHABET.len()]));
            if result.len() == GENERATED_LENGTH {
                if result.bytes().any(|b| b.is_ascii_digit())
                    && result.bytes().any(|b| b.is_ascii_lowercase())
                    && result.bytes().any(|b| b.is_ascii_uppercase())
                    && result.bytes().any(|b| b.is_ascii_punctuation())
                {
                    return Ok(result);
                }
                result.zeroize();
            }
        }
    }
}
