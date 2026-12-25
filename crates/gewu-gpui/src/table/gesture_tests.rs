use std::{fmt::Write, fs};

use gewu_app::ColumnEdit;
use gpui_kit::{
    InputEvent, Modifiers, MouseButton, MouseDownEvent, OperatingSystem, Pixels, PlatformInput,
    Point, ScrollDelta, ScrollEvent, TouchPhase, point, px, size, test::TestWindowExt,
};

use super::{
    HEADER_HEIGHT,
    ui_fixture::{ROW_HEIGHT, TableWindow, workflow},
};
use crate::table::{
    columns::fixture::{cell, col},
    selection::Selection,
};

const ROWS: u64 = 256;
const COLUMNS: usize = 16;

fn sample_cell(row: u64, column: usize) -> u64 {
    // Give one column enough digits for a font-size change to affect its width.
    let scale = if column == 2 { 10_000_000 } else { 1 };
    row * column as u64 * scale
}

fn drag(window: &mut TableWindow, from: Point<Pixels>, to: Point<Pixels>) {
    let modifiers = Modifiers::default();
    window
        .ui
        .simulate_mouse_down(from, MouseButton::Left, modifiers);
    window
        .ui
        .simulate_mouse_move(to, MouseButton::Left, modifiers);
    window
        .ui
        .simulate_mouse_up(to, MouseButton::Left, modifiers);
    window.settle();
}

/// Dispatch this directly to keep the normal pointer helpers from drawing before the press.
fn press(button: MouseButton, position: Point<Pixels>) -> PlatformInput {
    PlatformInput::MouseDown(MouseDownEvent {
        button,
        position,
        click_count: 1,
        ..Default::default()
    })
}

fn wheel(window: &mut TableWindow, dx: f32, dy: f32) {
    window.ui.simulate_event(ScrollEvent {
        position: window.cell(
            window.read(|t| t.layouts.drawn().vertical.anchor().row),
            window.read(|t| t.layouts.drawn().columns[0].column.index()),
        ),
        delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
}

fn open() -> (tempfile::TempDir, TableWindow) {
    let (directory, path) = sample();
    let window = TableWindow::open(&path);
    (directory, window)
}

fn sample() -> (tempfile::TempDir, std::path::PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("gestures.csv");
    let mut text = (1..=COLUMNS)
        .map(|c| format!("c{c}"))
        .collect::<Vec<_>>()
        .join(",");
    for r in 1..=ROWS {
        text.push('\n');
        for c in 1..=COLUMNS {
            if c > 1 {
                text.push(',');
            }
            write!(text, "{}", sample_cell(r, c)).unwrap();
        }
    }
    fs::write(&path, text).unwrap();
    (directory, path)
}

#[test]
fn jumped_frames_show_the_ordered_values_and_source_row_numbers_immediately() {
    let (_files, mut w) = open();
    w.click(w.header(0), Modifiers::default());
    w.click(w.header(0), Modifiers::default());
    for row in [129, 5, ROWS - 1, 67, 0, 215] {
        w.ui.update(|window, cx| {
            w.table.update(cx, |t, cx| {
                t.scroll_to_row(row);
                let geometry = t.prepare_grid_layout(t.layouts.drawn().bounds, window, cx);
                let rows = geometry.layout.vertical.visible_rows();
                let view = t.view().clone();
                let count = (rows.end - rows.start) as u32;
                let expected_rows = view
                    .source_rows(gewu_core::ViewRow(rows.start), count)
                    .map(|r| r.0)
                    .collect::<Vec<_>>();
                let frame = t.build_frame(geometry.layout, cx);
                assert_eq!(frame.rows.len(), expected_rows.len());
                for (frame_row, source) in frame.rows.iter().zip(expected_rows) {
                    assert_eq!(frame_row.source.0, source);
                    assert_eq!(
                        frame_row.label.as_ref(),
                        (source + t.prefs.row_number_base).to_string()
                    );
                }
                for (laid, painted) in frame.layout.columns.iter().zip(frame.columns) {
                    let column = &laid.column;
                    let mut reader = view.reader(t.columns()[*column].id).unwrap();
                    assert_eq!(painted.cells.len(), count as usize);
                    for (offset, cell) in painted.cells.iter().enumerate() {
                        let value = reader
                            .text(gewu_core::ViewRow(rows.start + offset as u64))
                            .unwrap();
                        assert_eq!(cell.missing, value.is_none());
                        assert_eq!(cell.text.as_ref(), value.unwrap_or("null"));
                    }
                }
            })
        });
    }
}

#[test]
fn selection_uses_the_column_widths_measured_for_this_frame() {
    let (_files, mut w) = open();
    w.click(w.cell(0, 2), Modifiers::default());
    let previous = w.header_bounds(1).size.width;
    w.app
        .update(|cx| crate::preferences::Preferences::update(cx, |p| p.font_size = 20.));
    w.ui.update(|window, cx| {
        w.table.update(cx, |table, cx| {
            let geometry = table.prepare_grid_layout(table.layouts.drawn().bounds, window, cx);
            assert!(px(geometry.layout.laid(col(1)).unwrap().width) > previous);
            let laid = *geometry.layout.laid(col(2)).unwrap();
            let (left, width) = (laid.x, laid.width);
            let frame = table.build_frame(geometry.layout, cx);
            let bounds = frame.head.unwrap();
            assert_eq!(bounds.left(), px(left));
            assert_eq!(bounds.size.width, px(width));
            assert_eq!(frame.selection_bounds().collect::<Vec<_>>(), [bounds]);
        });
    });
}

#[test]
fn a_hidden_header_cannot_receive_a_context_click_before_repaint() {
    let mut w = workflow();
    let position = w.header(2);
    w.ui.update(|window, cx| {
        w.table.update(cx, |table, cx| {
            let last = table.columns()[col(2)].id;
            assert!(table.edit_columns(ColumnEdit::Hide([last].into()), cx));
        });
        window.dispatch_event(press(MouseButton::Right, position), cx);
        assert!(w.table.read(cx).focus.is_focused(window));
    });
}

#[test]
fn a_queued_frame_cannot_select_a_different_column_after_reordering() {
    let (_files, mut w) = open();
    let position = w.cell(0, 0);
    w.ui.update(|window, cx| {
        w.table.update(cx, |table, _| table.scroll_to_row(5));
        window.render_frame(cx);
        // Replace the order while the painted layout still awaits its deferred commit.
        w.table.update(cx, |table, cx| {
            assert!(table.layouts.painted_slot().borrow().is_some());
            let edit = ColumnEdit::Move { from: 0, to: 1 };
            assert!(table.edit_columns(edit, cx));
        });
        window.dispatch_event(press(MouseButton::Left, position), cx);
    });
    assert!(w.selection().is_none());
    w.settle();
    w.click(position, Modifiers::default());
    assert_eq!(w.selection(), Some(Selection::single(cell(5, 0))));
}

#[test]
fn grid_geometry_is_committed_after_drawing_and_used_for_the_next_click() {
    use crate::table::columns::ColumnWidth;

    let (_files, mut w) = open();
    let previous = w.read(|table| table.layouts.drawn().clone());
    w.app
        .update(|cx| crate::preferences::Preferences::update(cx, |p| p.font_size = 20.));
    let last = col(COLUMNS - 1);
    let click = previous.bounds.origin
        + point(
            px(previous.body_right() - super::MIN_COLUMN / 2.),
            px(HEADER_HEIGHT + ROW_HEIGHT / 2.),
        );
    w.ui.update(|window, cx| {
        // Scroll to the far right, where layout must measure a new column.
        window.dispatch_event(
            ScrollEvent {
                position: click,
                delta: ScrollDelta::Pixels(point(
                    px(-previous.content_width),
                    px(-128. * ROW_HEIGHT),
                )),
                touch_phase: TouchPhase::Moved,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        {
            let table = w.table.read(cx);
            assert_eq!(table.layouts.drawn().vertical.anchor().row, 0);
            assert!(table.layouts.drawn().laid(last).is_none());
            assert!(table.columns().entry(last).width == ColumnWidth::Unmeasured);
        }
        // Dispatch within the same app update, before GPUI can flush the deferred commit.
        window.dispatch_event(press(MouseButton::Left, click), cx);
    });
    w.read(|table| {
        assert_eq!(table.layouts.drawn().vertical.anchor().row, 128);
        assert!(matches!(
            table.columns().entry(last).width,
            ColumnWidth::Measured(_)
        ));
        assert_eq!(
            table.layouts.drawn().laid(last).unwrap().width,
            table.columns().width(last)
        );
    });
    assert_eq!(
        w.selection(),
        Some(Selection::single(cell(128, COLUMNS - 1)))
    );
}

#[test]
fn pointer_and_keyboard_input_reach_the_selection_and_copy() {
    let (_files, mut w) = open();
    w.click(w.cell(2, 0), Modifiers::default());
    w.click(w.cell(5, 2), Modifiers {
        shift: true,
        ..Default::default()
    });
    assert_eq!(w.ranges(), Some((2..6, 0..3)));
    let from = w.cell(1, 0);
    let to = w.cell(4, 1);
    drag(&mut w, from, to);
    assert_eq!(w.ranges(), Some((1..5, 0..2)));
    w.keys("shift-down shift-down shift-right");
    assert_eq!(w.ranges(), Some((1..7, 0..3)));
    w.keys("secondary-c");
    let expected = (2..=7)
        .map(|r| {
            (1..=COLUMNS)
                .map(|c| sample_cell(r, c).to_string())
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\r\n")
        + "\r\n";
    assert_eq!(w.clipboard().unwrap(), expected);
    w.keys("end");
    assert_eq!(w.selection().unwrap().head.row.0, ROWS - 1);
    assert!(w.read(|t| {
        t.layouts
            .drawn()
            .vertical
            .visible_rows()
            .contains(&(ROWS - 1))
    }));
    w.keys("secondary-a");
    assert_eq!(w.ranges(), Some((0..ROWS, 0..COLUMNS)));
}

#[test]
fn selected_columns_keep_their_header_and_filter_affordance_when_rows_scroll_offscreen() {
    let (_files, mut w) = open();
    w.click(w.cell(0, 0), Modifiers::default());
    w.click(w.cell(1, 1), Modifiers {
        shift: true,
        ..Default::default()
    });
    wheel(&mut w, 0., -640.);
    w.settle();
    w.ui.update(|window, cx| {
        w.table.update(cx, |table, cx| {
            let geometry = table.prepare_grid_layout(table.layouts.drawn().bounds, window, cx);
            let frame = table.build_frame(geometry.layout, cx);
            assert!(frame.selection_bounds().next().is_none());
            assert!(frame.rows.iter().all(|row| !row.selected));
            for header in &frame.header[..2] {
                assert!(header.selected);
                assert_eq!(header.funnel, Some(false));
            }
            assert!(!frame.header[2].selected);
            assert!(frame.header[2].funnel.is_none());
        })
    });
}

#[test]
fn resizing_autofit_wheel_scrollbars_and_sorting_reach_the_table() {
    let (_files, mut w) = open();
    let normal = Modifiers::default();
    let initial = w.header_bounds(0).size.width.as_f32();
    let divider = w.divider(0);
    let end = divider + point(px(60.), px(0.));
    drag(&mut w, divider, end);
    assert_eq!(w.header_bounds(0).size.width.as_f32(), initial + 60.);
    let automatic = w.header_bounds(1).size.width.as_f32();
    w.app
        .update(|cx| crate::preferences::Preferences::update(cx, |p| p.font_size = 20.));
    w.settle();
    assert_eq!(w.header_bounds(0).size.width.as_f32(), initial + 60.);
    assert!(w.header_bounds(1).size.width.as_f32() > automatic);
    w.app
        .update(|cx| crate::preferences::Preferences::update(cx, |p| p.font_size = 12.));
    w.settle();
    w.ui.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: end,
        modifiers: normal,
        click_count: 2,
        first_mouse: false,
    });
    w.ui.simulate_mouse_up(end, MouseButton::Left, normal);
    w.settle();
    assert!(w.header_bounds(0).size.width.as_f32() < initial + 60.);

    wheel(&mut w, 0., -2. * ROW_HEIGHT);
    w.settle();
    assert_eq!(w.read(|t| t.layouts.drawn().vertical.anchor().row), 2);
    let (thumb, bottom) = w.read(|t| {
        let bar = t
            .layouts
            .drawn()
            .scrollbar(gpui_kit::Axis::Vertical)
            .unwrap();
        let origin = t.layouts.drawn().bounds.origin;
        (
            origin + bar.thumb.center(),
            origin + point(bar.thumb.center().x, bar.track.bottom()),
        )
    });
    drag(&mut w, thumb, bottom);
    assert_eq!(w.read(|t| t.layouts.drawn().vertical.fraction()), 1.);

    assert!(
        w.read(|t| t.layouts.drawn().column_left(col(COLUMNS - 1)))
            .is_none()
    );
    wheel(&mut w, -10_000., 0.);
    w.settle();
    let header = w.header(COLUMNS - 1);
    w.click(header, normal);
    assert_eq!(
        w.read(|t| t.applied_query().sorts()[0].column),
        w.read(|t| t.columns()[col(COLUMNS - 1)].id)
    );
    w.click(header, normal);
    assert_eq!(
        w.read(|t| t.view().source_row_at(gewu_core::ViewRow(0))),
        Some(gewu_core::SourceRow(ROWS - 1))
    );
}

#[test]
fn dragging_a_header_moves_the_column_without_sorting_or_losing_selection() {
    let (_files, mut w) = open();
    w.click(w.header(1), Modifiers::default());
    w.click(w.cell(3, 0), Modifiers::default());
    let ids = w.read(|t| t.snapshot().columns().ids().to_vec());
    let view = w.read(|t| t.view().clone());
    let (from, to) = (w.header(0), w.header(2));
    drag(&mut w, from, to);
    assert_eq!(w.read(|t| t.snapshot().columns().ids()[..3].to_vec()), [
        ids[1], ids[2], ids[0]
    ]);
    assert_eq!(w.selection().unwrap().head, cell(3, 2));
    assert!(w.read(|t| std::sync::Arc::ptr_eq(&view, t.view())));
    let (from, to) = (w.header(2), w.header(0));
    drag(&mut w, from, to);
    w.read(|t| assert_eq!(t.snapshot().columns().ids(), ids));
    assert_eq!(w.selection().unwrap().head, cell(3, 0));
}

#[test]
fn primary_modifier_click_toggles_rows_and_copy_keeps_display_order() {
    // Command on macOS; Control on Linux and Windows, where Super belongs to the desktop.
    for os in [
        OperatingSystem::Mac,
        OperatingSystem::Linux,
        OperatingSystem::Windows,
    ] {
        let (_files, path) = sample();
        let mut w = TableWindow::open_on(&path, os);
        w.click(w.header(0), Modifiers::default());
        w.click(w.header(0), Modifiers::default());
        let toggle = if os == OperatingSystem::Mac {
            Modifiers::command()
        } else {
            Modifiers::control()
        };
        w.click(w.cell(2, 0), Modifiers::default());
        w.click(w.cell(0, 0), toggle);
        let copied = |w: &mut TableWindow| {
            w.keys("secondary-c");
            w.clipboard()
                .unwrap()
                .lines()
                .map(|line| line.split('\t').next().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(copied(&mut w), ["256", "254"], "{os:?}");
        w.click(w.cell(1, 0), toggle);
        assert_eq!(copied(&mut w), ["256", "255", "254"], "{os:?}");
        w.click(w.cell(1, 0), toggle);
        assert_eq!(copied(&mut w), ["256", "254"], "{os:?}");
        w.click(w.cell(0, 0), toggle);
        assert_eq!(copied(&mut w), ["254"], "{os:?}");
        w.click(w.cell(2, 0), toggle);
        assert!(w.selection().is_none(), "{os:?}");
    }
}

#[test]
fn resizing_below_the_header_and_gutter_restores_the_same_selection() {
    let mut w = workflow();
    w.click(w.cell(2, 1), Modifiers::default());
    let selected = w.selection();
    w.ui.simulate_resize(size(px(14.), px(14.)));
    w.settle();
    w.ui.simulate_resize(size(px(680.), px(420.)));
    w.settle();
    assert_eq!(w.selection(), selected);
    w.keys("secondary-c");
    assert_eq!(w.clipboard().unwrap().lines().count(), 1);
}

#[test]
fn row_stripes_run_under_the_scrollbar_to_the_edge_of_the_grid() {
    let (_dir, mut w) = open();
    let (grid, body_right) = w.read(|t| {
        let layout = t.layouts.drawn();
        (layout.bounds, layout.body_right())
    });
    assert!(
        px(body_right) < grid.size.width,
        "the scrollbar keeps a lane of its own"
    );
    let right = w.ui.update(|window, cx| {
        window.render_frame(cx);
        let stripe = crate::theme::GewuPalette::get(cx).stripe;
        window
            .painted_quads()
            .iter()
            .find(|quad| quad.background.as_solid() == Some(stripe))
            .map(|quad| {
                quad.bounds.intersect(&quad.content_mask.bounds).right() / window.scale_factor()
            })
            .expect("a striped row")
    });
    assert_eq!(px(right.0), grid.right());
}
