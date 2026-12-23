#[path = "../fixtures/mod.rs"]
mod fixtures;

use fixtures::*;
use keyfold::vault::*;
use std::fs;
use std::path::Path;

const SAMPLE_COUNT: usize = 80;
const HEADER_RANGE: usize = 48;
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const TEST_IDLE: u8 = 15;
const TEST_CLIPBOARD: u8 = 60;

#[test]
fn complete_cycle_and_exclusive_lease() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    assert!(!vault.exists().unwrap());
    assert!(matches!(Vault::at(&profile.0), Err(Error::Busy)));
    assert_eq!(vault.create("a"), Err(Error::Weak));
    assert_eq!(vault.create("                  "), Err(Error::Weak));
    assert_eq!(vault.save(None, draft()), Err(Error::Locked));
    vault.create(PASSWORD).unwrap();
    assert_eq!(vault.create(OTHER), Err(Error::Changed));
    let id = vault.save(None, draft()).unwrap();
    assert_eq!(vault.save(None, draft()), Err(Error::Duplicate));
    assert_eq!(vault.value(id).unwrap().as_str(), VALUE);
    vault.favorite(id).unwrap();
    let settings = Settings { idle_minutes: TEST_IDLE, clipboard_seconds: TEST_CLIPBOARD };
    vault.configure(settings).unwrap();
    let file = fs::read(vault.directory().join(VAULT_FILE)).unwrap();
    for secret in [PASSWORD, KEY, VALUE, NOTE] {
        assert!(!file.windows(secret.len()).any(|w| w == secret.as_bytes()));
    }
    vault.lock();
    assert!(vault.entries().is_empty());
    assert!(matches!(vault.value(id), Err(Error::Locked)));
    assert_eq!(vault.unlock(OTHER), Err(Error::Authentication));
    assert!(!vault.is_open());
    drop(vault);
    let mut vault = profile.vault();
    vault.unlock(PASSWORD).unwrap();
    assert_eq!(vault.settings(), settings);
    let entry = vault.get(id).unwrap();
    assert!(entry.favorite);
    assert_eq!(entry.note, NOTE);
    assert_eq!(entry.kind, Kind::ApiKey);
    assert_eq!(entry.key, KEY);
    assert_eq!(vault.value(id).unwrap().as_str(), VALUE);
    let mut edit = draft();
    edit.key = "  别名   ";
    edit.value = "   spaces are intentional    ";
    assert_eq!(vault.save(Some(id), edit).unwrap(), id);
    assert_eq!(vault.get(id).unwrap().key, "别名");
    assert_eq!(vault.value(id).unwrap().as_str(), "   spaces are intentional    ");
    vault.remove(id).unwrap();
    assert_eq!(vault.remove(id), Err(Error::Missing));
    vault.lock();
    vault.unlock(PASSWORD).unwrap();
    assert!(vault.entries().is_empty());
}

#[test]
fn failed_writes_never_commit_to_memory() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let id = vault.save(None, draft()).unwrap();
    let path = vault.directory().join(VAULT_FILE);
    let original = fs::read(&path).unwrap();
    let reader = std::os::windows::fs::OpenOptionsExt::share_mode(
        fs::OpenOptions::new().read(true),
        windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ,
    )
    .open(&path)
    .unwrap();
    assert_eq!(vault.remove(id), Err(Error::Storage));
    drop(reader);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(vault.value(id).unwrap().as_str(), VALUE);
    assert!(
        fs::read_dir(vault.directory()).unwrap().all(|e| e
            .unwrap()
            .path()
            .extension()
            .is_none_or(|s| s != "tmp"))
    );
    fs::write(&path, b"external change").unwrap();
    assert_eq!(vault.favorite(id), Err(Error::Changed));
    assert_eq!(vault.remove(id), Err(Error::Changed));
    assert_eq!(fs::read(&path).unwrap(), b"external change");
    assert!(!vault.get(id).unwrap().favorite);
}

#[test]
fn damaged_and_oversize_files_fail_closed() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    vault.save(None, draft()).unwrap();
    let path = vault.directory().join(VAULT_FILE);
    vault.lock();
    let original = fs::read(&path).unwrap();
    for offset in [0, HEADER_RANGE - 1, HEADER_RANGE, original.len() - 1] {
        let mut bad = original.clone();
        bad[offset] ^= 1;
        fs::write(&path, &bad).unwrap();
        assert!(vault.unlock(PASSWORD).is_err());
        assert!(!vault.is_open());
        assert_eq!(fs::read(&path).unwrap(), bad);
    }
    fs::write(&path, &original[..HEADER_RANGE]).unwrap();
    assert_eq!(vault.unlock(PASSWORD), Err(Error::Format));
    fs::File::create(&path).unwrap().set_len(MAX_FILE_BYTES + 1).unwrap();
    assert_eq!(vault.unlock(PASSWORD), Err(Error::Full));
}

#[test]
fn restore_authenticates_and_preserves_both_revisions() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let id = vault.save(None, draft()).unwrap();
    vault.backup().unwrap();
    let backup = vault.backups().unwrap().pop().unwrap();
    let path = vault.directory().join(VAULT_FILE);
    let copy = vault.directory().join(BACKUPS).join(backup.name());
    assert_eq!(fs::read(&path).unwrap(), fs::read(&copy).unwrap());
    assert_eq!(vault.change_password(OTHER, PASSWORD), Err(Error::Authentication));
    assert_eq!(vault.change_password(PASSWORD, PASSWORD), Err(Error::SamePassword));
    vault.change_password(PASSWORD, OTHER).unwrap();
    vault.lock();
    assert_eq!(vault.unlock(PASSWORD), Err(Error::Authentication));
    vault.unlock(OTHER).unwrap();
    assert_eq!(vault.value(id).unwrap().as_str(), VALUE);
    vault.remove(id).unwrap();
    let before = fs::read(&path).unwrap();
    assert_eq!(vault.restore(&backup, OTHER), Err(Error::Authentication));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(vault.backups().unwrap().len(), 1);
    vault.lock();
    vault.restore(&backup, PASSWORD).unwrap();
    assert_eq!(vault.value(id).unwrap().as_str(), VALUE);
    let backups = vault.backups().unwrap();
    let saved = backups.iter().find(|f| f.name() != backup.name()).unwrap();
    assert_eq!(fs::read(vault.directory().join(BACKUPS).join(saved.name())).unwrap(), before);
    vault.restore(saved, OTHER).unwrap();
    assert!(vault.entries().is_empty());
    fs::remove_file(path).unwrap();
    vault.lock();
    vault.restore(&backup, PASSWORD).unwrap();
    assert_eq!(vault.value(id).unwrap().as_str(), VALUE);
}

#[test]
fn limits_multiline_values_and_exact_names() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    for name in ["   ", "two\nlines", "a\0b", &"v".repeat(MAX_NAME_BYTES + 1)] {
        assert_eq!(vault.save(None, Draft { key: name, ..draft() }), Err(Error::Name));
    }
    for value in ["", "a\0b", &"v".repeat(MAX_VALUE_BYTES + 1)] {
        assert_eq!(vault.save(None, Draft { value, ..draft() }), Err(Error::Value));
    }
    let large = "v".repeat(MAX_VALUE_BYTES);
    let id = vault.save(None, Draft { key: "api", value: &large, ..draft() }).unwrap();
    vault.save(None, Draft { key: "API", ..draft() }).unwrap();
    assert_eq!(vault.save(None, Draft { key: " api ", ..draft() }), Err(Error::Duplicate));
    vault.lock();
    vault.unlock(PASSWORD).unwrap();
    assert_eq!(vault.value(id).unwrap().as_str(), large);
}

#[test]
fn refuses_remote_or_ambiguous_location_before_io() {
    for path in [r"relative", r"\\server\share", r"\\?\C:\", r"C:relative", r"C:\.."] {
        assert!(matches!(Vault::at(Path::new(path)), Err(Error::Location)));
    }
}

#[test]
fn generator_produces_fresh_full_length_values() {
    let mut previous = Secret::default();
    for _ in 0..SAMPLE_COUNT {
        let value = generate_password().unwrap();
        assert_eq!(value.len(), GENERATED_LENGTH);
        assert!(value.bytes().any(|b| b.is_ascii_digit()));
        assert!(value.bytes().any(|b| b.is_ascii_uppercase()));
        assert!(value.bytes().any(|b| b.is_ascii_lowercase()));
        assert!(value.bytes().any(|b| b.is_ascii_punctuation()));
        assert_ne!(*value, *previous);
        previous = value;
    }
}

#[test]
fn new_directories_vault_and_backups_allow_only_user_and_system() {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
    use windows_sys::Win32::Security::{Authorization::*, *};
    const ACE_COUNT: u16 = 2;
    const ALLOW: u8 = 0;
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    vault.save(None, draft()).unwrap();
    vault.backup().unwrap();
    let base = vault.directory();
    let backups = base.join(BACKUPS);
    let copy = vault.backups().unwrap().pop().unwrap();
    for path in [base.to_owned(), base.join(VAULT_FILE), backups.clone(), backups.join(copy.name())] {
        let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut descriptor = null_mut();
        let mut dacl = null_mut();
        let mut owner = null_mut();
        unsafe {
            let info = DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION;
            let status = GetNamedSecurityInfoW(
                wide.as_ptr(),
                SE_FILE_OBJECT,
                info,
                &mut owner,
                null_mut(),
                &mut dacl,
                null_mut(),
                &mut descriptor,
            );
            assert_eq!(status, ERROR_SUCCESS);
            assert!(!dacl.is_null());
            assert_eq!((*dacl).AceCount, ACE_COUNT);
            let mut system = false;
            let mut user = false;
            for i in 0..ACE_COUNT {
                let mut raw = null_mut();
                assert_ne!(GetAce(dacl, i.into(), &mut raw), 0);
                let ace = raw.cast::<ACCESS_ALLOWED_ACE>();
                assert_eq!((*ace).Header.AceType, ALLOW);
                let sid = std::ptr::addr_of_mut!((*ace).SidStart).cast();
                system |= IsWellKnownSid(sid, WinLocalSystemSid) != 0;
                user |= EqualSid(sid, owner) != 0;
            }
            assert!(system && user);
            if path.is_dir() {
                let (mut control, mut rev) = (0, 0);
                assert_ne!(GetSecurityDescriptorControl(descriptor, &mut control, &mut rev), 0);
                assert_ne!(control & SE_DACL_PROTECTED, 0);
            }
            LocalFree(descriptor);
        }
    }
}

#[test]
fn authenticated_save_rewrites_even_for_unchanged_fields() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let id = vault.save(None, draft()).unwrap();
    let path = vault.directory().join(VAULT_FILE);
    let before = fs::read(&path).unwrap();
    vault.save(Some(id), draft()).unwrap();
    let after = fs::read(&path).unwrap();
    assert!(before != after);
    vault.lock();
    vault.unlock(PASSWORD).unwrap();
    assert_eq!(*vault.value(id).unwrap(), VALUE);
}

#[test]
fn invalid_backup_does_not_replace_or_snapshot_the_primary() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let id = vault.save(None, draft()).unwrap();
    let path = vault.directory().join(VAULT_FILE);
    let file = fs::read(&path).unwrap();
    let mut broken = file.clone();
    *broken.last_mut().unwrap() ^= 1;
    fs::write(vault.directory().join(BACKUPS).join("damaged.kfb"), broken).unwrap();
    let copy = vault.backups().unwrap().pop().unwrap();
    assert_eq!(vault.restore(&copy, PASSWORD), Err(Error::Authentication));
    assert!(fs::read(path).unwrap() == file);
    assert_eq!(vault.backups().unwrap().len(), 1);
    assert_eq!(*vault.value(id).unwrap(), VALUE);
}

const ACCOUNT: &str = "synthetic@example.test";
const SITES: &str =
    "https://Accounts.Example.test:443/signin?next=never-store#sample https://login.example.test:9443";
const SITE_ONE: &str = "https://accounts.example.test";
const SITE_TWO: &str = "https://login.example.test:9443";
const WEB_PASSWORD: &str = "synthetic-only.web.pw";
const TEST_PAIR: ClientHash = [1; CLIENT_HASH_SIZE];

fn login_draft() -> Draft<'static> {
    Draft {
        key: "browser.login",
        value: WEB_PASSWORD,
        username: ACCOUNT,
        websites: SITES,
        kind: Kind::Password,
        ..draft()
    }
}

#[test]
fn compatibility_with_v1_and_encrypted_login_metadata() {
    const OLD: &[u8] = include_bytes!("../fixtures/v1.bin");
    const OLD_COUNT: usize = 2;
    let profile = Profile::new();
    let mut vault = profile.vault();
    let path = vault.directory().join(VAULT_FILE);
    fs::write(&path, OLD).unwrap();
    vault.unlock(PASSWORD).unwrap();
    assert!(fs::read(&path).unwrap() == OLD);
    assert_eq!(vault.entries().len(), OLD_COUNT);
    assert!(vault.entries().iter().all(|e| e.login.is_none()));
    assert!(vault.entries().iter().any(|e| e.favorite && e.key == KEY));
    let legacy = vault.entries().iter().find(|e| e.kind == Kind::Password).unwrap().id;
    assert_eq!(vault.value(legacy).unwrap().as_str(), "legacy-synthetic-42");
    vault.backup().unwrap();
    let backup = vault.backups().unwrap().pop().unwrap();
    let id = vault.save(None, login_draft()).unwrap();
    let blob = fs::read(&path).unwrap();
    assert!(blob.starts_with(b"KEYFOLD\x02"));
    for field in [WEB_PASSWORD, ACCOUNT, SITE_ONE, SITE_TWO, "never-store"] {
        assert!(!blob.windows(field.len()).any(|w| w == field.as_bytes()));
    }
    vault.lock();
    vault.unlock(PASSWORD).unwrap();
    let login = vault.get(id).unwrap().login.as_ref().unwrap();
    assert_eq!(login.username(), ACCOUNT);
    assert_eq!(login.origins(), [SITE_ONE, SITE_TWO]);
    assert_eq!(vault.value(id).unwrap().as_str(), WEB_PASSWORD);
    vault.restore(&backup, PASSWORD).unwrap();
    assert_eq!(vault.entries().len(), OLD_COUNT);
    assert_eq!(vault.value(legacy).unwrap().as_str(), "legacy-synthetic-42");
}

#[test]
fn enforce_exact_secure_origin_and_binding_rules() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    for website in [
        "http://example.test",
        "https://*.example.test",
        "https://@test",
        "https://example.test@evil.test",
        "https://example.test\\@other",
        "https://a.test.",
        "file:///x",
        "//unknown",
        "https:///test",
        "https://a.test:65536",
        "https://a.test,b.test",
    ] {
        assert_eq!(vault.save(None, Draft { websites: website, ..login_draft() }), Err(Error::Website));
    }
    for bad in [
        Draft { kind: Kind::Token, ..login_draft() },
        Draft { username: "", ..login_draft() },
        Draft { websites: "", ..login_draft() },
    ] {
        assert_eq!(vault.save(None, bad), Err(Error::Account));
    }
    assert_eq!(vault.save(None, Draft { value: "x\ny", ..login_draft() }), Err(Error::LoginPassword));
    let id = vault.save(None, login_draft()).unwrap();
    let login = vault.get(id).unwrap().login.as_ref().unwrap();
    assert!(login.matches(SITE_ONE) && login.matches(SITE_TWO));
    assert!(!login.matches("https://example.test"));
    assert!(!login.matches("https://accounts.example.test.evil.test"));
    assert!(!login.matches("https://login.example.test"));
}

#[test]
fn pairing_survives_lock_but_not_revocation_restore_or_password_change() {
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    vault.authorize_browser(TEST_PAIR).unwrap();
    vault.lock();
    assert!(vault.clients().is_empty());
    vault.unlock(PASSWORD).unwrap();
    assert_eq!(vault.clients(), [TEST_PAIR]);
    vault.backup().unwrap();
    let snapshot = vault.backups().unwrap().pop().unwrap();
    vault.forget_browsers().unwrap();
    assert!(vault.clients().is_empty());
    vault.restore(&snapshot, PASSWORD).unwrap();
    vault.lock();
    vault.unlock(PASSWORD).unwrap();
    assert!(vault.clients().is_empty());
    vault.authorize_browser(TEST_PAIR).unwrap();
    vault.change_password(PASSWORD, OTHER).unwrap();
    assert!(vault.clients().is_empty());
}
