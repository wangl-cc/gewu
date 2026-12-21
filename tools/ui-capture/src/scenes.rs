use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Result, bail, ensure};
use gpui_kit::{
    MouseButton, Pixels, PlatformTextSystem, Point, Role, Size, px, size, test::TestWindowExt as _,
};

use crate::{report::Frame, session::CaptureSession};

pub const GROUPS: &[&str] = &[
    "overview",
    "facets",
    "range",
    "chart",
    "columns",
    "conditions",
    "cell",
    "preferences",
    "corrupt",
    "workbook",
    "large",
    "truncated",
];

pub fn run_group(
    group: &str,
    dataset: &Path,
    text_system: Arc<dyn PlatformTextSystem>,
    output: PathBuf,
    theme: &str,
) -> Result<Vec<Frame>> {
    let open = |window_size: Option<Size<Pixels>>| {
        CaptureSession::open(
            dataset,
            window_size,
            text_system.clone(),
            output.clone(),
            theme,
        )
    };
    let narrow_size = Some(size(px(680.), px(580.)));
    let mut s = open(if group == "range" { narrow_size } else { None })?;
    match group {
        "overview" => overview(&mut s),
        "facets" => {
            let mut narrow = open(narrow_size)?;
            facets(&mut s, &mut narrow)?;
            s.frames.extend(narrow.frames);
            Ok(())
        }
        "range" => range(&mut s),
        "chart" => chart(&mut s),
        "columns" => columns(&mut s),
        "conditions" => conditions(&mut s),
        "cell" => cell(&mut s),
        "preferences" => preferences(&mut s),
        "corrupt" => corrupt(&mut s),
        "workbook" => workbook(&mut s),
        "large" => large(&mut s),
        "truncated" => truncated(&mut s),
        other => bail!("unknown scene group {other:?}"),
    }?;
    for frame in &mut s.frames {
        frame.group = group.to_owned();
    }
    Ok(s.frames)
}

fn overview(s: &mut CaptureSession) -> Result<()> {
    s.click_cell("Station", 1, MouseButton::Left)?;
    s.capture("01-document", "Inspect column", None, false, None, None)?;
    s.key("secondary-f")?;
    s.input("survey")?;
    s.capture(
        "03-find-substring",
        "Match 1 of 104",
        None,
        false,
        None,
        None,
    )
}

fn all_selected(s: &mut CaptureSession) -> Result<()> {
    let all = s.require_by(
        "all values",
        |el| matches!(el.label(), Some("Select All" | "All Matching")),
        Some(Role::CheckBox),
    )?;
    ensure!(
        all.checked() == Some(true) && all.indeterminate() == Some(false),
        "expected all visible values selected"
    );
    Ok(())
}

fn facets(wide: &mut CaptureSession, narrow: &mut CaptureSession) -> Result<()> {
    wide.click_cell("Station", 0, MouseButton::Left)?;
    wide.action("filter")?;
    wide.capture(
        "10-value-filter",
        "Select All",
        None,
        false,
        None,
        Some(&mut all_selected),
    )?;
    wide.click_label("Text", Some(Role::Tab))?;
    wide.capture("11-text-filter", "Match case", None, false, None, None)?;
    wide.click_field("Match text")?;
    wide.input("Green")?;
    wide.capture_focus("11a-field-focus", "Match text")?;
    wide.key("tab")?;
    wide.capture_focus("11b-checkbox-focus", "whole")?;
    for _ in 0..3 {
        wide.key("tab")?;
    }
    wide.capture_focus("11c-button-focus", "cancel-filter")?;
    wide.key("tab")?;
    wide.capture_focus("11d-primary-focus", "apply-filter")?;
    wide.click_label("Values", Some(Role::Tab))?;
    wide.click_field("Search values")?;
    wide.key("shift-tab")?;
    wide.capture_focus("11e-segment-focus", "Values")?;
    for _ in 0..3 {
        wide.key("tab")?;
    }
    wide.capture_focus("11f-row-focus", ("facet", 0usize))?;
    wide.click_label("Text", Some(Role::Tab))?;
    wide.click_field("Match text")?;
    wide.input(" nowhere")?;
    wide.click_label("Apply", None)?;
    wide.capture(
        "17-no-rows",
        "Edit Filter…",
        None,
        false,
        None,
        Some(&mut |s| {
            ensure!(
                s.table_dimensions() == Some((0, 7)),
                "expected an empty table"
            );
            Ok(())
        }),
    )?;
    wide.click_label("Clear All Filters", None)?;
    wide.click_cell("Oxygen", 1, MouseButton::Left)?;
    wide.action("filter")?;
    wide.click_label("Values", Some(Role::Tab))?;
    wide.tab_to("Include missing", |el| {
        el.label()
            .is_some_and(|label| label.starts_with("Include missing ("))
    })?;
    wide.capture_focus("10c-missing-focus", "include-missing")?;

    narrow.click_cell("Station", 0, MouseButton::Left)?;
    narrow.action("filter")?;
    narrow.click_label("Select All", None)?;
    narrow.click_label("Blackwall, 16 rows", None)?;
    narrow.capture(
        "10b-value-filter-mixed",
        "Select All",
        None,
        false,
        None,
        Some(&mut |s| {
            let all = s.require_label("Select All", Some(Role::CheckBox))?;
            ensure!(all.indeterminate() == Some(true), "missing mixed selection");
            Ok(())
        }),
    )?;
    // A search narrows Select All to the values it lists: checking both of them checks it.
    let matching = ["Greenwich, 16 rows", "Woolwich, 16 rows"];
    narrow.click_field("Search values")?;
    narrow.input("wich")?;
    for value in matching {
        narrow.click_label(value, None)?;
    }
    narrow.capture(
        "10d-value-filter-search",
        "All Matching",
        Some(Role::CheckBox),
        false,
        None,
        Some(&mut all_selected),
    )?;
    for value in matching {
        narrow.click_label(value, None)?;
    }
    narrow.click_field("Search values")?;
    narrow.key("secondary-a")?;
    narrow.key("backspace")?;
    narrow.require_label("Select All", None)?;
    narrow.click_label("Apply", None)?;
    narrow.click_label("1 filter", None)?;
    narrow.capture(
        "16b-filter-summary",
        "Clear filter on Station",
        None,
        false,
        None,
        None,
    )
}

pub(super) fn open_temperature_range(s: &mut CaptureSession) -> Result<()> {
    s.action("filter")?;
    if !s.update_active(|w, _| w.try_find("range-plot").is_some())? {
        s.click_label("Range", None)?;
    }
    Ok(())
}

pub(super) fn brush_temperature(s: &mut CaptureSession) -> Result<(Point<Pixels>, Point<Pixels>)> {
    // The harbor fixture's default histogram covers [12.6, 15.6) in bins 8 through 17.
    let start = s.bounds(("range-bin", 8usize))?.center();
    let finish = s.bounds(("range-bin", 17usize))?.center();
    s.drag(start, finish)?;
    Ok((start, finish))
}

fn range(s: &mut CaptureSession) -> Result<()> {
    s.click_cell("Water temperature", 0, MouseButton::Left)?;
    open_temperature_range(s)?;
    s.capture(
        "14a-range-filter-unbrushed",
        "Display options",
        None,
        false,
        None,
        None,
    )?;
    let (start, finish) = brush_temperature(s)?;
    s.move_pointer(gpui_kit::point(px(10.), px(10.)))?;
    s.capture(
        "14-range-filter",
        "Display options",
        None,
        false,
        None,
        None,
    )?;
    let handle = s
        .require_label("Adjust minimum bound", None)?
        .bounds()
        .center();
    s.move_pointer(handle)?;
    s.capture(
        "14b-range-handle-hover",
        "Display options",
        None,
        true,
        None,
        None,
    )?;
    s.click_point(
        gpui_kit::point(start.x + px(24.), start.y),
        MouseButton::Left,
    )?;
    s.click_point(finish + gpui_kit::point(px(30.), px(0.)), MouseButton::Left)?;
    s.move_pointer(gpui_kit::point(px(10.), px(10.)))?;
    s.capture(
        "14c-range-single-bin",
        "Display options",
        None,
        true,
        None,
        None,
    )?;
    s.click_label("Display options", Some(Role::Button))?;
    s.capture("14d-range-options", "Log frequency", None, true, None, None)?;
    s.click_label("Display options", Some(Role::Button))?;
    s.tab_to("the histogram", |el| {
        el.label()
            .is_some_and(|label| label == "Distribution" || label.starts_with('['))
    })?;
    for key in [
        "right",
        "right",
        "right",
        "space",
        "right",
        "right",
        "shift-space",
        "right",
    ] {
        s.key(key)?;
    }
    s.capture_focus("14e-range-keyboard", "range-plot")
}

pub(super) fn open_temperature_chart(s: &mut CaptureSession) -> Result<()> {
    s.action("analyze")?;
    s.action("chart")
}

pub(super) fn select_temperature_point(s: &mut CaptureSession, log_y: bool) -> Result<()> {
    // The fixture has 96 observations with temperatures between 10.2 and 19.2.
    let (row, value) = if log_y {
        (81, 16.4_f32)
    } else {
        (33, 13.4_f32)
    };
    let (min, max) = (10.2_f32, 19.2_f32);
    let data = gewu_gpui::dev::scatter_data_bounds(s.bounds("scatter-plot")?);
    let x = (row - 1) as f32 / 95.;
    let y = if log_y {
        (value / min).ln() / (max / min).ln()
    } else {
        (value - min) / (max - min)
    };
    let point = gpui_kit::point(
        data.left() + data.size.width * x,
        data.bottom() - data.size.height * y,
    );
    s.click_point(point, MouseButton::Left)
}

fn chart(s: &mut CaptureSession) -> Result<()> {
    s.click_cell("Water temperature", 0, MouseButton::Left)?;
    open_temperature_chart(s)?;

    // Switching scales keeps the selection. Pick a different fixture row on each
    // scale so an ignored click cannot pass by reusing the previous selection.
    let mut selection = "Scatter plot, 96 points".to_owned();
    for (log_y, row) in [(false, 33), (true, 81)] {
        if log_y {
            s.click_label("Log Y", None)?;
        }
        s.require_label(&selection, Some(Role::Image))?;
        select_temperature_point(s, log_y)?;

        selection = format!("Scatter plot, 96 points, row {row} selected");
        let mut verify = |session: &mut CaptureSession| -> Result<()> {
            session.require_label(&selection, Some(Role::Image))?;
            let checked = session.require_label("Log Y", None)?.checked();
            ensure!(
                checked == Some(log_y),
                "unexpected Log Y checked state {checked:?}"
            );
            Ok(())
        };
        let state = if log_y { "on" } else { "off" };
        s.capture(
            &format!("log-y-{state}"),
            "Log Y",
            None,
            false,
            None,
            Some(&mut verify),
        )?;
    }
    s.click_label("Maximum points", Some(Role::Button))?;
    s.capture("22-scatter-limits", "4,096", None, true, None, None)?;
    s.key("escape")?;
    s.action("analyze")?;
    s.click_label("Display options", Some(Role::Button))?;
    s.capture("22a-histogram-options", "100 bins", None, true, None, None)?;
    s.key("escape")?;
    s.tab_to("Overview", |el| el.label() == Some("Overview"))?;
    s.capture_focus("22b-section-focus", ("inspect-section", 0usize))?;
    s.action("chart")?;
    // Changing pages removed the focused heading. The plot comes before the point limits.
    s.click_cell("Water temperature", 80, MouseButton::Left)?;
    s.tab_to("Maximum points", |el| {
        el.role() == Some(Role::Button) && el.label() == Some("Maximum points")
    })?;
    s.key("shift-tab")?;
    s.capture_focus("22c-scatter-focus", "scatter-plot")
}

fn columns(s: &mut CaptureSession) -> Result<()> {
    s.action("sort")?;
    s.capture("21a-sort-empty", "Not sorted", None, false, None, None)?;
    s.key("escape")?;
    let mut header_menu = |session: &mut CaptureSession| -> Result<()> {
        session.click_header("Source", MouseButton::Right)
    };
    header_menu(s)?;
    s.capture(
        "18-header-menu",
        "Sort Ascending",
        None,
        false,
        Some(&mut header_menu),
        None,
    )?;
    s.click_label("Sort Ascending", None)?;
    s.require_label("1 sort", None)?;
    s.action("columns")?;
    s.click_label("Find column", None)?;
    s.input("Water")?;
    s.capture(
        "19b-visible-columns",
        "All Matching",
        None,
        false,
        None,
        None,
    )?;
    s.tab_to("Water temperature", |el| {
        el.role() == Some(Role::CheckBox) && el.label() == Some("Water temperature")
    })?;
    s.capture_focus("19c-columns-focus", ("toggle-column", 3usize))?;
    let mut column_menu = |session: &mut CaptureSession| -> Result<()> {
        let row = session.require_label("Water temperature", Some(Role::CheckBox))?;
        session.click_point(row.bounds().center(), MouseButton::Right)
    };
    column_menu(s)?;
    s.capture(
        "19d-column-menu",
        "Move to Bottom",
        None,
        false,
        Some(&mut column_menu),
        None,
    )?;
    s.key("escape")?;
    s.click_label("Done", None)?;
    s.action("columns")?;
    s.click_label("Source", Some(Role::CheckBox))?;
    s.capture(
        "20-hide-confirmation",
        "Hide",
        Some(Role::Button),
        false,
        None,
        None,
    )?;
    s.click_label("Don’t ask again", None)?;
    s.key("tab")?;
    s.capture_focus("20a-secondary-focus", "cancel-hide")?;
    s.click_label("Don’t ask again", None)?;
    s.click_label("Cancel", None)?;
    s.click_label("Done", None)?;
    s.action("sort")?;
    s.click_label("Add Column…", None)?;
    s.click_label("Find column", None)?;
    s.input("Water")?;
    s.click_label("Water temperature", Some(Role::Label))?;

    let mut verify = |session: &mut CaptureSession| -> Result<()> {
        let mut rules: Vec<_> = session
            .elements()?
            .into_iter()
            .filter(|el| el.role() == Some(Role::ComboBox) && el.label() == Some("Sort column"))
            .collect();
        rules.sort_by_key(|a| a.bounds().origin.y);
        let cols: Vec<_> = rules.iter().filter_map(|el| el.value()).collect();
        if cols != ["Source", "Water temperature"] {
            bail!("unexpected sort rule priority: {cols:?}");
        }
        Ok(())
    };
    s.capture(
        "21-sort",
        "2 sorts",
        Some(Role::Button),
        false,
        None,
        Some(&mut verify),
    )
}

fn conditions(s: &mut CaptureSession) -> Result<()> {
    s.click_cell("Station", 0, MouseButton::Left)?;
    s.action("filter")?;
    s.click_label("Select All", None)?;
    s.click_label("Blackwall, 16 rows", None)?;
    s.click_label("Deptford, 16 rows", None)?;
    s.click_label("Apply", None)?;
    s.click_cell("Source", 0, MouseButton::Left)?;
    s.key("secondary-alt-shift-l")?;
    for (column, direction) in [
        ("Water temperature", "Sort Ascending"),
        ("Salinity", "Sort Descending"),
    ] {
        s.click_header(column, MouseButton::Right)?;
        s.click_label(direction, None)?;
    }
    s.click_cell("Remarks", 0, MouseButton::Left)?;
    s.capture("40-conditions", "2 filters", None, false, None, None)?;
    s.click_label("2 filters", Some(Role::Button))?;
    s.capture("41-filter-summary", "2 filters", None, false, None, None)?;
    let clear = s
        .require_label("Clear filter on Source", None)?
        .bounds()
        .center();
    s.hover(clear)?;
    s.capture("41a-control-tooltip", "2 filters", None, true, None, None)?;
    s.key("tab")?;
    s.key("tab")?;
    s.capture_focus("41b-icon-focus", ("clear-filter", 0usize))?;
    s.key("escape")?;
    s.click_label("2 sorts", Some(Role::Button))?;
    s.capture("42-sort-summary", "2 sorts", None, false, None, None)?;
    s.key("tab")?;
    s.capture_focus("42a-sort-handle-focus", ("sort-handle", 3usize))?;
    s.key("escape")?;
    let header = s.header_bounds("Station")?;
    s.hover(gpui_kit::point(header.left() + px(20.), header.center().y))?;
    s.capture("43-header-tooltip", "2 filters", None, true, None, None)
}

fn cell(s: &mut CaptureSession) -> Result<()> {
    let mut cell_menu = |session: &mut CaptureSession| -> Result<()> {
        session.click_cell("Remarks", 1, MouseButton::Right)
    };
    cell_menu(s)?;
    s.capture(
        "23-cell-menu",
        "View Cell…",
        None,
        false,
        Some(&mut cell_menu),
        None,
    )?;
    s.click_label("View Cell…", None)?;
    s.capture(
        "24-cell-preview",
        "Copy cell value",
        None,
        false,
        None,
        None,
    )
}

fn preferences(s: &mut CaptureSession) -> Result<()> {
    s.open_settings()?;
    s.capture("29-settings", "Show row numbers", None, false, None, None)?;
    for label in ["Increase Text size", "Decrease Text size"] {
        s.click_label(label, None)?;
    }
    s.tab_to("Increase Text size", |el| {
        el.label() == Some("Increase Text size")
    })?;
    s.capture_focus("29a-settings-focus", ("plus", 0usize))
}

fn corrupt(s: &mut CaptureSession) -> Result<()> {
    s.click_label("Technical details", None)?;
    s.capture(
        "30b-open-error",
        "Technical details",
        None,
        false,
        None,
        None,
    )?;
    // The click left focus on the disclosure. Moving away and back shows it.
    s.key("tab")?;
    s.key("shift-tab")?;
    s.capture_focus("30c-disclosure-focus", "open-error-details")?;
    s.capture_pending("30d-opening", "Retry")
}

fn workbook(s: &mut CaptureSession) -> Result<()> {
    s.tab_to("worksheet", |el| {
        el.role() == Some(Role::Tab) && el.label() == Some("First")
    })?;
    s.capture_focus("50-worksheet-focus", ("sheet", 0usize))
}

fn large(s: &mut CaptureSession) -> Result<()> {
    if s.table_dimensions() != Some((2_000_000, 28)) {
        bail!("wrong Parquet fixture: {:?}", s.table_dimensions());
    }
    s.key("secondary-f")?;
    s.input("city")?;
    s.capture(
        "31b-wide-find",
        "Match 1 of 2,000,000",
        None,
        false,
        None,
        None,
    )
}

fn truncated(s: &mut CaptureSession) -> Result<()> {
    let bounds = s.header_bounds("Remarks")?;
    let y = bounds.center().y;
    s.drag(
        gpui_kit::point(bounds.right(), y),
        gpui_kit::point(bounds.left() + px(76.0), y),
    )?;
    let width = s.header_bounds("Remarks")?.size.width.as_f32();
    if width.round() != 76.0 {
        bail!("column was not narrowed to 76 pt (got {width})");
    }
    s.key("secondary-f")?;
    s.input("transect")?;
    s.capture(
        "03b-truncated-ellipsis",
        "Match 1 of 16",
        None,
        true,
        None,
        None,
    )
}
