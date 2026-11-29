//! The sizes controls and text share. Feature code reads them through
//! [`RoleStyles`](crate::ui::style::RoleStyles).
use gpui_kit::{Pixels, px};

/// Labels, fields and buttons.
pub(crate) const TEXT_BODY: Pixels = px(13.);
/// The heading of a window that shows a message instead of content.
pub(crate) const TEXT_EMPTY_TITLE: Pixels = px(15.);
/// Hints, counts, legends, tooltips, compact buttons and the status bar.
pub(crate) const TEXT_SECONDARY: Pixels = px(11.);

/// Buttons and fields in windows and dialogs.
pub(crate) const CONTROL_HEIGHT: Pixels = px(28.);
/// Controls in popovers, and icon buttons beside text.
pub(crate) const COMPACT_HEIGHT: Pixels = px(22.);
/// Controls in the status bar.
pub(crate) const STATUS_HEIGHT: Pixels = px(19.);
/// Rows of menus and popover lists.
pub(crate) const MENU_ROW_HEIGHT: Pixels = px(24.);

/// The line or ring that marks focus.
pub(crate) const FOCUS_WIDTH: Pixels = px(2.);

/// Regular controls and list rows.
pub(crate) const CONTROL_RADIUS: Pixels = px(6.);
/// Compact controls.
pub(crate) const COMPACT_RADIUS: Pixels = px(5.);
/// Status-bar controls, and parts inset within a control.
pub(crate) const SMALL_RADIUS: Pixels = px(4.);
/// The space a floating container keeps to the window's sides, both together.
pub(crate) const CONTAINER_MARGIN: Pixels = px(12.);
/// The most a list popover or a dialog grows before it scrolls.
pub(crate) const CONTAINER_MAX_HEIGHT: Pixels = px(400.);
/// Popovers, dialogs and other floating surfaces.
pub(crate) const CONTAINER_RADIUS: Pixels = px(10.);
