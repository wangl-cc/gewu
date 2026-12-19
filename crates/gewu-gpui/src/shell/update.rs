//! The update feature: its menu and actions, periodic checks, and the window that reports a
//! check or installation. The updater library owns authentication and replacement.
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gewu_build_info::BuildInfo;
use gewu_update::{
    AvailableUpdate, Error, InstallOutcome, Update, Updater as Client, VerifiedUpdate,
};
use gpui_kit::{
    base::{Link, TestSupportExt, Theme, ThemeAppearance},
    component::{Sizable, progress::Progress},
    prelude::FluentBuilder,
    *,
};

use crate::{
    platform::{self, storage},
    preferences::Preferences,
    theme::{GewuPalette, tabular_digits},
    ui::{assets, button, container, errors, style::RoleStyles, text_button},
};

gpui_kit::actions!(gewu, [
    CheckForUpdates,
    ToggleUpdateChecks,
    ToggleUpdateDownloads
]);

const CHECK_INTERVAL: f64 = 24. * 60. * 60.;
const RETRY_INTERVAL: f64 = 60. * 60.;

struct UpdateService(Entity<Updater>);
impl Global for UpdateService {}

enum Status {
    Idle,
    Checking,
    Current,
    Available(Box<AvailableUpdate>),
    Downloading(u8),
    Installing,
    Installed(InstallOutcome),
    Failed(Error),
}

struct Updater {
    client: Client,
    history: CheckHistory,
    // The cache survives checking for a newer offer and downloading its replacement.
    saved: Option<Arc<VerifiedUpdate>>,
    status: Status,
    interactive: bool,
    task: Option<Task<()>>,
    timer: Option<Task<()>>,
}

pub(super) fn init(cx: &mut App) {
    let Some(client) = storage::update_cache_dir().and_then(Client::current) else {
        return;
    };
    let updater = cx.new(|_| Updater {
        client,
        history: CheckHistory::new(storage::state_path()),
        saved: None,
        status: Status::Idle,
        interactive: false,
        task: None,
        timer: None,
    });
    cx.set_global(UpdateService(updater.clone()));
    cx.on_action(|_: &CheckForUpdates, cx| {
        let updater = cx.global::<UpdateService>().0.clone();
        updater.update(cx, |this, cx| {
            cx.defer(Updater::show_window);
            this.interactive = true;
            if this.saved.is_none() {
                this.check(cx);
            } else if matches!(this.status, Status::Available(_) | Status::Current) {
                this.status = Status::Idle;
                cx.notify();
            }
        });
    });
    cx.on_action(|_: &ToggleUpdateChecks, cx| {
        let enabled = !Preferences::get(cx).automatic_update_checks;
        Preferences::update(cx, |p| p.automatic_update_checks = enabled);
        let updater = cx.global::<UpdateService>().0.clone();
        updater.update(cx, |this, cx| this.schedule(cx));
    });
    cx.on_action(|_: &ToggleUpdateDownloads, cx| {
        let enabled = !Preferences::get(cx).automatic_update_download;
        Preferences::update(cx, |p| p.automatic_update_download = enabled);
    });
    updater.update(cx, |this, cx| this.restore(cx));
}

fn next_check_after(now: f64, last: f64, interval: f64) -> Duration {
    // A future timestamp from a clock adjustment must not postpone checks indefinitely.
    let elapsed = (now - last).max(0.);
    Duration::from_secs_f64((interval - elapsed).clamp(0., interval))
}

pub(super) fn menu(cx: &App) -> Menu {
    let available = cx.has_global::<UpdateService>();
    let prefs = Preferences::get(cx);
    let enabled = available && prefs.automatic_update_checks;
    Menu::new("Updates").disabled(!available).items([
        MenuItem::action("Check for Updates…", CheckForUpdates),
        MenuItem::separator(),
        MenuItem::action("Automatically Check for Updates", ToggleUpdateChecks).checked(enabled),
        MenuItem::action("Automatically Download Updates", ToggleUpdateDownloads)
            .disabled(!enabled)
            .checked(enabled && prefs.automatic_update_download),
    ])
}

impl Updater {
    /// Only a visible, settled offer may be installed.
    fn ready(&self) -> Option<&Arc<VerifiedUpdate>> {
        match self.status {
            Status::Idle | Status::Failed(_) => self.saved.as_ref(),
            _ => None,
        }
    }

    fn restore(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let cached = blocking::unblock(move || client.cached()).await;
            let _ = this.update(cx, |this, cx| {
                this.task = None;
                if let Some(update) = cached {
                    this.saved = Some(Arc::new(update));
                } else if this.interactive {
                    this.check(cx);
                    return;
                } else {
                    this.status = Status::Idle;
                }
                this.schedule(cx);
                cx.notify();
            });
        }));
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        if !Preferences::get(cx).automatic_update_checks
            || self.task.is_some()
            || matches!(self.status, Status::Installed(_))
        {
            return;
        }
        let interval = match &self.status {
            Status::Failed(error) if error.is_transient() => RETRY_INTERVAL,
            _ => CHECK_INTERVAL,
        };
        let delay = self.history.delay(clock(), interval);
        let timer = cx.background_executor().timer(delay);
        self.timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                if Preferences::get(cx).automatic_update_checks {
                    this.interactive = false;
                    this.check(cx);
                }
            });
        }));
    }

    fn show_window(cx: &mut App) {
        platform::window::Dialog.show_singleton(
            "Gewu Updates",
            440.,
            148.,
            |cx| cx.global::<UpdateService>().0.clone(),
            cx,
            |error, cx| {
                cx.show_system_notification(SystemNotification {
                    tag: "gewu-update".into(),
                    title: "Gewu Updates".into(),
                    body: error.into(),
                    actions: Vec::new(),
                })
            },
        );
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        if self.task.is_some() || matches!(self.status, Status::Installed(_)) {
            return;
        }
        self.status = Status::Checking;
        self.timer = None;
        if let Err(error) = self.history.record(clock()) {
            cx.show_system_notification(SystemNotification {
                tag: "gewu-update-history".into(),
                title: "Could not save update check time".into(),
                body: crate::ui::errors::storage_message(&error).into(),
                actions: Vec::new(),
            });
        }
        let client = self.client.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = blocking::unblock(move || client.check()).await;
            let _ = this.update(cx, |this, cx| {
                this.task = None;
                let prefs = Preferences::get(cx);
                let show = this.interactive || prefs.automatic_update_checks;
                match result {
                    Ok(None) => this.status = Status::Current,
                    Ok(Some(Update::Available(offer))) => {
                        this.status = Status::Available(Box::new(offer));
                        if prefs.automatic_update_checks && prefs.automatic_update_download {
                            this.download(cx);
                            return;
                        }
                        if show {
                            cx.defer(Self::show_window);
                        }
                    }
                    Ok(Some(Update::Ready(ready))) => {
                        let previous = this.saved.replace(Arc::new(ready));
                        this.status = Status::Idle;
                        if show && (this.interactive || previous.is_none()) {
                            cx.defer(Self::show_window);
                        }
                    }
                    Err(error) => this.status = Status::Failed(error),
                }
                this.schedule(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn download(&mut self, cx: &mut Context<Self>) {
        let status = std::mem::replace(&mut self.status, Status::Downloading(0));
        let Status::Available(offer) = status else {
            self.status = status;
            return;
        };
        self.timer = None;
        let (send, updates) = async_channel::unbounded();
        let progress = cx.spawn(async move |this, cx| {
            while let Ok(percent) = updates.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.status = Status::Downloading(percent);
                    cx.notify();
                });
            }
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = blocking::unblock(move || {
                offer.download(|percent| {
                    let _ = send.try_send(percent);
                })
            })
            .await;
            progress.await;
            let _ = this.update(cx, |this, cx| {
                this.status = match result {
                    Ok(update) => {
                        this.saved = Some(Arc::new(update));
                        Status::Idle
                    }
                    Err(error) => Status::Failed(error),
                };
                this.task = None;
                this.schedule(cx);
                if this.interactive || Preferences::get(cx).automatic_update_checks {
                    cx.defer(Self::show_window);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn install(&mut self, selected: &Arc<VerifiedUpdate>, cx: &mut Context<Self>) {
        // A background check may have replaced the offer since this button was drawn.
        if !self
            .ready()
            .is_some_and(|current| Arc::ptr_eq(current, selected))
        {
            return;
        }
        let selected = selected.clone();
        self.status = Status::Installing;
        self.timer = None;
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = blocking::unblock(move || selected.install()).await;
            let _ = this.update(cx, |this, cx| {
                this.status = match result {
                    Ok(outcome) => {
                        this.saved = None;
                        Status::Installed(outcome)
                    }
                    Err(error) => {
                        // Installation errors are retryable. A failed archive recheck
                        // means the cached bytes can no longer back the offer.
                        if !matches!(error, Error::Install(_)) {
                            this.saved = None;
                        }
                        Status::Failed(error)
                    }
                };
                this.task = None;
                this.schedule(cx);
                cx.defer(Self::show_window);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn presentation(&self, cx: &Context<Self>) -> (&'static str, String, Div) {
        let colors = GewuPalette::get(cx);
        let dismiss = |label: &'static str| {
            button("dismiss-update", label, false, cx)
                .px_4()
                .on_click(|_, window, _| window.remove_window())
        };
        let check_again = cx.listener(|this, _, _, cx| {
            this.interactive = true;
            this.check(cx);
        });
        let footer = container::footer().flex_wrap();
        if let Some(update) = self.ready() {
            let update = update.clone();
            let version = &update.info().version;
            let (title, detail) = match &self.status {
                Status::Failed(error @ Error::Install(_)) => (
                    "Installation failed",
                    format!("Gewu {version} is saved. {}", errors::update_message(error)),
                ),
                Status::Failed(error) => (
                    "Update failed",
                    format!(
                        "Gewu {version} is still ready to install. {}",
                        errors::update_message(error)
                    ),
                ),
                _ => (
                    "Ready to install",
                    format!("Gewu {version} has been downloaded and verified."),
                ),
            };
            let actions = footer
                .child(
                    text_button("check-again", "Check Again", cx)
                        .text_color(colors.accent_ink)
                        .on_click(check_again),
                )
                .child(div().flex_1())
                .child(dismiss("Later"))
                .child(
                    button("install-update", "Install Update", true, cx)
                        .px_3()
                        .on_click(cx.listener(move |this, _, _, cx| this.install(&update, cx))),
                );
            return (title, detail, actions);
        }
        match &self.status {
            Status::Idle | Status::Checking => (
                "Checking for updates…",
                format!("You’re using Gewu {}.", BuildInfo::current().version),
                progress("Checking for updates", None, colors),
            ),
            Status::Current => (
                "Gewu is up to date",
                format!("You’re using version {}.", BuildInfo::current().version),
                footer.child(dismiss("Done")),
            ),
            Status::Available(offer) => (
                "Gewu update available",
                format!(
                    "Download {}?\nYou’re using {}.",
                    offer.info().version,
                    BuildInfo::current().version
                ),
                footer.child(dismiss("Later")).child(
                    button("download-update", "Download Update", true, cx)
                        .px_3()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.interactive = true;
                            this.download(cx);
                        })),
                ),
            ),
            Status::Downloading(percent) => (
                "Downloading update…",
                "You can keep working. Gewu will ask before installing the update.".into(),
                progress("Downloading update", Some(*percent), colors),
            ),
            Status::Installing => (
                "Installing update…",
                "Keep Gewu open until installation finishes.".into(),
                progress("Installing update", None, colors),
            ),
            Status::Installed(InstallOutcome::OnExit(version)) => (
                "Quit to finish updating",
                format!("Gewu {version} will be installed when you quit the app."),
                footer.child(dismiss("Done")),
            ),
            Status::Installed(InstallOutcome::Installed(version)) => (
                "Update installed",
                format!("Quit and reopen Gewu to use version {version}."),
                footer.child(dismiss("Done")),
            ),
            Status::Failed(error) => (
                "Update failed",
                errors::update_message(error),
                footer.child(dismiss("Close")).child(
                    button("check-again", "Check Again", true, cx)
                        .px_3()
                        .on_click(check_again),
                ),
            ),
        }
    }
}

impl Render for Updater {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = GewuPalette::get(cx);
        let icon = match Theme::global(cx).appearance {
            ThemeAppearance::Light => assets::GEWU_LIGHT,
            ThemeAppearance::Dark => assets::GEWU_DARK,
        };
        let (title, detail, actions) = self.presentation(cx);
        let target = match &self.status {
            Status::Available(offer) => Some(offer.info()),
            _ => self.ready().map(|update| update.info()),
        };
        let failed = matches!(self.status, Status::Failed(_));
        let message = div()
            .id("update-message")
            .role(if failed { Role::Alert } else { Role::Status })
            .aria_label(format!("{title}\n{detail}"))
            .test_support()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(failed, |row| {
                        row.child(errors::warning_icon().text_color(colors.danger_text))
                    })
                    .child(div().flex_1().min_w_0().text_empty_title().child(title))
                    .when_some(target, |row, info| row.child(release_link(info, colors))),
            )
            .child(div().text_color(colors.muted_foreground).child(detail));
        let content = div()
            .id("update-content")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .min_h_full()
                    .flex()
                    .items_center()
                    .gap_4()
                    .when(window.viewport_size().width >= px(360.), |row| {
                        row.child(img(icon).size(px(64.)).flex_none())
                    })
                    .child(message),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(content)
            .child(actions)
    }
}

fn release_link(target: &BuildInfo, colors: GewuPalette) -> Link {
    let repo = env!("CARGO_PKG_REPOSITORY");
    let (label, url) = if target.channel == "nightly" {
        // The nightly tag moves while an update can stay in the cache.
        let from = BuildInfo::current().commit;
        (
            "View Changes",
            format!("{repo}/compare/{from}...{}", target.commit),
        )
    } else {
        (
            "Release Notes",
            format!("{repo}/releases/tag/v{}", target.version),
        )
    };
    Link::new("update-changes")
        .href(url)
        .open_with(|url, _, _, cx| cx.open_url(url))
        .accessibility_label(label)
        .flex_none()
        .px_1()
        .rounded_small()
        .text_color(colors.accent_ink)
        .cursor_pointer()
        .hover(|style| style.underline())
        .focus_visible(|style| style.shadow(colors.focus_border_shadows()))
        .child(label)
}

fn progress(label: &'static str, percent: Option<u8>, colors: GewuPalette) -> Div {
    let bar = Progress::new("update-progress")
        .accessibility_label(label)
        .color(colors.accent)
        .small()
        .loading(percent.is_none())
        .value(f32::from(percent.unwrap_or_default()));
    div()
        .flex()
        .items_center()
        .h_control()
        .gap_3()
        .child(div().flex_1().child(bar))
        .when_some(percent, |row, value| {
            row.child(
                div()
                    .font_features(tabular_digits())
                    .child(format!("{value}%")),
            )
        })
}

fn clock() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

/// The state file supplies the first deadline. Later deadlines follow this session's
/// checks even if their timestamps could not be saved for the next launch.
struct CheckHistory {
    path: Option<PathBuf>,
    last: f64,
}

impl CheckHistory {
    fn new(path: Option<PathBuf>) -> Self {
        let last = path
            .as_deref()
            .map(storage::AppState::load_from)
            .unwrap_or_default()
            .last_update_check;
        Self { path, last }
    }

    fn delay(&self, now: f64, interval: f64) -> Duration {
        next_check_after(now, self.last, interval)
    }

    fn record(&mut self, now: f64) -> Result<(), storage::StorageError> {
        self.last = now;
        let path = self
            .path
            .as_deref()
            .ok_or(storage::StorageError::NoDirectory)?;
        storage::update_state_at(path, |state| state.last_update_check = now)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
