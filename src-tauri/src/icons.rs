use crate::wide;
use std::{
    collections::HashMap,
    mem::{size_of, zeroed},
    ptr::null_mut,
    sync::{Mutex, OnceLock},
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
type Cache = HashMap<String, Option<Vec<u8>>>;
pub fn pixels(path: &str) -> Option<Vec<u8>> {
    if path.is_empty() {
        return None;
    }
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    cache
        .entry(path.to_owned())
        .or_insert_with(|| unsafe { extract(path) })
        .clone()
}
unsafe fn extract(path: &str) -> Option<Vec<u8>> {
    let mut info: SHFILEINFOW = zeroed();
    if SHGetFileInfoW(
        wide(path).as_ptr(),
        0,
        &mut info,
        size_of::<SHFILEINFOW>() as _,
        SHGFI_ICON | SHGFI_LARGEICON,
    ) == 0
    {
        return None;
    }
    let dc = CreateCompatibleDC(null_mut());
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as _,
        biWidth: 32,
        biHeight: -32,
        biPlanes: 1,
        biBitCount: 32,
        ..zeroed()
    };
    let mut bits = null_mut();
    let bm = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let old = SelectObject(dc, bm);
    let result = if !bits.is_null()
        && DrawIconEx(dc, 0, 0, info.hIcon, 32, 32, 0, null_mut(), DI_NORMAL) != 0
    {
        GdiFlush();
        let bytes = std::slice::from_raw_parts(bits.cast::<u8>(), 32 * 32 * 4);
        bytes
            .chunks_exact(4)
            .any(|v| v[3] > 0)
            .then(|| bytes.to_vec())
    } else {
        None
    };
    SelectObject(dc, old);
    DeleteObject(bm);
    DeleteDC(dc);
    DestroyIcon(info.hIcon);
    result
}
