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
pub(crate) mod update;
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

pub(crate) fn window_options(cx: &mut App) -> WindowOptions {
    let mut options = sized_window(1280., 800., cx);
    if cx.platform_info().os == OperatingSystem::Mac {
        options.titlebar = Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(19.))),
        });
    }
    options
}

fn sized_window(width: f32, height: f32, cx: &mut App) -> WindowOptions {
    let size = size(px(width), px(height));
    let bounds = WindowBounds::centered(None, size, cx);
    WindowOptions {
        window_bounds: Some(bounds),
        app_id: (cx.platform_info().os == OperatingSystem::Linux).then(|| "cc.loongw.Gewu".into()),
        focus: true,
        ..WindowOptions::default()
    }
}

/// Open a utility window of `content`, such as Settings, centered at `width` × `height`. It
/// follows the system appearance and holds focus of its own from the start and whenever the
/// focused element goes away: a window without focus has no key context, so Tab would not
/// reach its controls.
pub(crate) fn open_utility_window(
    title: &str,
    width: f32,
    height: f32,
    content: AnyView,
    cx: &mut App,
) -> impl Future<Output = Result<AnyWindowHandle>> + use<> {
    let title = title.to_owned();
    let options = sized_window(width, height, cx);
    let opening = gpui_kit::open_window(options, cx, move |window, cx| {
        window.set_window_title(&title);
        cx.new(|cx| {
            follow_appearance(window, cx);
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            UtilityWindow {
                content,
                focus,
                _restore_focus: restore_focus(window, cx, |this: &UtilityWindow, _| {
                    this.focus.clone()
                }),
            }
        })
    });
    async move { opening.await.map(|(handle, _)| handle) }
}

// Key the window by the content type. GPUI Kit wraps every view in the same Root.
enum Singleton<V> {
    Opening(std::marker::PhantomData<V>),
    Open(AnyWindowHandle),
}
impl<V: 'static> Global for Singleton<V> {}

pub(crate) fn show_singleton_window<V: Render>(
    title: &'static str,
    width: f32,
    height: f32,
    content: impl FnOnce(&mut App) -> Entity<V>,
    cx: &mut App,
    on_error: impl FnOnce(String, &mut App) + 'static,
) {
    match cx.try_global::<Singleton<V>>() {
        Some(Singleton::Opening(_)) => return,
        Some(Singleton::Open(handle)) if cx.windows().contains(handle) => {
            // A command sent by this very window cannot borrow it again.
            // Its presence in the window list is enough to establish identity.
            let _ = (*handle).update(cx, |_, window, _| window.activate_window());
            return;
        }
        _ => {}
    }
    cx.set_global(Singleton::<V>::Opening(std::marker::PhantomData));
    let opening = open_utility_window(title, width, height, content(cx).into(), cx);
    cx.spawn(async move |cx| {
        let result = opening.await;
        cx.update(|cx| match result {
            Ok(handle) => cx.set_global(Singleton::<V>::Open(handle)),
            Err(error) => {
                cx.remove_global::<Singleton<V>>();
                on_error(error.to_string(), cx);
            }
        });
    })
    .detach();
}

struct UtilityWindow {
    content: AnyView,
    focus: FocusHandle,
    _restore_focus: Subscription,
}

/// Returns focus to `fallback` whenever the focused element leaves `window` for good, such as a
/// button that removes itself: a window without focus has no key context, so Tab and its other
/// key bindings would do nothing. Focus given to an element that its view renders later, such as
/// a popover that opens on the next frame, stays where it is.
pub(crate) fn restore_focus<V: 'static>(
    window: &mut Window,
    cx: &mut Context<V>,
    fallback: fn(&V, &App) -> FocusHandle,
) -> Subscription {
    cx.on_focus_lost(window, move |_, window, cx| {
        cx.defer_in(window, move |view, window, cx| {
            if window.focused(cx).is_none() {
                let focus = fallback(view, cx);
                window.focus(&focus, cx);
            }
        });
    })
}

impl Render for UtilityWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .track_focus(&self.focus)
            .child(self.content.clone())
    }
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
