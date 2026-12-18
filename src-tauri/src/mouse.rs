//! The low-level hook runs on a dedicated message loop. It never touches
//! the store, opens windows or sends input.
use crate::{keys, store::Settings, surface, target::Target};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc, Mutex, OnceLock,
    },
};
use windows_sys::Win32::{
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::*,
};

pub const EVENT: u32 = WM_APP + 30;
const UPDATE: u32 = WM_APP + 31;
const REINSTALL: u32 = WM_APP + 32;
const LOCK: u32 = WM_APP + 33;
const NORMAL: &str = "Normal";
pub const SHOW: &str = "Show shortcuts here";
pub type Map = [String; 5];
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub enabled: bool,
    pub hotkey: String,
    pub maps: BTreeMap<String, Map>,
}
impl Default for Options {
    fn default() -> Self {
        let mut maps = BTreeMap::new();
        maps.insert(
            "all".into(),
            [SHOW, NORMAL, NORMAL, "Volume down", "Volume up"].map(String::from),
        );
        Self {
            enabled: false,
            hotkey: "Ctrl+Alt+End".into(),
            maps,
        }
    }
}
impl Options {
    pub fn valid(&self) -> bool {
        self.maps.contains_key("all")
            && keys::Keys::parse(&self.hotkey).is_some_and(|k| k.0.len() == 1)
            && self.maps.values().flatten().all(|a| {
                matches!(
                    a.as_str(),
                    NORMAL | SHOW | "Volume up" | "Volume down" | "Play or pause" | "Do nothing"
                ) || keys::Keys::parse(a).is_some()
            })
    }
}
#[derive(Default)]
struct Buttons {
    held: [Option<bool>; 3],
    tilt: i32,
}
impl Buttons {
    fn button(&mut self, i: usize, down: bool, mapped: bool) -> (bool, bool) {
        if !down {
            return (self.held[i].take().unwrap_or(false), false);
        }
        if let Some(eaten) = self.held[i] {
            return (eaten, false);
        }
        self.held[i] = Some(mapped);
        (mapped, mapped)
    }
    fn wheel(&mut self, delta: i32) -> i32 {
        self.tilt += delta;
        let steps = self.tilt / 120;
        self.tilt %= 120;
        steps
    }
    fn pending(&self) -> bool {
        self.held.contains(&Some(true))
    }
}
#[derive(Default)]
struct Config {
    install: bool,
    watch: bool,
    map: Map,
    target: Option<Target>,
}
pub struct Event {
    pub target: Option<Target>,
    pub action: String,
    pub button: usize,
    pub point: (i32, i32),
}
struct Hook {
    buttons: Buttons,
    config: Config,
    tx: mpsc::Sender<Event>,
}
impl Hook {
    unsafe fn decide(&mut self, m: u32, e: &MSLLHOOKSTRUCT) -> bool {
        let wheel = m == WM_MOUSEHWHEEL;
        let data = (e.mouseData >> 16) as i16;
        let i = match m {
            WM_XBUTTONDOWN | WM_XBUTTONUP if data == 1 => 0,
            WM_XBUTTONDOWN | WM_XBUTTONUP if data == 2 => 1,
            WM_MBUTTONDOWN | WM_MBUTTONUP => 2,
            WM_MOUSEHWHEEL if data != 0 => {
                if data < 0 {
                    3
                } else {
                    4
                }
            }
            _ => return false,
        };
        let cfg = &self.config;
        let action = &cfg.map[i];
        let active = cfg.install
            && (cfg.watch
                || (action != NORMAL
                    && cfg
                        .target
                        .as_ref()
                        .is_some_and(|t| t.hwnd == GetForegroundWindow() as isize)));
        let (eat, repeats) = if wheel {
            if !active {
                self.buttons.tilt = 0;
                return false;
            }
            (true, self.buttons.wheel(data as i32).unsigned_abs())
        } else {
            let (eat, fire) =
                self.buttons
                    .button(i, matches!(m, WM_MBUTTONDOWN | WM_XBUTTONDOWN), active);
            if !cfg.install && !self.buttons.pending() {
                wake(UPDATE)
            }
            (eat, fire as u32)
        };
        for _ in 0..repeats {
            if !cfg.watch && action == "Do nothing" {
                continue;
            }
            let event = Event {
                target: if cfg.watch { None } else { cfg.target.clone() },
                action: action.clone(),
                button: i,
                point: (e.pt.x, e.pt.y),
            };
            if self.tx.send(event).is_ok() {
                surface::post(EVENT, 0, 0)
            }
        }
        eat
    }
}
thread_local! {static HOOK:RefCell<Option<Hook>>=const{RefCell::new(None)};}
static THREAD: AtomicU32 = AtomicU32::new(0);
static NEXT: Mutex<Option<Config>> = Mutex::new(None);
static WATCH: AtomicBool = AtomicBool::new(false);
static EVENTS: OnceLock<Mutex<mpsc::Receiver<Event>>> = OnceLock::new();
pub fn next() -> Option<Event> {
    EVENTS.get()?.lock().ok()?.try_recv().ok()
}
unsafe extern "system" fn callback(code: i32, w: usize, l: isize) -> isize {
    if code == 0
        && matches!(
            w as u32,
            WM_XBUTTONDOWN | WM_XBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_MOUSEHWHEEL
        )
    {
        let e = &*(l as *const MSLLHOOKSTRUCT);
        if e.flags & LLMHF_INJECTED == 0
            && e.dwExtraInfo != keys::TAG
            && HOOK.with(|h| {
                h.try_borrow_mut()
                    .ok()
                    .is_some_and(|mut v| v.as_mut().is_some_and(|s| s.decide(w as u32, e)))
            })
        {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
fn wake(msg: u32) {
    let id = THREAD.load(Ordering::Acquire);
    if id != 0 {
        unsafe {
            PostThreadMessageW(id, msg, 0, 0);
        }
    }
}
pub fn lock() {
    wake(LOCK)
}
pub fn reinstall() {
    wake(REINSTALL)
}
#[tauri::command]
pub fn mouse_page(focused: bool) {
    watch(focused)
}
pub fn watch(focused: bool) {
    if WATCH.swap(focused, Ordering::AcqRel) != focused {
        surface::post(surface::FOCUS, 0, 0)
    }
}
pub fn refresh(settings: &Settings, target: Option<&Target>, paused: bool) {
    let s = &settings.mouse;
    let install = s.enabled && !paused && s.maps.values().flatten().any(|a| a != NORMAL);
    if !install && THREAD.load(Ordering::Acquire) == 0 {
        return;
    }
    let map = target
        .and_then(|t| s.maps.get(&t.id))
        .or_else(|| s.maps.get("all"))
        .cloned()
        .unwrap_or_default();
    *NEXT.lock().unwrap() = Some(Config {
        install,
        map,
        watch: WATCH.load(Ordering::Acquire),
        target: target.cloned(),
    });
    if EVENTS.get().is_none() {
        let (tx, rx) = mpsc::channel();
        if EVENTS.set(Mutex::new(rx)).is_ok() {
            std::thread::spawn(move || unsafe { message_loop(tx) });
        }
    }
    wake(UPDATE);
}
unsafe fn message_loop(tx: mpsc::Sender<Event>) {
    let mut msg = std::mem::zeroed();
    PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
    HOOK.with(|h| {
        *h.borrow_mut() = Some(Hook {
            buttons: Buttons::default(),
            config: Config::default(),
            tx,
        })
    });
    THREAD.store(GetCurrentThreadId(), Ordering::Release);
    wake(UPDATE);
    let mut hook: HHOOK = null_mut();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if !matches!(msg.message, UPDATE | REINSTALL | LOCK) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        let want = HOOK.with(|slot| {
            let mut guard = slot.borrow_mut();
            let h = guard.as_mut().unwrap();
            if let Some(c) = NEXT.lock().unwrap().take() {
                if h.config.map != c.map
                    || h.config.target.as_ref().map(|t| t.hwnd) != c.target.as_ref().map(|t| t.hwnd)
                {
                    h.buttons.tilt = 0
                }
                h.config = c;
            }
            if msg.message == LOCK {
                h.buttons = Buttons::default()
            }
            h.config.install || h.buttons.pending()
        });
        if (!want || msg.message == REINSTALL) && !hook.is_null() {
            UnhookWindowsHookEx(hook);
            hook = null_mut();
        }
        if want && hook.is_null() {
            hook = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(callback),
                GetModuleHandleW(std::ptr::null()),
                0,
            );
        }
    }
}
#[test]
fn paired_buttons_and_tilt() {
    let mut b = Buttons::default();
    assert_eq!(b.button(0, true, true), (true, true));
    assert_eq!(b.button(0, false, false), (true, false));
    assert_eq!(b.button(1, true, false), (false, false));
    assert_eq!(b.button(1, false, true), (false, false));
    assert_eq!(b.wheel(30), 0);
    assert_eq!(b.wheel(60), 0);
    assert_eq!(b.wheel(30), 1)
}
