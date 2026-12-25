use gpui_kit::{Axis, Bounds, Point};

use super::{HEADER_HEIGHT, Layout, SCROLLBAR, VerticalScroll, size_, ui_fixture::ROW_HEIGHT};
use crate::table::{
    PAD,
    columns::fixture::{cell, col, columns},
    layout::{HeaderPart, HorizontalScroll, LaidColumn},
    scroll::Anchor,
};

fn laid(column: usize, x: f32, width: f32) -> LaidColumn {
    LaidColumn {
        column: col(column),
        x,
        width,
        right_aligned: false,
    }
}

#[test]
fn click_requires_a_painted_cell_but_drag_extends_to_the_edge() {
    let mut layout = Layout {
        bounds: gpui_kit::Bounds::new(Default::default(), size_(200., 200.)),
        viewport: size_(200., 200.),
        gutter: 24.,
        scroll_x: 194.,
        content_width: 100.,
        // Column 2 starts behind the frozen gutter.
        columns: vec![laid(2, -10., 80.), laid(3, 70., 60.)],
        vertical: VerticalScroll::new(2, ROW_HEIGHT.into(), 168.),
    };
    let first = cell(0, 2);
    let last = cell(1, 3);
    assert_eq!(layout.column_edges(col(2)..col(3)), Some((-10., 70.)));
    assert_eq!(layout.column_edges(col(0)..col(8)), Some((-10., 130.)));
    assert_eq!(layout.column_edges(col(4)..col(5)), None);
    assert_eq!(layout.cell_at(24., 32.), Some(first));
    assert_eq!(layout.cell_at(70., 64.), Some(last));
    for (x, y) in [(23., 32.), (24., 31.), (130., 48.), (80., 96.)] {
        assert_eq!(layout.cell_at(x, y), None);
    }
    assert_eq!(layout.drag_cell_at(-10., 0.), Some(first));
    assert_eq!(layout.drag_cell_at(300., 300.), Some(last));

    layout.vertical = VerticalScroll::new(100, ROW_HEIGHT.into(), 168.);
    layout.vertical.set_anchor(Anchor {
        row: 45,
        offset: 12.,
    });
    layout.columns[1].width = 180.;
    assert_eq!(layout.cell_at(70., 52.), Some(cell(46, 3)));
    assert_eq!(layout.cell_at(199., 52.), Some(cell(46, 3)));
    assert_eq!(layout.cell_at(200., 52.), None);
    assert_eq!(layout.cell_at(70., 200.), None);
    assert_eq!(layout.drag_cell_at(300., 300.), Some(cell(50, 3)));
}

#[test]
fn header_parts_share_one_funnel_and_divider_geometry() {
    let layout = Layout {
        bounds: Bounds::new(Default::default(), size_(400., 200.)),
        viewport: size_(400., 200.),
        gutter: 20.,
        scroll_x: 0.,
        content_width: 200.,
        columns: vec![laid(0, 20., 100.), laid(1, 120., 100.)],
        vertical: VerticalScroll::new(2, ROW_HEIGHT.into(), 168.),
    };
    let right = 120.;
    assert_eq!(layout.columns[0].funnel_left(), right - PAD - 11.);
    for (x, part) in [
        (19., None),
        (21., Some(HeaderPart::Title(col(0)))),
        (right - PAD - 16.5, Some(HeaderPart::Title(col(0)))),
        (right - PAD - 16., Some(HeaderPart::Funnel(col(0)))),
        (right - 4.5, Some(HeaderPart::Funnel(col(0)))),
        (right - 4., Some(HeaderPart::Divider(col(0)))),
        (right + 4., Some(HeaderPart::Divider(col(0)))),
        (right + 4.5, Some(HeaderPart::Title(col(1)))),
        (224., Some(HeaderPart::Divider(col(1)))),
        (224.5, None),
    ] {
        assert_eq!(layout.header_part_at(x), part, "at {x}");
    }
    assert_eq!(layout.divider_band(col(0)), Some((116., 124.)));
    assert_eq!(layout.divider_band(col(1)), Some((216., 224.)));
}

#[test]
fn a_right_aligned_header_has_its_funnel_on_the_left() {
    let number = LaidColumn {
        right_aligned: true,
        ..laid(1, 120., 100.)
    };
    let layout = Layout {
        bounds: Bounds::new(Default::default(), size_(400., 200.)),
        viewport: size_(400., 200.),
        gutter: 20.,
        scroll_x: 0.,
        content_width: 200.,
        columns: vec![laid(0, 20., 100.), number],
        vertical: VerticalScroll::new(2, ROW_HEIGHT.into(), 168.),
    };
    let left = 120.;
    assert_eq!(number.funnel_left(), left + PAD - 1.);
    for (x, part) in [
        // The funnels of a text column and the number column after it meet at the divider.
        (left - 4.5, HeaderPart::Funnel(col(0))),
        (left + 4., HeaderPart::Divider(col(0))),
        (left + 4.5, HeaderPart::Funnel(col(1))),
        (left + PAD + 16., HeaderPart::Funnel(col(1))),
        (left + PAD + 16.5, HeaderPart::Title(col(1))),
        (left + 95.5, HeaderPart::Title(col(1))),
        (left + 96., HeaderPart::Divider(col(1))),
    ] {
        assert_eq!(layout.header_part_at(x), Some(part), "at {x}");
    }
}

#[test]
fn number_columns_align_their_header_with_their_values() {
    let mut w = super::ui_fixture::workflow();
    let frame = w.frame();
    let aligned: Vec<_> = (frame.columns.iter().zip(&frame.layout.columns))
        .map(|(values, header)| (values.right_aligned, header.right_aligned))
        .collect();
    // The workflow table has a text, a number and another text column.
    assert_eq!(aligned, [(false, false), (true, true), (false, false)]);
}

#[test]
fn scrollbar_lanes_appear_only_for_overflow_including_overflow_induced_by_the_other_axis() {
    const ROWS: u64 = 256;
    const WIDTH: f32 = 100.;
    const GUTTER: f32 = 40.;
    let columns = columns(16, WIDTH);
    let scroll = VerticalScroll::new(ROWS, ROW_HEIGHT.into(), 0.);
    let fit_w = 16. * WIDTH + GUTTER;
    let fit_h = HEADER_HEIGHT + ROWS as f32 * ROW_HEIGHT;
    for (dw, dh, horizontal, vertical) in [
        (0., 0., false, false),
        (16., -1., false, true),
        (-1., 16., true, false),
        (6., -1., true, true),
        (-1., 6., true, true),
    ] {
        let outer = size_(fit_w + dw, fit_h + dh);
        let bounds = Bounds::new(Point::default(), outer);
        let layout = |auto_hide| {
            Layout::new(
                bounds,
                GUTTER,
                &columns.view(),
                &scroll,
                HorizontalScroll::Offset(0.),
                auto_hide,
            )
        };
        let always = layout(false);
        assert_eq!(always.scrollbar(Axis::Horizontal).is_some(), horizontal);
        assert_eq!(always.scrollbar(Axis::Vertical).is_some(), vertical);
        let reserved = size_(
            if vertical { SCROLLBAR } else { 0. },
            if horizontal { SCROLLBAR } else { 0. },
        );
        assert_eq!(always.viewport, outer - reserved);
        let overlay = layout(true);
        assert_eq!(overlay.viewport, outer);
        assert_eq!(overlay.scrollbar(Axis::Horizontal).is_some(), dw < 0.);
        assert_eq!(overlay.scrollbar(Axis::Vertical).is_some(), dh < 0.);
    }
}
