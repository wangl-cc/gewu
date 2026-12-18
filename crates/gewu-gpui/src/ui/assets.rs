//! Lucide 1.43.0 SVGs from lucide-icons/lucide, licensed in assets/licenses/lucide.txt.
//! The close icon is Lucide's x under the name used by GPUI Kit's search field.
use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

// Declare the path used by the UI and the embedded file together.
macro_rules! icons {
    ($($name:ident => $path:literal),+ $(,)?) => {
        $(pub(crate) const $name: &str = $path;)+
        const ICONS: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../../../../assets/", $path))),)+
        ];
    };
}

icons! {
    ARROW_DOWN => "icons/arrow-down.svg",
    ARROW_UP => "icons/arrow-up.svg",
    ARROW_UP_DOWN => "icons/arrow-up-down.svg",
    CLOSE => "icons/close.svg",
    FUNNEL => "icons/funnel.svg",
    FUNNEL_FILLED => "icons/funnel-filled.svg",
    GRIP_VERTICAL => "icons/grip-vertical.svg",
    SEARCH => "icons/search.svg",
    TRIANGLE_ALERT => "icons/triangle-alert.svg",
    // GPUI Kit also draws these in Select and PopupMenu.
    CHECK => "icons/check.svg",
    CHEVRON_DOWN => "icons/chevron-down.svg",
    CHEVRON_LEFT => "icons/chevron-left.svg",
    CHEVRON_RIGHT => "icons/chevron-right.svg",
    INBOX => "icons/inbox.svg",
}

pub(crate) struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find_map(|&(name, bytes)| (name == path).then_some(Cow::Borrowed(bytes))))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .map(|&(name, _)| name)
            .filter(|name| name.starts_with(path))
            .map(Into::into)
            .collect())
    }
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
