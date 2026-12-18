use crate::{
    icons,
    store::{self, App},
    target, wide,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{collections::HashMap, path::Path, ptr::null_mut, sync::OnceLock};
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        System::Com::*,
        UI::Shell::{IShellLinkW, ShellLink},
    },
};
use windows_sys::Win32::{
    Foundation::*, System::Diagnostics::ToolHelp::*, UI::WindowsAndMessaging::*,
};
type Found = HashMap<String, String>;
fn string(v: &[u16]) -> String {
    String::from_utf16_lossy(&v[..v.iter().position(|&u| u == 0).unwrap_or(v.len())])
}
pub fn discover() -> &'static Found {
    static CACHE: OnceLock<Found> = OnceLock::new();
    CACHE.get_or_init(|| unsafe {
        let mut found = Found::new();
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot != INVALID_HANDLE_VALUE {
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of_val(&e) as _;
            let mut next = Process32FirstW(snapshot, &mut e);
            while next != 0 {
                let file = string(&e.szExeFile).to_lowercase();
                found
                    .entry(file)
                    .or_insert_with(|| target::process(e.th32ProcessID).0);
                next = Process32NextW(snapshot, &mut e);
            }
            CloseHandle(snapshot);
        }
        let local = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
        if let Ok(items) = std::fs::read_dir(Path::new(&local).join(r"Microsoft\WindowsApps")) {
            for e in items.flatten() {
                found
                    .entry(e.file_name().to_string_lossy().to_lowercase())
                    .or_default();
            }
        }
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let seed = store::seed();
        for root in ["APPDATA", "ProgramData"] {
            if let Some(root) = std::env::var_os(root) {
                links(
                    &Path::new(&root).join(r"Microsoft\Windows\Start Menu"),
                    &seed,
                    &mut found,
                )
            }
        }
        if init {
            CoUninitialize()
        }
        found
    })
}
unsafe fn links(root: &Path, seed: &[App], found: &mut Found) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for file in entries.flatten() {
        let p = file.path();
        if file.file_type().is_ok_and(|t| t.is_dir()) {
            links(&p, seed, found);
            continue;
        }
        if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            continue;
        }
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
        else {
            continue;
        };
        let Ok(file) = link.cast::<IPersistFile>() else {
            continue;
        };
        if file
            .Load(PCWSTR(wide(&p.to_string_lossy()).as_ptr()), STGM_READ)
            .is_err()
        {
            continue;
        }
        let mut buf = [0u16; 4096];
        let mut args = [0u16; 4096];
        let _ = link.GetPath(&mut buf, null_mut(), 4);
        let _ = link.GetArguments(&mut args);
        let path = string(&buf);
        let args = string(&args).to_lowercase();
        let name = target::exe(&path);
        if !name.is_empty() {
            found.entry(name).or_insert(path);
        }
        for exe in seed.iter().flat_map(|a| &a.exe) {
            if args.contains(exe) {
                found
                    .entry(exe.clone())
                    .or_insert_with(|| p.to_string_lossy().into_owned());
            }
        }
    }
}
pub fn icon(path: &str) -> Option<String> {
    icons::pixels(path).map(|v| STANDARD.encode(v))
}
pub fn custom(path: &str) -> App {
    let file = target::exe(path);
    App {
        id: format!("custom-{}", file.trim_end_matches(".exe")),
        name: target::description(path),
        exe: vec![file],
        enabled: true,
        ..Default::default()
    }
}
pub fn visible(apps: &[App]) -> Vec<App> {
    unsafe extern "system" fn visit(h: HWND, data: LPARAM) -> BOOL {
        let (apps, list) = &mut *(data as *mut (&[App], Vec<App>));
        if GetWindowTextLengthW(h) > 0
            && GetWindow(h, GW_OWNER).is_null()
            && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
        {
            if let Some(t) = target::inspect(h, apps) {
                let file = target::exe(&t.path);
                if !file.is_empty()
                    && t.id.is_empty()
                    && !apps
                        .iter()
                        .chain(list.iter())
                        .any(|a| a.exe.contains(&file))
                {
                    list.push(custom(&t.path))
                }
            }
        }
        1
    }
    let mut pair = (apps, Vec::<App>::new());
    unsafe {
        EnumWindows(Some(visit), (&mut pair as *mut (&[App], Vec<App>)) as _);
    }
    pair.1
}
