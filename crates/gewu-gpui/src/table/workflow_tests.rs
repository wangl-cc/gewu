use gpui_kit::{ClipboardItem, Modifiers, test::TestWindowExt};

use super::{
    columns::fixture::cell,
    selection::Selection,
    ui_fixture::{highlights, workflow},
};

fn single(row: u64, column: usize) -> Option<Selection> {
    Some(Selection::single(cell(row, column)))
}

#[test]
fn only_bound_keys_reach_the_grid() {
    let mut w = workflow();
    w.click(w.cell(0, 0), Modifiers::default());
    w.app
        .write_to_clipboard(ClipboardItem::new_string("unchanged".into()));
    w.keys("cmd-shift-c ctrl-cmd-f");
    assert_eq!(w.clipboard().as_deref(), Some("unchanged"));
    assert!(
        !w.app
            .read(|cx| w.table.read(cx).find_bar().read(cx).is_open())
    );
}

#[test]
fn sorted_filtered_find_and_copy_use_the_displayed_result() {
    let mut w = workflow();
    w.filter_by_cell(0, 0);
    assert_eq!(w.source_rows(), [0, 2, 4]);
    w.click_header_before_settling(1, 2);
    w.settle();
    assert_eq!(w.source_rows(), [4, 2, 0]);

    w.keys("secondary-f");
    let empty_field =
        w.ui.update(|window, _| window.find("table-search").bounds());
    w.type_in_find("marker");
    assert_eq!(w.selection(), single(0, 2));
    w.ui.update(|window, _| {
        assert_eq!(
            window.find("table-search").description(),
            Some("Row 5 · note")
        );
        let count = window.find("find-count");
        assert_eq!(count.label(), Some("Match 1 of 2"));
        let field = window.find("table-search").bounds();
        assert_eq!(field, empty_field, "a query should not move the field");
        assert!(field.contains(&count.bounds().center()));
        assert!(window.try_find("find-notice").is_none());
    });
    let frame = w.frame();
    let cells = &frame.columns[2].cells;
    assert_eq!(cells.len(), 3);
    assert_eq!(highlights(&frame, &cells[0]), ["marker"]);
    assert_eq!(highlights(&frame, &cells[1]), ["marker"]);
    assert!(highlights(&frame, &cells[2]).is_empty());
    w.keys("secondary-g");
    assert_eq!(w.selection(), single(1, 2));
    w.ui.update(|window, _| assert_eq!(window.find("find-count").label(), Some("Match 2 of 2")));
    w.keys("secondary-g");
    assert_eq!(w.selection(), single(0, 2));
    w.ui.update(|window, _| {
        assert_eq!(
            window.find("table-search").description(),
            Some("Wrapped · Row 5 · note")
        );
        assert_eq!(window.find("find-notice").label(), Some("Wrapped"));
        assert_eq!(window.find("find-count").label(), Some("Match 1 of 2"));
    });
    w.keys("secondary-shift-g");
    assert_eq!(w.selection(), single(1, 2));
    w.keys("escape");
    assert!(w.ui.update(|window, cx| w.table.read(cx).focus.is_focused(window)));

    // Only the note cell is selected. Copy captures that row and all shown columns
    // even though clearing the filter replaces the query immediately afterwards.
    w.ui.update(|window, cx| {
        window.press("secondary-c", cx);
        window.press("secondary-shift-l", cx);
    });
    w.settle();
    assert_eq!(w.clipboard().unwrap(), "keep\t5\tmarker-low\r\n");
    assert_eq!(w.source_rows(), [1, 3, 4, 2, 0]);

    w.keys("secondary-f secondary-a");
    w.type_in_find("absent");
    w.ui.update(|window, _| {
        assert_eq!(
            window.find("table-search").description(),
            Some("No matches")
        );
        let notice = window.find("find-notice");
        let field = window.find("table-search").bounds();
        assert_eq!(notice.label(), Some("No matches"));
        assert!(window.try_find("find-count").is_none());
        assert!(field.contains(&notice.bounds().center()));
    });
    assert!(!w.app.read(|cx| w.table.read(cx).can_step_find(cx)));
    w.keys("escape");
    w.click(w.header(1), Modifiers::default());
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
}

#[test]
fn find_keeps_each_navigation_request_and_filters_compose_by_column() {
    let mut w = workflow();
    w.filter_by_cell(0, 0);
    w.filter_by_cell(1, 1);
    assert_eq!(w.source_rows(), [2]);
    w.keys("secondary-shift-l");
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
    w.click(w.cell(0, 0), Modifiers::default());
    w.ui.update(|window, cx| {
        window.dispatch_action(Box::new(crate::actions::FilterSelection), cx);
        window.press("secondary-f", cx);
    });
    w.settle();
    w.type_in_find("marker");
    assert_eq!(w.selection(), single(1, 2));
    w.ui.update(|window, cx| {
        for _ in 0..3 {
            window.press("secondary-g", cx);
        }
    });
    w.settle();
    assert_eq!(w.selection(), single(2, 2));
    w.ui.update(|window, _| assert_eq!(window.find("find-count").label(), Some("Match 2 of 2")));
}
