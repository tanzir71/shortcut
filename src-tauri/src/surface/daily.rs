use super::*;
use crate::{
    keys::{self, Keys},
    settings, startup,
};
use std::sync::{atomic::AtomicU32, mpsc, Mutex};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{HiDpi::GetDpiForSystem, Shell::*},
};
pub const TRAY: u32 = WM_APP + 12;
pub const REGISTER: u32 = WM_APP + 13;
pub const RESTART: u32 = WM_APP + 14;
pub const CHECK: usize = 6;
pub const RESUME: usize = 7;
pub static CREATED: AtomicU32 = AtomicU32::new(0);
static CHANGES: Mutex<Vec<(Settings, mpsc::Sender<Result<(), String>>)>> = Mutex::new(Vec::new());
pub fn configure(settings: Settings) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    CHANGES.lock().unwrap().push((settings, tx));
    post(REGISTER, 0, 0);
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|_| "Shortcut is busy. Try again.")?
}
#[derive(Default)]
pub struct Binding {
    pub id: i32,
    pub value: String,
}
impl Binding {
    pub unsafe fn set(&mut self, hwnd: HWND, key: &str, base: i32) -> Result<(), String> {
        if key == self.value {
            return Ok(());
        }
        let keys = Keys::parse(key)
            .filter(|k| k.0.len() == 1)
            .ok_or("Check the keyboard shortcut")?;
        let step = &keys.0[0];
        let vk = step.vk(0).ok_or("Key unavailable on this keyboard")?;
        let new_id = if self.id == base { base + 1 } else { base };
        if RegisterHotKey(hwnd, new_id, step.modifiers | MOD_NOREPEAT, vk as u32) == 0 {
            return Err(format!("{} is already in use", keys::display(key)));
        }
        if self.id != 0 {
            UnregisterHotKey(hwnd, self.id);
        }
        self.value = key.to_owned();
        self.id = new_id;
        Ok(())
    }
}
pub unsafe fn fullscreen(h: HWND, monitor: HMONITOR) -> bool {
    if !target::real(h)
        || IsIconic(h) != 0
        || matches!(target::class(h).as_str(), "Progman" | "WorkerW")
        || MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) != monitor
    {
        return false;
    }
    let mut status = 0;
    if SHQueryUserNotificationState(&mut status) >= 0 && matches!(status, 2..=4) {
        return true;
    }
    if IsZoomed(h) != 0 {
        return false;
    }
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as _;
    let mut r = zeroed();
    if GetWindowRect(h, &mut r) == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
        return false;
    }
    let m = info.rcMonitor;
    (r.left - m.left).abs() <= 1
        && (r.right - m.right).abs() <= 1
        && (r.bottom - m.bottom).abs() <= 1
        && (r.top - m.top).abs() <= 1
}
unsafe fn tray(h: HWND, op: u32) {
    let mut t: NOTIFYICONDATAW = zeroed();
    t.cbSize = size_of::<NOTIFYICONDATAW>() as _;
    t.hWnd = h;
    t.uID = 1;
    t.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    t.uCallbackMessage = TRAY;
    t.szTip[..9].copy_from_slice(&wide("Shortcut"));
    if op != NIM_DELETE {
        let light = startup::value(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "SystemUsesLightTheme",
        )
        .is_some_and(|b| b.first() == Some(&1));
        macro_rules! png {
            ($theme:literal,$size:literal) => {
                include_bytes!(concat!(
                    "../../icons/tray/tray-on-",
                    $theme,
                    "-",
                    $size,
                    ".png"
                ))
                .as_slice()
            };
        }
        let dpi = GetDpiForSystem();
        let bytes = match (light, dpi) {
            (true, 0..=96) => png!("light", "16"),
            (true, 97..=120) => png!("light", "20"),
            (true, 121..=144) => png!("light", "24"),
            (true, _) => png!("light", "32"),
            (false, 0..=96) => png!("dark", "16"),
            (false, 97..=120) => png!("dark", "20"),
            (false, 121..=144) => png!("dark", "24"),
            (false, _) => png!("dark", "32"),
        };
        let size = (dpi / 6) as i32;
        t.hIcon = CreateIconFromResourceEx(
            bytes.as_ptr(),
            bytes.len() as _,
            1,
            0x30000,
            size,
            size,
            LR_DEFAULTCOLOR,
        );
    }
    Shell_NotifyIconW(op, &t);
    if !t.hIcon.is_null() {
        DestroyIcon(t.hIcon);
    }
}
impl State {
    pub unsafe fn initialise(&mut self) {
        CREATED.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Release,
        );
        tray(self.control, NIM_ADD);
        let key = self.data.lock().unwrap().settings.hotkey.clone();
        if let Err(e) = self.binding.set(self.control, &key, 100) {
            self.hotkey_error(e)
        }
        let mouse = self.data.lock().unwrap().settings.mouse.hotkey.clone();
        if let Err(e) = self.pause_key.set(self.control, &mouse, 102) {
            self.hotkey_error(e)
        }
        self.timer(CHECK, 1000);
    }
    fn hotkey_error(&self, message: String) {
        use tauri_plugin_dialog::DialogExt;
        self.handle
            .dialog()
            .message(message)
            .title("Shortcut")
            .show(|_| {});
    }
    pub unsafe fn apply_changes(&mut self) {
        for (s, tx) in std::mem::take(&mut *CHANGES.lock().unwrap()) {
            let result = (|| {
                if !s.valid() {
                    return Err("Check the keyboard shortcut".to_string());
                }
                let old = self.settings.clone();
                if s.hotkey != old.hotkey {
                    self.binding.set(self.control, &s.hotkey, 100)?;
                }
                if s.mouse.hotkey != old.mouse.hotkey {
                    if let Err(e) = self.pause_key.set(self.control, &s.mouse.hotkey, 102) {
                        let _ = self.binding.set(self.control, &old.hotkey, 100);
                        return Err(e);
                    }
                }
                let result = self.data.lock().unwrap().configure(s);
                if result.is_err() {
                    let _ = self.pause_key.set(self.control, &old.mouse.hotkey, 102);
                    let _ = self.binding.set(self.control, &old.hotkey, 100);
                }
                if result.is_ok() {
                    settings::changed(&self.handle)
                }
                result
            })();
            let _ = tx.send(result);
        }
    }
    pub unsafe fn numbers(&self, on: bool) {
        for i in 0..=6 {
            let key = if i == 0 {
                VK_ESCAPE as u32
            } else {
                0x30 + i as u32
            };
            if on {
                RegisterHotKey(self.control, i + 10, MOD_NOREPEAT, key);
            } else {
                UnregisterHotKey(self.control, i + 10);
            }
        }
    }
    pub unsafe fn key(&mut self, id: i32) {
        if id == self.pause_key.id {
            self.toggle_mouse();
            return;
        }
        if id == self.binding.id {
            if self.opened {
                self.close(true)
            } else {
                self.open(true, None)
            }
        } else if self.opened && self.panel.numbered {
            if id == 10 {
                self.close(true)
            } else if (11..=16).contains(&id) {
                self.trigger((id - 11) as usize)
            }
        }
    }
    pub unsafe fn check_screen(&mut self) {
        let h = GetForegroundWindow();
        let monitor = placement::monitor(self.last.0 as _, self.settings.primary, None);
        let hide = self.settings.hide_full && fullscreen(h, monitor);
        if hide != self.full && h == GetForegroundWindow() {
            self.refresh(false)
        }
    }
    pub unsafe fn restart(&mut self, explorer: bool) {
        tray(self.control, if explorer { NIM_ADD } else { NIM_MODIFY });
        self.refresh(true);
    }
    pub unsafe fn tray_menu(&mut self) {
        let target = target::resolve(self.last, &self.data.lock().unwrap().apps);
        let menu = CreatePopupMenu();
        let item = |id, name: &str, tick| {
            AppendMenuW(
                menu,
                if tick { MF_CHECKED } else { MF_STRING },
                id,
                wide(name).as_ptr(),
            );
        };
        let divider = || {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        };
        item(
            1,
            &format!("Open shortcuts\t{}", keys::display(&self.settings.hotkey)),
            false,
        );
        if let Some(t) = target.as_ref() {
            item(
                2,
                &format!("Edit shortcuts for {}", t.name.replace('&', "&&")),
                false,
            );
        }
        divider();
        item(3, "Show the line", self.settings.show_line);
        item(
            4,
            &format!(
                "Mouse buttons\t{}",
                keys::display(&self.settings.mouse.hotkey)
            ),
            self.settings.mouse.enabled,
        );
        item(
            5,
            if self.paused {
                "Resume"
            } else {
                "Pause for an hour"
            },
            false,
        );
        divider();
        item(6, "Settings", false);
        item(7, "Quit", false);
        let mut p = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(self.control);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_WORKAREA,
            p.x,
            p.y,
            0,
            self.control,
            null(),
        );
        PostMessageW(self.control, WM_NULL, 0, 0);
        DestroyMenu(menu);
        match cmd {
            1 => self.open(false, None),
            2 => {
                if let Some(t) = target {
                    let route = if t.id.is_empty() {
                        serde_json::json!({"add":crate::found::custom(&t.path)})
                    } else {
                        serde_json::json!({"id":t.id})
                    };
                    settings::show(&self.handle, route)
                }
            }
            3 => {
                let mut s = self.settings.clone();
                s.show_line = !s.show_line;
                if self.data.lock().unwrap().configure(s).is_ok() {
                    settings::changed(&self.handle)
                }
            }
            4 => self.toggle_mouse(),
            5 => {
                self.paused = !self.paused;
                if self.paused {
                    self.timer(RESUME, 3_600_000)
                } else {
                    self.cancel(RESUME)
                }
                self.refresh(true)
            }
            6 => settings::show(&self.handle, serde_json::json!({})),
            7 => {
                tray(self.control, NIM_DELETE);
                self.handle.exit(0)
            }
            _ => {}
        }
    }
}
