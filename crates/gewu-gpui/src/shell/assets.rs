//! Icons bundled with the app beyond the component library's set.
use std::borrow::Cow;

use gpui_kit::{
    AssetSource, Result, SharedString,
    assets::{Assets, IconName, icon_assets},
};

use crate::ui::marks::FILLED_FUNNEL;

icon_assets!(ExtraIcons, [ArrowUpDown, Funnel, GripVertical, X]);

pub(crate) struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == FILLED_FUNNEL {
            let outline = ExtraIcons.load(&IconName::Funnel.path())?;
            return Ok(outline.map(|svg| {
                let svg = String::from_utf8_lossy(&svg);
                svg.replace("fill=\"none\"", "fill=\"currentColor\"")
                    .into_bytes()
                    .into()
            }));
        }
        if let Some(icon) = ExtraIcons.load(path)? {
            return Ok(Some(icon));
        }
        Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut icons = Assets.list(path)?;
        icons.extend(ExtraIcons.list(path)?);
        Ok(icons)
    }
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
