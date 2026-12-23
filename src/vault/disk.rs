//! Local, bounded file access. Writes are encrypted before a temporary file exists.
use super::codec::{FILE_LIMIT, Revision, revision};
use super::{Error, Result, crypto};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::{Component, Path, PathBuf, Prefix};
use std::ptr::null_mut;
use std::time::UNIX_EPOCH;
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_SHARING_VIOLATION, GetLastError, LocalFree, SYSTEMTIME,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED;

pub const VAULT_FILE: &str = "vault.kfv";
pub const BACKUPS: &str = "Backups";
const LEASE_FILE: &str = "session.lockfile";
#[derive(Clone, Copy)]
pub(crate) enum DeviceFlag {
    ScreenProtection,
    ExitOnClose,
}

impl DeviceFlag {
    fn filename(self) -> &'static str {
        match self {
            Self::ScreenProtection => "screen-protection.enabled",
            Self::ExitOnClose => "exit-on-close.enabled",
        }
    }
}
const BACKUP_EXTENSION: &str = "kfb";
const RANDOM_SUFFIX: usize = 8;

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn user_sid() -> Result<String> {
    // SAFETY: the process token and SID buffer outlive each Win32 call. The
    // token handle is owned by the RAII guard, and LocalFree releases the SID.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(Error::Permissions);
        }
        let _handle = OwnedHandle::from_raw_handle(token);
        let mut size = 0;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut size);
        if (size as usize) < size_of::<TOKEN_USER>() {
            return Err(Error::Permissions);
        }
        let mut aligned = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        let info = aligned.as_mut_ptr().cast::<TOKEN_USER>();
        if GetTokenInformation(token, TokenUser, info.cast(), size, &mut size) == 0 {
            return Err(Error::Permissions);
        }
        let mut str_ptr = null_mut();
        if ConvertSidToStringSidW((*info).User.Sid, &mut str_ptr) == 0 {
            return Err(Error::Permissions);
        }
        let mut length = 0;
        while *str_ptr.add(length) != 0 {
            length += 1;
        }
        let text = String::from_utf16(std::slice::from_raw_parts(str_ptr, length));
        LocalFree(str_ptr.cast());
        text.map_err(|_| Error::Permissions)
    }
}

fn private_directory(path: &Path) -> Result<()> {
    if !path.try_exists()? {
        // Set permissions at creation, so a new directory never has an open ACL.
        let sddl = format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{})", user_sid()?);
        let sddl: Vec<_> = sddl.encode_utf16().chain([0]).collect();
        let mut descriptor = null_mut();
        // SAFETY: both strings are NUL terminated. The descriptor is valid
        // until the synchronous CreateDirectoryW call returns.
        unsafe {
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            ) == 0
            {
                return Err(Error::Permissions);
            }
            let attributes = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: 0,
            };
            let ok = CreateDirectoryW(wide(path).as_ptr(), &attributes);
            let code = GetLastError();
            LocalFree(descriptor);
            if ok == 0 && code != ERROR_ALREADY_EXISTS {
                return Err(Error::Permissions);
            }
        }
    }
    check_dir(path)
}

fn check_dir(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Error::Location);
    }
    Ok(())
}

fn require_local(base: &Path) -> Result<()> {
    let mut components = base.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(Error::Location);
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return Err(Error::Location);
    };
    if components.next() != Some(Component::RootDir) {
        return Err(Error::Location);
    }
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: root is a NUL-terminated local drive root.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
        return Err(Error::Location);
    }
    let mut path = PathBuf::from(format!("{}:\\", char::from(letter)));
    for part in components {
        let Component::Normal(name) = part else {
            return Err(Error::Location);
        };
        path.push(name);
        check_dir(&path)?;
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Error::Location);
    }
    if meta.len() > FILE_LIMIT as u64 {
        return Err(Error::Full);
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(FILE_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > FILE_LIMIT {
        return Err(Error::Full);
    }
    Ok(bytes)
}

fn write_atomic(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let parent = path.parent().ok_or(Error::Location)?;
    check_dir(parent)?;
    let suffix = u64::from_le_bytes(crypto::random::<RANDOM_SUFFIX>()?);
    let temp = parent.join(format!(".{suffix:016x}.tmp"));
    let mut file = OpenOptions::new().create_new(true).write(true).share_mode(0).open(&temp)?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let flags = MOVEFILE_WRITE_THROUGH | if replace { MOVEFILE_REPLACE_EXISTING } else { 0 };
    let result = result.and_then(|_| {
        // SAFETY: names live for the call and share one checked directory.
        if unsafe { MoveFileExW(wide(&temp).as_ptr(), wide(path).as_ptr(), flags) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    });
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result.map_err(Into::into)
}

#[derive(Clone)]
pub struct Backup {
    name: String,
    pub modified: u64,
    pub bytes: u64,
}

impl Backup {
    pub fn name(&self) -> &str {
        &self.name
    }
}

pub(super) struct Disk {
    pub dir: PathBuf,
    _lease: File,
}

impl Disk {
    pub fn open(base: &Path) -> Result<Self> {
        require_local(base)?;
        let dir = base.join("Keyfold");
        private_directory(&dir)?;
        let lease = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(dir.join(LEASE_FILE))
            .map_err(|error| {
                if error.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) {
                    Error::Busy
                } else {
                    Error::Permissions
                }
            })?;
        private_directory(&dir.join(BACKUPS))?;
        Ok(Self { dir, _lease: lease })
    }

    pub fn exists(&self) -> Result<bool> {
        match fs::symlink_metadata(self.dir.join(VAULT_FILE)) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    // Empty device preferences work before unlock and never follow a backup.
    pub fn flag(&self, flag: DeviceFlag) -> Result<bool> {
        check_dir(&self.dir)?;
        match fs::symlink_metadata(self.dir.join(flag.filename())) {
            Ok(meta)
                if meta.is_file()
                    && meta.len() == 0
                    && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 =>
            {
                Ok(true)
            }
            Ok(_) => Err(Error::Location),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    pub fn set_flag(&self, flag: DeviceFlag, enabled: bool) -> Result<()> {
        if self.flag(flag)? == enabled {
            return Ok(());
        }
        let path = self.dir.join(flag.filename());
        if enabled { write_atomic(&path, &[], false) } else { fs::remove_file(path).map_err(Into::into) }
    }

    pub fn read(&self) -> Result<Vec<u8>> {
        check_dir(&self.dir)?;
        read(&self.dir.join(VAULT_FILE))
    }

    pub fn current(&self, expected: &Revision) -> Result<Vec<u8>> {
        let file = self.read()?;
        if revision(&file) != *expected {
            return Err(Error::Changed);
        }
        Ok(file)
    }

    pub fn write(&self, bytes: &[u8], previous: Option<&Revision>) -> Result<()> {
        if let Some(rev) = previous {
            self.current(rev)?;
        } else if self.exists()? {
            return Err(Error::Changed);
        }
        write_atomic(&self.dir.join(VAULT_FILE), bytes, previous.is_some())
    }

    pub fn backup(&self, bytes: &[u8]) -> Result<()> {
        let mut date = SYSTEMTIME::default();
        // SAFETY: initialized writable SYSTEMTIME.
        unsafe {
            GetLocalTime(&mut date);
        }
        let suffix = u32::from_le_bytes(crypto::random()?);
        let name = format!(
            "Keyfold-{:04}{:02}{:02}-{:02}{:02}{:02}-{suffix:08x}.kfb",
            date.wYear, date.wMonth, date.wDay, date.wHour, date.wMinute, date.wSecond
        );
        check_dir(&self.dir)?;
        write_atomic(&self.dir.join(BACKUPS).join(name), bytes, false)
    }

    pub fn backups(&self) -> Result<Vec<Backup>> {
        let dir = self.dir.join(BACKUPS);
        check_dir(&self.dir)?;
        check_dir(&dir)?;
        let mut files = Vec::new();
        for file in fs::read_dir(dir)? {
            let file = file?;
            let path = file.path();
            if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case(BACKUP_EXTENSION)) {
                continue;
            }
            let meta = file.metadata()?;
            if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
            let Ok(name) = file.file_name().into_string() else {
                continue;
            };
            let modified = meta.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
            files.push(Backup { name, modified, bytes: meta.len() });
        }
        files.sort_by_key(|f| std::cmp::Reverse(f.modified));
        Ok(files)
    }

    pub fn read_backup(&self, backup: &Backup) -> Result<Vec<u8>> {
        let dir = self.dir.join(BACKUPS);
        check_dir(&self.dir)?;
        check_dir(&dir)?;
        read(&dir.join(&backup.name))
    }
}
