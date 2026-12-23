//! Encrypted key/value storage. Failed operations preserve the last committed view.
mod codec;
mod crypto;
mod disk;
mod login;
mod model;

pub(crate) use disk::DeviceFlag;
pub use disk::{BACKUPS, Backup, VAULT_FILE};
pub use login::*;
pub use model::*;

use codec::{Data, Session, revision};
use disk::Disk;
use std::path::Path;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Error {
    Busy,
    Location,
    Permissions,
    Storage,
    Changed,
    Locked,
    Authentication,
    Weak,
    SamePassword,
    Format,
    Random,
    Crypto,
    Memory,
    Full,
    Duplicate,
    Missing,
    Name,
    Value,
    Note,
    Account,
    Website,
    LoginPassword,
    BrowserLimit,
    Expired,
}

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Storage
    }
}

impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::Busy => "密钥库已在另一个窗口中打开。",
            Self::Location => "请使用本机固定磁盘上的普通目录。",
            Self::Permissions => "无法访问本地目录，请检查当前账户权限。",
            Self::Storage => "读写失败，请检查磁盘空间、文件和权限。",
            Self::Changed => "文件已变化，请重新锁定并解锁后再操作。",
            Self::Locked => "请先解锁密钥库。",
            Self::Authentication => "主密码错误，或文件未通过完整性校验。",
            Self::Weak => "主密码至少需要 12 个字符，首尾空白不计入。",
            Self::SamePassword => "新主密码需要与当前密码不同。",
            Self::Format => "文件格式异常或版本不支持，请检查备份。",
            Self::Random => "系统随机数不可用，请稍后重试。",
            Self::Crypto => "加密操作失败，数据未保存。",
            Self::Memory => "可用内存不足，请关闭其他应用后重试。",
            Self::Full => "超出密钥库容量限制（8 MiB，4096 条）。",
            Self::Duplicate => "这个键名已存在，请换一个名称。",
            Self::Missing => "找不到该条目，请重新选择。",
            Self::Name => "请输入单行键名，最多 256 字节。",
            Self::Value => "请输入非空的值，最多 64 KiB。",
            Self::Note => "备注最多 2048 字节。",
            Self::Account => "请填写登录账号和网站，或将两栏都留空。",
            Self::Website => "请输入完整的 HTTPS 网址，最多 8 个，用空格分隔。",
            Self::LoginPassword => "网站登录只支持单行密码，最多 4096 字节。",
            Self::BrowserLimit => "最多连接 8 个浏览器配置，请先在设置中撤销连接。",
            Self::Expired => "连接请求已过期，请在扩展中重新发起。",
        }
    }
}

pub struct Vault {
    disk: Disk,
    session: Option<Session>,
}

impl Vault {
    pub fn local() -> Result<Self> {
        let local = std::env::var_os("LOCALAPPDATA").ok_or(Error::Location)?;
        Self::at(Path::new(&local))
    }

    /// Opens an exclusive lease on the Keyfold directory inside an existing local profile.
    pub fn at(base: &Path) -> Result<Self> {
        Ok(Self { disk: Disk::open(base)?, session: None })
    }

    pub fn directory(&self) -> &Path {
        &self.disk.dir
    }

    pub fn exists(&self) -> Result<bool> {
        self.disk.exists()
    }

    pub(crate) fn device_flag(&self, flag: DeviceFlag) -> Result<bool> {
        self.disk.flag(flag)
    }

    pub(crate) fn set_device_flag(&self, flag: DeviceFlag, enabled: bool) -> Result<()> {
        self.session()?;
        self.disk.set_flag(flag, enabled)
    }

    pub fn is_open(&self) -> bool {
        self.session.is_some()
    }

    pub fn lock(&mut self) {
        self.session = None;
    }

    pub fn create(&mut self, password: &str) -> Result<()> {
        if self.exists()? {
            return Err(Error::Changed);
        }
        let mut session = Session::create(password)?;
        let file = session.encode(&session.data)?;
        self.disk.write(&file, None)?;
        session.revision = revision(&file);
        self.session = Some(session);
        Ok(())
    }

    pub fn unlock(&mut self, password: &str) -> Result<()> {
        self.lock();
        let file = self.disk.read()?;
        self.session = Some(Session::decode(&file, password)?);
        Ok(())
    }

    fn session(&self) -> Result<&Session> {
        self.session.as_ref().ok_or(Error::Locked)
    }

    pub fn entries(&self) -> &[Entry] {
        self.session.as_ref().map(|s| s.data.entries.as_slice()).unwrap_or_default()
    }

    pub fn get(&self, id: EntryId) -> Option<&Entry> {
        self.entries().iter().find(|e| e.id == id)
    }

    pub fn value(&self, id: EntryId) -> Result<Secret> {
        let session = self.session()?;
        self.get(id).ok_or(Error::Missing)?.reveal(&session.data.inner)
    }

    pub fn settings(&self) -> Settings {
        self.session.as_ref().map(|s| s.data.settings).unwrap_or_default()
    }

    pub fn clients(&self) -> &[ClientHash] {
        self.session.as_ref().map(|s| s.data.clients.as_slice()).unwrap_or_default()
    }

    pub fn authorize_browser(&mut self, digest: ClientHash) -> Result<()> {
        self.update(|data| {
            if !data.clients.contains(&digest) {
                if data.clients.len() >= MAX_BROWSERS {
                    return Err(Error::BrowserLimit);
                }
                data.clients.push(digest);
            }
            Ok(())
        })
    }

    pub fn forget_browsers(&mut self) -> Result<()> {
        self.update(|data| {
            data.clients.clear();
            Ok(())
        })
    }

    pub(crate) fn current_revision(&self) -> Result<codec::Revision> {
        Ok(self.session()?.revision)
    }

    fn update(&mut self, change: impl FnOnce(&mut Data) -> Result<()>) -> Result<()> {
        let session = self.session.as_mut().ok_or(Error::Locked)?;
        let mut data = session.data.clone();
        change(&mut data)?;
        let file = session.encode(&data)?;
        self.disk.write(&file, Some(&session.revision))?;
        session.revision = revision(&file);
        session.data = data;
        Ok(())
    }

    pub fn configure(&mut self, settings: Settings) -> Result<()> {
        settings.validate()?;
        self.update(|data| {
            data.settings = settings;
            Ok(())
        })
    }

    pub fn save(&mut self, target: Option<EntryId>, draft: Draft<'_>) -> Result<EntryId> {
        let session = self.session()?;
        if target.is_none() && session.data.entries.len() >= MAX_ENTRIES {
            return Err(Error::Full);
        }
        let previous = target.map(|id| self.get(id).ok_or(Error::Missing)).transpose()?;
        let entry = Entry::from_draft(draft, previous, &session.data.inner)?;
        let id = entry.id;
        if self.entries().iter().any(|e| Some(e.id) != target && (e.key == entry.key || e.id == id)) {
            return Err(Error::Duplicate);
        }
        self.update(move |data| {
            if let Some(index) = data.entries.iter().position(|e| Some(e.id) == target) {
                data.entries.remove(index);
            }
            data.entries.insert(0, entry);
            Ok(())
        })?;
        Ok(id)
    }

    pub fn favorite(&mut self, id: EntryId) -> Result<()> {
        self.update(|data| {
            let entry = data.entries.iter_mut().find(|e| e.id == id).ok_or(Error::Missing)?;
            entry.favorite = !entry.favorite;
            Ok(())
        })
    }

    pub fn remove(&mut self, id: EntryId) -> Result<()> {
        self.update(|data| {
            let index = data.entries.iter().position(|e| e.id == id).ok_or(Error::Missing)?;
            data.entries.remove(index);
            Ok(())
        })
    }

    pub fn change_password(&mut self, current: &str, new: &str) -> Result<()> {
        let session = self.session()?;
        validate_new_password(new)?;
        let snapshot = self.disk.current(&session.revision)?;
        let mut verified = Session::decode(&snapshot, current)?;
        if current == new {
            return Err(Error::SamePassword);
        }
        verified.salt = crypto::random()?;
        verified.data.clients.clear();
        verified.outer = crypto::derive(new, &verified.salt)?;
        let file = verified.encode(&verified.data)?;
        self.disk.write(&file, Some(&session.revision))?;
        verified.revision = revision(&file);
        self.session = Some(verified);
        Ok(())
    }

    pub fn backup(&self) -> Result<()> {
        let bytes = self.disk.current(&self.session()?.revision)?;
        self.disk.backup(&bytes)
    }

    pub fn backups(&self) -> Result<Vec<Backup>> {
        self.disk.backups()
    }

    /// Authenticate the snapshot before touching the primary. Preserve a copy
    /// even if the current file is damaged, or its password is unavailable.
    pub fn restore(&mut self, backup: &Backup, password: &str) -> Result<()> {
        let bytes = self.disk.read_backup(backup)?;
        let mut restored = Session::decode(&bytes, password)?;
        for entry in &restored.data.entries {
            entry.reveal(&restored.data.inner)?;
        }
        // A snapshot must not re-enable previously revoked browser access.
        restored.data.clients.clear();
        let bytes = restored.encode(&restored.data)?;
        restored.revision = revision(&bytes);
        let previous = if self.disk.exists()? {
            let file = if let Some(s) = self.session.as_ref() {
                self.disk.current(&s.revision)?
            } else {
                self.disk.read()?
            };
            self.disk.backup(&file)?;
            Some(revision(&file))
        } else {
            None
        };
        self.disk.write(&bytes, previous.as_ref())?;
        self.session = Some(restored);
        Ok(())
    }
}
