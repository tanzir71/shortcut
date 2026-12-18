use super::*;
use crate::{mouse, store::Entry};
use renderer::{BG, FG, RAISED};
use tauri::Emitter;
pub const NOTICE: usize = 8;

impl State {
    pub unsafe fn toggle_mouse(&mut self) {
        let mut s = self.settings.clone();
        s.mouse.enabled = !s.mouse.enabled;
        if self.data.lock().unwrap().configure(s).is_ok() {
            self.notice = true;
            self.timer(NOTICE, 3000);
            crate::settings::changed(&self.handle);
        }
    }
    pub unsafe fn draw_notice(&self) {
        let scale = self.monitor.scale;
        let mut b = self
            .monitor
            .place(&self.settings.position, true, 0, None)
            .line;
        let w = if self.settings.mouse.enabled {
            160.
        } else {
            204.
        };
        let desired = (w * scale).round() as i32;
        b.x += match self.settings.position.as_str() {
            "Left" => 0,
            "Right" => b.w - desired,
            _ => (b.w - desired) / 2,
        };
        b.w = desired;
        position(self.line, b);
        let _ = self.bar.paint(w, 26., scale, |c| {
            c.fill(shape(0., 1., w, 24., 12.), BG, 1.)?;
            if self.settings.mouse.enabled {
                c.label("Mouse buttons resumed", 9., 5., 144., FG, false)?;
            } else {
                c.label("Mouse buttons paused", 8., 5., 132., FG, false)?;
                c.fill(shape(142., 5., 57., 16., 8.), RAISED, 1.)?;
                c.label("Resume", 148., 5., 50., FG, false)?;
            }
            Ok(())
        });
        let s = shape(0., 0., w, 26., 0.);
        let _ = self.bar.reveal(s, s, scale, 0., None);
        ShowWindow(self.line, SW_SHOWNOACTIVATE);
    }
    pub unsafe fn mapped(&mut self) {
        let Some(event) = mouse::next() else { return };
        let Some(target) = event.target else {
            let _ = self.handle.emit("mouse-row", event.button);
            return;
        };
        if !target.foreground() || self.paused || !self.settings.mouse.enabled {
            return;
        }
        let action = event.action.as_str();
        if action == mouse::SHOW {
            if self.opened {
                self.close(false)
            }
            self.open(false, Some(event.point));
            return;
        }
        let media = match action {
            "Volume up" => Some(VK_VOLUME_UP),
            "Volume down" => Some(VK_VOLUME_DOWN),
            "Play or pause" => Some(VK_MEDIA_PLAY_PAUSE),
            _ => None,
        };
        let entry = Entry {
            keys: media.is_none().then_some(event.action),
            ..Default::default()
        };
        let _ = self.tx.send(send::Request {
            target,
            entry,
            origin: Some(event.point),
            reply: 0,
            ticket: 0,
            media,
        });
    }
}
