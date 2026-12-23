//! Only explicitly bound password entries are eligible for browser suggestions.
use super::{Error, Kind, Result};
use url::Url;
use zeroize::Zeroize;

pub const MAX_USERNAME_BYTES: usize = 256;
pub const MAX_ORIGINS: usize = 8;
pub const MAX_ORIGIN_BYTES: usize = 300;
pub const MAX_WEBSITES_BYTES: usize = (MAX_ORIGIN_BYTES + 1) * MAX_ORIGINS;
pub const MAX_BROWSERS: usize = 8;
pub const CLIENT_HASH_SIZE: usize = 32;
pub type ClientHash = [u8; CLIENT_HASH_SIZE];
const MAX_LOGIN_PASSWORD_BYTES: usize = 4096;
const SCHEME: &str = "https://";

#[derive(Clone)]
pub struct Login {
    username: String,
    origins: Vec<String>,
}

impl Drop for Login {
    fn drop(&mut self) {
        self.username.zeroize();
        self.origins.zeroize();
    }
}

impl Login {
    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn origins(&self) -> &[String] {
        &self.origins
    }

    pub fn matches(&self, origin: &str) -> bool {
        self.origins.iter().any(|allowed| allowed == origin)
    }

    pub(super) fn from_fields(kind: Kind, username: &str, websites: &str) -> Result<Option<Self>> {
        let username = username.trim();
        let websites = websites.trim();
        if username.is_empty() && websites.is_empty() {
            return Ok(None);
        }
        if kind != Kind::Password
            || username.is_empty()
            || websites.is_empty()
            || username.len() > MAX_USERNAME_BYTES
            || username.chars().any(char::is_control)
        {
            return Err(Error::Account);
        }
        if websites.len() > MAX_WEBSITES_BYTES {
            return Err(Error::Website);
        }
        let mut login = Self { username: username.to_owned(), origins: Vec::new() };
        for raw in websites.split_whitespace() {
            let origin = normalize_website(raw)?;
            if !login.matches(&origin) {
                if login.origins.len() >= MAX_ORIGINS {
                    return Err(Error::Website);
                }
                login.origins.push(origin);
            }
        }
        Ok(Some(login))
    }
}

/// Accept pasted login URLs but retain only their exact HTTPS origin.
/// Never infer sibling subdomains, wildcard scopes, or a request endpoint.
pub fn normalize_website(raw: &str) -> Result<String> {
    let Some(prefix) = raw.get(..SCHEME.len()) else {
        return Err(Error::Website);
    };
    if !prefix.eq_ignore_ascii_case(SCHEME) || raw.contains('\\') || raw.chars().any(char::is_control) {
        return Err(Error::Website);
    }
    let authority = raw[SCHEME.len()..].split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains(['@', '*', '%', '，', ',', ';']) || authority.ends_with(':')
    {
        return Err(Error::Website);
    }
    let url = Url::parse(raw).map_err(|_| Error::Website)?;
    let host = url.host_str().ok_or(Error::Website)?;
    if host.ends_with('.') || host.contains("..") || host.starts_with('.') || host.contains('*') {
        return Err(Error::Website);
    }
    let origin = url.origin().ascii_serialization();
    if origin.len() > MAX_ORIGIN_BYTES || !origin.starts_with(SCHEME) {
        return Err(Error::Website);
    }
    Ok(origin)
}

pub(crate) fn validate_web_password(value: &str) -> Result<()> {
    if value.len() > MAX_LOGIN_PASSWORD_BYTES || value.contains(['\r', '\n']) {
        return Err(Error::LoginPassword);
    }
    Ok(())
}
