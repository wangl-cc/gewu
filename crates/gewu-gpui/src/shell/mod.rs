//! Files are opened in separate document windows. Each window owns one replaceable load.
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use document::Document;
use gpui_kit::*;
use menus::update_menus;

use crate::{platform, ui::assets::AppAssets};

mod clipboard;
pub(crate) mod document;
mod export;
mod info;
mod menus;
mod picker;
#[cfg(feature = "native-updates")]
mod update;

fn reveal_file_label(cx: &App) -> &'static str {
    match cx.platform_info().os {
        OperatingSystem::Mac => "Show in Finder",
        _ => "Show in File Manager",
    }
}

gpui_kit::actions!(gewu, [
    OpenFiles,
    ClearRecent,
    GetInfo,
    ImportOptions,
    Reload,
    CloseWindow,
    MinimizeWindow,
    ZoomWindow,
    ToggleFullScreen,
    HideGewu,
    HideOthers,
    ShowAllApps,
    Preferences,
    Quit
]);
#[derive(Action, Clone, Debug, Default, PartialEq)]
#[action(namespace = gewu, no_json)]
struct OpenRecent(PathBuf);

struct OpenDocument {
    path: PathBuf,
    window: AnyWindowHandle,
    document: WeakEntity<Document>,
}

struct Documents {
    windows: Vec<OpenDocument>,
    opening: HashSet<PathBuf>,
    recent: platform::RecentDocuments,
    picker: Option<picker::FilePicker>,
    _events: Task<()>,
}
impl Global for Documents {}

/// Build the native application with Gewu's bundled icons.
pub fn application() -> Application {
    gpui_kit::application().with_assets(AppAssets)
}

pub(crate) fn run(arguments: impl Iterator<Item = PathBuf>) {
    let app = application();
    let (send, receive) = async_channel::unbounded();
    app.on_open_urls(move |urls| {
        let paths: Vec<_> = urls
            .into_iter()
            .filter_map(|s| url::Url::parse(&s).ok()?.to_file_path().ok())
            .collect();
        if !paths.is_empty() {
            // The receiver only closes when the application is quitting.
            let _ = send.try_send(paths);
        }
    });
    app.on_reopen(|cx| {
        if cx
            .try_global::<Documents>()
            .is_some_and(|docs| !docs.has_open_window(cx))
        {
            choose_files(cx);
        }
    });
    let mut initial: Vec<_> = arguments
        .filter(|path| {
            path != Path::new("--") && !path.as_os_str().to_string_lossy().starts_with("-psn_")
        })
        .collect();
    app.run(move |cx| {
        gpui_kit::init(cx);
        platform::init_system(cx);
        // Unpackaged Windows apps need an identity before the first notification.
        if cx.platform_info().os == OperatingSystem::Windows {
            cx.set_app_identity("cc.loongw.Gewu", "Gewu");
        }
        crate::keymap::init_with_custom_keys(cx);
        while let Ok(paths) = receive.try_recv() {
            initial.extend(paths);
        }
        crate::preferences::init(cx);
        #[cfg(feature = "native-updates")]
        update::init(cx);
        install_file_actions(platform::RecentDocuments::system(), receive, cx);
        cx.activate(true);
        if initial.is_empty() {
            cx.defer(|cx| {
                if !cx.global::<Documents>().has_open_window(cx) {
                    choose_files(cx)
                }
            });
        } else {
            open_paths(initial, cx);
        }
    });
}

// Cancelling the initial picker or failing to create the first window doesn't
// trigger LastWindowClosed. Only macOS still has a menu bar in that state.
fn quit_if_windowless(cx: &mut App) {
    let docs = cx.global::<Documents>();
    if cx.platform_info().os != OperatingSystem::Mac
        && cx.windows().is_empty()
        && docs.opening.is_empty()
        && docs.picker.is_none()
    {
        cx.dispatch_action(&Quit);
    }
}

impl Documents {
    fn file_replaced(path: &Path, cx: &mut App) {
        if let Some(doc) = cx
            .global::<Self>()
            .windows
            .iter()
            .find(|d| d.path == path)
            .and_then(|d| d.document.upgrade())
        {
            doc.update(cx, |doc, cx| doc.source_changed(cx));
        }
    }

    fn has_open_window(&self, cx: &App) -> bool {
        let windows = cx.windows();
        !self.opening.is_empty() || self.windows.iter().any(|d| windows.contains(&d.window))
    }
}

pub(crate) fn install_file_actions(
    recent: platform::RecentDocuments,
    receive: async_channel::Receiver<Vec<PathBuf>>,
    cx: &mut App,
) {
    let events = cx.spawn(async move |cx| {
        while let Ok(paths) = receive.recv().await {
            cx.update(|cx| open_paths(paths, cx));
        }
    });
    cx.set_global(Documents {
        windows: Vec::new(),
        opening: HashSet::new(),
        recent,
        picker: None,
        _events: events,
    });
    clipboard::init(cx);
    cx.on_action(|_: &OpenFiles, cx| choose_files(cx));
    cx.on_action(|_: &ClearRecent, cx| {
        let result = cx.global_mut::<Documents>().recent.clear();
        recent_changed(result, cx);
    });
    cx.on_action(|_: &Preferences, cx| crate::preferences::open(cx));
    cx.on_action(|OpenRecent(path), cx| open_paths(vec![path.clone()], cx));
    cx.on_action(|_: &Quit, cx| cx.quit());
    if cx.platform_info().os == OperatingSystem::Mac {
        cx.on_action(|_: &HideGewu, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());
    }
    cx.on_action(|_: &MinimizeWindow, cx| with_active_window(cx, Window::minimize_window));
    cx.on_action(|_: &ZoomWindow, cx| with_active_window(cx, Window::zoom_window));
    cx.on_action(|_: &ToggleFullScreen, cx| with_active_window(cx, Window::toggle_fullscreen));
    cx.on_action(|_: &CloseWindow, cx| {
        if let Some(active) = cx.active_window() {
            let _ = active.update(cx, |_, w, _| w.remove_window());
        }
    });
    cx.observe_global::<crate::preferences::Preferences>(|cx| update_menus(cx))
        .detach();
    update_menus(cx);
}

fn with_active_window(cx: &mut App, action: fn(&Window)) {
    if let Some(active) = cx.active_window() {
        let _ = active.update(cx, |_, window, _| action(window));
    }
}

fn report_window_error(message: &str, cx: &mut App) {
    const TITLE: &str = "Could Not Open Table";
    if let Some(active) = cx.active_window() {
        let _ = active.update(cx, |_, window, cx| {
            window.prompt(PromptLevel::Critical, TITLE, Some(message), &["OK"], cx)
        });
        return;
    }
    // The Linux backend sends notifications on a detached thread. With no window
    // the event loop can exit before the notification reaches the desktop.
    if cx.platform_info().os == OperatingSystem::Linux && cx.windows().is_empty() {
        let error = cx.new(|_| StartupError(message.to_owned().into()));
        let opening = platform::window::Dialog.open(TITLE, 460., 180., error.into(), cx);
        let message = message.to_owned();
        cx.spawn(async move |cx| {
            if let Err(error) = opening.await {
                eprintln!("{TITLE}: {message} (could not open error window: {error})");
                cx.update(|cx| notify_window_error(TITLE, &message, cx));
            }
        })
        .detach();
        return;
    }
    notify_window_error(TITLE, message, cx);
}

fn notify_window_error(title: &'static str, message: &str, cx: &mut App) {
    cx.show_system_notification(SystemNotification {
        tag: "gewu-open-error".into(),
        title: title.into(),
        body: message.to_owned().into(),
        actions: Vec::new(),
    });
    quit_if_windowless(cx);
}

struct StartupError(SharedString);

impl Render for StartupError {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::base::{SelectableText, TestSupportExt};

        use crate::ui::{button, container};
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .id("open-error")
                    .role(Role::Label)
                    .aria_label(self.0.clone())
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(SelectableText::new("open-error-message", self.0.clone())),
            )
            .child(
                container::footer().child(
                    button("dismiss-open-error", "Close", true, cx)
                        .on_click(|_, window, _| window.remove_window()),
                ),
            )
    }
}

fn choose_files(cx: &mut App) {
    if let Some(picker) = &cx.global::<Documents>().picker {
        picker.panel.activate();
        return;
    }
    match picker::FilePicker::show(cx) {
        Ok(picker) => cx.global_mut::<Documents>().picker = Some(picker),
        Err(error) => report_window_error(&crate::ui::errors::picker_message(&error), cx),
    }
}

pub(crate) fn open_paths(paths: Vec<PathBuf>, cx: &mut App) {
    open_with_header(paths, true, cx);
}

#[cfg(any(test, feature = "dev-tools"))]
/// Install the app's actions, globals and document handling for a session that tools,
/// examples and tests drive: the given preferences, recent documents kept in memory,
/// portable dialogs and clipboard, and no opened-URL events.
pub(crate) fn init_session(preferences: crate::preferences::Preferences, cx: &mut App) {
    gpui_kit::init(cx);
    crate::keymap::init(cx);
    cx.set_global(platform::Services::Portable);
    cx.set_global(preferences);
    let (_, receive) = async_channel::unbounded();
    install_file_actions(platform::RecentDocuments::session(), receive, cx);
}

/// Open `path` in its own document window, at `window_size` if given.
#[cfg(any(test, feature = "dev-tools"))]
pub(crate) fn open_document_with_size(
    path: PathBuf,
    window_size: Option<Size<Pixels>>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Document>)>> {
    let bounds = window_size.map(|size| Bounds::new(Point::default(), size));
    open_document(canonical(path), true, bounds, cx, |document, _, _| document)
}

pub(crate) fn canonical(path: PathBuf) -> PathBuf {
    path.canonicalize()
        .or_else(|_| std::path::absolute(&path))
        .unwrap_or(path)
}

/// Open and register a canonical path. A benchmark can wrap the document to measure
/// painting without taking over native window configuration.
pub(crate) fn open_document<V: Render>(
    path: PathBuf,
    has_header: bool,
    bounds: Option<Bounds<Pixels>>,
    cx: &mut App,
    host: impl FnOnce(Entity<Document>, &mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<Result<(AnyWindowHandle, Entity<V>)>> {
    let mut options = platform::window::document_options(cx);
    if let Some(bounds) = bounds {
        options.window_bounds = Some(WindowBounds::Windowed(bounds));
    }
    gpui_kit::open_window(options, cx, move |window, cx| {
        let document = cx.new(|cx| Document::new(path.clone(), has_header, window, cx));
        cx.global_mut::<Documents>().windows.push(OpenDocument {
            path,
            window: window.window_handle(),
            document: document.downgrade(),
        });
        host(document, window, cx)
    })
}

/// Whether the file at `path` offers reading its first row as column names, judged by name
/// before it is opened.
fn supports_header(path: &Path) -> bool {
    gewu_core::FileType::from_path(path).is_some_and(gewu_core::FileType::has_header_choice)
}

fn open_with_header(paths: Vec<PathBuf>, has_header: bool, cx: &mut App) {
    if !paths.is_empty()
        && let Some(picker) = &cx.global::<Documents>().picker
    {
        picker.panel.request_cancel();
    }
    let windows = cx.windows();
    cx.global_mut::<Documents>()
        .windows
        .retain(|d| windows.contains(&d.window));
    for path in paths {
        let path = canonical(path);
        if let Some(open) = cx
            .global::<Documents>()
            .windows
            .iter()
            .find(|d| d.path == path)
        {
            let _ = open.window.update(cx, |_, w, _| w.activate_window());
            continue;
        }
        // Finder, the picker and drops can request the same file before GPUI
        // has built the first window. Reserve its canonical path until completion.
        if !cx.global_mut::<Documents>().opening.insert(path.clone()) {
            continue;
        }
        // A mixed selection applies the header policy only to eligible files.
        let has_header = has_header || !supports_header(&path);
        let opening = open_document(path.clone(), has_header, None, cx, |document, _, _| {
            document
        });
        cx.spawn(async move |cx| {
            let result = opening.await;
            cx.update(|cx| {
                cx.global_mut::<Documents>().opening.remove(&path);
                if let Err(error) = result {
                    report_window_error(&error.to_string(), cx);
                }
            });
        })
        .detach();
    }
}

fn record_recent(path: &Path, cx: &mut App) {
    let result = cx.update_global::<Documents, _>(|docs, cx| docs.recent.record(path, cx));
    recent_changed(result, cx);
}

fn recent_changed(result: Result<(), crate::platform::storage::StorageError>, cx: &App) {
    match result {
        Ok(()) => update_menus(cx),
        Err(error) => cx.show_system_notification(SystemNotification {
            tag: "gewu-recent".into(),
            title: "Could not save recent documents".into(),
            body: crate::ui::errors::storage_message(&error).into(),
            actions: Vec::new(),
        }),
    }
}
