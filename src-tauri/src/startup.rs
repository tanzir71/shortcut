use crate::wide;
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
pub fn value(key: &str, name: &str) -> Option<Vec<u8>> {
    unsafe {
        let mut n = 0;
        let get = |buf, len| {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(key).as_ptr(),
                wide(name).as_ptr(),
                RRF_RT_ANY,
                null_mut(),
                buf,
                len,
            )
        };
        if get(null_mut(), &mut n) != 0 {
            return None;
        }
        let mut bytes = vec![0u8; n as usize];
        (get(bytes.as_mut_ptr().cast(), &mut n) == 0).then_some(bytes)
    }
}
pub fn enabled() -> bool {
    value(RUN, "Shortcut").is_some()
        && !value(APPROVED, "Shortcut").is_some_and(|b| b.iter().rev().take(8).any(|&v| v != 0))
}
fn command() -> Vec<u16> {
    wide(&format!(
        "\"{}\" --autostart",
        std::env::current_exe().unwrap().display()
    ))
}
fn check(code: u32) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(code as i32).to_string())
    }
}
fn write() -> Result<(), String> {
    let cmd = command();
    check(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide("Shortcut").as_ptr(),
            REG_SZ,
            cmd.as_ptr().cast(),
            (cmd.len() * 2) as _,
        )
    })
}
pub fn repair() {
    if let Some(bytes) = value(RUN, "Shortcut") {
        let existing = bytes
            .chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect::<Vec<_>>();
        if existing != command() {
            let _ = write();
        }
    }
}
pub fn set(on: bool) -> Result<(), String> {
    if on {
        write()?
    }
    let e = unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            wide(if on { APPROVED } else { RUN }).as_ptr(),
            wide("Shortcut").as_ptr(),
        )
    };
    if e == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        check(e)
    }
}
