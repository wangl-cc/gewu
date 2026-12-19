//! Native window defaults, system services, and persistent settings and state storage.
//!
//! Interface conventions such as menus, shortcuts and window lifetime follow
//! `cx.platform_info().os`, so tests can exercise each platform's conventions anywhere.
//! Calls into the operating system are compiled only for their platform, and windows use
//! them only when the application entry point selects [`Services::System`].
pub(crate) mod clipboard;
pub(crate) mod dialogs;
#[cfg(target_os = "macos")]
mod macos;
mod recent;
pub(crate) mod storage;
pub(crate) mod window;
#[cfg(windows)]
mod windows;

use gpui_kit::{base::ThemeAppearance, *};
pub(crate) use recent::RecentDocuments;

/// Which services windows use for file dialogs and the clipboard. The application entry
/// point selects the operating system's own: on macOS its open and save panels and its
/// pasteboard, and on Windows the clipboard's change counter. Sessions that tools,
/// examples and tests drive keep GPUI's portable prompts and clipboard, which its test
/// platform can drive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Services {
    System,
    #[default]
    Portable,
}

impl Global for Services {}

impl Services {
    pub(crate) fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }
}

pub(crate) fn init_system(cx: &mut App) {
    cx.set_global(Services::System);
    #[cfg(target_os = "macos")]
    observe_display_options(cx);
}

/// Register on the window so appearance continues to update when only an auxiliary window is open.
pub(crate) fn follow_appearance<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    apply_appearance(window, cx);
    window
        .observe_window_appearance(|w, cx| apply_appearance(w, cx))
        .detach();
    // Windows can switch contrast schemes without changing light/dark appearance.
    // Re-read the system setting on return from Settings, including in utility windows.
    if cx.platform_info().os == OperatingSystem::Windows {
        cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                apply_appearance(window, cx);
            }
        })
        .detach();
    }
}

fn apply_appearance(window: &Window, cx: &mut App) {
    let appearance = match window.appearance() {
        WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeAppearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeAppearance::Dark,
    };
    install_theme(appearance, cx);
}

pub(crate) fn refresh_theme(cx: &mut App) {
    install_theme(base::Theme::global(cx).appearance, cx);
}

pub(crate) fn install_theme(appearance: ThemeAppearance, cx: &mut App) {
    use crate::{
        preferences::Preferences,
        theme::{Theme, VisualCues},
    };
    let (system_contrast, differentiate) = match Services::get(cx) {
        Services::Portable => (false, false),
        #[cfg(target_os = "macos")]
        Services::System => macos::accessibility_display_options(),
        #[cfg(windows)]
        Services::System => (windows::high_contrast(), false),
        #[cfg(not(any(target_os = "macos", windows)))]
        Services::System => (false, false),
    };
    let prefs = Preferences::get(cx);
    let contrast = prefs.high_contrast.enabled(system_contrast);
    let cues = VisualCues::for_enhancement(contrast || differentiate);
    if cx.try_global::<VisualCues>() != Some(&cues) {
        cx.set_global(cues);
        cx.refresh_windows();
    }
    let theme = if contrast {
        Theme::high_contrast_for(appearance)
    } else {
        match appearance {
            ThemeAppearance::Light => prefs.light_theme,
            ThemeAppearance::Dark => prefs.dark_theme,
        }
    };
    theme.install(cx);
}

#[cfg(target_os = "macos")]
fn observe_display_options(cx: &mut App) {
    struct DisplayUpdates {
        _observation: macos::DisplayObservation,
        _updates: Task<()>,
    }
    impl Global for DisplayUpdates {}
    // Each wake reads the latest system settings, so a pending wake covers further notifications.
    let (send, recv) = async_channel::bounded(1);
    let observation = macos::DisplayObservation::new(move || {
        let _ = send.try_send(());
    });
    let updates = cx.spawn(async move |cx| {
        while recv.recv().await.is_ok() {
            cx.update(refresh_theme);
        }
    });
    cx.set_global(DisplayUpdates {
        _observation: observation,
        _updates: updates,
    });
}
