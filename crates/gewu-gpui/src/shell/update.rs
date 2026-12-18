//! The update feature: its menu and actions, periodic checks, and the window that reports a
//! check or installation. The updater library owns authentication and replacement.
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gewu_update::{AvailableUpdate, Error, InstallOutcome, Updater as Client};
use gpui_kit::*;

use crate::{
    platform::{self, storage},
    preferences::Preferences,
    ui::button,
};

gpui_kit::actions!(gewu, [
    CheckForUpdates,
    ToggleUpdateChecks,
    ToggleAutomaticUpdates
]);

const CHECK_INTERVAL: f64 = 24. * 60. * 60.;
const RETRY_INTERVAL: f64 = 60. * 60.;

struct UpdateService(Entity<Updater>);
impl Global for UpdateService {}

enum Status {
    Idle,
    Checking,
    Current,
    Available(AvailableUpdate),
    Installing(u8),
    Installed(InstallOutcome),
    Failed(Error),
}

struct Updater {
    client: Client,
    history: CheckHistory,
    status: Status,
    interactive: bool,
    task: Option<Task<()>>,
    timer: Option<Task<()>>,
}

pub(super) fn init(cx: &mut App) {
    let Some(client) = Client::current() else {
        return;
    };
    let updater = cx.new(|_| Updater {
        client,
        history: CheckHistory::new(storage::state_path()),
        status: Status::Idle,
        interactive: false,
        task: None,
        timer: None,
    });
    cx.set_global(UpdateService(updater.clone()));
    cx.on_action(|_: &CheckForUpdates, cx| {
        let updater = cx.global::<UpdateService>().0.clone();
        updater.update(cx, |this, cx| this.check(true, cx));
    });
    cx.on_action(|_: &ToggleUpdateChecks, cx| {
        let enabled = !Preferences::get(cx).automatic_update_checks;
        Preferences::update(cx, |p| p.automatic_update_checks = enabled);
        let updater = cx.global::<UpdateService>().0.clone();
        updater.update(cx, |this, cx| this.schedule(cx));
    });
    cx.on_action(|_: &ToggleAutomaticUpdates, cx| {
        let enabled = !Preferences::get(cx).automatic_update_install;
        Preferences::update(cx, |p| p.automatic_update_install = enabled);
    });
    updater.update(cx, |this, cx| this.schedule(cx));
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
        MenuItem::action("Automatically Install Updates", ToggleAutomaticUpdates)
            .disabled(!enabled)
            .checked(available && prefs.automatic_update_install),
    ])
}

impl Updater {
    fn schedule(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        if !Preferences::get(cx).automatic_update_checks
            || matches!(
                self.status,
                Status::Checking | Status::Installing(_) | Status::Installed(_)
            )
        {
            return;
        }
        let interval = if matches!(self.status, Status::Failed(_)) {
            RETRY_INTERVAL
        } else {
            CHECK_INTERVAL
        };
        let delay = self.history.delay(clock(), interval);
        let timer = cx.background_executor().timer(delay);
        self.timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                if Preferences::get(cx).automatic_update_checks {
                    this.check(false, cx);
                }
            });
        }));
    }

    fn show_window(cx: &mut App) {
        platform::show_singleton_window(
            "Gewu Updates",
            460.,
            200.,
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

    fn check(&mut self, manual: bool, cx: &mut Context<Self>) {
        if manual {
            cx.defer(Self::show_window);
        }
        if matches!(
            self.status,
            Status::Checking | Status::Installing(_) | Status::Installed(_)
        ) {
            self.interactive |= manual;
            return;
        }
        self.interactive = manual;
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
                match result {
                    Ok(None) => this.status = Status::Current,
                    Ok(Some(offer)) => {
                        this.status = Status::Available(offer);
                        let prefs = Preferences::get(cx);
                        if !this.interactive
                            && prefs.automatic_update_checks
                            && prefs.automatic_update_install
                        {
                            this.install(cx);
                        } else if this.interactive || prefs.automatic_update_checks {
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

    fn install(&mut self, cx: &mut Context<Self>) {
        let Status::Available(offer) = &self.status else {
            return;
        };
        let offer = offer.clone();
        self.status = Status::Installing(0);
        self.timer = None;
        let (send, updates) = async_channel::unbounded();
        let progress = cx.spawn(async move |this, cx| {
            while let Ok(percent) = updates.recv().await {
                let _ = this.update(cx, |this, cx| {
                    this.status = Status::Installing(percent);
                    cx.notify();
                });
            }
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = blocking::unblock(move || {
                let download = offer.download(|percent| {
                    let _ = send.try_send(percent);
                });
                drop(send);
                download?.install()
            })
            .await;
            progress.await;
            let _ = this.update(cx, |this, cx| {
                this.status = match result {
                    Ok(outcome) => Status::Installed(outcome),
                    Err(error) => Status::Failed(error),
                };
                this.task = None;
                this.schedule(cx);
                cx.defer(Self::show_window);
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for Updater {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let message = match &self.status {
            Status::Idle | Status::Checking => "Checking for updates…".into(),
            Status::Current => "Gewu is up to date.".into(),
            Status::Available(offer) => format!("Gewu {} is available.", offer.version()),
            Status::Installing(100) => "Verifying and installing the update…".into(),
            Status::Installing(percent) => format!("Downloading Gewu… {percent}%"),
            Status::Installed(InstallOutcome::OnExit(version)) => {
                format!("Gewu {version} is ready. Quit Gewu to finish the update.")
            }
            Status::Installed(InstallOutcome::Installed(version)) => {
                format!("Gewu {version} is installed. Quit and reopen Gewu to use the new version.")
            }
            Status::Failed(error) => {
                format!(
                    "Update failed: {}",
                    crate::ui::errors::update_message(error)
                )
            }
        };
        let mut view = div()
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .bg(colors.canvas)
            .text_color(colors.foreground)
            .child(if matches!(self.status, Status::Failed(_)) {
                crate::ui::errors::inline_warning(message).into_any_element()
            } else {
                div().child(message).into_any_element()
            });
        if matches!(self.status, Status::Available(_)) {
            view = view.child(
                button("install-update", "Install Update", true, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.install(cx))),
            );
        }
        view
    }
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
