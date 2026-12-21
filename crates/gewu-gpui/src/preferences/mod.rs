//! Application-wide display, export, and update preferences.
use gpui_kit::*;

use crate::theme::Theme;

mod file;
pub(crate) use file::Preferences;
mod window;
pub(crate) use window::open;

const MIN_FONT_SIZE: f32 = 10.;
const MAX_FONT_SIZE: f32 = 20.;
const MIN_STATISTICS_DIGITS: usize = 3;
const MAX_STATISTICS_DIGITS: usize = 15;
const ROW_HEIGHTS: [f32; 3] = [24., 28., 32.];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HighContrast {
    #[default]
    System,
    Off,
    On,
}

impl HighContrast {
    pub fn enabled(self, system: bool) -> bool {
        match self {
            Self::System => system,
            Self::Off => false,
            Self::On => true,
        }
    }
}

impl Global for Preferences {}

struct SettingsPath(std::path::PathBuf);
impl Global for SettingsPath {}

pub(crate) fn init(cx: &mut App) {
    if let Some(path) = crate::platform::storage::settings_path() {
        cx.set_global(file::load_from(&path));
        cx.set_global(SettingsPath(path));
    } else {
        cx.set_global(Preferences::default());
    }
}

impl Preferences {
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    /// Apply one edit to the latest settings. Resolve toggles against the value
    /// shown in the window before entering this callback.
    pub fn update(cx: &mut App, edit: impl FnOnce(&mut Self)) {
        let before = Self::get(cx);
        let after = if let Some(SettingsPath(path)) = cx.try_global::<SettingsPath>() {
            match file::update_at(path, edit) {
                Ok(saved) => saved,
                Err(error) => {
                    cx.show_system_notification(SystemNotification {
                        tag: "preferences".into(),
                        title: "Could not save settings".into(),
                        body: crate::ui::errors::storage_message(&error).into(),
                        actions: Vec::new(),
                    });
                    return;
                }
            }
        } else {
            let mut session = before;
            edit(&mut session);
            session
        };
        if before == after {
            return;
        }
        cx.set_global(after);
        if before.high_contrast != after.high_contrast
            || before.light_theme != after.light_theme
            || before.dark_theme != after.dark_theme
        {
            crate::platform::refresh_theme(cx);
        }
        cx.refresh_windows();
    }
}
