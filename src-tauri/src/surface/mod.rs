mod buttons;
mod daily;
pub const FOCUS: u32 = WM_APP + 37;
pub use daily::configure;
mod fonts;
mod panel;
mod renderer;
use crate::{
    placement::{self, Monitor, Rect},
    send,
    store::{App, Settings},
    target::{self, Target},
    wide, Shared,
};
use panel::{Hit, Panel};
use renderer::{shape, Renderer, Shape};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicIsize, Ordering},
        mpsc::Sender,
    },
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Accessibility::*, Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
};

static CONTROL: AtomicIsize = AtomicIsize::new(0);
const REFRESH: u32 = WM_APP + 1;
const CONFIG: u32 = WM_APP + 2;
const WAIT: usize = 1;
const LEAVE: usize = 2;
const HIDE: usize = 3;
const SENT: usize = 4;
const COLLAPSE: usize = 5;
pub fn reload() {
    post(CONFIG, 0, 0)
}
pub fn post(msg: u32, w: usize, l: isize) {
    let h = CONTROL.load(Ordering::Acquire);
    if h != 0 {
        unsafe {
            PostMessageW(h as _, msg, w, l);
        }
    }
}
unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    post(REFRESH, 0, 0)
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if m != 0 && m == daily::CREATED.load(Ordering::Acquire) {
        post(daily::RESTART, 0, 0);
        return 0;
    }
    match m {
        WM_WTSSESSION_CHANGE if w == 7 => {
            crate::mouse::lock();
            0
        }
        WM_WTSSESSION_CHANGE if w == 8 => {
            crate::mouse::reinstall();
            post(REFRESH, 1, 0);
            0
        }
        WM_POWERBROADCAST if matches!(w, 6 | 7 | 18) => {
            crate::mouse::reinstall();
            post(REFRESH, 1, 0);
            1
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as _,
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            post(REFRESH, 1, 0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe fn window(surface: bool) -> HWND {
    let flags = if surface {
        WS_EX_LAYERED
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_NOACTIVATE
            | WS_EX_TOOLWINDOW
            | WS_EX_TOPMOST
    } else {
        WS_EX_TOOLWINDOW
    };
    let h = CreateWindowExW(
        flags,
        w!("ShortcutHost"),
        w!("Shortcut"),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    if surface {
        SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
    }
    h
}
unsafe fn position(h: HWND, r: Rect) {
    SetWindowPos(h, HWND_TOPMOST, r.x, r.y, r.w, r.h, SWP_NOACTIVATE);
}
unsafe fn track(h: HWND) {
    let mut t = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as _,
        dwFlags: TME_LEAVE,
        hwndTrack: h,
        dwHoverTime: 0,
    };
    TrackMouseEvent(&mut t);
}
fn animations() -> bool {
    unsafe {
        let mut on = 1i32;
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut on as *mut i32).cast(),
            0,
        );
        on != 0
    }
}
pub fn start(handle: tauri::AppHandle, data: Shared) {
    std::thread::spawn(move || unsafe {
        if let Err(e) = launch(handle, data) {
            eprintln!("Shortcut surface: {e}")
        }
    });
}
struct State {
    handle: tauri::AppHandle,
    data: Shared,
    tx: Sender<send::Request>,
    control: HWND,
    line: HWND,
    host: HWND,
    bar: Renderer,
    body: Renderer,
    near: bool,
    outside: bool,
    opened: bool,
    hidden: bool,
    last: (isize, u32),
    monitor: Monitor,
    scale: f32,
    panel: Panel,
    app: App,
    settings: Settings,
    pill: Option<Target>,
    ticket: usize,
    pending: usize,
    binding: daily::Binding,
    pause_key: daily::Binding,
    notice: bool,
    paused: bool,
    full: bool,
}
unsafe fn launch(handle: tauri::AppHandle, data: Shared) -> windows::core::Result<()> {
    let class = WNDCLASSW {
        lpszClassName: w!("ShortcutHost"),
        lpfnWndProc: Some(proc),
        hInstance: GetModuleHandleW(null()),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..zeroed()
    };
    RegisterClassW(&class);
    let control = window(false);
    let line = window(true);
    let host = window(true);
    if control.is_null() || line.is_null() || host.is_null() {
        return Err(windows::core::Error::from_thread());
    }
    let mut s = State {
        handle,
        data,
        tx: send::worker(),
        control,
        line,
        host,
        bar: Renderer::new(line as _, false)?,
        body: Renderer::new(host as _, true)?,
        near: false,
        outside: false,
        opened: false,
        hidden: false,
        last: (0, 0),
        monitor: Monitor::default(),
        scale: 1.,
        panel: Panel::default(),
        app: App::default(),
        settings: Settings::default(),
        pill: None,
        ticket: 0,
        pending: 0,
        binding: Default::default(),
        pause_key: Default::default(),
        notice: false,
        paused: false,
        full: false,
    };
    CONTROL.store(control as _, Ordering::Release);
    for event in [
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_MOVESIZEEND,
        EVENT_SYSTEM_MINIMIZESTART,
        EVENT_SYSTEM_MINIMIZEEND,
    ] {
        SetWinEventHook(
            event,
            event,
            null_mut(),
            Some(changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
    }
    windows_sys::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(control, 0);
    s.initialise();
    s.refresh(true);
    let mut m = zeroed();
    while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
        if [control, line, host].contains(&m.hwnd) {
            s.message(m.hwnd, m.message, m.wParam, m.lParam)
        }
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    Ok(())
}
impl State {
    unsafe fn timer(&self, id: usize, ms: u32) {
        SetTimer(self.control, id, ms, None);
    }
    unsafe fn cancel(&self, id: usize) {
        KillTimer(self.control, id);
    }
    unsafe fn refresh(&mut self, force: bool) {
        let fg = GetForegroundWindow();
        if target::real(fg) {
            let mut pid = 0;
            GetWindowThreadProcessId(fg, &mut pid);
            if GetForegroundWindow() != fg {
                return;
            }
            self.last = (fg as _, pid);
            if self.opened && self.panel.target.hwnd != fg as isize {
                self.close(false)
            }
        }
        let store = self.data.lock().unwrap();
        let settings = store.settings.clone();
        let mon = placement::monitor(self.last.0 as _, settings.primary, None);
        let monitor = placement::facts(mon);
        let current =
            if settings.mouse.enabled || settings.app_name || store.apps.iter().any(|a| !a.enabled)
            {
                target::resolve(self.last, &store.apps)
            } else {
                None
            };
        let full = settings.hide_full && daily::fullscreen(fg, mon);
        if fg != GetForegroundWindow() {
            return;
        }
        crate::mouse::refresh(&settings, current.as_ref(), self.paused);
        self.full = full;
        let hidden = (!settings.show_line && !self.notice)
            || self.paused
            || full
            || current
                .as_ref()
                .and_then(|t| store.get(&t.id))
                .is_some_and(|a| !a.enabled);
        drop(store);
        let redo = force
            || self.settings != settings
            || self.monitor != monitor
            || self.hidden != hidden
            || settings.app_name;
        self.settings = settings;
        self.monitor = monitor;
        self.pill = current.filter(|_| self.settings.app_name);
        self.hidden = hidden;
        if hidden {
            if self.paused || full || self.settings.show_line || force {
                self.near = false;
                self.close(false);
            }
            ShowWindow(self.line, SW_HIDE);
            return;
        }
        if !redo {
            return;
        }
        if self.opened {
            self.close(false)
        }
        if self.notice {
            self.draw_notice();
            return;
        }
        let b = monitor.place(&self.settings.position, self.pill.is_some(), 0, None);
        position(self.line, b.line);
        self.draw_line(false);
        ShowWindow(self.line, SW_SHOWNOACTIVATE);
    }
    unsafe fn draw_line(&self, animate: bool) {
        if self.notice {
            self.draw_notice();
            return;
        }
        let scale = self.monitor.scale;
        let pill = self.pill.as_ref();
        let (w, h) = if pill.is_some() {
            (180., 26.)
        } else {
            (112., 16.)
        };
        let near = self.near;
        let _ = self.bar.paint(w, h, scale, |c| panel::line(c, near, pill));
        let rest = shape(23., 4., 66., 8., 4.);
        let wide = shape(15., 3., 82., 10., 5.);
        let (a, b) = if pill.is_some() {
            let s = shape(0., 0., w, h, 0.);
            (s, s)
        } else if near {
            (rest, wide)
        } else {
            (wide, rest)
        };
        let _ = self.bar.reveal(
            a,
            b,
            scale,
            if animate && animations() { 0.12 } else { 0. },
            None,
        );
    }
    unsafe fn open(&mut self, numbered: bool, origin: Option<(i32, i32)>) {
        if self.opened || self.paused || self.full {
            return;
        }
        let store = self.data.lock().unwrap();
        let Some(target) = target::resolve(self.last, &store.apps) else {
            return;
        };
        if store.get(&target.id).is_some_and(|a| !a.enabled) {
            return;
        }
        let windows = target.id.is_empty() || target.id == "windows";
        let mon = placement::facts(placement::monitor(
            target.hwnd as _,
            self.settings.primary,
            origin,
        ));
        self.scale = mon.scale;
        self.panel = Panel {
            windows,
            target,
            numbered,
            origin,
            ..Default::default()
        };
        self.panel.height = self.panel.max_height(&store);
        self.app = store.get(self.panel.id()).unwrap().clone();
        drop(store);
        for id in [WAIT, LEAVE, HIDE, SENT, COLLAPSE] {
            self.cancel(id)
        }
        self.opened = true;
        if numbered {
            self.numbers(true);
        }
        self.outside = false;
        self.near = false;
        if origin.is_none() {
            ShowWindow(self.line, SW_HIDE);
        }
        let rect = mon
            .place(&self.settings.position, false, self.panel.height, origin)
            .panel;
        position(self.host, rect);
        self.draw();
        self.motion(self.small(), self.panel.bounds(&self.app), 0.2, true);
        ShowWindow(self.host, SW_SHOWNOACTIVATE);
    }
    fn small(&self) -> Shape {
        let x = match self.settings.position.as_str() {
            "Left" => 48.,
            "Right" => 448.,
            _ => 248.,
        };
        shape(x, self.panel.height as f32 + 27., 80., 8., 4.)
    }
    unsafe fn motion(&self, from: Shape, to: Shape, duration: f64, show: bool) {
        let reduced = !animations();
        let fade = reduced.then_some(if show { (0., 1.) } else { (1., 0.) });
        let _ = self.body.reveal(
            from,
            if reduced && !show { from } else { to },
            self.scale,
            if reduced { 0.1 } else { duration },
            fade,
        );
    }
    unsafe fn draw(&mut self) {
        let _ = self
            .body
            .paint(576., (self.panel.height + 38) as _, self.scale, |c| {
                self.panel.draw(c, &self.app)
            });
    }
    unsafe fn close(&mut self, animate: bool) {
        for id in [WAIT, LEAVE, SENT, COLLAPSE] {
            self.cancel(id)
        }
        self.ticket += 1;
        if self.opened {
            if self.panel.numbered {
                self.numbers(false)
            }
            self.opened = false;
            if animate {
                self.motion(self.panel.bounds(&self.app), self.small(), 0.14, false);
                self.timer(HIDE, if animations() { 140 } else { 100 });
                return;
            }
        }
        self.cancel(HIDE);
        ShowWindow(self.host, SW_HIDE);
        if !self.hidden {
            self.draw_line(false);
            ShowWindow(self.line, SW_SHOWNOACTIVATE);
        }
    }
    unsafe fn trigger(&mut self, i: usize) {
        if !self.opened || self.panel.target.elevated {
            return;
        }
        if let Some(entry) = self.app.shortcuts.get(i) {
            self.ticket += 1;
            self.pending = i;
            if self.panel.numbered {
                self.numbers(false)
            }
            let _ = self.tx.send(send::Request {
                target: self.panel.target.clone(),
                entry: entry.clone(),
                origin: self.panel.origin,
                reply: self.control as _,
                ticket: self.ticket,
                media: None,
            });
        }
    }
    unsafe fn action(&mut self, hit: Hit) {
        let before = self.panel.bounds(&self.app);
        match hit {
            Hit::Tile(i) => self.trigger(i),
            Hit::More | Hit::Tab(_) => {
                if let Hit::Tab(windows) = hit {
                    if !windows && self.panel.target.id.is_empty() {
                        self.edit(None);
                        return;
                    }
                    self.panel.windows = windows;
                    self.panel.all = false;
                    self.app = self
                        .data
                        .lock()
                        .unwrap()
                        .get(self.panel.id())
                        .unwrap()
                        .clone();
                    self.panel.sent = None;
                    self.ticket += 1;
                } else {
                    self.panel.all = !self.panel.all
                }
                let after = self.panel.bounds(&self.app);
                if hit == Hit::More && !self.panel.all {
                    self.timer(COLLAPSE, 160)
                } else {
                    self.draw()
                }
                self.motion(before, after, 0.16, true);
            }
            Hit::Settings => {
                crate::settings::show(&self.handle, serde_json::json!({"page":"General"}));
                self.close(false)
            }
            Hit::Add => self.edit(Some(self.app.shortcuts.len())),
            Hit::Edit => self.edit(None),
            Hit::None => {}
        }
    }
    unsafe fn edit(&mut self, row: Option<usize>) {
        let mut route = serde_json::json!({"page":"Shortcuts","id":self.app.id,"row":row});
        if self.panel.target.id.is_empty() && self.panel.hover == Hit::Add {
            route = serde_json::json!({"page":"Shortcuts","add":crate::found::custom(&self.panel.target.path)});
        }
        crate::settings::show(&self.handle, route);
        self.close(false);
    }
    unsafe fn menu(&mut self, i: usize) {
        let menu = CreatePopupMenu();
        for (id, name) in [
            (1, "Edit"),
            (
                2,
                if i < 6 {
                    "Move to full list"
                } else {
                    "Show on hover"
                },
            ),
            (3, "Remove"),
        ] {
            AppendMenuW(
                menu,
                if id == 2 && self.app.shortcuts.len() <= 6 {
                    MF_GRAYED
                } else {
                    MF_STRING
                },
                id,
                wide(name).as_ptr(),
            );
        }
        let mut p = zeroed();
        GetCursorPos(&mut p);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            p.x,
            p.y,
            0,
            self.host,
            null(),
        );
        DestroyMenu(menu);
        if choice == 1 {
            self.edit(Some(i))
        }
        if choice == 2 || choice == 3 {
            let entry = self.app.shortcuts.remove(i);
            if choice == 2 {
                self.app.shortcuts.insert(if i < 6 { 6 } else { 5 }, entry)
            }
            let result = self.data.lock().unwrap().update(&self.app, false);
            if result.is_ok() {
                crate::settings::changed(&self.handle)
            }
            self.close(false)
        }
    }
    unsafe fn message(&mut self, h: HWND, m: u32, w: usize, l: isize) {
        match m {
            FOCUS => self.refresh(false),
            crate::mouse::EVENT => self.mapped(),
            WM_TIMER if w == buttons::NOTICE => {
                self.cancel(w);
                self.notice = false;
                self.refresh(true)
            }
            WM_LBUTTONUP if h == self.line && self.notice => {
                if !self.settings.mouse.enabled {
                    self.toggle_mouse()
                } else {
                    self.notice = false;
                    self.refresh(true)
                }
            }
            WM_MOUSEMOVE if h == self.line && self.notice => {}
            daily::RESTART => self.restart(true),
            daily::REGISTER => self.apply_changes(),
            daily::TRAY if l as u32 == WM_RBUTTONUP => self.tray_menu(),
            daily::TRAY if l as u32 == WM_LBUTTONUP => self.open(false, None),
            WM_HOTKEY => self.key(w as i32),
            WM_TIMER if w == daily::CHECK => self.check_screen(),
            WM_TIMER if w == daily::RESUME => {
                self.cancel(w);
                self.paused = false;
                self.refresh(true)
            }
            REFRESH if w != 0 => self.restart(false),
            REFRESH | CONFIG => self.refresh(m == CONFIG),
            WM_MOUSEMOVE if h == self.line && !self.near && !self.opened => {
                self.near = true;
                track(h);
                self.draw_line(true);
                if !self.settings.click {
                    if self.settings.wait == 0 {
                        self.open(false, None)
                    } else {
                        self.timer(WAIT, self.settings.wait)
                    }
                }
            }
            WM_MOUSELEAVE if h == self.line => {
                self.near = false;
                self.cancel(WAIT);
                if !self.opened {
                    self.draw_line(true)
                }
            }
            WM_LBUTTONUP if h == self.line => self.open(false, None),
            WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONUP if h == self.host && self.opened => {
                let (x, y) = (
                    l as i16 as f32 / self.scale,
                    (l >> 16) as i16 as f32 / self.scale,
                );
                let b = self.panel.bounds(&self.app);
                let inside = Shape { h: b.h + 14., ..b }.contains(x, y);
                let hit = self.panel.hit(x, y);
                if m == WM_MOUSEMOVE {
                    track(h);
                    if inside {
                        self.cancel(LEAVE)
                    } else if !self.outside {
                        self.timer(LEAVE, 280)
                    }
                    self.outside = !inside;
                    if self.panel.hover != hit {
                        self.panel.hover = hit;
                        self.draw()
                    }
                } else if !b.contains(x, y) {
                    self.close(true)
                } else if m == WM_LBUTTONUP {
                    self.action(hit)
                } else if let Hit::Tile(i) = hit {
                    self.menu(i)
                }
            }
            WM_MOUSELEAVE if h == self.host && self.opened => {
                self.timer(LEAVE, 280);
            }
            send::RESULT if self.opened && w == self.ticket && l == 0 => {
                if self.panel.numbered {
                    self.numbers(true)
                }
            }
            send::RESULT if self.opened && w == self.ticket && l == 1 => {
                self.panel.sent = Some(self.pending);
                self.draw();
                self.timer(SENT, 600);
            }
            WM_TIMER => {
                self.cancel(w);
                match w {
                    WAIT if self.near => self.open(false, None),
                    LEAVE => self.close(true),
                    HIDE => self.close(false),
                    SENT => {
                        self.panel.sent = None;
                        if self.panel.numbered || self.panel.origin.is_some() {
                            self.close(true)
                        } else {
                            self.draw()
                        }
                    }
                    COLLAPSE => self.draw(),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
