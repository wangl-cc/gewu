//! The marks of a column's filter and sort, drawn alike in the header and the status bar.
use gpui_kit::*;

use super::assets;

pub(crate) const MARK_SIZE: f32 = 12.;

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
            Self::Filtered => assets::FUNNEL_FILLED,
            Self::Unfiltered => assets::FUNNEL,
            Self::Ascending => assets::ARROW_UP,
            Self::Descending => assets::ARROW_DOWN,
        }
        .into()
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
