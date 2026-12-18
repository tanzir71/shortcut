use super::renderer::*;
use crate::{
    store::{App, Store},
    target::Target,
};
use windows::core::Result;
macro_rules! svg {
    ($name:literal) => {
        include_str!(concat!("../../../src/assets/icons/", $name, ".svg"))
    };
}
#[derive(PartialEq, Clone, Copy, Debug, Default)]
pub enum Hit {
    #[default]
    None,
    Tile(usize),
    Tab(bool),
    More,
    Edit,
    Settings,
    Add,
}
#[derive(Default)]
pub struct Panel {
    pub target: Target,
    pub windows: bool,
    pub all: bool,
    pub numbered: bool,
    pub origin: Option<(i32, i32)>,
    pub hover: Hit,
    pub sent: Option<usize>,
    pub hits: Vec<(Shape, Hit)>,
    pub height: i32,
}
impl Panel {
    pub fn id(&self) -> &str {
        if self.windows || self.target.id.is_empty() {
            "windows"
        } else {
            &self.target.id
        }
    }
    pub fn size(&self, app: &App, all: bool) -> i32 {
        let count = app.shortcuts.len().min(24);
        let rows = count.min(6).div_ceil(3) as i32;
        let extra = if all && count > 6 {
            (count - 6).div_ceil(3) as i32 * 52 + 15
        } else {
            0
        };
        let banner = if self.target.elevated {
            42
        } else if self.target.id.is_empty() || count == 0 {
            36
        } else {
            0
        };
        50 + if count > 0 { rows * 52 + 4 } else { 0 } + extra + banner
    }
    pub fn max_height(&self, store: &Store) -> i32 {
        [self.target.id.as_str(), "windows"]
            .iter()
            .filter_map(|id| store.get(id))
            .map(|a| self.size(a, true))
            .max()
            .unwrap_or(158)
    }
    pub fn bounds(&self, app: &App) -> Shape {
        let h = self.size(app, self.all) as f32;
        shape(24., self.height as f32 + 24. - h, 528., h, 20.)
    }
    pub fn hit(&self, x: f32, y: f32) -> Hit {
        self.hits
            .iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|p| p.1)
            .unwrap_or_default()
    }
    pub unsafe fn draw(&mut self, c: &Canvas, app: &App) -> Result<()> {
        self.hits.clear();
        let b = self.bounds(app);
        let x = b.x + 13.;
        let bottom = b.y + b.h;
        let n = app.shortcuts.len().min(24);
        c.fill(b, TRACK, 1.)?;
        c.fill(shape(b.x + 1., b.y + 1., 526., b.h - 2., 19.), BG, 1.)?;
        let name = &self.target.name;
        let admin = self.target.elevated;
        let unknown = self.target.id.is_empty();
        if admin {
            let who = if self.target.id == "windows-terminal" {
                "This terminal".into()
            } else {
                name.clone()
            };
            let _ = c.icon(svg!("shield-alert"), x + 4., b.y + 21., false);
            c.label(&format!("{who} runs as administrator, so Windows blocks clicks from here. Press the keys"),x+27.,b.y+13.,476.,MUTED,false)?;
            c.label("yourself.", x + 27., b.y + 29., 476., MUTED, false)?;
        } else if unknown || n == 0 {
            let msg = if unknown {
                format!("No shortcuts for {name} yet. These are for Windows.")
            } else {
                format!("You removed every {} shortcut.", app.name)
            };
            let action = if unknown {
                format!("Add for {name}")
            } else {
                "Add shortcut".into()
            };
            let y = b.y + 13.;
            let w = c.label(&action, 0., 0., 150., 0, false)? + 20.;
            let btn = shape(x + 504. - w, y, w, 26., 13.);
            let _ = c.icon(svg!("plus"), x + 4., y + 6., false);
            c.label(&msg, x + 26., y + 5., 468. - w, MUTED, false)?;
            c.fill(btn, FG, 1.)?;
            c.label(&action, btn.x + 10., y + 5., w - 18., BG, false)?;
            self.hits.push((btn, Hit::Add))
        }
        let start = bottom - 47. - (n.min(6).div_ceil(3) * 52) as f32 + 6.;
        if self.all && n > 6 {
            c.fill(shape(x, start - 11., 504., 1., 0.), TRACK, 1.)?
        }
        for (i, e) in app
            .shortcuts
            .iter()
            .take(if self.all { 24 } else { 6 })
            .enumerate()
        {
            let y = start
                + if i < 6 {
                    (i / 3 * 52) as f32
                } else {
                    -15. - ((n - 6).div_ceil(3) * 52) as f32 + ((i - 6) / 3 * 52) as f32
                };
            let x = x + (i % 3) as f32 * 170.;
            let r = shape(x, y, 164., 46., 10.);
            let hovered = self.hover == Hit::Tile(i);
            let sent = self.sent == Some(i);
            c.fill(r, if hovered || admin { TRACK } else { RAISED }, 1.)?;
            if admin {
                c.fill(shape(x + 1., y + 1., 162., 44., 9.), BG, 1.)?
            }
            let numbered = self.numbered && i < 6;
            let width = if numbered || sent { 122. } else { 144. };
            c.label(
                &e.label,
                x + 10.,
                y + 7.,
                width,
                if admin { MUTED } else { FG },
                false,
            )?;
            c.label(
                &e.caption(),
                x + 10.,
                y + 25.,
                width,
                if sent {
                    SIGNAL
                } else if hovered && !admin {
                    FG
                } else {
                    MUTED
                },
                true,
            )?;
            if sent {
                let _ = c.icon(svg!("check"), x + 140., y + 16., true);
            } else if numbered {
                c.label(&(i + 1).to_string(), x + 147., y + 16., 12., MUTED, true)?;
            }
            self.hits.push((r, Hit::Tile(i)));
        }
        let y = bottom - 37.;
        let mut left = x;
        for windows in [false, true] {
            if !windows && self.target.id == "windows" {
                continue;
            }
            let label = if windows { "Windows" } else { name };
            let active = windows == self.windows;
            let ink = if active { FG } else { MUTED };
            let w = c.label(label, 0., 0., 195., 0, false)? + 38.;
            let r = shape(left, y, w, 26., 13.);
            if active || self.hover == Hit::Tab(windows) {
                c.fill(r, RAISED, 1.)?
            }
            c.app(
                label,
                if windows { "" } else { &self.target.path },
                left + 8.,
                y + 6.,
                ink,
            )?;
            c.label(label, left + 28., y + 5., w - 36., ink, false)?;
            self.hits.push((r, Hit::Tab(windows)));
            left += w + 2.;
        }
        if n > 6 && !admin {
            let r = shape(x + 382., y, 66., 26., 10.);
            let label = if self.all {
                "Fewer".into()
            } else {
                format!("All {n}")
            };
            c.label(
                &label,
                r.x + 9.,
                y + 5.,
                38.,
                if self.hover == Hit::More { FG } else { MUTED },
                false,
            )?;
            let _ = c.icon(
                if self.all {
                    svg!("chevron-down")
                } else {
                    svg!("chevron-up")
                },
                r.x + 42.,
                y + 6.,
                false,
            );
            self.hits.push((r, Hit::More))
        }
        for (i, hit, svg) in [
            (0., Hit::Edit, svg!("pencil")),
            (28., Hit::Settings, svg!("settings")),
        ] {
            let r = shape(x + 449. + i, y, 26., 26., 10.);
            if hit == self.hover {
                c.fill(r, RAISED, 1.)?
            }
            let _ = c.icon(svg, r.x + 6., y + 6., false);
            self.hits.push((r, hit))
        }
        Ok(())
    }
}
pub unsafe fn line(c: &Canvas, near: bool, pill: Option<&Target>) -> Result<()> {
    if let Some(t) = pill {
        let width = c.label(&t.name, 0., 0., 140., 0, false)? + 38.;
        let x = (180. - width) / 2.;
        c.fill(shape(x, 1., width, 24., 12.), BG, 1.)?;
        c.app(&t.name, &t.path, x + 8., 6., FG)?;
        c.label(&t.name, x + 28., 5., width - 36., FG, false)?;
    } else {
        let (w, h) = if near { (80., 8.) } else { (64., 6.) };
        let (x, y) = ((112. - w) * 0.5, 8. - h * 0.5);
        c.fill(shape(x - 1., y - 1., w + 2., h + 2., h / 2. + 1.), FG, 0.28)?;
        c.fill(shape(x, y, w, h, h / 2.), BG, 1.)?;
    }
    Ok(())
}
