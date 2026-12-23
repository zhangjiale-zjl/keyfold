use super::editor::{Editor, FIELD_COUNT, Field, Move};
use crate::vault::*;
use zeroize::Zeroizing;

mod sites;
pub use sites::AccountAction;
pub(super) use sites::Site;

pub const MS_PER_SECOND: u64 = 1000;
const MS_PER_MINUTE: u64 = 60 * MS_PER_SECOND;
const SHOW_FOR: u64 = 12 * MS_PER_SECOND;
const TOAST_FOR: u64 = 2600;
const ERROR_FOR: u64 = 5500;
const LOCKED_CLEAR: u64 = 3 * MS_PER_MINUTE;
const WARNING_BEFORE: u64 = 15 * MS_PER_SECOND;
pub const PROTECTION_PREVIEW_MS: u64 = 15 * MS_PER_SECOND;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Create,
    Unlock,
    Entries,
    Settings,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum Dialog {
    #[default]
    None,
    Edit,
    Delete,
    Change,
    Backups,
    Restore,
    Replace,
    Discard,
    Shortcuts,
    BrowserHelp,
    Protection,
    Pair,
    Revoke,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Stars,
    Sites,
    Group(Kind),
}

impl Filter {
    pub fn title(self) -> &'static str {
        match self {
            Self::All => "全部条目",
            Self::Stars => "我的收藏",
            Self::Sites => "网站账号",
            Self::Group(k) => k.name(),
        }
    }

    pub fn accepts(self, entry: &Entry) -> bool {
        match self {
            Self::All => true,
            Self::Stars => entry.favorite,
            Self::Sites => entry.login.is_some(),
            Self::Group(k) => entry.kind == k,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Action {
    Focus(Field),
    Show(Field),
    Submit,
    Cancel,
    Lock,
    Minimize,
    Maximize,
    Close,
    Quit,
    Filter(Filter),
    ClearSearch,
    Select(EntryId),
    SelectSite(usize),
    OpenSite,
    AddAccount,
    Account(EntryId, AccountAction),
    SelectPrevious,
    SelectNext,
    Sort,
    New,
    Edit,
    Favorite,
    ChooseKind(Kind),
    Generate,
    Delete,
    CopyKey,
    CopyUsername,
    CopyValue,
    Reveal,
    Settings,
    Idle(u8),
    Clipboard(u8),
    ToggleProtection,
    ToggleBackground,
    Password,
    CreateBackup,
    Backups,
    BackupAt(usize),
    CopyDirectory,
    Refresh,
    Shortcuts,
    Scroll(i32),
    DetailScroll(i32),
    Paste,
    CopySelection,
    SelectAll,
    BrowserHelp,
    CopyExtension,
    RevokeBrowsers,
}

pub enum Effect {
    None,
    Copy(Secret),
    Paste,
    Cut(Secret),
    Purge,
    Minimize,
    Maximize,
    Background,
    Close,
}

pub struct Toast {
    pub text: &'static str,
    pub error: bool,
    until: u64,
}

#[derive(Default)]
struct DraftState {
    target: Option<EntryId>,
    add_account: bool,
    kind: Kind,
    favorite: bool,
    dirty: bool,
    pending: Option<Action>,
}

pub struct App {
    vault: Vault,
    browser: crate::browser::Access,
    pub page: Page,
    pub dialog: Dialog,
    pub filter: Filter,
    pub selected: Option<EntryId>,
    pub results: Vec<EntryId>,
    pub(super) sites: Vec<Site>,
    pub(super) site_index: usize,
    pub(super) card_capacity: usize,
    inspected_origin: Option<usize>,
    pub alphabetical: bool,
    pub list_offset: usize,
    pub list_capacity: usize,
    pub detail_offset: usize,
    pub detail_max: usize,
    pub focus: Option<Action>,
    pub hover: Option<Action>,
    pub show_hint: bool,
    pub popup: Option<super::menu::Popup>,
    pub pressed: Option<Action>,
    pub keyboard_focus: bool,
    pub active: bool,
    pub maximized: bool,
    pub shown: Option<Field>,
    pub revealed: Option<Secret>,
    pub reveal_seconds: u64,
    pub toast: Option<Toast>,
    pub backups: Vec<Backup>,
    pub backup_offset: usize,
    pub backup_capacity: usize,
    pub backup_index: usize,
    pub lock_warning: bool,
    pub caps: bool,
    editors: [Editor; FIELD_COUNT],
    edit: DraftState,
    reveal_until: u64,
    protection_enabled: bool,
    background_enabled: bool,
    preview_until: u64,
    pub preview_seconds: u64,
    activity: u64,
}

impl App {
    pub fn new(vault: Vault, now: u64) -> Result<Self> {
        let page = if vault.is_open() {
            Page::Entries
        } else if vault.exists()? {
            Page::Unlock
        } else {
            Page::Create
        };
        let protection_enabled = vault.device_flag(DeviceFlag::ScreenProtection)?;
        let background_enabled = !vault.device_flag(DeviceFlag::ExitOnClose)?;
        let mut app = Self {
            vault,
            browser: crate::browser::Access::default(),
            page,
            dialog: Dialog::None,
            filter: Filter::All,
            selected: None,
            results: Vec::new(),
            sites: Vec::new(),
            site_index: 0,
            card_capacity: 1,
            inspected_origin: None,
            alphabetical: false,
            list_offset: 0,
            list_capacity: 1,
            detail_offset: 0,
            detail_max: 0,
            focus: None,
            hover: None,
            pressed: None,
            keyboard_focus: false,
            show_hint: false,
            popup: None,
            active: true,
            maximized: false,
            shown: None,
            revealed: None,
            reveal_seconds: 0,
            toast: None,
            backups: Vec::new(),
            backup_offset: 0,
            backup_capacity: 1,
            backup_index: 0,
            lock_warning: false,
            caps: false,
            editors: std::array::from_fn(|_| Editor::default()),
            edit: DraftState::default(),
            reveal_until: 0,
            protection_enabled,
            background_enabled,
            preview_until: 0,
            preview_seconds: 0,
            activity: now,
        };
        if page == Page::Entries {
            app.refresh();
        } else {
            app.focus_field(Field::Master);
        }
        Ok(app)
    }

    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    pub fn screen_protected(&self) -> bool {
        self.protection_enabled || self.dialog == Dialog::Protection
    }

    pub fn runs_in_background(&self) -> bool {
        self.background_enabled
    }

    pub(crate) fn protection_failed(&mut self, active: bool, now: u64) {
        if self.dialog == Dialog::Protection {
            self.clear_form();
        }
        self.protection_enabled = active;
        let message = if active {
            "Windows 未能关闭保护，请退出 Keyfold 后重新打开。"
        } else {
            "Windows 未能启用防截屏，当前窗口仍可被捕获。"
        };
        self.notify(message, true, now);
    }

    pub fn pairing_code(&self) -> Option<String> {
        self.browser.code()
    }

    /// A browser query cannot reset inactivity or authorize itself.
    pub fn browser_request(&mut self, raw: &[u8], now: u64) -> (crate::browser::Wire, bool) {
        let can_prompt = matches!(self.dialog, Dialog::None | Dialog::BrowserHelp) && self.popup.is_none();
        let (reply, bring_forward) = self.browser.request(&self.vault, raw, now, can_prompt);
        if bring_forward && self.browser.code().is_some() && can_prompt {
            self.toast = None;
            self.show_dialog(Dialog::Pair, None);
            self.pressed = None;
            self.focus = Some(Action::Cancel);
        }
        (reply, bring_forward)
    }

    pub fn editor(&self, field: Field) -> &Editor {
        &self.editors[field as usize]
    }

    pub fn editor_mut(&mut self, field: Field) -> &mut Editor {
        &mut self.editors[field as usize]
    }

    pub fn text(&self, field: Field) -> &str {
        self.editor(field).text()
    }

    pub fn editing(&self) -> bool {
        self.edit.target.is_some()
    }

    pub fn adding_account(&self) -> bool {
        self.edit.add_account
    }

    pub fn draft_kind(&self) -> Kind {
        self.edit.kind
    }

    pub fn draft_starred(&self) -> bool {
        self.edit.favorite
    }

    pub fn field(&self) -> Option<Field> {
        if let Some(Action::Focus(field)) = self.focus { Some(field) } else { None }
    }

    pub fn focus_field(&mut self, field: Field) {
        if self.shown.is_some_and(|shown| shown != field) {
            self.hide();
        }
        self.focus = Some(Action::Focus(field));
    }

    pub fn touch(&mut self, now: u64) {
        self.activity = now;
        self.lock_warning = false;
    }

    pub fn insert(&mut self, text: &str, now: u64) {
        if self.popup.is_some() {
            return;
        }
        self.touch(now);
        let Some(field) = self.field() else {
            return;
        };
        match self.editor_mut(field).insert(text, field) {
            Ok(()) => self.changed(field),
            Err(e) => self.notify(e, true, now),
        }
    }

    pub fn erase(&mut self, backwards: bool, by_word: bool, now: u64) {
        self.touch(now);
        if let Some(field) = self.field() {
            self.editor_mut(field).erase(backwards, by_word);
            self.changed(field);
        }
    }

    pub fn move_cursor(&mut self, movement: Move, extend: bool, control: bool) {
        if let Some(field) = self.field() {
            self.editor_mut(field).navigate(movement, extend, control);
        }
    }

    pub fn copy_selection(&mut self, cut: bool, now: u64) -> Effect {
        let Some(field) = self.field() else {
            return Effect::None;
        };
        if self.editor(field).selection().is_empty() {
            return Effect::None;
        }
        if field.sensitive() && !(field == Field::Value && self.shown == Some(field)) {
            self.notify("已隐藏的内容和主密码禁止复制。", true, now);
            return Effect::None;
        }
        let selected = Secret::new(self.editor(field).selected().to_owned());
        if cut { Effect::Cut(selected) } else { Effect::Copy(selected) }
    }

    fn changed(&mut self, field: Field) {
        self.toast = None;
        if field == Field::Search {
            self.list_offset = 0;
            self.select(None);
            self.refresh();
        } else if self.dialog == Dialog::Edit {
            self.edit.dirty = true;
        }
    }

    fn refresh(&mut self) {
        let query = Zeroizing::new(self.text(Field::Search).trim().to_lowercase());
        if self.filter == Filter::Sites {
            self.refresh_sites(&query);
            self.ensure_visible();
            return;
        }
        self.sites.clear();
        self.site_index = 0;
        let mut entries: Vec<_> = self
            .vault
            .entries()
            .iter()
            .filter(|e| {
                self.filter.accepts(e)
                    && (sites::matches_entry(e, &query)
                        || e.login
                            .as_ref()
                            .is_some_and(|l| l.origins().iter().any(|o| o.contains(query.as_str()))))
            })
            .collect();
        if self.alphabetical {
            entries.sort_by(|a, b| a.key.cmp(&b.key));
        }
        self.results = entries.iter().map(|e| e.id).collect();
        if !self.selected.is_some_and(|id| self.results.contains(&id)) {
            self.select(self.results.first().copied());
        }
        self.ensure_visible();
    }

    fn select(&mut self, id: Option<EntryId>) {
        self.hide();
        self.inspected_origin = None;
        self.detail_offset = 0;
        self.selected = id;
    }

    fn ensure_visible(&mut self) {
        let capacity = self.list_capacity.max(1);
        self.list_offset = self.list_offset.min(self.list_len().saturating_sub(capacity));
        let index = if self.filter == Filter::Sites {
            Some(self.site_index)
        } else {
            self.results.iter().position(|id| Some(*id) == self.selected)
        };
        if let Some(i) = index {
            self.list_offset = self.list_offset.min(i).max((i + 1).saturating_sub(capacity));
        }
    }

    pub fn scroll(&mut self, delta: i32, detail: bool) {
        let scroll = |n: usize, max: usize| n.saturating_add_signed(delta as isize).min(max);
        if self.dialog == Dialog::Backups {
            self.backup_offset =
                scroll(self.backup_offset, self.backups.len().saturating_sub(self.backup_capacity));
        } else if self.dialog == Dialog::None && self.page == Page::Entries {
            if detail && self.filter == Filter::Sites {
                self.page_accounts(delta);
            } else if detail {
                self.detail_offset = scroll(self.detail_offset, self.detail_max);
            } else {
                self.list_offset =
                    scroll(self.list_offset, self.list_len().saturating_sub(self.list_capacity));
            }
        }
    }

    pub fn notify(&mut self, text: &'static str, error: bool, now: u64) {
        self.toast = Some(Toast { text, error, until: now + if error { ERROR_FOR } else { TOAST_FOR } });
    }

    pub fn hide(&mut self) {
        self.shown = None;
        self.revealed = None;
        self.reveal_until = 0;
        self.reveal_seconds = 0;
    }

    pub fn deactivate(&mut self) {
        if self.dialog == Dialog::Protection {
            self.clear_form();
        }
        self.hide();
        self.popup = None;
        self.active = false;
        self.pressed = None;
        self.hover = None;
    }

    fn clear_form(&mut self) {
        self.preview_until = 0;
        self.preview_seconds = 0;
        self.browser.cancel_pairing();
        self.popup = None;
        for (i, editor) in self.editors.iter_mut().enumerate() {
            if i != Field::Search as usize {
                editor.clear();
            }
        }
        self.edit = DraftState::default();
        self.backups.clear();
        self.backup_offset = 0;
        self.backup_index = 0;
        self.dialog = Dialog::None;
        self.hover = None;
        self.show_hint = false;
        self.focus = None;
        self.pressed = None;
        self.toast = None;
        self.hide();
    }

    pub fn lock(&mut self, now: u64) -> Effect {
        self.browser.clear();
        self.vault.lock();
        self.clear_form();
        self.editor_mut(Field::Search).clear();
        self.filter = Filter::All;
        self.list_offset = 0;
        self.alphabetical = false;
        self.results.clear();
        self.sites.clear();
        self.site_index = 0;
        self.select(None);
        self.page = if self.vault.exists() == Ok(false) { Page::Create } else { Page::Unlock };
        self.focus_field(Field::Master);
        self.touch(now);
        Effect::Purge
    }

    /// Returns (redraw, clear owned clipboard).
    pub fn tick(&mut self, now: u64) -> (bool, bool) {
        let idle = now.saturating_sub(self.activity);
        let mut redraw = false;
        if self.dialog == Dialog::Protection {
            let remaining = self.preview_until.saturating_sub(now).div_ceil(MS_PER_SECOND);
            if remaining == 0 {
                self.clear_form();
                self.notify("没有确认，防截屏已自动关闭。", false, now);
                redraw = true;
            } else if self.preview_seconds != remaining {
                self.preview_seconds = remaining;
                redraw = true;
            }
        }
        if self.browser.expire(now) && self.dialog == Dialog::Pair {
            self.clear_form();
            self.notify(Error::Expired.message(), true, now);
            redraw = true;
        }
        if self.vault.is_open() {
            let limit = u64::from(self.vault.settings().idle_minutes) * MS_PER_MINUTE;
            if idle >= limit {
                self.lock(now);
                return (true, true);
            }
            if limit - idle <= WARNING_BEFORE && !self.lock_warning {
                self.lock_warning = true;
                redraw = true;
            }
        } else if idle >= LOCKED_CLEAR {
            self.lock(now);
            return (true, true);
        }
        if self.reveal_until != 0 && now >= self.reveal_until {
            self.hide();
            redraw = true;
        } else if self.revealed.is_some() {
            let remaining = self.reveal_until.saturating_sub(now).div_ceil(MS_PER_SECOND);
            if remaining != self.reveal_seconds {
                self.reveal_seconds = remaining;
                redraw = true;
            }
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.until) {
            self.toast = None;
            redraw = true;
        }
        (redraw, false)
    }

    pub fn act(&mut self, action: Action, now: u64) -> Effect {
        self.touch(now);
        self.popup = None;
        self.toast = None;
        self.hover = None;
        match self.apply(action, now) {
            Ok(effect) => effect,
            Err(error) => {
                self.notify(error.message(), true, now);
                Effect::None
            }
        }
    }

    fn show_entries(&mut self) {
        self.clear_form();
        self.page = Page::Entries;
        self.refresh();
    }

    fn show_dialog(&mut self, dialog: Dialog, focus: Option<Field>) {
        self.hide();
        self.dialog = dialog;
        self.focus = focus.map(Action::Focus);
    }

    fn edit_entry(&mut self, edit: bool) -> Result<()> {
        self.clear_form();
        if edit {
            let id = self.selected.ok_or(Error::Missing)?;
            let entry = self.vault.get(id).ok_or(Error::Missing)?;
            let value = self.vault.value(id)?;
            self.editors[Field::Name as usize].set(&entry.key, Field::Name).map_err(|_| Error::Name)?;
            self.editors[Field::Note as usize].set(&entry.note, Field::Note).map_err(|_| Error::Note)?;
            if let Some(login) = &entry.login {
                self.editors[Field::Username as usize]
                    .set(login.username(), Field::Username)
                    .map_err(|_| Error::Account)?;
                let websites = Zeroizing::new(login.origins().join(" "));
                self.editors[Field::Websites as usize]
                    .set(&websites, Field::Websites)
                    .map_err(|_| Error::Website)?;
            }
            self.editors[Field::Value as usize].set(&value, Field::Value).map_err(|_| Error::Value)?;
            self.edit.target = Some(id);
            self.edit.kind = entry.kind;
            self.edit.favorite = entry.favorite;
        } else {
            self.edit.favorite = self.filter == Filter::Stars;
            if let Filter::Group(k) = self.filter {
                self.edit.kind = k;
            }
        }
        self.show_dialog(Dialog::Edit, Some(Field::Name));
        Ok(())
    }

    fn generate(&mut self) -> Result<()> {
        let generated = generate_password()?;
        self.editor_mut(Field::Value).set(&generated, Field::Value).map_err(|_| Error::Value)?;
        self.edit.dirty = true;
        self.show_dialog(Dialog::Edit, Some(Field::Value));
        Ok(())
    }

    fn cancel(&mut self, action: Action, now: u64) -> Result<Effect> {
        let closing = matches!(action, Action::Close | Action::Quit);
        let confirm_discard = match self.dialog {
            Dialog::Edit => closing || action == Action::Cancel,
            Dialog::Discard | Dialog::Replace => closing,
            _ => false,
        };
        if self.edit.dirty && confirm_discard {
            self.edit.pending = Some(action);
            self.show_dialog(Dialog::Discard, None);
            self.focus = Some(Action::Cancel);
            return Ok(Effect::None);
        }
        match action {
            Action::Close if self.background_enabled => {
                // Never leave an unlocked editor, a master password or a
                // confirmation dialog pending while the window is hidden.
                self.clear_form();
                self.deactivate();
                if !self.vault.is_open() {
                    self.focus_field(Field::Master);
                }
                return Ok(Effect::Background);
            }
            Action::Close | Action::Quit => return Ok(Effect::Close),
            Action::Minimize => return Ok(Effect::Minimize),
            Action::Lock => return Ok(self.lock(now)),
            _ => {}
        }
        match self.dialog {
            Dialog::Discard | Dialog::Replace => self.show_dialog(Dialog::Edit, Some(Field::Value)),
            Dialog::Restore => {
                self.editor_mut(Field::Master).clear();
                self.show_dialog(Dialog::Backups, None);
            }
            Dialog::None if self.page == Page::Settings => self.show_entries(),
            Dialog::None if self.page == Page::Entries => {
                if !self.text(Field::Search).is_empty() {
                    self.editor_mut(Field::Search).clear();
                    self.changed(Field::Search);
                }
                self.focus = None;
                self.hide();
            }
            Dialog::None => {
                self.clear_form();
                self.focus_field(Field::Master);
            }
            _ => {
                self.clear_form();
                if !self.vault.is_open() {
                    self.focus_field(Field::Master);
                }
            }
        }
        Ok(Effect::None)
    }

    fn submit(&mut self, now: u64) -> Result<Effect> {
        if (self.page == Page::Create && self.dialog == Dialog::None || self.dialog == Dialog::Change)
            && self.text(Field::Master) != self.text(Field::Confirm)
        {
            self.hide();
            self.focus_field(Field::Confirm);
            self.editor_mut(Field::Confirm).select_all();
            self.notify("两次输入的主密码不一致。", true, now);
            return Ok(Effect::None);
        }
        let text = |field: Field| self.editors[field as usize].text();
        match self.dialog {
            Dialog::None if matches!(self.page, Page::Create | Page::Unlock) => {
                let result = if self.page == Page::Create {
                    self.vault.create(text(Field::Master))
                } else {
                    self.vault.unlock(text(Field::Master))
                };
                if result.is_err() {
                    self.hide();
                    self.focus_field(Field::Master);
                    if self.page == Page::Unlock {
                        self.editor_mut(Field::Master).clear();
                    }
                    result?;
                }
                self.show_entries();
            }
            Dialog::Edit => {
                let generated_key = if self.edit.add_account {
                    if let Some(field) = [Field::Websites, Field::Username]
                        .into_iter()
                        .find(|&field| text(field).trim().is_empty())
                    {
                        self.hide();
                        self.focus_field(field);
                        self.notify("请填写登录网站和登录账号。", true, now);
                        return Ok(Effect::None);
                    }
                    if text(Field::Name).trim().is_empty() { Some(self.account_key()?) } else { None }
                } else {
                    None
                };
                let id = self.vault.save(
                    self.edit.target,
                    Draft {
                        key: generated_key.as_ref().map_or(text(Field::Name), |key| key.as_str()),
                        value: text(Field::Value),
                        note: text(Field::Note),
                        username: if self.edit.kind == Kind::Password { text(Field::Username) } else { "" },
                        websites: if self.edit.kind == Kind::Password { text(Field::Websites) } else { "" },
                        kind: self.edit.kind,
                        favorite: self.edit.favorite,
                    },
                )?;
                let edited = self.editing();
                if self.edit.add_account {
                    self.filter = Filter::Sites;
                }
                if !self.vault.get(id).is_some_and(|entry| self.filter.accepts(entry)) {
                    self.filter = Filter::All;
                }
                self.editor_mut(Field::Search).clear();
                self.select(Some(id));
                self.show_entries();
                let message = if edited {
                    "已保存修改"
                } else if self.filter == Filter::Sites {
                    "已添加账号"
                } else {
                    "已添加条目"
                };
                self.notify(message, false, now);
            }
            Dialog::Delete => {
                self.vault.remove(self.selected.ok_or(Error::Missing)?)?;
                self.show_entries();
                self.notify("条目已删除", false, now);
                return Ok(Effect::Purge);
            }
            Dialog::Discard => {
                let action = self.edit.pending.take().unwrap_or(Action::Cancel);
                self.edit.dirty = false;
                self.dialog = Dialog::Edit;
                return self.cancel(action, now);
            }
            Dialog::Change => {
                let result = self.vault.change_password(text(Field::Current), text(Field::Master));
                self.hide();
                self.editor_mut(Field::Current).clear();
                self.focus_field(Field::Current);
                result?;
                self.browser.clear();
                self.clear_form();
                self.notify("主密码已更新，请创建新备份。", false, now);
                return Ok(Effect::Purge);
            }
            Dialog::Restore => {
                let backup = self.backups.get(self.backup_index).ok_or(Error::Missing)?;
                let result = self.vault.restore(backup, text(Field::Master));
                self.hide();
                self.editor_mut(Field::Master).clear();
                self.focus_field(Field::Master);
                result?;
                self.browser.clear();
                self.editor_mut(Field::Search).clear();
                self.filter = Filter::All;
                self.select(None);
                self.show_entries();
                self.notify("已恢复加密备份", false, now);
                return Ok(Effect::Purge);
            }
            Dialog::Replace => {
                self.generate()?;
                self.notify("已生成 24 位随机密码，保存后生效。", false, now);
            }
            Dialog::Shortcuts | Dialog::BrowserHelp => self.clear_form(),
            Dialog::Protection => {
                let confirmed = now < self.preview_until;
                self.clear_form();
                if confirmed {
                    self.vault.set_device_flag(DeviceFlag::ScreenProtection, true)?;
                    self.protection_enabled = true;
                    self.notify("防截屏已开启，远程画面可能隐藏窗口。", false, now);
                } else {
                    self.notify("确认已超时，防截屏已自动关闭。", false, now);
                }
            }
            Dialog::Pair => {
                self.browser.accept(&mut self.vault, now)?;
                self.clear_form();
                self.notify("已连接浏览器。请在扩展中启用登录网站。", false, now);
            }
            Dialog::Revoke => {
                self.vault.forget_browsers()?;
                self.browser.clear();
                self.clear_form();
                self.notify("已撤销所有浏览器连接", false, now);
            }
            _ => {}
        }
        Ok(Effect::None)
    }
}

impl App {
    fn apply(&mut self, action: Action, now: u64) -> Result<Effect> {
        match action {
            Action::Cancel | Action::Close | Action::Quit | Action::Minimize | Action::Lock => {
                return self.cancel(action, now);
            }
            Action::Maximize => return Ok(Effect::Maximize),
            Action::Paste => return Ok(Effect::Paste),
            Action::CopySelection => return Ok(self.copy_selection(false, now)),
            Action::SelectAll => {
                if let Some(f) = self.field() {
                    self.editor_mut(f).select_all();
                }
            }
            Action::Focus(field) => self.focus_field(field),
            Action::Show(field) => {
                let visible = self.shown == Some(field);
                self.hide();
                if !visible {
                    self.shown = Some(field);
                    self.reveal_until = now + SHOW_FOR;
                }
                self.focus_field(field);
            }
            Action::Submit => return self.submit(now),
            Action::Backups | Action::Refresh => {
                let backups = self.vault.backups()?;
                self.clear_form();
                self.backups = backups;
                self.show_dialog(Dialog::Backups, None);
            }
            Action::CopyDirectory => {
                let path = self.vault.directory().join(BACKUPS);
                return Ok(Effect::Copy(Secret::new(path.to_string_lossy().into_owned())));
            }
            Action::BackupAt(index) => {
                if index >= self.backups.len() {
                    return Err(Error::Missing);
                }
                self.backup_index = index;
                self.show_dialog(Dialog::Restore, Some(Field::Master));
            }
            Action::Scroll(n) => self.scroll(n, false),
            Action::DetailScroll(n) => self.scroll(n, true),
            _ if !self.vault.is_open() => return Err(Error::Locked),
            Action::Filter(filter) => {
                self.page = Page::Entries;
                self.filter = filter;
                self.list_offset = 0;
                self.editor_mut(Field::Search).clear();
                self.focus = None;
                let current = if filter == Filter::Sites { self.selected } else { None };
                self.select(current);
                self.refresh();
            }
            Action::ClearSearch => {
                self.editor_mut(Field::Search).clear();
                self.changed(Field::Search);
                self.focus_field(Field::Search);
            }
            Action::Sort => {
                self.alphabetical = !self.alphabetical;
                self.list_offset = 0;
                if self.filter == Filter::Sites {
                    self.hide();
                } else {
                    self.select(None);
                }
                self.refresh();
                let label = match (self.alphabetical, self.filter) {
                    (true, Filter::Sites) => "按网站排序",
                    (true, _) => "按键名排序",
                    (false, _) => "最近更新的条目在前",
                };
                self.notify(label, false, now);
            }
            Action::SelectSite(index) => self.select_site(index)?,
            Action::OpenSite => self.open_site()?,
            Action::AddAccount => self.add_account(true)?,
            Action::Account(id, op) => return self.account_action(id, op, now),
            Action::Select(id) => {
                if !self.results.contains(&id) {
                    return Err(Error::Missing);
                }
                self.select(Some(id));
                self.focus = Some(Action::Select(id));
                self.ensure_visible();
            }
            Action::SelectPrevious | Action::SelectNext => {
                if self.filter == Filter::Sites
                    && !matches!(self.focus, Some(Action::Select(_) | Action::Account(..)))
                {
                    let next = if action == Action::SelectNext {
                        self.site_index.saturating_add(1)
                    } else {
                        self.site_index.saturating_sub(1)
                    };
                    if next < self.sites.len() && next != self.site_index {
                        let search = self.field() == Some(Field::Search);
                        self.select_site(next)?;
                        if search {
                            self.focus_field(Field::Search);
                        }
                    }
                    return Ok(Effect::None);
                }
                let index = self.results.iter().position(|&id| Some(id) == self.selected).unwrap_or_default();
                let next = if action == Action::SelectNext {
                    (index + 1).min(self.results.len().saturating_sub(1))
                } else {
                    index.saturating_sub(1)
                };
                if let Some(&id) = self.results.get(next) {
                    self.select(Some(id));
                    if self.field() != Some(Field::Search) {
                        self.focus = Some(Action::Select(id));
                    }
                    self.ensure_visible();
                }
            }
            Action::New if self.filter == Filter::Sites => self.add_account(false)?,
            Action::New | Action::Edit => self.edit_entry(action == Action::Edit)?,
            Action::ChooseKind(_) if self.adding_account() => {}
            Action::ChooseKind(kind) => {
                if self.field().is_some_and(|f| matches!(f, Field::Username | Field::Websites)) {
                    self.focus_field(Field::Name);
                }
                self.edit.kind = kind;
                self.edit.dirty = true;
            }
            Action::Generate => {
                if self.text(Field::Value).is_empty() {
                    self.generate()?;
                    self.notify("已生成 24 位随机密码", false, now);
                } else {
                    self.show_dialog(Dialog::Replace, None);
                    self.focus = Some(Action::Cancel);
                }
            }
            Action::Delete => {
                self.show_dialog(Dialog::Delete, None);
                self.focus = Some(Action::Cancel);
            }
            Action::Favorite if self.dialog == Dialog::Edit => {
                self.edit.favorite = !self.edit.favorite;
                self.edit.dirty = true;
            }
            Action::Favorite => {
                self.vault.favorite(self.selected.ok_or(Error::Missing)?)?;
                self.refresh();
            }
            Action::CopyKey => {
                let e = self.selected.and_then(|id| self.vault.get(id)).ok_or(Error::Missing)?;
                return Ok(Effect::Copy(Secret::new(e.key.clone())));
            }
            Action::CopyUsername => {
                let entry = self.selected.and_then(|id| self.vault.get(id)).ok_or(Error::Missing)?;
                let login = entry.login.as_ref().ok_or(Error::Account)?;
                let username = Secret::new(login.username().to_owned());
                self.hide();
                return Ok(Effect::Copy(username));
            }
            Action::CopyValue => {
                let value = self.vault.value(self.selected.ok_or(Error::Missing)?)?;
                self.hide();
                return Ok(Effect::Copy(value));
            }
            Action::Reveal => {
                self.detail_offset = 0;
                if self.revealed.is_some() {
                    self.hide();
                } else {
                    self.revealed = Some(self.vault.value(self.selected.ok_or(Error::Missing)?)?);
                    self.reveal_until = now + SHOW_FOR;
                    self.reveal_seconds = SHOW_FOR / MS_PER_SECOND;
                }
            }
            Action::Settings => {
                self.clear_form();
                self.page = Page::Settings;
            }
            Action::ToggleProtection if self.page == Page::Settings && self.dialog == Dialog::None => {
                if self.protection_enabled {
                    self.vault.set_device_flag(DeviceFlag::ScreenProtection, false)?;
                    self.protection_enabled = false;
                    self.notify("防截屏已关闭", false, now);
                } else {
                    self.preview_until = now + PROTECTION_PREVIEW_MS;
                    self.preview_seconds = PROTECTION_PREVIEW_MS / MS_PER_SECOND;
                    self.show_dialog(Dialog::Protection, None);
                    self.focus = Some(Action::Cancel);
                }
            }
            Action::ToggleProtection => {}
            Action::ToggleBackground => {
                self.vault.set_device_flag(DeviceFlag::ExitOnClose, self.background_enabled)?;
                self.background_enabled = !self.background_enabled;
                let message = if self.background_enabled {
                    "关闭窗口后驻留托盘，按 Ctrl+Q 完全退出。"
                } else {
                    "关闭窗口时将退出 Keyfold。"
                };
                self.notify(message, false, now);
            }
            Action::Idle(idle_minutes) => {
                self.vault.configure(Settings { idle_minutes, ..self.vault.settings() })?;
                self.notify("自动锁定时间已保存", false, now);
            }
            Action::Clipboard(clipboard_seconds) => {
                self.vault.configure(Settings { clipboard_seconds, ..self.vault.settings() })?;
                self.notify("剪贴板清理时间已保存", false, now);
            }
            Action::Password => self.show_dialog(Dialog::Change, Some(Field::Current)),
            Action::CreateBackup => {
                self.vault.backup()?;
                self.notify("已创建加密备份，可在备份列表查看。", false, now);
            }
            Action::Shortcuts => self.show_dialog(Dialog::Shortcuts, None),
            Action::BrowserHelp => self.show_dialog(Dialog::BrowserHelp, None),
            Action::CopyExtension => {
                let path = std::env::current_exe().map_err(|_| Error::Location)?.with_file_name("extension");
                if !path.join("manifest.json").is_file() {
                    self.notify("未找到扩展，请使用完整的 dist 文件夹。", true, now);
                    return Ok(Effect::None);
                }
                return Ok(Effect::Copy(Secret::new(path.to_string_lossy().into_owned())));
            }
            Action::RevokeBrowsers => {
                self.show_dialog(Dialog::Revoke, None);
                self.focus = Some(Action::Cancel);
            }
        }
        Ok(Effect::None)
    }
}
