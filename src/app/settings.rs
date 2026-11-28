use super::App;
use crate::{catalog::Language, config::write_json};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Language,
    Theme,
    Mouse,
    ReducedMotion,
    CollapseOnStartup,
    PackageBadges,
}

impl Setting {
    pub const ALL: [Self; 6] = [
        Self::Language,
        Self::Theme,
        Self::Mouse,
        Self::ReducedMotion,
        Self::CollapseOnStartup,
        Self::PackageBadges,
    ];
}

impl App {
    pub fn move_setting(&mut self, delta: isize) {
        let count = Setting::ALL.len() as isize;
        self.settings_cursor = (self.settings_cursor as isize + delta).rem_euclid(count) as usize;
        self.notice = None;
    }

    pub fn focused_setting(&self) -> Setting {
        Setting::ALL[self.settings_cursor]
    }

    pub fn monochrome(&self) -> bool {
        self.options.no_color || self.preferences.monochrome
    }

    pub fn mouse_enabled(&self) -> bool {
        !self.options.no_mouse && self.preferences.mouse
    }

    pub fn reduced_motion(&self) -> bool {
        self.preferences.reduced_motion
    }

    pub fn collapse_on_startup(&self) -> bool {
        self.preferences.collapse_on_startup
    }

    pub fn package_badges(&self) -> bool {
        self.preferences.package_badges
    }

    pub fn setting_overridden(&self, setting: Setting) -> bool {
        match setting {
            Setting::Theme => self.options.no_color,
            Setting::Mouse => self.options.no_mouse,
            _ => false,
        }
    }

    pub(super) fn focus_setting(&mut self, setting: Setting) {
        self.settings_cursor = Setting::ALL
            .iter()
            .position(|item| *item == setting)
            .unwrap();
    }

    pub(super) fn change_setting(&mut self, setting: Setting) {
        self.focus_setting(setting);
        if self.setting_overridden(setting) {
            self.notice = Some(self.t("SettingsOverrideShort").to_owned());
            return;
        }
        match setting {
            Setting::Language => {
                self.language = match self.language {
                    Language::En => Language::Es,
                    Language::Es => Language::En,
                };
                self.preferences.language = self.language;
                self.reconcile_tool();
            }
            Setting::Theme => self.preferences.monochrome = !self.preferences.monochrome,
            Setting::Mouse => self.preferences.mouse = !self.preferences.mouse,
            Setting::ReducedMotion => {
                self.preferences.reduced_motion = !self.preferences.reduced_motion
            }
            Setting::CollapseOnStartup => {
                self.preferences.collapse_on_startup = !self.preferences.collapse_on_startup;
                if self.collapse_on_startup() {
                    self.collapsed = self.catalog.collapsed_branches();
                    // Keep the current category reachable without changing the active filter.
                    let parent = self
                        .category
                        .and_then(|node| self.catalog.categories[node].parent);
                    if let Some(parent) = parent {
                        for index in self.catalog.ancestors(parent) {
                            self.collapsed.remove(&index);
                        }
                    }
                } else {
                    self.collapsed.clear();
                }
                self.category_offset = 0;
            }
            Setting::PackageBadges => {
                self.preferences.package_badges = !self.preferences.package_badges
            }
        }
        self.notice = Some(
            match save_config(&self.directory, "preferences.json", &self.preferences) {
                Ok(()) => self.t("SettingsSaved").to_owned(),
                Err(error) => format!("{} {error}", self.t("SettingsSaveFailed")),
            },
        );
    }
}

fn config_folders(data: &Path) -> impl Iterator<Item = PathBuf> {
    let config = data.parent().unwrap_or(data).join("config");
    let user = (!config.join("portable").is_file())
        .then(|| std::env::var_os("LOCALAPPDATA"))
        .flatten()
        .map(|root| PathBuf::from(root).join("PenGrab"));
    std::iter::once(config).chain(user)
}

pub(super) fn save_config(data: &Path, name: &str, value: &impl Serialize) -> io::Result<()> {
    let mut result = Ok(());
    for folder in config_folders(data) {
        result = fs::create_dir_all(&folder).and_then(|()| write_json(&folder.join(name), value));
        if result.is_ok() {
            break;
        }
    }
    result
}

#[derive(Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub(super) struct Preferences {
    pub(super) language: Language,
    pub(super) monochrome: bool,
    pub(super) mouse: bool,
    pub(super) reduced_motion: bool,
    pub(super) collapse_on_startup: bool,
    pub(super) package_badges: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::En,
            monochrome: false,
            mouse: true,
            reduced_motion: false,
            collapse_on_startup: false,
            package_badges: true,
        }
    }
}

impl Preferences {
    pub(super) fn load(data: &Path) -> Self {
        let mut files: Vec<_> = config_folders(data)
            .map(|folder| folder.join("preferences.json"))
            .filter_map(|path| {
                let modified = fs::metadata(&path).ok()?.modified().ok()?;
                Some((modified, path))
            })
            .collect();
        files.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        files
            .into_iter()
            .find_map(|(_, path)| {
                let raw = fs::read_to_string(path).ok()?;
                serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()
            })
            .unwrap_or_default()
    }
}
