//! The outer AEAD covers the entire payload and authenticates the fixed header.
//! Entry values remain sealed while the user browses metadata.
use super::crypto::{self, KEY_SIZE, Key, NONCE_SIZE, Nonce, SALT_SIZE, Salt, TAG_SIZE};
use super::login::{ClientHash, Login, MAX_BROWSERS, MAX_ORIGIN_BYTES, MAX_ORIGINS, MAX_USERNAME_BYTES};
use super::model::*;
use super::{Error, Result};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::rc::Rc;
use zeroize::Zeroizing;

const V1: &[u8] = b"KEYFOLD\x01";
const MAGIC: &[u8] = b"KEYFOLD\x02";
const HEADER: usize = MAGIC.len() + SALT_SIZE + NONCE_SIZE;
const COUNT_BYTES: usize = size_of::<u32>();
const FIELD_COUNT: usize = 3;
const TIMESTAMP_COUNT: usize = 2;
const FLAG_BYTES: usize = 2;
const SETTINGS_BYTES: usize = 2;
const RECORD_FIXED: usize = size_of::<EntryId>()
    + TIMESTAMP_COUNT * size_of::<u64>()
    + FLAG_BYTES
    + NONCE_SIZE
    + FIELD_COUNT * COUNT_BYTES;
pub(super) const FILE_LIMIT: usize = 8 * 1024 * 1024;
const REVISION_SIZE: usize = 32;
pub(super) type Revision = [u8; REVISION_SIZE];

pub(super) fn revision(bytes: &[u8]) -> Revision {
    Sha256::digest(bytes).into()
}

pub(super) struct Session {
    pub salt: Salt,
    pub outer: Key,
    pub revision: Revision,
    pub data: Data,
}

#[derive(Clone)]
pub(super) struct Data {
    pub inner: Rc<Key>,
    pub clients: Vec<ClientHash>,
    pub settings: Settings,
    pub entries: Vec<Entry>,
}

impl Session {
    pub fn create(password: &str) -> Result<Self> {
        validate_new_password(password)?;
        let salt = crypto::random()?;
        Ok(Self {
            salt,
            outer: crypto::derive(password, &salt)?,
            revision: Revision::default(),
            data: Data {
                inner: Rc::new(crypto::new_key()?),
                clients: Vec::new(),
                settings: Settings::default(),
                entries: Vec::new(),
            },
        })
    }

    pub fn decode(file: &[u8], password: &str) -> Result<Self> {
        let with_logins = file.starts_with(MAGIC);
        if file.len() < HEADER + TAG_SIZE || !(with_logins || file.starts_with(V1)) {
            return Err(Error::Format);
        }
        if password.is_empty() || password.len() > MAX_PASSWORD_BYTES {
            return Err(Error::Authentication);
        }
        let mut reader = Reader(&file[MAGIC.len()..]);
        let salt = reader.fixed::<SALT_SIZE>()?;
        let nonce = reader.fixed::<NONCE_SIZE>()?;
        let outer = crypto::derive(password, &salt)?;
        let buf = crypto::open(&outer, &nonce, &file[..HEADER], reader.0)?;
        Ok(Self { salt, outer, revision: revision(file), data: Data::decode(&buf, with_logins)? })
    }

    pub fn encode(&self, data: &Data) -> Result<Vec<u8>> {
        let nonce = crypto::random::<NONCE_SIZE>()?;
        let mut body = data.encode()?;
        let mut file = Vec::with_capacity(HEADER + body.len() + TAG_SIZE);
        file.extend_from_slice(MAGIC);
        file.extend_from_slice(&self.salt);
        file.extend_from_slice(&nonce);
        crypto::seal(&self.outer, &nonce, &file, &mut body)?;
        file.extend_from_slice(&body);
        Ok(file)
    }
}

impl Data {
    fn encode(&self) -> Result<Zeroizing<Vec<u8>>> {
        // Reserve once, before writing keys, so growth never releases plaintext.
        let bytes = self
            .entries
            .iter()
            .map(|item| {
                let extra = item.login.as_ref().map_or(0, |login| {
                    COUNT_BYTES
                        + login.username().len()
                        + login.origins().iter().map(|o| COUNT_BYTES + o.len()).sum::<usize>()
                });
                RECORD_FIXED
                    + item.key.len()
                    + item.note.len()
                    + item.ciphertext.len()
                    + size_of::<u8>()
                    + extra
            })
            .sum::<usize>()
            + KEY_SIZE
            + size_of::<u8>()
            + self.clients.len() * size_of::<ClientHash>()
            + SETTINGS_BYTES
            + COUNT_BYTES;
        if HEADER + bytes + TAG_SIZE > FILE_LIMIT {
            return Err(Error::Full);
        }
        let mut buf = Zeroizing::new(Vec::with_capacity(bytes + TAG_SIZE));
        buf.extend_from_slice(&self.inner[..]);
        buf.push(self.settings.idle_minutes);
        buf.push(self.settings.clipboard_seconds);
        buf.push(self.clients.len() as u8);
        for client in &self.clients {
            buf.extend_from_slice(client);
        }
        buf.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for item in &self.entries {
            buf.extend_from_slice(&item.id.to_le_bytes());
            buf.extend_from_slice(&item.created.to_le_bytes());
            buf.extend_from_slice(&item.modified.to_le_bytes());
            buf.push(item.kind as u8);
            buf.push(u8::from(item.favorite));
            buf.extend_from_slice(&item.nonce);
            for field in [item.key.as_bytes(), item.note.as_bytes(), item.ciphertext.as_slice()] {
                buf.extend_from_slice(&(field.len() as u32).to_le_bytes());
                buf.extend_from_slice(field);
            }
            if let Some(login) = &item.login {
                buf.push(login.origins().len() as u8);
                for text in
                    std::iter::once(login.username()).chain(login.origins().iter().map(String::as_str))
                {
                    buf.extend_from_slice(&(text.len() as u32).to_le_bytes());
                    buf.extend_from_slice(text.as_bytes());
                }
            } else {
                buf.push(0);
            }
        }
        debug_assert_eq!(buf.len(), bytes);
        Ok(buf)
    }

    fn decode(bytes: &[u8], with_logins: bool) -> Result<Self> {
        let mut r = Reader(bytes);
        let mut inner = Key::allocate()?;
        inner.copy_from_slice(r.take(KEY_SIZE)?);
        let settings = Settings { idle_minutes: r.byte()?, clipboard_seconds: r.byte()? };
        settings.validate()?;
        let mut clients = Vec::new();
        if with_logins {
            let n = usize::from(r.byte()?);
            if n > MAX_BROWSERS {
                return Err(Error::Format);
            }
            for _ in 0..n {
                let digest: ClientHash = r.fixed()?;
                if clients.contains(&digest) {
                    return Err(Error::Format);
                }
                clients.push(digest);
            }
        }
        let count = r.count(MAX_ENTRIES)?;
        let mut entries = Vec::with_capacity(count);
        let mut ids = HashSet::with_capacity(count);
        for _ in 0..count {
            let id = u64::from_le_bytes(r.fixed()?);
            if !ids.insert(id) {
                return Err(Error::Format);
            }
            let created = u64::from_le_bytes(r.fixed()?);
            let modified = u64::from_le_bytes(r.fixed()?);
            let kind = *Kind::ALL.get(usize::from(r.byte()?)).ok_or(Error::Format)?;
            let favorite = match r.byte()? {
                0 => false,
                1 => true,
                _ => return Err(Error::Format),
            };
            let nonce: Nonce = r.fixed()?;
            let key = r.text(MAX_NAME_BYTES)?;
            let note = r.text(MAX_NOTE_BYTES)?;
            validate_metadata(key, note).map_err(|_| Error::Format)?;
            let ciphertext = r.bytes(MAX_VALUE_BYTES + TAG_SIZE)?;
            if ciphertext.len() <= TAG_SIZE {
                return Err(Error::Format);
            }
            let login = if with_logins { r.login(kind)? } else { None };
            entries.push(Entry {
                id,
                key: key.to_owned(),
                note: note.to_owned(),
                kind,
                favorite,
                login,
                created,
                modified,
                nonce,
                ciphertext: ciphertext.to_vec(),
            });
        }
        let mut names = HashSet::with_capacity(count);
        if !r.0.is_empty() || entries.iter().any(|e| !names.insert(e.key.as_str())) {
            return Err(Error::Format);
        }
        Ok(Self { inner: Rc::new(inner), clients, settings, entries })
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn login(&mut self, kind: Kind) -> Result<Option<Login>> {
        let count = usize::from(self.byte()?);
        if count == 0 {
            return Ok(None);
        }
        if count > MAX_ORIGINS {
            return Err(Error::Format);
        }
        let username = self.text(MAX_USERNAME_BYTES)?;
        let mut fields = Vec::with_capacity(count);
        for _ in 0..count {
            fields.push(self.text(MAX_ORIGIN_BYTES)?);
        }
        let websites = Zeroizing::new(fields.join(" "));
        let login =
            Login::from_fields(kind, username, &websites).map_err(|_| Error::Format)?.ok_or(Error::Format)?;
        if login.origins() != fields || login.username() != username {
            return Err(Error::Format);
        }
        Ok(Some(login))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (item, rest) = self.0.split_at_checked(n).ok_or(Error::Format)?;
        self.0 = rest;
        Ok(item)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Error::Format)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn count(&mut self, limit: usize) -> Result<usize> {
        let n = u32::from_le_bytes(self.fixed()?) as usize;
        if n > limit {
            return Err(Error::Format);
        }
        Ok(n)
    }

    fn bytes(&mut self, limit: usize) -> Result<&'a [u8]> {
        let n = self.count(limit)?;
        self.take(n)
    }

    fn text(&mut self, limit: usize) -> Result<&'a str> {
        std::str::from_utf8(self.bytes(limit)?).map_err(|_| Error::Format)
    }
}
