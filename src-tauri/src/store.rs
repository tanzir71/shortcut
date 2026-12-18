use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Entry {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keys: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
}
impl Entry {
    pub fn caption(&self) -> String {
        if let Some(k) = &self.keys {
            crate::keys::display(k)
        } else {
            self.text
                .as_ref()
                .or(self.open.as_ref())
                .cloned()
                .unwrap_or_default()
        }
    }
}
fn enabled() -> bool {
    true
}
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct App {
    pub id: String,
    pub name: String,
    pub exe: Vec<String>,
    #[serde(default)]
    pub aka: Vec<String>,
    #[serde(default)]
    pub window_class: Vec<String>,
    #[serde(default)]
    pub web_title: Vec<String>,
    #[serde(default)]
    pub follows_pointer: bool,
    #[serde(default = "enabled")]
    pub enabled: bool,
    pub shortcuts: Vec<Entry>,
}
pub fn seed() -> Vec<App> {
    #[derive(Deserialize)]
    struct Seed {
        apps: Vec<App>,
    }
    serde_json::from_str::<Seed>(include_str!("../data/seed-shortcuts.json"))
        .expect("embedded shortcuts")
        .apps
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub position: String,
    pub app_name: bool,
    pub click: bool,
    pub wait: u32,
    pub primary: bool,
    pub hide_full: bool,
    pub show_line: bool,
    pub hotkey: String,
    pub theme: String,
    pub onboarded: bool,
    pub mouse: crate::mouse::Options,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            position: "Centre".into(),
            app_name: false,
            click: false,
            wait: 120,
            primary: false,
            hide_full: true,
            show_line: true,
            hotkey: "Ctrl+Alt+/".into(),
            theme: "System".into(),
            onboarded: false,
            mouse: Default::default(),
        }
    }
}
use crate::keys::Keys;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA")).join("Shortcut")
}
fn save(path: &Path, data: &impl Serialize) -> Result<(), String> {
    let temp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
    fs::write(&temp, bytes)
        .and_then(|_| fs::rename(temp, path))
        .map_err(|e| e.to_string())
}
fn read<T: Default>(file: &str, parse: impl FnOnce(&[u8]) -> Option<T>) -> T {
    let path = dir().join(file);
    if let Ok(bytes) = fs::read(&path) {
        if let Some(value) = parse(&bytes) {
            return value;
        }
        let _ = fs::rename(&path, path.with_extension("broken.json"));
    }
    T::default()
}
#[derive(Deserialize, Serialize, Clone)]
struct Profile {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exe: Option<Vec<String>>,
    enabled: bool,
    shortcuts: Vec<Entry>,
}
#[derive(Deserialize, Serialize, Clone)]
pub struct User {
    version: u8,
    apps: BTreeMap<String, Profile>,
}
impl Default for User {
    fn default() -> Self {
        Self {
            version: 1,
            apps: BTreeMap::new(),
        }
    }
}
impl User {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let user: Self = serde_json::from_slice(bytes).ok()?;
        user.merge().ok()?;
        Some(user)
    }
    pub fn opens(&self) -> usize {
        self.apps
            .values()
            .flat_map(|a| &a.shortcuts)
            .filter(|e| e.open.is_some())
            .count()
    }
    fn merge(&self) -> Result<Vec<App>, String> {
        if self.version != 1 {
            return Err("Unsupported file version".into());
        }
        let mut apps = seed();
        for (id, p) in &self.apps {
            for e in &p.shortcuts {
                if e.label.trim().is_empty()
                    || [e.keys.as_ref(), e.text.as_ref(), e.open.as_ref()]
                        .iter()
                        .flatten()
                        .count()
                        != 1
                    || e.keys.as_ref().is_some_and(|k| Keys::parse(k).is_none())
                    || e.text
                        .as_ref()
                        .or(e.open.as_ref())
                        .is_some_and(|t| t.is_empty() || t.contains('\0'))
                {
                    return Err(format!("Invalid shortcut: {}", e.label));
                }
            }
            if let Some(a) = apps.iter_mut().find(|a| &a.id == id) {
                a.enabled = p.enabled;
                a.shortcuts = p.shortcuts.clone()
            } else {
                let name = p
                    .name
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or("Missing app name")?;
                let exe = p
                    .exe
                    .clone()
                    .filter(|v| !v.is_empty())
                    .ok_or("Missing executable")?;
                if id.is_empty()
                    || exe.iter().any(|e| {
                        !e.to_lowercase().ends_with(".exe")
                            || apps
                                .iter()
                                .any(|a| a.exe.iter().any(|f| f.eq_ignore_ascii_case(e)))
                    })
                {
                    return Err(
                        "This app is already in the list or has an invalid executable".into(),
                    );
                }
                apps.push(App {
                    id: id.clone(),
                    name,
                    exe,
                    enabled: p.enabled,
                    shortcuts: p.shortcuts.clone(),
                    ..Default::default()
                })
            }
        }
        Ok(apps)
    }
}
pub struct Store {
    pub apps: Vec<App>,
    pub settings: Settings,
    user: User,
}
impl Store {
    pub fn load() -> Self {
        let _ = fs::create_dir_all(dir());
        let user = read("shortcuts.json", User::parse);
        let settings = read("settings.json", |b| {
            serde_json::from_slice::<Settings>(b)
                .ok()
                .filter(Settings::valid)
        });
        Self {
            apps: user.merge().unwrap_or_else(|_| seed()),
            settings,
            user,
        }
    }
    pub fn get(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn update(&mut self, app: &App, reset: bool) -> Result<(), String> {
        let mut user = self.user.clone();
        let defaults = seed();
        let original = defaults.iter().find(|a| a.id == app.id);
        if reset || original == Some(app) {
            user.apps.remove(&app.id);
        } else {
            user.apps.insert(
                app.id.clone(),
                Profile {
                    name: original.is_none().then(|| app.name.clone()),
                    exe: original.is_none().then(|| app.exe.clone()),
                    enabled: app.enabled,
                    shortcuts: app.shortcuts.clone(),
                },
            );
        }
        self.replace(user)
    }
    pub fn replace(&mut self, user: User) -> Result<(), String> {
        let apps = user.merge()?;
        save(&dir().join("shortcuts.json"), &user)?;
        self.user = user;
        self.apps = apps;
        Ok(())
    }
    pub fn export(&self, path: &Path) -> Result<(), String> {
        save(path, &self.user)
    }
    pub fn configure(&mut self, settings: Settings) -> Result<(), String> {
        if !settings.valid() {
            return Err("Check the keyboard shortcut".into());
        }
        save(&dir().join("settings.json"), &settings)?;
        self.settings = settings;
        Ok(())
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        self.mouse.valid()
            && matches!(self.wait, 0 | 120 | 250 | 500)
            && matches!(self.position.as_str(), "Left" | "Centre" | "Right")
            && Keys::parse(&self.hotkey).is_some_and(|k| k.0.len() == 1)
    }
}
