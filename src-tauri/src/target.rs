use crate::{store::App, wide};
use std::{path::Path, ptr::null_mut, thread::sleep, time::Duration};
use windows_sys::Win32::{
    Foundation::*, Graphics::Dwm::*, Security::*, Storage::FileSystem::*, System::Threading::*,
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Default, Debug)]
pub struct Target {
    pub hwnd: isize,
    pub pid: u32,
    pub thread: u32,
    pub path: String,
    pub name: String,
    pub id: String,
    pub elevated: bool,
    pub follows: bool,
}
impl Target {
    pub fn valid(&self) -> bool {
        unsafe {
            let mut pid = 0;
            let h = self.hwnd as HWND;
            !h.is_null()
                && GetWindowThreadProcessId(h, &mut pid) == self.thread
                && pid == self.pid
                && pid != 0
                && IsWindowVisible(h) != 0
                && !cloaked(h)
        }
    }
    pub fn foreground(&self) -> bool {
        self.valid() && unsafe { GetForegroundWindow() as isize == self.hwnd }
    }
}
pub fn exe(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
fn matching<'a>(apps: &'a [App], file: &str, class: &str, title: &str) -> Option<&'a App> {
    let file = file.to_lowercase();
    if matches!(class, "Progman" | "WorkerW") {
        return apps.iter().find(|a| a.id == "windows");
    }
    if matches!(
        file.as_str(),
        "chrome.exe" | "msedge.exe" | "brave.exe" | "firefox.exe"
    ) {
        let mut rest = title;
        while let Some(i) = [" - ", " – ", " — ", " | "]
            .iter()
            .filter_map(|sep| rest.find(sep).map(|n| (n, sep.len())))
            .min()
        {
            rest = &rest[i.0 + i.1..];
            if let Some(app) = apps.iter().find(|a| {
                a.web_title.iter().any(|t| {
                    rest == t
                        || rest.strip_prefix(t.as_str()).is_some_and(|r| {
                            [" - ", " – ", " — ", " | "]
                                .iter()
                                .any(|s| r.starts_with(s))
                        })
                })
            }) {
                return Some(app);
            }
        }
    }
    apps.iter().find(|a| {
        a.exe.iter().any(|e| e.eq_ignore_ascii_case(&file))
            && (file != "explorer.exe" || a.window_class.iter().any(|c| c == class))
    })
}
pub unsafe fn class(h: HWND) -> String {
    let mut c = [0; 256];
    let n = GetClassNameW(h, c.as_mut_ptr(), 256);
    String::from_utf16_lossy(&c[..n as usize])
}
pub unsafe fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, (&mut v as *mut u32).cast(), 4);
    v != 0
}
pub unsafe fn real(h: HWND) -> bool {
    let mut pid = 0;
    !h.is_null()
        && GetWindowThreadProcessId(h, &mut pid) != 0
        && pid != GetCurrentProcessId()
        && IsWindowVisible(h) != 0
        && !cloaked(h)
        && !matches!(
            class(h).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
}
pub unsafe fn process(pid: u32) -> (String, bool) {
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if handle.is_null() {
        return (String::new(), true);
    }
    let mut path = vec![0u16; 32768];
    let mut size = path.len() as u32;
    let got = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut size);
    let mut token = null_mut();
    let mut elevated = true;
    if OpenProcessToken(handle, TOKEN_QUERY, &mut token) != 0 {
        let mut info: TOKEN_ELEVATION = std::mem::zeroed();
        let mut n = 0;
        if GetTokenInformation(
            token,
            TokenElevation,
            (&mut info as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of_val(&info) as _,
            &mut n,
        ) != 0
        {
            elevated = info.TokenIsElevated != 0
        }
        CloseHandle(token);
    }
    CloseHandle(handle);
    (
        if got != 0 {
            String::from_utf16_lossy(&path[..size as usize])
        } else {
            String::new()
        },
        elevated,
    )
}
pub fn description(path: &str) -> String {
    unsafe {
        let p = wide(path);
        let n = GetFileVersionInfoSizeW(p.as_ptr(), null_mut());
        if n > 0 {
            let mut bytes = vec![0u8; n as usize];
            let buf = bytes.as_mut_ptr().cast();
            let mut ptr = null_mut();
            let mut len = 0;
            if GetFileVersionInfoW(p.as_ptr(), 0, n, buf) != 0
                && VerQueryValueW(
                    buf,
                    wide(r"\VarFileInfo\Translation").as_ptr(),
                    &mut ptr,
                    &mut len,
                ) != 0
                && len >= 4
            {
                let lang = ptr.cast::<u16>();
                let key = wide(&format!(
                    r"\StringFileInfo\{:04x}{:04x}\FileDescription",
                    *lang,
                    *lang.add(1)
                ));
                if VerQueryValueW(buf, key.as_ptr(), &mut ptr, &mut len) != 0 && len > 1 {
                    return String::from_utf16_lossy(std::slice::from_raw_parts(
                        ptr.cast(),
                        len as usize - 1,
                    ));
                }
            }
        }
    }
    Path::new(path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
unsafe extern "system" fn child(h: HWND, data: LPARAM) -> BOOL {
    let pair = &mut *(data as *mut (u32, u32));
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid != 0 && pid != pair.0 {
        pair.1 = pid;
        0
    } else {
        1
    }
}
pub unsafe fn inspect(h: HWND, apps: &[App]) -> Option<Target> {
    if !real(h) {
        return None;
    }
    let mut pid = 0;
    let thread = GetWindowThreadProcessId(h, &mut pid);
    let (mut path, mut elevated) = process(pid);
    if exe(&path) == "applicationframehost.exe" {
        let mut pair = (pid, 0u32);
        for _ in 0..10 {
            EnumChildWindows(h, Some(child), (&mut pair as *mut (u32, u32)) as _);
            if pair.1 != 0 {
                break;
            }
            sleep(Duration::from_millis(5))
        }
        if pair.1 != 0 {
            let child = process(pair.1);
            path = child.0;
            elevated |= child.1
        }
    }
    let file = exe(&path);
    let mut title = String::new();
    if matches!(
        file.as_str(),
        "chrome.exe" | "msedge.exe" | "brave.exe" | "firefox.exe"
    ) {
        let mut s = vec![0; GetWindowTextLengthW(h) as usize + 1];
        let n = GetWindowTextW(h, s.as_mut_ptr(), s.len() as i32);
        title = String::from_utf16_lossy(&s[..n as usize]);
    }
    let app = matching(apps, &file, &class(h), &title);
    let name = app.map(|a| a.name.clone()).unwrap_or_else(|| {
        if path.is_empty() {
            "App".into()
        } else {
            description(&path)
        }
    });
    let t = Target {
        hwnd: h as _,
        pid,
        thread,
        path,
        name,
        id: app.map(|a| a.id.clone()).unwrap_or_default(),
        elevated,
        follows: app.is_some_and(|a| a.follows_pointer),
    };
    t.valid().then_some(t)
}
pub fn resolve(last: (isize, u32), apps: &[App]) -> Option<Target> {
    unsafe {
        let before = GetForegroundWindow();
        let h = if real(before) {
            before
        } else {
            let mut pid = 0;
            GetWindowThreadProcessId(last.0 as _, &mut pid);
            if pid != last.1 {
                return None;
            }
            last.0 as HWND
        };
        let target = inspect(h, apps)?;
        (GetForegroundWindow() == before).then_some(target)
    }
}
#[test]
fn app_matching() {
    let apps = crate::store::seed();
    let id = |file: &str, class: &str, title: &str| {
        matching(&apps, file, class, title).map(|a| a.id.as_str())
    };
    assert_eq!(id("FiGma.EXE", "", ""), Some("figma"));
    assert_eq!(id("explorer.exe", "", ""), None);
    assert_eq!(id("explorer.exe", "CabinetWClass", ""), Some("explorer"));
    assert_eq!(
        id("chrome.exe", "", "Checkout – Figma - Google Chrome"),
        Some("figma")
    );
    assert_eq!(
        id("chrome.exe", "", "Figma - Google Search - Google Chrome"),
        Some("chrome")
    );
}
