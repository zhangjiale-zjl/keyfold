//! A message-only stand-in for the notification area on our private desktop.
//! No Explorer process, current-desktop windows or private packet parsing.
use std::{
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, StationsAndDesktops::*, Threading::GetCurrentThreadId},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

pub struct Shell {
    worker: Option<JoinHandle<()>>,
    thread_id: u32,
    calls: Arc<AtomicUsize>,
}

unsafe extern "system" fn receive(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_COPYDATA {
            let calls = GetWindowLongPtrW(window, GWLP_USERDATA) as *const AtomicUsize;
            if let Some(counter) = calls.as_ref() {
                counter.fetch_add(1, Ordering::Relaxed);
            }
            return 1;
        }
        DefWindowProcW(window, msg, w, l)
    }
}

impl Shell {
    pub fn start(desktop: HDESK) -> Self {
        let handle = desktop as isize;
        let (ready, receiver) = mpsc::sync_channel(1);
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let worker = thread::spawn(move || unsafe {
            let desktop = handle as HDESK;
            assert_ne!(GetThreadDesktop(GetCurrentThreadId()), desktop, "isolated desktop required");
            assert_ne!(SetThreadDesktop(desktop), 0);
            assert_eq!(GetThreadDesktop(GetCurrentThreadId()), desktop);
            let class = w!("Shell_TrayWnd");
            assert!(FindWindowW(class, null()).is_null());
            let app = GetModuleHandleW(null());
            let desc = WNDCLASSW {
                lpfnWndProc: Some(receive),
                hInstance: app,
                lpszClassName: class,
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&desc), 0);
            let window = CreateWindowExW(
                0,
                class,
                w!("Keyfold fixture"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                app,
                null(),
            );
            assert!(!window.is_null());
            SetWindowLongPtrW(window, GWLP_USERDATA, Arc::as_ptr(&count) as isize);
            ready.send(GetCurrentThreadId()).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
            DestroyWindow(window);
            UnregisterClassW(class, app);
        });
        Self { worker: Some(worker), thread_id: receiver.recv().unwrap(), calls }
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
            let _ = worker.join();
        }
    }
}
