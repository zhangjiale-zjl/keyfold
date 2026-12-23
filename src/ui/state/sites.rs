//! An unlocked-only index over exact login origins. Cards retain entry IDs, never passwords.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum AccountAction {
    Inspect,
    Favorite,
    Username,
    Password,
    Reveal,
    Edit,
    Delete,
}

pub(crate) struct Site {
    pub origin: Secret,
    pub accounts: Vec<EntryId>,
}

impl Site {
    pub fn host(&self) -> &str {
        self.origin.strip_prefix("https://").unwrap_or(&self.origin)
    }
}

pub(super) fn matches_entry(entry: &Entry, query: &str) -> bool {
    query.is_empty()
        || Zeroizing::new(entry.key.to_lowercase()).contains(query)
        || Zeroizing::new(entry.note.to_lowercase()).contains(query)
        || entry
            .login
            .as_ref()
            .is_some_and(|login| Zeroizing::new(login.username().to_lowercase()).contains(query))
}

fn groups(entries: &[Entry], query: &str, alphabetical: bool) -> Vec<Site> {
    let mut indices = HashMap::new();
    let mut sites = Vec::new();
    for entry in entries {
        let Some(login) = &entry.login else { continue };
        let account_match = matches_entry(entry, query);
        for origin in login.origins() {
            if !account_match && !origin.contains(query) {
                continue;
            }
            let index = *indices.entry(origin.as_str()).or_insert_with(|| {
                sites.push(Site { origin: Secret::new(origin.clone()), accounts: Vec::new() });
                sites.len() - 1
            });
            sites[index].accounts.push(entry.id);
        }
    }
    if alphabetical {
        sites.sort_unstable_by(|a, b| a.origin.as_str().cmp(&b.origin));
    }
    sites
}

impl App {
    pub fn list_len(&self) -> usize {
        if self.filter == Filter::Sites { self.sites.len() } else { self.results.len() }
    }

    pub fn current_site(&self) -> Option<&str> {
        self.sites.get(self.site_index).map(|s| s.origin.as_str())
    }

    pub(super) fn refresh_sites(&mut self, query: &str) {
        let sites = groups(self.vault.entries(), query, self.alphabetical);
        let selected = self.selected.filter(|id| self.vault.get(*id).is_some());
        let matches = |s: &Site| selected.is_none_or(|id| s.accounts.contains(&id));
        let preferred = self
            .current_site()
            .and_then(|origin| sites.iter().position(|s| s.origin.as_str() == origin && matches(s)));
        self.site_index = preferred.or_else(|| sites.iter().position(matches)).unwrap_or_default();
        self.sites = sites;
        self.sync_accounts(selected);
    }

    fn sync_accounts(&mut self, preferred: Option<EntryId>) {
        self.results.clear();
        if let Some(site) = self.sites.get(self.site_index) {
            self.results.extend_from_slice(&site.accounts);
        }
        let selected =
            preferred.filter(|id| self.results.contains(id)).or_else(|| self.results.first().copied());
        if self.selected != selected {
            self.select(selected);
        }
    }

    pub(super) fn select_site(&mut self, index: usize) -> Result<()> {
        if self.filter != Filter::Sites || index >= self.sites.len() {
            return Err(Error::Missing);
        }
        self.hide();
        self.site_index = index;
        self.sync_accounts(None);
        self.focus = Some(Action::SelectSite(index));
        self.ensure_visible();
        Ok(())
    }

    pub fn login_origin(&self) -> Option<&str> {
        if self.filter == Filter::Sites {
            return self.current_site();
        }
        let login = self.vault.get(self.selected?)?.login.as_ref()?;
        if let Some(index) = self.inspected_origin {
            return login.origins().get(index).map(String::as_str);
        }
        let query = Zeroizing::new(self.text(Field::Search).trim().to_lowercase());
        login
            .origins()
            .iter()
            .find(|s| s.contains(query.as_str()))
            .or_else(|| login.origins().first())
            .map(String::as_str)
    }

    pub(super) fn open_site(&mut self) -> Result<()> {
        let origin = Secret::new(self.login_origin().ok_or(Error::Account)?.to_owned());
        let selected = self.selected;
        self.hide();
        self.editor_mut(Field::Search).clear();
        self.filter = Filter::Sites;
        self.focus = selected.map(Action::Select);
        self.refresh();
        if let Some(index) = self.sites.iter().position(|site| *site.origin == *origin) {
            self.site_index = index;
            self.sync_accounts(selected);
            self.ensure_visible();
        }
        Ok(())
    }

    pub(super) fn add_account(&mut self, for_site: bool) -> Result<()> {
        let site = if for_site {
            Some(Secret::new(self.login_origin().ok_or(Error::Account)?.to_owned()))
        } else {
            None
        };
        self.clear_form();
        self.edit.add_account = true;
        self.edit.kind = Kind::Password;
        if let Some(origin) = site {
            self.editor_mut(Field::Websites).set(&origin, Field::Websites).map_err(|_| Error::Website)?;
        }
        self.show_dialog(Dialog::Edit, Some(if for_site { Field::Username } else { Field::Websites }));
        Ok(())
    }

    pub(super) fn account_key(&self) -> Result<Secret> {
        let website = self.text(Field::Websites).split_whitespace().next().ok_or(Error::Website)?;
        let origin = Secret::new(normalize_website(website)?);
        let host = origin.strip_prefix("https://").ok_or(Error::Website)?;
        let name = self.text(Field::Username).trim();
        let base = Secret::new(format!("{host} · {name}"));
        let used: HashSet<_> = self.vault.entries().iter().map(|e| e.key.as_str()).collect();
        // Leave room for a collision suffix without splitting a UTF-8 character.
        for n in 1..=used.len() + 1 {
            let suffix = if n == 1 { String::new() } else { format!(" ({n})") };
            let end = base.floor_char_boundary(MAX_NAME_BYTES - suffix.len());
            let mut key = Secret::new(String::with_capacity(end + suffix.len()));
            key.push_str(base[..end].trim_end());
            key.push_str(&suffix);
            if !used.contains(key.as_str()) {
                return Ok(key);
            }
        }
        Err(Error::Duplicate)
    }

    pub(super) fn account_action(&mut self, id: EntryId, op: AccountAction, now: u64) -> Result<Effect> {
        if self.page != Page::Entries
            || self.dialog != Dialog::None
            || self.filter != Filter::Sites
            || !self.results.contains(&id)
        {
            return Err(Error::Missing);
        }
        if self.selected != Some(id) {
            self.select(Some(id));
        }
        if !self.keyboard_focus || self.focus != Some(Action::Account(id, op)) {
            self.focus = Some(Action::Select(id));
        }
        let action = match op {
            AccountAction::Inspect => {
                self.hide();
                self.focus = Some(Action::Select(id));
                self.inspected_origin = self.vault.get(id).and_then(|e| e.login.as_ref()).and_then(|login| {
                    login.origins().iter().position(|url| Some(url.as_str()) == self.current_site())
                });
                self.editor_mut(Field::Search).clear();
                self.filter = Filter::All;
                self.refresh();
                return Ok(Effect::None);
            }
            AccountAction::Username => Action::CopyUsername,
            AccountAction::Password => Action::CopyValue,
            AccountAction::Edit => Action::Edit,
            AccountAction::Delete => Action::Delete,
            AccountAction::Favorite => Action::Favorite,
            AccountAction::Reveal => Action::Reveal,
        };
        self.apply(action, now)
    }

    pub(in crate::ui) fn account_page_start(&self, capacity: usize) -> usize {
        let index = self.results.iter().position(|&id| Some(id) == self.selected).unwrap_or_default();
        index / capacity * capacity
    }

    pub(super) fn page_accounts(&mut self, delta: i32) {
        let capacity = self.card_capacity.max(1);
        let start = self.account_page_start(capacity);
        let last = self.results.len().saturating_sub(1) / capacity * capacity;
        let next = start.saturating_add_signed(delta as isize * capacity as isize).min(last);
        if next != start
            && let Some(&id) = self.results.get(next)
        {
            self.select(Some(id));
            self.focus = Some(Action::Select(id));
        }
    }
}
