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
        }
    }
}
pub struct Store {
    pub apps: Vec<App>,
    pub settings: Settings,
}
impl Store {
    pub fn load() -> Self {
        Self {
            apps: seed(),
            settings: Settings::default(),
        }
    }
    pub fn get(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id)
    }
}
