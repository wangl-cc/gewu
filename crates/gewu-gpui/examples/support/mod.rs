//! Run one document benchmark and report failures to the invoking shell.
use std::{error::Error, fmt::Display, path::PathBuf, sync::OnceLock};

use gewu_gpui::examples::{self, Document};
use gpui_kit::{ActivationPolicy, App, Bounds, Entity, Pixels, Render, Size, Window};

static FAILURE: OnceLock<String> = OnceLock::new();

pub fn fail(error: impl Display, cx: &mut App) {
    let _ = FAILURE.set(error.to_string());
    #[cfg(target_os = "macos")]
    if let Some(main) = objc2::MainThreadMarker::new() {
        use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
        let app = NSApplication::sharedApplication(main);
        // GPUI's quit() calls [NSApplication terminate:], which exits successfully before
        // main can return the error. Stop and wake the event loop so main reports the failure.
        app.stop(None);
        if let Some(wake) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined, Default::default(), NSEventModifierFlags::empty(),
            0., 0, None, 0, 0, 0,
        ) {
            app.postEvent_atStart(&wake, true);
        }
        return;
    }
    cx.quit();
}

pub fn run<V: Render>(
    path: PathBuf,
    size: Option<Size<Pixels>>,
    host: impl FnOnce(Document, &mut Window, &mut App) -> Entity<V> + 'static,
) -> Result<(), Box<dyn Error>> {
    examples::application().run(move |cx| {
        examples::init(cx);
        cx.set_activation_policy(ActivationPolicy::Regular);
        cx.activate(true);
        let bounds = size.map(|size| Bounds::centered(None, size, cx));
        let opening = Document::open_window(path, bounds, cx, host);
        cx.spawn(async move |cx| {
            let result = opening.await;
            cx.update(|cx| match result {
                Ok(_) => cx.activate(true),
                Err(error) => fail(error, cx),
            });
        })
        .detach();
    });
    FAILURE
        .get()
        .map_or(Ok(()), |error| Err(error.clone().into()))
}
