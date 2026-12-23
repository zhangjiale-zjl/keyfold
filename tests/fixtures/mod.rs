use keyfold::vault::{Draft, Kind, Vault};
use std::fs;
use std::path::PathBuf;

pub const PASSWORD: &str = "test-only/雪松/042!seed";
pub const OTHER: &str = "test-only/新月/077#seed";
pub const KEY: &str = "演示环境.prod";
pub const VALUE: &str = " \tfixture-only🔑\r\nsecond line\n ";
pub const NOTE: &str = "用于离线集成验证";
const SUFFIX_BYTES: usize = 8;

pub fn draft() -> Draft<'static> {
    Draft {
        key: KEY,
        value: VALUE,
        note: NOTE,
        kind: Kind::ApiKey,
        favorite: false,
        username: "",
        websites: "",
    }
}

pub struct Profile(pub PathBuf);

impl Profile {
    pub fn new() -> Self {
        let mut bytes = [0; SUFFIX_BYTES];
        getrandom::fill(&mut bytes).unwrap();
        let suffix = u64::from_le_bytes(bytes);
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("profiles");
        fs::create_dir_all(&base).unwrap();
        let dir = base.join(format!("test-{suffix:016x}"));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    pub fn vault(&self) -> Vault {
        Vault::at(&self.0).expect("test profile")
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("profiles");
        if self.0.parent() == Some(base.as_path())
            && self
                .0
                .canonicalize()
                .is_ok_and(|dir| dir.parent() == Some(base.canonicalize().unwrap().as_path()))
            && self.0.file_name().is_some_and(|n| n.to_string_lossy().starts_with("test-"))
        {
            // Chromium can release its last file handles shortly after the runner exits.
            const RETRIES: usize = 180;
            const RETRY: std::time::Duration = std::time::Duration::from_millis(250);
            let cache = self.0.join("AppData/Local/Microsoft/Windows/INetCache");
            let link = cache.join("Content.IE5");
            // Edge can create this compatibility junction in a synthetic profile.
            // Unlink only the junction when both ends are inside this fixture.
            if fs::read_link(&link).is_ok()
                && cache.canonicalize().is_ok_and(|p| p.starts_with(self.0.canonicalize().unwrap()))
                && link
                    .canonicalize()
                    .is_ok_and(|dest| cache.canonicalize().is_ok_and(|dir| dest == dir.join("IE")))
            {
                let _ = fs::remove_dir(&link);
            }
            let mut last_error = None;
            for _ in 0..RETRIES {
                match fs::remove_dir_all(&self.0) {
                    Ok(()) => return,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                    Err(e) => {
                        last_error = Some(e);
                        std::thread::sleep(RETRY);
                    }
                }
            }
            if !std::thread::panicking() {
                panic!("test profile cleanup failed: {last_error:?}");
            }
        }
    }
}
