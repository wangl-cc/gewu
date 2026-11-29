//! Sizes and shapes by role, so feature code states what an element is instead of its pixels.
use gpui_kit::{FontWeight, Styled};

use crate::theme::metrics;

pub(crate) trait RoleStyles: Styled {
    fn text_body(self) -> Self {
        self.text_size(metrics::TEXT_BODY)
    }

    fn text_empty_title(self) -> Self {
        self.text_size(metrics::TEXT_EMPTY_TITLE)
            .font_weight(FontWeight::SEMIBOLD)
    }

    fn text_secondary(self) -> Self {
        self.text_size(metrics::TEXT_SECONDARY)
    }

    fn h_control(self) -> Self {
        self.h(metrics::CONTROL_HEIGHT)
    }

    fn h_compact(self) -> Self {
        self.h(metrics::COMPACT_HEIGHT)
    }

    fn h_status(self) -> Self {
        self.h(metrics::STATUS_HEIGHT)
    }

    fn h_menu_row(self) -> Self {
        self.h(metrics::MENU_ROW_HEIGHT)
    }

    fn size_control(self) -> Self {
        self.size(metrics::CONTROL_HEIGHT)
    }

    fn size_compact(self) -> Self {
        self.size(metrics::COMPACT_HEIGHT)
    }

    fn rounded_control(self) -> Self {
        self.rounded(metrics::CONTROL_RADIUS)
    }

    fn rounded_compact(self) -> Self {
        self.rounded(metrics::COMPACT_RADIUS)
    }

    fn rounded_small(self) -> Self {
        self.rounded(metrics::SMALL_RADIUS)
    }

    fn rounded_container(self) -> Self {
        self.rounded(metrics::CONTAINER_RADIUS)
    }
}

impl<T: Styled> RoleStyles for T {}
