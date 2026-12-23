//! Black-box checks on a new, isolated desktop with a synthetic profile. Never
//! issue global keystrokes, attach to the input desktop, or use its clipboard.
#[path = "../fixtures/mod.rs"]
mod fixtures;
#[path = "../fixtures/tray.rs"]
mod tray_shell;

use fixtures::*;
use keyfold::{
    platform::{CLASS, tray},
    ui::{
        state::PROTECTION_PREVIEW_MS,
        view::{MIN_HEIGHT, MIN_WIDTH, NARROW, RAIL, RAIL_COMPACT},
    },
    vault::*,
};
use std::{
    ffi::OsStr,
    fs, io,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{ProcessStatus::*, StationsAndDesktops::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const WAIT: u32 = 8000;
const POLL: Duration = Duration::from_millis(10);
const IDLE_INTERVAL: Duration = Duration::from_millis(2400);
const MIB: f64 = (1024 * 1024) as f64;
const MS: f64 = 1000.;
const DESKTOP_RIGHTS: u32 = DESKTOP_CREATEWINDOW
    | DESKTOP_CREATEMENU
    | DESKTOP_READOBJECTS
    | DESKTOP_WRITEOBJECTS
    | DESKTOP_ENUMERATE;
const MAX_TEXT: usize = 1024;
const TEST_EXE: &str = env!("CARGO_BIN_EXE_Keyfold");
const EXIT_FAILURE: u32 = 1;
const STANDARD_DPI: f32 = 96.;
const MEDIAN: usize = 50;
const P95: usize = 95;
const PERCENT: usize = 100;
enum Target {
    New,
    Sites,
    AddAccount,
    Master,
    Save,
    Star,
    Settings,
    Protection,
    Background,
    WindowClose,
    KeepProtection,
}

fn distribution(label: &str, samples: &mut [f64]) {
    samples.sort_by(f64::total_cmp);
    let rank = |pct: usize| samples[(samples.len() * pct).div_ceil(PERCENT) - 1];
    println!(
        "{label} n={} p50={:.2} p95={:.2} max={:.2}",
        samples.len(),
        rank(MEDIAN),
        rank(P95),
        samples.last().unwrap()
    );
}
const TEST_KEY: &str = "fixture.interface";
const TEST_VALUE: &str = "local-秘密🔒";
const SHIFT: u32 = u16::BITS;
const DEFAULT_RUNS: usize = 1;
const MAX_RUNS: usize = 40;
const STABILITY_CYCLES: usize = 10;
const MAX_GDI_GROWTH: u32 = 3;
const GDI_SETTLE: Duration = Duration::from_millis(150);
const IDLE_SAMPLES: usize = 3;

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain([0]).collect()
}

struct Station {
    name: String,
    old_desktop: HDESK,
    desktop: HDESK,
}

impl Station {
    fn new() -> Self {
        unsafe {
            let old_station = GetProcessWindowStation();
            let old_desktop = GetThreadDesktop(GetCurrentThreadId());
            let mut label = [0u16; MAX_TEXT];
            assert_ne!(
                GetUserObjectInformationW(
                    old_station,
                    UOI_NAME,
                    label.as_mut_ptr().cast(),
                    size_of_val(&label) as u32,
                    null_mut()
                ),
                0
            );
            let name = String::from_utf16(&label[..label.iter().position(|x| *x == 0).unwrap()]).unwrap();
            assert!(!name.is_empty());
            let desktop_name = format!("KeyfoldFixture{}", getrandom::u64().unwrap());
            let desktop =
                CreateDesktopW(wide(&desktop_name).as_ptr(), null(), null(), 0, DESKTOP_RIGHTS, null());
            let name = format!("{name}\\{desktop_name}");
            assert!(!desktop.is_null(), "private desktop required: {}", io::Error::last_os_error());
            assert_ne!(
                SetThreadDesktop(desktop),
                0,
                "select private desktop: {}",
                io::Error::last_os_error()
            );
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let fixture = Self { name, old_desktop, desktop };
            fixture.verify();
            fixture
        }
    }

    fn verify(&self) {
        unsafe {
            assert_eq!(GetThreadDesktop(GetCurrentThreadId()), self.desktop);
            assert_ne!(self.desktop, self.old_desktop);
        }
    }

    fn environment(&self, base: &Path) -> Vec<u16> {
        let mut variables = Vec::new();
        for name in ["APPDATA", "LOCALAPPDATA", "TEMP", "TMP", "USERPROFILE"] {
            variables.push(format!("{name}={}", base.display()));
        }
        for name in [
            "PATH",
            "SystemRoot",
            "windir",
            "NODE_PATH",
            "PLAYWRIGHT_BROWSERS_PATH",
            "KEYFOLD_TEST_BROWSER",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
            "ComSpec",
        ] {
            if let Ok(value) = std::env::var(name) {
                variables.push(format!("{name}={value}"));
            }
        }
        variables.sort_by_key(|s| s.to_lowercase());
        let mut block: Vec<_> = variables.into_iter().flat_map(wide).collect();
        block.push(0);
        block
    }

    fn launch(&self, profile: &Profile) -> Client {
        self.launch_from(profile, &self.executable())
    }

    fn executable(&self) -> std::path::PathBuf {
        if std::env::var("KEYFOLD_TEST_PACKAGE").as_deref() == Ok("1") {
            return Path::new(env!("CARGO_MANIFEST_DIR")).join("dist/Keyfold.exe");
        }
        Path::new(TEST_EXE).to_owned()
    }

    fn spawn(&self, profile: &Profile, executable: &Path) -> (Client, Instant) {
        self.verify();
        let mut name = wide(&self.name);
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: name.as_mut_ptr(),
            ..Default::default()
        };
        let mut process = PROCESS_INFORMATION::default();
        let env = self.environment(&profile.0);
        let exe = wide(executable);
        let start = Instant::now();
        unsafe {
            assert_ne!(
                CreateProcessW(
                    exe.as_ptr(),
                    null_mut(),
                    null(),
                    null(),
                    0,
                    CREATE_UNICODE_ENVIRONMENT,
                    env.as_ptr().cast(),
                    null(),
                    &startup,
                    &mut process
                ),
                0,
                "launch: {}",
                io::Error::last_os_error()
            );
            CloseHandle(process.hThread);
            (Client { process: process.hProcess, window: null_mut(), start_ms: 0., scale: 1. }, start)
        }
    }

    fn launch_from(&self, profile: &Profile, executable: &Path) -> Client {
        let (mut client, start) = self.spawn(profile, executable);
        unsafe {
            let pid = GetProcessId(client.process);
            assert_ne!(pid, 0);
            assert_eq!(WaitForInputIdle(client.process, WAIT), 0, "process did not become interactive");
            struct Query {
                pid: u32,
                window: HWND,
                classes: Vec<String>,
            }
            unsafe extern "system" fn lookup(window: HWND, param: LPARAM) -> i32 {
                unsafe {
                    let query = &mut *(param as *mut Query);
                    let mut pid = 0;
                    if GetWindowThreadProcessId(window, &mut pid) != 0 && pid == query.pid {
                        let mut name = [0u16; MAX_TEXT];
                        let n = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32);
                        let class = String::from_utf16_lossy(&name[..n as usize]);
                        if class == "Keyfold.LocalVault.1" {
                            query.window = window;
                        }
                        query.classes.push(class);
                    }
                    1
                }
            }
            loop {
                let mut query = Query { pid, window: null_mut(), classes: Vec::new() };
                EnumDesktopWindows(self.desktop, Some(lookup), (&mut query as *mut Query) as LPARAM);
                if !query.window.is_null() {
                    client.window = query.window;
                    break;
                }
                let mut code = 0;
                GetExitCodeProcess(client.process, &mut code);
                if query.classes.iter().any(|s| s == "#32770") {
                    panic!(
                        "fixture initialization failure, profile directory created={}",
                        profile.0.join("Keyfold").exists()
                    );
                }
                assert!(
                    code == STILL_ACTIVE as u32 && start.elapsed() < Duration::from_millis(WAIT.into()),
                    "fixture window missing; exit={code:x} classes={:?} dir={} desktop_class={}",
                    query.classes,
                    profile.0.join("Keyfold").exists(),
                    !FindWindowW(CLASS, null()).is_null()
                );
                thread::sleep(POLL);
            }
            client.send(WM_NULL, 0, 0);
            assert_ne!(GetWindowLongPtrW(client.window, GWL_STYLE) & WS_VISIBLE as isize, 0);
            client.redraw();
            client.start_ms = start.elapsed().as_secs_f64() * MS;
            let mut rect = RECT::default();
            assert_ne!(GetClientRect(client.window, &mut rect), 0);
            client.scale = (GetDpiForWindow(client.window) as f32 / STANDARD_DPI)
                .min(rect.right as f32 / MIN_WIDTH as f32)
                .min(rect.bottom as f32 / MIN_HEIGHT as f32);
            let mut affinity = 0;
            let can_query = GetWindowDisplayAffinity(client.window, &mut affinity) != 0;
            println!(
                "launch_ms={:.2} size={}x{} capture_affinity={:?}",
                client.start_ms,
                rect.right,
                rect.bottom,
                can_query.then_some(affinity)
            );
            client
        }
    }
}

impl Drop for Station {
    fn drop(&mut self) {
        unsafe {
            SetThreadDesktop(self.old_desktop);
            CloseDesktop(self.desktop);
        }
    }
}

struct Client {
    process: HANDLE,
    window: HWND,
    start_ms: f64,
    scale: f32,
}

impl Client {
    fn send(&self, message: u32, w: usize, l: isize) {
        let mut result = 0;
        unsafe {
            assert_ne!(
                SendMessageTimeoutW(self.window, message, w, l, SMTO_ABORTIFHUNG, WAIT, &mut result),
                0,
                "window message {message}: {}",
                io::Error::last_os_error()
            );
        }
    }

    fn type_text(&self, text: &str) {
        for code in text.encode_utf16() {
            self.send(WM_CHAR, code.into(), 0);
        }
    }

    fn enter(&self) {
        self.send(WM_KEYDOWN, VK_RETURN.into(), 0);
    }

    fn redraw(&self) {
        self.send(WM_PAINT, 0, 0);
    }

    fn wait_visible(&self, visible: bool) {
        let start = Instant::now();
        while (unsafe { IsWindowVisible(self.window) } != 0) != visible {
            assert!(start.elapsed() < Duration::from_millis(WAIT.into()), "visible={visible}");
            thread::sleep(POLL);
        }
        assert_eq!(unsafe { WaitForSingleObject(self.process, 0) }, WAIT_TIMEOUT);
    }

    fn click(&self, target: Target) {
        // Points are relative to the right edge or center, matching the window's
        // anchoring at different monitor sizes. Keep these independent of hit testing.
        const NEW_RIGHT: f32 = 222.;
        const NEW_Y: f32 = 38.;
        const PASSWORD_X: f32 = 0.707;
        const PASSWORD_Y: f32 = 22.;
        const SAVE_X: f32 = 200.;
        const EDIT_HEIGHT: f32 = 586.;
        const WINDOW_PADDING: f32 = 40.;
        const SAVE_BOTTOM: f32 = 47.;
        const STAR_RIGHT: f32 = 145.;
        const STAR_Y: f32 = 133.;
        const HALF: f32 = 0.5;
        const NAV_X: f32 = 38.;
        const SITES_Y: f32 = 205.;
        const ADD_RIGHT: f32 = 82.;
        const ADD_Y: f32 = 120.;
        const NAV_BOTTOM: f32 = 88.;
        const PROTECTION_X: f32 = 312.;
        const PROTECTION_Y: f32 = 0.47;
        const BACKGROUND_Y: f32 = 0.56;
        const CLOSE_RIGHT: f32 = 22.;
        const CLOSE_TOP: f32 = 18.;
        const KEEP_X: f32 = 165.;
        const KEEP_Y: f32 = 67.;
        let mut r = RECT::default();
        assert_ne!(unsafe { GetClientRect(self.window, &mut r) }, 0);
        let w = r.right as f32 / self.scale;
        let h = r.bottom as f32 / self.scale;
        let (x, y) = match target {
            Target::New => (w - NEW_RIGHT, NEW_Y),
            Target::Sites => (NAV_X, SITES_Y),
            Target::AddAccount => (w - ADD_RIGHT, ADD_Y),
            Target::Master => (w * PASSWORD_X, h * HALF + PASSWORD_Y),
            Target::Save => {
                (w * HALF + SAVE_X, h * HALF + (h - WINDOW_PADDING).min(EDIT_HEIGHT) * HALF - SAVE_BOTTOM)
            }
            Target::Star => (w - STAR_RIGHT, STAR_Y),
            Target::WindowClose => (w - CLOSE_RIGHT, CLOSE_TOP),
            Target::Settings => (NAV_X, h - NAV_BOTTOM),
            Target::Protection | Target::Background => {
                let rail = if w < NARROW { RAIL_COMPACT } else { RAIL };
                let y = if matches!(target, Target::Protection) { PROTECTION_Y } else { BACKGROUND_Y };
                ((w + rail) * HALF + PROTECTION_X, h * y)
            }
            Target::KeepProtection => (w * HALF + KEEP_X, h * HALF + KEEP_Y),
        };
        self.click_at((x, y));
    }

    fn click_at(&self, (x, y): (f32, f32)) {
        let point = ((y * self.scale).round() as isize) << SHIFT | (x * self.scale).round() as isize;
        self.send(WM_LBUTTONDOWN, 1, point);
        self.send(WM_LBUTTONUP, 0, point);
        self.redraw();
    }

    fn verify_affinity(&self, expected: u32) {
        let mut actual = u32::MAX;
        let ok = unsafe { GetWindowDisplayAffinity(self.window, &mut actual) };
        assert_ne!(ok, 0, "affinity query failed: {}", io::Error::last_os_error());
        assert_eq!(actual, expected);
        println!("verified_display_affinity={actual}");
    }

    fn memory(&self, stage: &str) -> PROCESS_MEMORY_COUNTERS_EX2 {
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let mut stats = PROCESS_MEMORY_COUNTERS_EX2 { cb: size, ..Default::default() };
        unsafe {
            assert_ne!(
                K32GetProcessMemoryInfo(
                    self.process,
                    (&mut stats as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
                    size
                ),
                0
            );
            println!(
                "{stage} private_commit_mib={:.2} private_ws_mib={:.2} working_set_mib={:.2} peak_ws_mib={:.2} gdi_objects={}",
                stats.PrivateUsage as f64 / MIB,
                stats.PrivateWorkingSetSize as f64 / MIB,
                stats.WorkingSetSize as f64 / MIB,
                stats.PeakWorkingSetSize as f64 / MIB,
                GetGuiResources(self.process, GR_GDIOBJECTS)
            );
        }
        stats
    }

    fn close(&self) {
        self.send(WM_SYSCOMMAND, tray::EXIT_ID, 0);
        self.assert_exited();
    }

    fn assert_exited(&self) {
        unsafe {
            assert_eq!(WaitForSingleObject(self.process, WAIT), WAIT_OBJECT_0);
            let mut exit = u32::MAX;
            assert_ne!(GetExitCodeProcess(self.process, &mut exit), 0);
            assert_eq!(exit, 0);
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            if WaitForSingleObject(self.process, 0) != WAIT_OBJECT_0 {
                // The handle comes directly from this fixture's CreateProcessW.
                TerminateProcess(self.process, EXIT_FAILURE);
                WaitForSingleObject(self.process, WAIT);
            }
            CloseHandle(self.process);
        }
    }
}

#[test]
fn tray_resident_lock_relaunch_and_explicit_exit() {
    let station = Station::new();
    let shell = tray_shell::Shell::start(station.desktop);
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    vault.save(None, draft()).unwrap();
    let path = vault.directory().join(VAULT_FILE);
    drop(vault);
    let client = station.launch(&profile);
    client.type_text(PASSWORD);
    client.enter();
    client.redraw();
    let before = fs::read(&path).unwrap();
    client.click(Target::WindowClose);
    client.wait_visible(false);
    thread::sleep(IDLE_INTERVAL);
    client.memory("tray-idle");
    let initial = shell.calls();
    assert!(initial > 0);
    let restart = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    assert_ne!(restart, 0);
    client.send(restart, 0, 0);
    assert!(shell.calls() > initial);
    client.wait_visible(false);
    let icon_id = 1isize << SHIFT;
    client.send(tray::CALLBACK, 0, icon_id | WM_LBUTTONUP as isize);
    client.wait_visible(true);
    client.redraw();
    client.click(Target::Star);
    let after = fs::read(&path).unwrap();
    assert!(before != after, "unlocked session should survive a tray round trip");
    client.send(WM_CLOSE, 0, 0);
    client.wait_visible(false);
    client.send(WM_COMMAND, tray::LOCK_ID, 0);
    client.wait_visible(false);
    let (second, _) = station.spawn(&profile, &station.executable());
    second.assert_exited();
    client.wait_visible(true);
    client.redraw();
    client.click(Target::Star);
    assert!(fs::read(&path).unwrap() == after, "restoring a locked vault must not unlock it");
    client.send(WM_CLOSE, 0, 0);
    client.wait_visible(false);
    client.send(WM_COMMAND, tray::EXIT_ID, 0);
    client.assert_exited();
    drop(profile.vault());
    println!("tray: hide, taskbar restart, click restore, lock, single-instance relaunch, exit passed");
}

#[test]
fn close_without_tray_and_background_opt_out() {
    let station = Station::new();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    drop(vault);
    let client = station.launch(&profile);
    client.send(WM_CLOSE, 0, 0);
    client.wait_visible(true);
    assert_ne!(unsafe { IsIconic(client.window) }, 0);
    client.send(tray::RESTORE, 0, 0);
    assert_eq!(unsafe { IsIconic(client.window) }, 0);
    client.type_text(PASSWORD);
    client.enter();
    client.redraw();
    client.click(Target::Settings);
    client.click(Target::Background);
    client.send(WM_CLOSE, 0, 0);
    client.assert_exited();
    let client = station.launch(&profile);
    client.send(WM_CLOSE, 0, 0);
    client.assert_exited();
}

#[test]
fn optional_screen_protection() {
    let station = Station::new();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    drop(vault);
    let client = station.launch(&profile);
    client.verify_affinity(WDA_NONE);
    client.type_text(PASSWORD);
    client.enter();
    client.redraw();
    client.click(Target::Settings);
    client.click(Target::Protection);
    client.verify_affinity(WDA_EXCLUDEFROMCAPTURE);
    client.send(WM_KEYDOWN, VK_ESCAPE.into(), 0);
    client.verify_affinity(WDA_NONE);
    client.click(Target::Protection);
    client.verify_affinity(WDA_EXCLUDEFROMCAPTURE);
    thread::sleep(Duration::from_millis(PROTECTION_PREVIEW_MS));
    client.send(WM_TIMER, 0, 0);
    client.verify_affinity(WDA_NONE);
    client.redraw();
    client.click(Target::Protection);
    client.click(Target::KeepProtection);
    client.verify_affinity(WDA_EXCLUDEFROMCAPTURE);
    client.close();
    let client = station.launch(&profile);
    client.verify_affinity(WDA_EXCLUDEFROMCAPTURE);
    client.type_text(PASSWORD);
    client.enter();
    client.redraw();
    client.click(Target::Settings);
    client.click(Target::Protection);
    client.verify_affinity(WDA_NONE);
    client.close();
    let client = station.launch(&profile);
    client.verify_affinity(WDA_NONE);
    client.close();
}

#[test]
fn isolated_windows_session() {
    let station = Station::new();
    let profile = Profile::new();
    let client = station.launch(&profile);
    client.memory("first-run");
    client.type_text(PASSWORD);
    client.enter();
    client.type_text(PASSWORD);
    client.enter();
    client.redraw();
    assert!(profile.0.join("Keyfold").join(VAULT_FILE).is_file());
    client.memory("new-vault");
    client.click(Target::New);
    client.type_text(TEST_KEY);
    client.enter();
    client.type_text(TEST_VALUE);
    client.click(Target::Save);
    client.close();
    let mut vault = profile.vault();
    vault.unlock(PASSWORD).unwrap();
    let created = vault.entries().first().unwrap();
    assert_eq!(created.key, TEST_KEY);
    assert_eq!(*vault.value(created.id).unwrap(), TEST_VALUE);
    vault.save(None, draft()).unwrap();
    drop(vault);
    let runs = std::env::var("KEYFOLD_BENCH_RUNS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(DEFAULT_RUNS)
        .clamp(1, MAX_RUNS);
    let path = profile.0.join("Keyfold").join(VAULT_FILE);
    let mut launches = Vec::new();
    let mut unlocks = Vec::new();
    let mut locked_idle = Vec::new();
    let mut private_idle = Vec::new();
    let mut total_idle = Vec::new();
    let mut peak = Vec::new();
    for i in 0..runs {
        let client = station.launch(&profile);
        launches.push(client.start_ms);
        client.memory("locked");
        if i < IDLE_SAMPLES {
            thread::sleep(IDLE_INTERVAL);
            let stats = client.memory("locked-idle");
            locked_idle.push(stats.PrivateWorkingSetSize as f64 / MIB);
        }
        client.type_text(PASSWORD);
        let start = Instant::now();
        client.enter();
        client.redraw();
        let took = start.elapsed().as_secs_f64() * MS;
        println!("unlock_and_draw_ms={took:.2}");
        unlocks.push(took);
        let stats = client.memory("unlocked");
        peak.push(stats.PeakWorkingSetSize as f64 / MIB);
        if i < IDLE_SAMPLES {
            thread::sleep(IDLE_INTERVAL);
            let stats = client.memory("unlocked-idle");
            private_idle.push(stats.PrivateWorkingSetSize as f64 / MIB);
            total_idle.push(stats.WorkingSetSize as f64 / MIB);
        }
        let before = fs::read(&path).unwrap();
        client.click(Target::Star);
        let after = fs::read(&path).unwrap();
        assert!(before != after, "unlocked click must update the file");
        client.send(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK as usize, 0);
        client.redraw();
        client.click(Target::Star);
        assert!(fs::read(&path).unwrap() == after, "lock must hide all entry actions");
        if i == 0 {
            client.click(Target::Master);
            client.type_text(OTHER);
            client.enter();
            client.redraw();
            client.click(Target::Star);
            assert!(fs::read(&path).unwrap() == after, "wrong password must not unlock");
            client.session_stability(&path);
        }
        client.memory("relocked");
        client.close();
    }
    distribution("launch_ms", &mut launches);
    distribution("unlock_and_draw_ms", &mut unlocks);
    distribution("locked_idle_private_ws_mib", &mut locked_idle);
    distribution("unlocked_idle_private_ws_mib", &mut private_idle);
    distribution("unlocked_idle_total_ws_mib", &mut total_idle);
    distribution("unlock_peak_total_ws_mib", &mut peak);
    assert_eq!(fs::read_dir(profile.0.join("Keyfold").join(BACKUPS)).unwrap().count(), 0);
}

impl Client {
    fn session_stability(&self, path: &Path) {
        const EVENT_VARIANTS: usize = 2;
        let mut baseline = 0;
        thread::sleep(GDI_SETTLE);
        for cycle in 0..STABILITY_CYCLES {
            self.click(Target::Master);
            self.type_text(PASSWORD);
            self.enter();
            self.redraw();
            let before = fs::read(path).unwrap();
            self.click(Target::Star);
            let after = fs::read(path).unwrap();
            assert!(before != after, "cycle {cycle} must unlock");
            if cycle.is_multiple_of(EVENT_VARIANTS) {
                self.send(WM_POWERBROADCAST, PBT_APMSUSPEND as usize, 0);
            } else {
                self.send(WM_SIZE, SIZE_MINIMIZED as usize, 0);
            }
            self.redraw();
            self.click(Target::Star);
            assert!(fs::read(path).unwrap() == after, "cycle {cycle} must lock");
            let objects = unsafe { GetGuiResources(self.process, GR_GDIOBJECTS) };
            if cycle == 0 {
                baseline = objects;
            }
            assert!(objects <= baseline + MAX_GDI_GROWTH, "GDI objects grew from {baseline} to {objects}");
        }
        println!("lock_cycles={STABILITY_CYCLES} start_gdi_objects={baseline}");
        self.memory("after-cycles");
    }
}

#[test]
fn create_two_accounts_for_one_site_in_native_window() {
    const SITE: &str = "https://login.keyfold.test";
    const ACCOUNTS: [(&str, &str); 2] =
        [("personal@example.test", "fixture-only/personal"), ("work@example.test", "fixture-only/work")];
    let station = Station::new();
    let profile = Profile::new();
    let client = station.launch(&profile);
    client.type_text(PASSWORD);
    client.enter();
    client.type_text(PASSWORD);
    client.enter();
    client.redraw();
    client.click(Target::Sites);
    for (index, (name, password)) in ACCOUNTS.iter().enumerate() {
        if index == 0 {
            client.click(Target::New);
            client.type_text(SITE);
            client.enter();
        } else {
            client.click(Target::AddAccount);
        }
        client.type_text(name);
        client.enter();
        client.type_text(password);
        client.click(Target::Save);
    }
    client.close();
    let mut vault = profile.vault();
    vault.unlock(PASSWORD).unwrap();
    assert_eq!(vault.entries().len(), ACCOUNTS.len());
    for (name, password) in ACCOUNTS {
        let entry = vault
            .entries()
            .iter()
            .find(|entry| {
                entry.login.as_ref().is_some_and(|login| login.username() == name && login.matches(SITE))
            })
            .unwrap();
        assert!(vault.value(entry.id).unwrap().as_str() == password);
    }
}

#[test]
fn larger_vault_search_and_unlock() {
    const TOTAL: usize = 256;
    const LONG_EVERY: usize = 32;
    const LINES: usize = 80;
    const FIND: &str = "fixture-0127";
    const SEARCH: (f32, f32) = (298., 38.);
    let station = Station::new();
    let profile = Profile::new();
    let mut vault = profile.vault();
    vault.create(PASSWORD).unwrap();
    let repeated = VALUE.repeat(LINES);
    for i in 0..TOTAL {
        let key = format!("fixture-{i:04}");
        let value = if i.is_multiple_of(LONG_EVERY) { repeated.as_str() } else { VALUE };
        let kind = Kind::ALL[i % Kind::ALL.len()];
        vault
            .save(
                None,
                Draft { key: &key, value, note: NOTE, kind, favorite: false, username: "", websites: "" },
            )
            .unwrap();
    }
    let bytes = fs::metadata(vault.directory().join(VAULT_FILE)).unwrap().len();
    drop(vault);
    let client = station.launch(&profile);
    client.type_text(PASSWORD);
    let start = Instant::now();
    client.enter();
    client.redraw();
    let unlock = start.elapsed().as_secs_f64() * MS;
    thread::sleep(IDLE_INTERVAL);
    let stats = client.memory("large-idle");
    client.click_at(SEARCH);
    let start = Instant::now();
    client.type_text(FIND);
    client.redraw();
    let search = start.elapsed().as_secs_f64() * MS;
    client.click(Target::Star);
    client.close();
    let mut verified = profile.vault();
    verified.unlock(PASSWORD).unwrap();
    assert_eq!(verified.entries().len(), TOTAL);
    let mut favorites = verified.entries().iter().filter(|e| e.favorite);
    assert_eq!(favorites.next().unwrap().key, FIND);
    assert!(favorites.next().is_none());
    println!(
        "large_vault entries={TOTAL} bytes={bytes} launch_ms={:.2} unlock_ms={unlock:.2} query_ms={search:.2} idle_private_ws_mib={:.2} idle_total_ws_mib={:.2}",
        client.start_ms,
        stats.PrivateWorkingSetSize as f64 / MIB,
        stats.WorkingSetSize as f64 / MIB
    );
}

#[cfg(feature = "browser-e2e")]
mod browser_fixture {
    use super::*;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;

    const WEB_ORIGIN: &str = "https://login.keyfold.test";
    const TEAM: &str = "team@example.test";
    const HOME: &str = "river@example.test";
    const TIMEOUT: Duration = Duration::from_secs(90);
    const TAP_Y: f32 = 109.;
    const TAP_X: f32 = 166.;
    const CENTER: f32 = 0.5;
    const POLL_MS: u32 = 40;

    fn web_app(station: &Station, profile: &Profile) -> Client {
        let mut vault = profile.vault();
        vault.create(PASSWORD).unwrap();
        for (key, user, pass, favorite) in
            [("个人工作区", HOME, "sample-only.pw.1", true), ("项目组账号", TEAM, "sample-only.pw.2", false)]
        {
            vault
                .save(
                    None,
                    Draft {
                        key,
                        username: user,
                        websites: WEB_ORIGIN,
                        value: pass,
                        kind: Kind::Password,
                        note: NOTE,
                        favorite,
                    },
                )
                .unwrap();
        }
        vault.save(None, draft()).unwrap();
        drop(vault);
        let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist/Keyfold.exe");
        let client = station.launch_from(profile, &exe);
        client.type_text(PASSWORD);
        client.enter();
        client.redraw();
        client
    }

    fn node(station: &Station, profile: &Profile) -> (Client, OwnedHandle) {
        station.verify();
        let exe =
            std::env::var("KEYFOLD_TEST_NODE").expect("Set KEYFOLD_TEST_NODE to the full path to node.exe");
        let executable = Path::new(&exe);
        assert!(executable.is_absolute() && executable.file_name() == Some(OsStr::new("node.exe")));
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/integration/browser.cjs");
        let mut cmd = wide(format!("\"{}\" \"{}\"", exe, script.display()));
        let mut name = wide(&station.name);
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: name.as_mut_ptr(),
            ..Default::default()
        };
        let env = station.environment(&profile.0);
        let mut process = PROCESS_INFORMATION::default();
        unsafe {
            let handle = CreateJobObjectW(null(), null());
            assert!(!handle.is_null());
            let job = OwnedHandle::from_raw_handle(handle);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            assert_ne!(
                SetInformationJobObject(
                    job.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of_val(&limits) as u32
                ),
                0
            );
            assert_ne!(
                CreateProcessW(
                    wide(executable).as_ptr(),
                    cmd.as_mut_ptr(),
                    null(),
                    null(),
                    0,
                    CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
                    env.as_ptr().cast(),
                    null(),
                    &startup,
                    &mut process
                ),
                0
            );
            let runner = Client { process: process.hProcess, window: null_mut(), start_ms: 0., scale: 1. };
            let thread = OwnedHandle::from_raw_handle(process.hThread);
            assert_ne!(AssignProcessToJobObject(job.as_raw_handle(), runner.process), 0);
            assert_ne!(ResumeThread(thread.as_raw_handle()), u32::MAX);
            (runner, job)
        }
    }

    fn close_reopened(station: &Station, job: &OwnedHandle) {
        station.verify();
        // The browser-spawned desktop app must stay in this fixture's job.
        // Never send a message to an unrelated process or the input desktop.
        unsafe {
            let window = FindWindowW(CLASS, null());
            assert!(!window.is_null());
            let mut pid = 0;
            assert_ne!(GetWindowThreadProcessId(window, &mut pid), 0);
            let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, pid);
            assert!(!raw.is_null());
            let process = OwnedHandle::from_raw_handle(raw);
            let mut belongs = 0;
            assert_ne!(IsProcessInJob(process.as_raw_handle(), job.as_raw_handle(), &mut belongs), 0);
            assert_ne!(belongs, 0);
            assert_ne!(PostMessageW(window, WM_SYSCOMMAND, tray::EXIT_ID, 0), 0);
            assert_eq!(WaitForSingleObject(process.as_raw_handle(), WAIT), WAIT_OBJECT_0);
        }
    }

    fn control(client: &Client, name: &str) {
        match name {
            "background" => {
                client.send(WM_CLOSE, 0, 0);
                client.wait_visible(false);
            }
            "hidden" => client.wait_visible(false),
            "visible" => client.wait_visible(true),
            "approve" => {
                client.redraw();
                let mut rect = RECT::default();
                assert_ne!(unsafe { GetClientRect(client.window, &mut rect) }, 0);
                let cx = rect.right as f32 * CENTER / client.scale;
                let cy = rect.bottom as f32 * CENTER / client.scale;
                client.click_at((cx + TAP_X, cy + TAP_Y));
            }
            "lock" => {
                client.send(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK as usize, 0);
                client.redraw();
            }
            "unlock" => {
                client.click(Target::Master);
                client.type_text(PASSWORD);
                client.enter();
                client.redraw();
            }
            "close" => client.close(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn browser_sign_in() {
        let station = Station::new();
        let _shell = tray_shell::Shell::start(station.desktop);
        let profile = Profile::new();
        let client = web_app(&station, &profile);
        let (runner, job) = node(&station, &profile);
        let start = Instant::now();
        let actions = ["approve", "lock", "unlock", "close", "finish", "background", "hidden", "visible"];
        let mut approvals = 0;
        while unsafe { WaitForSingleObject(runner.process, POLL_MS) } != WAIT_OBJECT_0 {
            assert!(start.elapsed() < TIMEOUT, "browser test timed out");
            for name in actions {
                let request = profile.0.join(format!("{name}.request"));
                if request.is_file() {
                    fs::remove_file(request).unwrap();
                    if name == "finish" {
                        close_reopened(&station, &job);
                    } else {
                        control(&client, name);
                    }
                    if name == "approve" {
                        approvals += 1;
                    }
                    fs::write(profile.0.join(format!("{name}.done")), b"ok").unwrap();
                }
            }
        }
        let mut code = 0;
        assert_ne!(unsafe { GetExitCodeProcess(runner.process, &mut code) }, 0);
        println!("{}", fs::read_to_string(profile.0.join("browser.log")).unwrap_or_default());
        assert_eq!(code, 0);
        assert_eq!(approvals, 1);
        assert_eq!(unsafe { WaitForSingleObject(client.process, 0) }, WAIT_OBJECT_0);
    }
}
