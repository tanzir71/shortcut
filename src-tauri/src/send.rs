use crate::{
    keys::{self, Keys},
    store::Entry,
    target::Target,
    wide,
};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::mpsc,
    thread::{self, sleep},
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::ClientToScreen,
        System::{Shutdown::LockWorkStation, Threading::GetCurrentProcessId},
        UI::{Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
};

pub const RESULT: u32 = WM_APP + 10;
pub struct Request {
    pub target: Target,
    pub entry: Entry,
    pub origin: Option<(i32, i32)>,
    pub reply: isize,
    pub ticket: usize,
    pub media: Option<u16>,
}
pub fn worker() -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    thread::spawn(move || unsafe {
        for req in rx {
            let success = run(&req);
            if req.reply != 0 {
                PostMessageW(req.reply as _, RESULT, req.ticket, success as isize);
            }
        }
    });
    tx
}
unsafe fn inject(events: &[INPUT]) -> bool {
    let count = SendInput(events.len() as _, events.as_ptr(), size_of::<INPUT>() as _) as usize;
    if count == events.len() {
        return true;
    }
    // Only release downs that were accepted and not yet paired.
    let mut pending: Vec<INPUT> = vec![];
    for &event in &events[..count] {
        let ki = event.Anonymous.ki;
        if ki.dwFlags & KEYEVENTF_KEYUP == 0 {
            pending.push(event)
        } else if let Some(i) = pending
            .iter()
            .rposition(|e| e.Anonymous.ki.wVk == ki.wVk && e.Anonymous.ki.wScan == ki.wScan)
        {
            pending.remove(i);
        }
    }
    pending.reverse();
    for e in &mut pending {
        e.Anonymous.ki.dwFlags |= KEYEVENTF_KEYUP
    }
    if !pending.is_empty() {
        SendInput(
            pending.len() as _,
            pending.as_ptr(),
            size_of::<INPUT>() as _,
        );
    }
    false
}
pub fn open(path: &str) -> bool {
    unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            wide(path).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}
unsafe fn run(req: &Request) -> bool {
    let t = &req.target;
    let hwnd = t.hwnd as HWND;
    if t.elevated || !t.valid() {
        return false;
    }
    if !t.foreground() {
        SetForegroundWindow(hwnd);
        if !t.foreground() {
            return false;
        }
    }
    let start = Instant::now();
    while [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
        .iter()
        .any(|&vk| GetAsyncKeyState(vk as i32) < 0)
    {
        if start.elapsed() >= Duration::from_millis(300) {
            return false;
        }
        sleep(Duration::from_millis(5))
    }
    if !t.foreground() {
        return false;
    }
    if let Some(vk) = req.media {
        return inject(&keys::press(&[vk]));
    }
    if t.follows {
        let (x, y) = if let Some(p) = req.origin {
            p
        } else {
            let mut r = zeroed();
            if GetClientRect(hwnd, &mut r) == 0 {
                return false;
            }
            let mut p = POINT {
                x: r.right / 2,
                y: r.bottom / 2,
            };
            if ClientToScreen(hwnd, &mut p) == 0 {
                return false;
            }
            (p.x, p.y)
        };
        if SetCursorPos(x, y) == 0 {
            return false;
        }
        sleep(Duration::from_millis(30));
    }
    if !t.foreground() {
        return false;
    }
    if let Some(path) = &req.entry.open {
        return open(path);
    }
    if let Some(text) = &req.entry.text {
        let events: Vec<_> = text
            .encode_utf16()
            .flat_map(|c| {
                [
                    keys::input(0, c, KEYEVENTF_UNICODE),
                    keys::input(0, c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
                ]
            })
            .collect();
        return !events.is_empty() && t.foreground() && inject(&events);
    }
    let Some(keys) = req.entry.keys.as_deref().and_then(Keys::parse) else {
        return false;
    };
    for (i, step) in keys.0.iter().enumerate() {
        if i > 0 {
            sleep(Duration::from_millis(40))
        }
        if !t.foreground() {
            return false;
        }
        if step.lock() {
            return LockWorkStation() != 0;
        }
        let Some(events) = step.events(t.thread) else {
            return false;
        };
        if !t.foreground() || !inject(&events) {
            return false;
        }
    }
    true
}

// Exercise the real foreground, keyboard queue, edit control and Unicode path.
pub fn selftest() -> bool {
    unsafe {
        // The installed GUI binary has no standard console. Keep diagnostic
        // output confined to an explicit --selftest run.
        #[cfg(not(debug_assertions))]
        {
            use windows_sys::Win32::System::Console::*;
            if AttachConsole(ATTACH_PARENT_PROCESS) == 0 && GetConsoleCP() == 0 {
                AllocConsole();
            }
        }
        eprintln!("Waiting for the Shortcut self-test edit box to have focus.");
        unsafe extern "system" fn focus(h: HWND, m: u32, w: usize, l: isize) -> isize {
            if m == WM_SETFOCUS {
                let edit = GetWindow(h, GW_CHILD);
                if !edit.is_null() {
                    SetFocus(edit);
                    return 0;
                }
            }
            DefWindowProcW(h, m, w, l)
        }
        let class = WNDCLASSW {
            lpszClassName: w!("ShortcutTest"),
            lpfnWndProc: Some(focus),
            hInstance: windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
            ..zeroed()
        };
        RegisterClassW(&class);
        let h = CreateWindowExW(
            WS_EX_TOPMOST,
            class.lpszClassName,
            w!("Shortcut self-test"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            320,
            110,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        if h.is_null() {
            return false;
        }
        let edit = CreateWindowExW(
            0,
            w!("EDIT"),
            null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER,
            10,
            10,
            280,
            32,
            h,
            null_mut(),
            null_mut(),
            null(),
        );
        ShowWindow(h, SW_SHOW);
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
        let start = Instant::now();
        let mut ready = 0;
        let mut prompted = false;
        while ready < 15 && IsWindow(h) != 0 && start.elapsed() < Duration::from_secs(30) {
            if !prompted && ready == 0 && start.elapsed() >= Duration::from_secs(1) {
                prompted = true;
                SetWindowTextW(h, w!("Shortcut self-test (click to start)"));
            }
            if GetForegroundWindow() == h {
                if GetFocus() != edit {
                    SetFocus(edit);
                }
                if GetFocus() == edit {
                    ready += 1;
                }
            } else {
                ready = 0;
            }
            let mut msg = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            sleep(Duration::from_millis(10));
        }
        if ready < 15 || edit.is_null() {
            eprintln!("The test edit box did not receive focus. No keys sent.");
            DestroyWindow(h);
            return false;
        }
        let target = Target {
            hwnd: h as _,
            pid: GetCurrentProcessId(),
            thread: GetWindowThreadProcessId(h, null_mut()),
            ..Default::default()
        };
        let tx = worker();
        let mut ok = true;
        for (ticket, s) in ["Shift+A", "Ctrl+A", "Shortcut ✓"].iter().enumerate() {
            let mut entry = Entry::default();
            if ticket < 2 {
                entry.keys = Some(s.to_string())
            } else {
                entry.text = Some(s.to_string())
            }
            if tx
                .send(Request {
                    entry,
                    target: target.clone(),
                    origin: None,
                    reply: h as _,
                    ticket,
                    media: None,
                })
                .is_err()
            {
                ok = false;
                break;
            }
            let start = Instant::now();
            let mut sent = false;
            let mut verified = false;
            while start.elapsed() < Duration::from_secs(3) {
                let mut msg = zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == RESULT {
                        sent = msg.lParam == 1;
                        if !sent {
                            ok = false
                        }
                    } else {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if !ok {
                    break;
                }
                let mut buf = [0; 64];
                let len = GetWindowTextW(edit, buf.as_mut_ptr(), 64);
                let text = String::from_utf16_lossy(&buf[..len as usize]);
                if sent
                    && match ticket {
                        0 => text == "A",
                        1 => SendMessageW(edit, 0x00b0, 0, 0) == 1 << 16,
                        _ => text == *s,
                    }
                {
                    verified = true;
                    break;
                }
                sleep(Duration::from_millis(5))
            }
            if !verified {
                eprintln!("Step {ticket} failed. Sent {sent}, foreground {}, valid {}, focus {}, length {}, selection {}",target.foreground(),target.valid(),GetFocus()==edit,GetWindowTextLengthW(edit),SendMessageW(edit,0x00b0,0,0));
                ok = false;
                break;
            }
        }
        DestroyWindow(h);
        if ok {
            eprintln!("Shift+A, Ctrl+A and Unicode input passed.");
        }
        ok
    }
}
