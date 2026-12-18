use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::*, Shell::*},
};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Monitor {
    pub work: Rect,
    pub scale: f32,
    pub auto_hide: bool,
}
#[derive(Clone, Copy, Default)]
pub struct Bounds {
    pub line: Rect,
    pub panel: Rect,
}
impl Monitor {
    pub fn place(&self, align: &str, pill: bool, height: i32, point: Option<(i32, i32)>) -> Bounds {
        let px = |n: i32| (n as f32 * self.scale).round() as i32;
        let Rect { x, y, w, h } = self.work;
        let bottom = y + h - if self.auto_hide { px(6) } else { 0 };
        let anchor = |width| match align {
            "Left" => x + px(12),
            "Right" => x + w - width - px(12),
            _ => x + (w - width) / 2,
        };
        let (lw, lh) = if pill {
            (px(180), px(26))
        } else {
            (px(112), px(16))
        };
        let line = Rect {
            x: anchor(lw),
            y: bottom - lh,
            w: lw,
            h: lh,
        };
        let pw = px(528);
        let ph = px(height);
        let (mut left, mut base) = (anchor(pw), bottom - px(14));
        if let Some((mx, my)) = point {
            left = if mx + px(12) + pw <= x + w {
                mx + px(12)
            } else {
                mx - px(12) - pw
            };
            base = if my - px(12) - ph >= y {
                my - px(12)
            } else {
                my + px(12) + ph
            };
            left = left.clamp(x, (x + w - pw).max(x));
            base = base.clamp((y + ph).min(bottom - px(14)), bottom - px(14));
        }
        Bounds {
            line,
            panel: Rect {
                x: left - px(24),
                y: base - ph - px(24),
                w: px(576),
                h: px(height + 38),
            },
        }
    }
}
pub unsafe fn monitor(hwnd: HWND, primary: bool, point: Option<(i32, i32)>) -> HMONITOR {
    if let Some((x, y)) = point {
        MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)
    } else if primary {
        MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
    } else {
        MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY)
    }
}
pub unsafe fn facts(h: HMONITOR) -> Monitor {
    let mut info: MONITORINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of_val(&info) as _;
    GetMonitorInfoW(h, &mut info);
    let r = info.rcWork;
    let (mut dx, mut dy) = (96, 96);
    GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let mut bar: APPBARDATA = std::mem::zeroed();
    bar.cbSize = std::mem::size_of_val(&bar) as _;
    Monitor {
        work: Rect {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        },
        scale: dx as f32 / 96.,
        auto_hide: SHAppBarMessage(ABM_GETSTATE, &mut bar) & 1 != 0,
    }
}
#[test]
fn placement() {
    for scale in [1., 1.5] {
        let px = |n: i32| (n as f32 * scale).round() as i32;
        for x in [0, -1920] {
            let mut m = Monitor {
                work: Rect {
                    x,
                    y: 40,
                    w: 1920,
                    h: 1040,
                },
                scale,
                auto_hide: false,
            };
            for align in ["Left", "Centre", "Right"] {
                let b = m.place(align, false, 158, None);
                let anchor = |w| match align {
                    "Left" => x + px(12),
                    "Right" => x + 1920 - w - px(12),
                    _ => x + (1920 - w) / 2,
                };
                assert_eq!(b.line.x, anchor(px(112)));
                assert_eq!(b.line.y, 1080 - px(16));
                assert_eq!(b.panel.x + px(24), anchor(px(528)));
                assert_eq!(b.panel.y + b.panel.h, 1080);
            }
            m.auto_hide = true;
            let b = m.place("Centre", false, 158, None);
            assert_eq!(b.line.y + b.line.h, 1080 - px(6));
            for p in [(x, 40), (x + 1919, 40), (x, 1079), (x + 1919, 1079)] {
                let panel = m.place("Centre", false, 277, Some(p)).panel;
                assert!(panel.x + px(24) >= x && panel.x + panel.w - px(24) <= x + 1920);
                assert!(panel.y + px(24) >= 40 && panel.y + panel.h <= 1080 - px(6));
            }
        }
    }
}
