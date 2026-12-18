use std::fmt;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const TAG: usize = 0x53484f5254435554;
#[derive(Clone)]
pub struct Step {
    pub modifiers: u32,
    key: String,
}
pub struct Keys(pub Vec<Step>);
const MODS: [(&str, u32, u16); 4] = [
    ("Win", MOD_WIN, VK_LWIN),
    ("Ctrl", MOD_CONTROL, VK_CONTROL),
    ("Alt", MOD_ALT, VK_MENU),
    ("Shift", MOD_SHIFT, VK_SHIFT),
];
const NAMED: &[(&str, u16)] = &[
    ("Enter", VK_RETURN),
    ("Esc", VK_ESCAPE),
    ("Tab", VK_TAB),
    ("Space", VK_SPACE),
    ("Backspace", VK_BACK),
    ("Delete", VK_DELETE),
    ("Insert", VK_INSERT),
    ("Home", VK_HOME),
    ("End", VK_END),
    ("PageUp", VK_PRIOR),
    ("PageDown", VK_NEXT),
    ("Up", VK_UP),
    ("Down", VK_DOWN),
    ("Left", VK_LEFT),
    ("Right", VK_RIGHT),
];
const PUNCT: &str = ",./;'[]\\-=`";

fn fixed(s: &str) -> Option<u16> {
    if s.len() == 1 && (s.as_bytes()[0].is_ascii_uppercase() || s.as_bytes()[0].is_ascii_digit()) {
        return Some(s.as_bytes()[0] as u16);
    }
    if let Some(f) = s
        .strip_prefix('F')
        .and_then(|n| n.parse::<u16>().ok())
        .filter(|n| (1..=24).contains(n) && s == format!("F{n}"))
    {
        return Some(VK_F1 + f - 1);
    }
    NAMED.iter().find(|v| v.0 == s).map(|v| v.1)
}
impl Keys {
    pub fn parse(s: &str) -> Option<Self> {
        let mut steps = vec![];
        for part in s.split(' ') {
            let mut tokens = part.split('+');
            let key = tokens.next_back()?;
            if fixed(key).is_none() && !(key.len() == 1 && PUNCT.contains(key)) {
                return None;
            }
            let mut modifiers = 0;
            for m in tokens {
                let bit = MODS.iter().find(|v| v.0 == m)?.1;
                if modifiers & bit != 0 {
                    return None;
                }
                modifiers |= bit;
            }
            if key == "Delete" && modifiers & (MOD_CONTROL | MOD_ALT) == MOD_CONTROL | MOD_ALT {
                return None;
            }
            steps.push(Step {
                modifiers,
                key: key.into(),
            })
        }
        Some(Self(steps))
    }
}
impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, step) in self.0.iter().enumerate() {
            if i > 0 {
                write!(f, " ")?;
            }
            for (name, bit, _) in MODS {
                if step.modifiers & bit != 0 {
                    write!(f, "{name}+")?;
                }
            }
            write!(f, "{}", step.key)?;
        }
        Ok(())
    }
}
pub fn display(s: &str) -> String {
    s.replace(' ', ", ").replace('+', " ")
}
impl Step {
    pub fn vk(&self, thread: u32) -> Option<u16> {
        fixed(&self.key).or_else(|| {
            let v =
                unsafe { VkKeyScanExW(self.key.as_bytes()[0] as u16, GetKeyboardLayout(thread)) };
            (v != -1).then_some(v as u16 & 255)
        })
    }
    pub fn lock(&self) -> bool {
        self.modifiers == MOD_WIN && self.key == "L"
    }
    pub fn events(&self, thread: u32) -> Option<Vec<INPUT>> {
        let mut keys: Vec<_> = MODS
            .iter()
            .filter(|m| m.1 & self.modifiers != 0)
            .map(|m| m.2)
            .collect();
        keys.push(self.vk(thread)?);
        Some(press(&keys))
    }
}
pub fn press(keys: &[u16]) -> Vec<INPUT> {
    let mut result = Vec::with_capacity(keys.len() * 2);
    for &vk in keys {
        let ext = matches!(
            vk,
            VK_INSERT
                | VK_DELETE
                | VK_HOME
                | VK_END
                | VK_PRIOR
                | VK_NEXT
                | VK_LEFT
                | VK_RIGHT
                | VK_UP
                | VK_DOWN
                | VK_LWIN
                | VK_RWIN
                | VK_VOLUME_MUTE..=VK_MEDIA_PLAY_PAUSE
        );
        result.push(input(
            vk,
            unsafe { MapVirtualKeyW(vk as _, MAPVK_VK_TO_VSC) } as _,
            if ext { KEYEVENTF_EXTENDEDKEY } else { 0 },
        ));
    }
    for i in (0..keys.len()).rev() {
        let mut up = result[i];
        unsafe { up.Anonymous.ki.dwFlags |= KEYEVENTF_KEYUP }
        result.push(up)
    }
    result
}
pub fn input(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: TAG,
            },
        },
    }
}
#[test]
fn seed_round_trips() {
    for app in crate::store::seed() {
        for entry in app.shortcuts {
            let s = entry.keys.unwrap();
            assert_eq!(
                Keys::parse(&s).unwrap_or_else(|| panic!("{s}")).to_string(),
                s
            )
        }
    }
}
