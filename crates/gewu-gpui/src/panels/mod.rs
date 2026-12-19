//! Inspector and filter controls over the table's applied snapshot.
mod charts;
mod draft;
mod filter;
mod inspector;

#[cfg(any(test, feature = "dev-tools"))]
pub use charts::scatter_data_bounds;
pub(crate) use filter::{FilterEditor, FilterEvent};
use gpui_kit::*;
pub(crate) use inspector::{Inspector, Page as InspectorPage};

fn row() -> Div {
    div().flex().items_center().flex_wrap().gap_1()
}

#[cfg(test)]
mod tests;
