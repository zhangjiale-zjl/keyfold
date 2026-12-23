//! Browser protocol. The desktop owns decryption and all authorization decisions.
use crate::vault::{ClientHash, EntryId, Kind, Vault, normalize_website, validate_web_password};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

pub const EXTENSION_ORIGIN: &str = "chrome-extension://dghbgahlgcmklleckcfclafjhefkmddd/";
pub const MAX_REQUEST: usize = 4096;
pub const MAX_REPLY: usize = 256 * 1024;
pub const PAIR_LIFETIME_MS: u64 = 60_000;
pub const TICKET_LIFETIME_MS: u64 = 30_000;
const KEY_CHARS: usize = 64;
const MAX_CHOICES: usize = 32;
const MAX_TICKETS: usize = MAX_CHOICES * 4;
const CODE_BYTES: usize = 4;
const TICKET_BYTES: usize = 16;
const STATUS_CAPACITY: usize = 128;
const HEX_WIDTH: usize = 2;

pub type Wire = Zeroizing<Vec<u8>>;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Request<'a> {
    Open,
    Status { client: &'a str },
    Pair { client: &'a str },
    List { client: &'a str, origin: &'a str, mode: Mode },
    Fill { client: &'a str, origin: &'a str, ticket: &'a str },
}

#[derive(Copy, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Login,
    Username,
}

#[derive(Serialize)]
struct Choice<'a> {
    ticket: String,
    username: &'a str,
    title: &'a str,
}

#[derive(Serialize)]
struct Choices<'a> {
    status: &'static str,
    choices: Vec<Choice<'a>>,
    more: bool,
}

#[derive(Serialize)]
struct Credential<'a> {
    status: &'static str,
    username: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<&'a str>,
}

pub fn status(name: &'static str) -> Wire {
    let mut wire = Zeroizing::new(Vec::with_capacity(STATUS_CAPACITY));
    wire.extend_from_slice(b"{\"status\":\"");
    wire.extend_from_slice(name.as_bytes());
    wire.extend_from_slice(b"\"}");
    wire
}

fn encode(value: &impl Serialize) -> Wire {
    // Avoid reallocating a partially written credential. Only the final encoded
    // message passes through the broker, and its buffer is wiped on drop.
    let mut bytes = Zeroizing::new(Vec::with_capacity(MAX_REPLY));
    if serde_json::to_writer(&mut *bytes, value).is_err() || bytes.len() > MAX_REPLY {
        return status("failed");
    }
    bytes
}

fn valid_hex(s: &str, size: usize) -> bool {
    s.len() == size && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn client_hash(token: &str) -> Option<ClientHash> {
    valid_hex(token, KEY_CHARS).then(|| Sha256::digest(token.as_bytes()).into())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * HEX_WIDTH);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn pairing_code(client: &ClientHash) -> String {
    hex(&client[..CODE_BYTES]).to_ascii_uppercase()
}

fn exact(origin: &str) -> bool {
    normalize_website(origin).is_ok_and(|canonical| canonical == origin)
}

struct Ticket {
    value: String,
    client: ClientHash,
    origin: String,
    mode: Mode,
    id: EntryId,
    revision: ClientHash,
    until: u64,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.value.zeroize();
        self.origin.zeroize();
    }
}

#[derive(Default)]
pub struct Access {
    tickets: Vec<Ticket>,
    pending: Option<(ClientHash, u64)>,
}

impl Access {
    pub fn clear(&mut self) {
        self.tickets.clear();
        self.pending = None;
    }

    pub fn expire(&mut self, now: u64) -> bool {
        self.tickets.retain(|item| item.until > now);
        if self.pending.is_some_and(|(_, end)| now >= end) {
            self.pending = None;
            return true;
        }
        false
    }

    pub fn code(&self) -> Option<String> {
        self.pending.as_ref().map(|(client, _)| pairing_code(client))
    }

    pub fn cancel_pairing(&mut self) {
        self.pending = None;
    }

    pub fn accept(&mut self, vault: &mut Vault, now: u64) -> crate::vault::Result<()> {
        self.expire(now);
        let Some((client, _)) = self.pending else {
            return Err(crate::vault::Error::Expired);
        };
        vault.authorize_browser(client)?;
        self.clear();
        Ok(())
    }

    /// The native UI consumes the paired flag to show a confirmation dialog.
    /// No request received over this channel can approve a client.
    pub fn request(&mut self, vault: &Vault, raw: &[u8], now: u64, can_prompt: bool) -> (Wire, bool) {
        self.expire(now);
        if raw.len() > MAX_REQUEST {
            return (status("invalid"), false);
        }
        let Ok(request) = serde_json::from_slice::<Request<'_>>(raw) else {
            return (status("invalid"), false);
        };
        let token = match request {
            Request::Open => return (status(if vault.is_open() { "opened" } else { "locked" }), true),
            Request::Status { client }
            | Request::Pair { client }
            | Request::List { client, .. }
            | Request::Fill { client, .. } => client,
        };
        let Some(client) = client_hash(token) else {
            return (status("invalid"), false);
        };
        if !vault.is_open() {
            return (status("locked"), false);
        }
        if !vault.clients().contains(&client) {
            if matches!(request, Request::Pair { .. }) {
                if !can_prompt || self.pending.is_some() {
                    return (status("busy"), false);
                }
                self.pending = Some((client, now + PAIR_LIFETIME_MS));
                return (status("pending"), true);
            }
            if self.pending.is_some_and(|(waiting, _)| waiting == client) {
                return (status("pending"), false);
            }
            return (status("unpaired"), false);
        }
        let reply = match request {
            Request::Status { .. } | Request::Pair { .. } => status("ready"),
            Request::List { origin, mode, .. } if exact(origin) => {
                self.list(vault, client, origin, mode, now)
            }
            Request::Fill { origin, ticket, .. } if exact(origin) => self.fill(vault, client, origin, ticket),
            _ => status("invalid"),
        };
        (reply, false)
    }

    fn list(&mut self, vault: &Vault, client: ClientHash, origin: &str, mode: Mode, now: u64) -> Wire {
        let Ok(revision) = vault.current_revision() else {
            return status("locked");
        };
        self.tickets.retain(|t| t.client != client || t.origin != origin);
        let mut choices = Vec::new();
        let mut more = false;
        let mut matched: Vec<_> = vault
            .entries()
            .iter()
            .filter_map(|entry| {
                let login = entry.login.as_ref()?;
                (entry.kind == Kind::Password && login.matches(origin)).then_some((entry, login))
            })
            .collect();
        matched.sort_by_key(|(entry, _)| !entry.favorite);
        for (entry, login) in matched {
            if choices.len() >= MAX_CHOICES {
                more = true;
                break;
            }
            let mut random = [0; TICKET_BYTES];
            if getrandom::fill(&mut random).is_err() {
                return status("failed");
            }
            let ticket = hex(&random);
            if self.tickets.len() >= MAX_TICKETS {
                self.tickets.remove(0);
            }
            self.tickets.push(Ticket {
                value: ticket.clone(),
                client,
                origin: origin.to_owned(),
                mode,
                id: entry.id,
                revision,
                until: now + TICKET_LIFETIME_MS,
            });
            choices.push(Choice { ticket, username: login.username(), title: &entry.key });
        }
        encode(&Choices { status: "choices", choices, more })
    }

    fn fill(&mut self, vault: &Vault, client: ClientHash, origin: &str, ticket: &str) -> Wire {
        let Some(index) = self.tickets.iter().position(|t| t.client == client && t.value == ticket) else {
            return status("expired");
        };
        let selected = self.tickets.remove(index);
        self.tickets.retain(|t| t.client != client || t.origin != selected.origin);
        if selected.origin != origin || vault.current_revision() != Ok(selected.revision) {
            return status("expired");
        }
        let Some(entry) = vault.get(selected.id) else {
            return status("expired");
        };
        let Some(login) = entry.login.as_ref() else {
            return status("expired");
        };
        if entry.kind != Kind::Password || !login.matches(origin) {
            return status("expired");
        }
        if selected.mode == Mode::Username {
            return encode(&Credential { status: "filled", username: login.username(), password: None });
        }
        let Ok(password) = vault.value(selected.id) else {
            return status("failed");
        };
        if validate_web_password(&password).is_err() {
            return status("failed");
        }
        encode(&Credential { status: "filled", username: login.username(), password: Some(&password) })
    }
}
