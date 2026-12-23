//! Each Native Messaging invocation owns a short-lived, local-only pipe.
//! The HWND receives only a process ID and random rendezvous number. The
//! credential never passes through window messages or an OS clipboard.
use super::{CLASS, TITLE};
use crate::browser::{EXTENSION_ORIGIN, MAX_REPLY, MAX_REQUEST, Request, Wire, status};
use std::{
    ffi::OsString,
    fs::File,
    io::{Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    process::ExitCode,
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE, HWND, INVALID_HANDLE_VALUE},
    Storage::FileSystem::*,
    System::{Console::*, Pipes::*, Threading::*},
    UI::WindowsAndMessaging::*,
};
use zeroize::Zeroizing;

pub const WM_BROWSER: u32 = WM_APP + 41;
const HOST_WAIT: Duration = Duration::from_secs(3);
const GUI_WAIT: Duration = Duration::from_millis(250);
const RETRY: Duration = Duration::from_millis(1);
const PREFIX: usize = size_of::<u32>();
const IMAGE_PATH_UNITS: usize = 32768;
const PARENT_PREFIX: &str = "--parent-window=";

fn image_path(pid: u32) -> Option<PathBuf> {
    let mut name = vec![0u16; IMAGE_PATH_UNITS];
    let mut len = name.len() as u32;
    // SAFETY: process query handle is released by OwnedHandle; returned
    // length is measured in UTF-16 code units, excluding the terminator.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let _owned = OwnedHandle::from_raw_handle(handle);
        if QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, name.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
    }
    Some(PathBuf::from(OsString::from_wide(name.get(..len as usize)?)))
}

fn same_binary(pid: u32) -> bool {
    if pid == std::process::id() {
        return false;
    }
    let Some(peer) = image_path(pid) else {
        return false;
    };
    let Ok(own) = std::env::current_exe() else {
        return false;
    };
    peer == own
}

fn browser_pipes() -> Option<(File, File)> {
    // SAFETY: this process runs in one-shot native host mode. We take sole
    // ownership of the browser-provided stdin/out handles, never a console.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        let output = GetStdHandle(STD_OUTPUT_HANDLE);
        if input == output || GetFileType(input) != FILE_TYPE_PIPE || GetFileType(output) != FILE_TYPE_PIPE {
            return None;
        }
        let (mut read_pid, mut write_pid) = (0, 0);
        if GetNamedPipeServerProcessId(input, &mut read_pid) == 0
            || GetNamedPipeServerProcessId(output, &mut write_pid) == 0
            || read_pid != write_pid
        {
            return None;
        }
        let path = image_path(read_pid)?;
        let name = path.file_name()?.to_str()?;
        if !name.eq_ignore_ascii_case("chrome.exe") && !name.eq_ignore_ascii_case("msedge.exe") {
            return None;
        }
        Some((File::from_raw_handle(input), File::from_raw_handle(output)))
    }
}

fn pipe_name(pid: u32, nonce: u64) -> Vec<u16> {
    format!(r"\\.\pipe\Keyfold.Login.{pid}.{nonce:016x}").encode_utf16().chain([0]).collect()
}

fn create_server(nonce: u64) -> Option<File> {
    let name = pipe_name(std::process::id(), nonce);
    // SAFETY: only one instance is permitted, remote transports are rejected,
    // and the exact client PID is checked before the first write.
    unsafe {
        let raw = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            (MAX_REQUEST + PREFIX) as u32,
            (MAX_REPLY + PREFIX) as u32,
            0,
            null(),
        );
        if raw == INVALID_HANDLE_VALUE {
            return None;
        }
        let pipe = File::from_raw_handle(raw);
        ConnectNamedPipe(raw, null_mut());
        Some(pipe)
    }
}

fn receive_local(file: &mut File, limit: usize, timeout: Duration) -> Option<Wire> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        let mut prefix = [0u8; PREFIX];
        let (mut peeked, mut available) = (0, 0);
        // SAFETY: peek at most one fixed-size length word. No blocking read
        // is issued on the GUI thread until the complete frame is buffered.
        let ok = unsafe {
            PeekNamedPipe(
                file.as_raw_handle(),
                prefix.as_mut_ptr().cast(),
                PREFIX as u32,
                &mut peeked,
                &mut available,
                null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        if peeked as usize == PREFIX {
            let n = u32::from_le_bytes(prefix) as usize;
            if n == 0 || n > limit {
                return None;
            }
            if available as usize >= PREFIX + n {
                return read_frame(file, limit);
            }
        }
        thread::sleep(RETRY);
    }
    None
}

fn read_frame(file: &mut File, limit: usize) -> Option<Wire> {
    let mut prefix = [0u8; PREFIX];
    file.read_exact(&mut prefix).ok()?;
    let n = u32::from_le_bytes(prefix) as usize;
    if n == 0 || n > limit {
        return None;
    }
    let mut bytes = Zeroizing::new(vec![0; n]);
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn send_frame(file: &mut File, bytes: &[u8]) -> Option<()> {
    let n = u32::try_from(bytes.len()).ok()?;
    file.write_all(&n.to_le_bytes()).ok()?;
    file.write_all(bytes).ok()?;
    Some(())
}

fn forward(window: HWND, pid: u32, request: &[u8]) -> Option<Wire> {
    let nonce = getrandom::u64().ok()?;
    let mut pipe = create_server(nonce)?;
    let server = pipe.as_raw_handle();
    let start = Instant::now();
    if unsafe { PostMessageW(window, WM_BROWSER, std::process::id() as usize, nonce as isize) } == 0 {
        return None;
    }
    while start.elapsed() < HOST_WAIT {
        let mut client = 0;
        if unsafe { GetNamedPipeClientProcessId(server, &mut client) } != 0 && client != 0 {
            if client != pid || !same_binary(client) {
                return None;
            }
            send_frame(&mut pipe, request)?;
            return receive_local(&mut pipe, MAX_REPLY, HOST_WAIT);
        }
        thread::sleep(RETRY);
    }
    None
}

/// Called on the desktop UI thread. An invalid rendezvous cannot access the vault.
pub fn answer(pid: u32, nonce: u64, handle: impl FnOnce(&[u8]) -> (Wire, bool)) -> bool {
    if !same_binary(pid) {
        return false;
    }
    let name = pipe_name(pid, nonce);
    // SAFETY: SECURITY_ANONYMOUS prevents the server from impersonating the GUI.
    let raw = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            null(),
            OPEN_EXISTING,
            SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS,
            null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return false;
    }
    let mut pipe = unsafe { File::from_raw_handle(raw) };
    let mut owner = 0;
    if unsafe { GetNamedPipeServerProcessId(raw, &mut owner) } == 0 || owner != pid {
        return false;
    }
    let Some(bytes) = receive_local(&mut pipe, MAX_REQUEST, GUI_WAIT) else {
        return false;
    };
    let (reply, show) = handle(&bytes);
    send_frame(&mut pipe, &reply).is_some() && show
}

fn launch_desktop() -> bool {
    let Ok(path) = std::env::current_exe() else {
        return false;
    };
    let exe: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut command: Vec<u16> = [u16::from(b'"')]
        .into_iter()
        .chain(path.as_os_str().encode_wide())
        .chain([u16::from(b'"'), 0])
        .collect();
    let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut child = PROCESS_INFORMATION::default();
    // SAFETY: no inherited browser pipe handles, secrets, or arguments.
    // Use only the absolute image path of this process on the same desktop.
    unsafe {
        if CreateProcessW(
            exe.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            0,
            0,
            null(),
            null(),
            &startup,
            &mut child,
        ) == 0
        {
            return false;
        }
        let _thread = OwnedHandle::from_raw_handle(child.hThread);
        let _process = OwnedHandle::from_raw_handle(child.hProcess);
        true
    }
}

fn exchange(bytes: &[u8]) -> Wire {
    let Ok(query) = serde_json::from_slice::<Request<'_>>(bytes) else {
        return status("invalid");
    };
    let window = unsafe { FindWindowW(CLASS, TITLE) };
    if window.is_null() {
        if matches!(query, Request::Open) && launch_desktop() {
            return status("opened");
        }
        return status("offline");
    }
    let mut pid = 0;
    if unsafe { GetWindowThreadProcessId(window, &mut pid) } == 0 || !same_binary(pid) {
        return status("mismatch");
    }
    if matches!(query, Request::Open | Request::Pair { .. }) {
        unsafe {
            AllowSetForegroundWindow(pid);
        }
    }
    forward(window, pid, bytes).unwrap_or_else(|| status("busy"))
}

pub fn entry() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    let origin = args.next()?;
    let extra = args.next();
    if origin != EXTENSION_ORIGIN
        || args.next().is_some()
        || extra.is_some_and(|s| {
            s.to_str()
                .and_then(|v| v.strip_prefix(PARENT_PREFIX))
                .and_then(|n| n.parse::<u64>().ok())
                .is_none()
        })
    {
        return Some(ExitCode::FAILURE);
    }
    let Some((mut input, mut output)) = browser_pipes() else {
        return Some(ExitCode::FAILURE);
    };
    let Some(request) = read_frame(&mut input, MAX_REQUEST) else {
        return Some(ExitCode::FAILURE);
    };
    let result = exchange(&request);
    Some(if send_frame(&mut output, &result).is_some() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
