//! The marks of a column's filter and sort, drawn alike in the header and the status bar.
use gpui_kit::{assets::IconName, *};

pub(crate) const MARK_SIZE: f32 = 12.;
/// The library's funnel, filled. `AppAssets` derives it.
pub(crate) const FILLED_FUNNEL: &str = "icons/funnel-filled.svg";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Filtered,
    Unfiltered,
    Ascending,
    Descending,
}

impl Mark {
    fn path(self) -> SharedString {
        match self {
            Self::Filtered => SharedString::new_static(FILLED_FUNNEL),
            Self::Unfiltered => IconName::Funnel.path(),
            Self::Ascending => IconName::ArrowUp.path(),
            Self::Descending => IconName::ArrowDown.path(),
        }
    }

    /// Paint the mark at `origin` in a canvas that draws without elements.
    pub(crate) fn paint(self, origin: Point<Pixels>, color: Hsla, window: &mut Window, cx: &App) {
        let bounds = Bounds::new(origin, size(px(MARK_SIZE), px(MARK_SIZE)));
        // A mark that fails to rasterize leaves its tooltip and accessible name.
        let _ = window.paint_svg(
            bounds,
            self.path(),
            None,
            TransformationMatrix::unit(),
            color,
            cx,
        );
    }

    pub(crate) fn element(self, color: Hsla) -> Svg {
        svg()
            .path(self.path())
            .flex_none()
            .size(px(MARK_SIZE))
            .text_color(color)
    }
}
