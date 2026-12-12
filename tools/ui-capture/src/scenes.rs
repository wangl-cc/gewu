use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Result, bail};
use gpui_kit::{MouseButton, Pixels, PlatformTextSystem, Role, Size, px, size};

use crate::session::{CaptureSession, CaptureTarget};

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
    target: &CaptureTarget,
) -> Result<()> {
    let open = |window_size: Option<Size<Pixels>>| {
        CaptureSession::open(
            dataset,
            window_size,
            text_system.clone(),
            output.clone(),
            target.clone(),
        )
    };
    match group {
        "overview" => overview(&mut open(None)?),
        "facets" => facets(&mut open(None)?, &mut open(Some(size(px(680.), px(580.))))?),
        "range" => range(&mut open(Some(size(px(680.), px(580.))))?),
        "chart" => chart(&mut open(None)?),
        "columns" => columns(&mut open(None)?),
        "conditions" => conditions(&mut open(None)?),
        "cell" => cell(&mut open(None)?),
        "preferences" => preferences(&mut open(None)?),
        "corrupt" => corrupt(&mut open(None)?),
        "workbook" => workbook(&mut open(None)?),
        "large" => large(&mut open(None)?),
        "truncated" if !target.is_high_contrast() => truncated(&mut open(None)?),
        "truncated" => Ok(()),
        other => bail!("unknown scene group {other:?}"),
    }
}

fn overview(s: &mut CaptureSession) -> Result<()> {
    s.click_cell("Station", 1, MouseButton::Left)?;
    s.capture("01-document", "Inspect column", None, false, None, None)?;
    s.key("cmd-f")?;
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

fn facets(wide: &mut CaptureSession, narrow: &mut CaptureSession) -> Result<()> {
    wide.click_cell("Station", 0, MouseButton::Left)?;
    wide.action("filter")?;
    wide.capture("10-value-filter", "Select All", None, false, None, None)?;
    wide.click_label("Text", Some(Role::Tab))?;
    wide.capture("11-text-filter", "Match case", None, false, None, None)?;
    // The field sits above its checkboxes. Clicking it starts the tab order there.
    let whole = wide.require_label("Whole value", None)?.bounds().center();
    wide.click_point(whole - gpui_kit::point(px(0.), px(34.)), MouseButton::Left)?;
    wide.input("Green")?;
    wide.capture("11a-field-focus", "Match case", None, true, None, None)?;
    wide.key("tab")?;
    wide.capture("11b-checkbox-focus", "Match case", None, true, None, None)?;
    for _ in 0..3 {
        wide.key("tab")?;
    }
    wide.capture("11c-button-focus", "Match case", None, true, None, None)?;
    wide.key("tab")?;
    wide.capture("11d-primary-focus", "Match case", None, true, None, None)?;
    wide.click_label("Values", Some(Role::Tab))?;
    // The search field sits above Select All. Clicking it starts the tab order there.
    let all = wide.require_label("Select All", None)?.bounds();
    let search = gpui_kit::point(all.left() + px(60.), all.center().y - px(34.));
    wide.click_point(search, MouseButton::Left)?;
    wide.key("shift-tab")?;
    wide.capture("11e-segment-focus", "Select All", None, true, None, None)?;
    for _ in 0..3 {
        wide.key("tab")?;
    }
    wide.capture("11f-row-focus", "Select All", None, true, None, None)?;
    wide.click_label("Text", Some(Role::Tab))?;
    let whole = wide.require_label("Whole value", None)?.bounds().center();
    wide.click_point(whole - gpui_kit::point(px(0.), px(34.)), MouseButton::Left)?;
    wide.input(" nowhere")?;
    wide.click_label("Apply", None)?;
    wide.capture("17-no-rows", "Edit filter…", None, false, None, None)?;
    wide.click_label("Clear filters", None)?;
    wide.click_cell("Oxygen", 1, MouseButton::Left)?;
    wide.action("filter")?;
    wide.click_label("Values", Some(Role::Tab))?;
    wide.tab_to("Include missing", |el| {
        el.label()
            .is_some_and(|label| label.starts_with("Include missing ("))
    })?;
    wide.capture("10c-missing-focus", "Select All", None, true, None, None)?;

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
        None,
    )?;
    // A search narrows Select All to the values it lists: checking both of them checks it.
    let all = narrow.require_label("Select All", None)?.bounds();
    let search = gpui_kit::point(all.left() + px(60.), all.center().y - px(34.));
    let matching = ["Greenwich, 16 rows", "Woolwich, 16 rows"];
    narrow.click_point(search, MouseButton::Left)?;
    narrow.input("wich")?;
    for value in matching {
        narrow.click_label(value, None)?;
    }
    narrow.capture(
        "10d-value-filter-search",
        "Woolwich, 16 rows",
        None,
        false,
        None,
        None,
    )?;
    for value in matching {
        narrow.click_label(value, None)?;
    }
    narrow.click_point(search, MouseButton::Left)?;
    narrow.key("cmd-a")?;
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

fn range(s: &mut CaptureSession) -> Result<()> {
    s.click_cell("Water temperature", 0, MouseButton::Left)?;
    s.action("filter")?;
    if s.find_by(|el| el.label() == Some("Display options"), None)?
        .is_none()
    {
        s.click_label("Range", None)?;
    }
    s.capture(
        "14a-range-filter-unbrushed",
        "Display options",
        None,
        false,
        None,
        None,
    )?;
    let start = s
        .require_by(
            "[12.7,",
            |el| el.label().is_some_and(|l| l.starts_with("[12.7,")),
            None,
        )?
        .bounds()
        .center();
    let finish = s
        .require_by(
            "15.6) · 4 rows",
            |el| el.label().is_some_and(|l| l.ends_with("15.6) · 4 rows")),
            None,
        )?
        .bounds()
        .center();
    s.drag(start, finish)?;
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
    s.capture(
        "14e-range-keyboard",
        "Display options",
        None,
        true,
        None,
        None,
    )
}

fn chart(s: &mut CaptureSession) -> Result<()> {
    s.click_cell("Water temperature", 0, MouseButton::Left)?;
    s.action("analyze")?;
    s.action("chart")?;

    for state in ["off", "on"] {
        if state == "on" {
            s.click_label("Log Y", None)?;
        }
        // Row 81 of the fixture has temperature 16.4 on a 10.2–19.2 domain.
        let point = s.scatter_point(80, 96, 16.4, 10.2, 19.2, state == "on")?;
        s.click_point(point, MouseButton::Left)?;

        let expected = state == "on";
        let mut verify = |session: &mut CaptureSession| -> Result<()> {
            let elements = session.elements()?;
            if !elements
                .iter()
                .any(|el| el.label() == Some("Scatter plot, 96 points, row 81 selected"))
            {
                bail!("missing selected scatter point for row 81");
            }
            let checked = elements
                .iter()
                .find(|el| el.label() == Some("Log Y"))
                .and_then(|el| el.checked());
            if checked != Some(expected) {
                bail!("unexpected Log Y checked state {checked:?}");
            }
            Ok(())
        };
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
    s.capture("22b-section-focus", "Overview", None, true, None, None)?;
    s.action("chart")?;
    // Changing pages removed the focused heading. The plot comes before the point limits.
    s.click_cell("Water temperature", 80, MouseButton::Left)?;
    s.tab_to("Maximum points", |el| {
        el.role() == Some(Role::Button) && el.label() == Some("Maximum points")
    })?;
    s.key("shift-tab")?;
    s.capture("22c-scatter-focus", "Log Y", None, true, None, None)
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
    s.capture("19c-columns-focus", "All Matching", None, true, None, None)?;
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
    s.capture("20a-secondary-focus", "Cancel", None, true, None, None)?;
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
    s.key("cmd-alt-shift-l")?;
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
    s.capture("41b-icon-focus", "2 filters", None, true, None, None)?;
    s.key("escape")?;
    s.click_label("2 sorts", Some(Role::Button))?;
    s.capture("42-sort-summary", "2 sorts", None, false, None, None)?;
    s.key("tab")?;
    s.capture("42a-sort-handle-focus", "2 sorts", None, true, None, None)?;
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
    s.capture(
        "29a-settings-focus",
        "Show row numbers",
        None,
        true,
        None,
        None,
    )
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
    s.capture(
        "30c-disclosure-focus",
        "Technical details",
        None,
        true,
        None,
        None,
    )?;
    s.capture_pending("30d-opening", "Retry")
}

fn workbook(s: &mut CaptureSession) -> Result<()> {
    s.tab_to("worksheet", |el| {
        el.role() == Some(Role::Tab) && el.label() == Some("First")
    })?;
    s.capture(
        "50-worksheet-focus",
        "First",
        Some(Role::Tab),
        true,
        None,
        None,
    )
}

fn large(s: &mut CaptureSession) -> Result<()> {
    if s.table_dimensions() != Some((2_000_000, 28)) {
        bail!("wrong Parquet fixture: {:?}", s.table_dimensions());
    }
    s.key("cmd-f")?;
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
    s.key("cmd-f")?;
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
