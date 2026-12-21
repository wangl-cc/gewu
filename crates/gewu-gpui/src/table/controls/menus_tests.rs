use gpui_kit::{Modifiers, test::TestWindowExt};

use super::{TableWindow, click, window};
use crate::{
    table::columns::fixture::col,
    ui_fixture::{click_open_item, menu_hints},
};

#[test]
fn cell_context_menu_copies_the_clicked_value_with_embedded_line_breaks() {
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("notes.csv");
    let text = format!(
        "{}\nsecond line, end",
        "資料, one row with long preview text\n".repeat(90)
    );
    std::fs::write(&path, format!("key,note\nother,\"{text}\"\n")).unwrap();
    let mut w = TableWindow::open(&path);
    w.click(w.cell(0, 0), Modifiers::default());
    let position = w.cell(0, 1);

    let open_menu = |w: &mut TableWindow| {
        w.ui.simulate_event(gpui_kit::MouseDownEvent {
            button: gpui_kit::MouseButton::Right,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        w.settle();
    };
    open_menu(&mut w);
    w.ui.update(|window, _| {
        let bounds = window.find("popup-menu").bounds();
        let mut menu = window.within("popup-menu");
        assert!(
            bounds.top() > position.y,
            "cell menu should open below the clicked line ({bounds:?} vs {position:?})"
        );
        let first = menu.find(0usize);
        assert_eq!(
            menu.within(0usize).find("menu-content").value(),
            Some("Copy Cell")
        );
        assert_eq!(
            menu.within(2usize).find("menu-content").value(),
            Some("View Cell…")
        );
        assert_eq!(
            first.bounds().size.height,
            crate::theme::metrics::MENU_ROW_HEIGHT
        );
    });
    w.keys("down enter");
    assert_eq!(w.clipboard().as_deref(), Some(text.as_str()));

    open_menu(&mut w);
    click_open_item(&mut w.ui, "View Cell…");
    w.settle();
    assert_eq!(w.selection().unwrap().head.column, col(1));
    let row_bottom = w.read(|table| {
        table.layouts.drawn().bounds.top()
            + gpui_kit::px(
                crate::table::HEADER_HEIGHT + table.layouts.drawn().vertical.row_top(1) as f32,
            )
    });
    let long = w.ui.update(|window, cx| {
        let preview = window.find("cell-preview").bounds();
        assert!(preview.top() >= row_bottom + gpui_kit::px(3.));
        let copy = window.find("copy-cell");
        assert!(copy.visible() && copy.bounds().center().y < window.viewport_size().height);
        assert!(window.try_find("close-dialog").is_none());
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("previous".into()));
        preview.size
    });
    click(&mut w, "copy-cell");
    assert_eq!(w.clipboard().as_deref(), Some(text.as_str()));
    w.keys("escape");
    w.ui.update(|window, _| assert!(window.try_find("cell-preview").is_none()));

    w.ui.simulate_event(gpui_kit::MouseDownEvent {
        button: gpui_kit::MouseButton::Left,
        position: w.cell(0, 0),
        modifiers: Modifiers::default(),
        click_count: 2,
        first_mouse: false,
    });
    w.settle();
    let short =
        w.ui.update(|window, _| window.find("cell-preview").bounds().size);
    assert!(
        short.width >= gpui_kit::px(160.) && short.width < long.width && short.height < long.height,
        "short {short:?}, long {long:?}"
    );
    w.click(w.header(0), Modifiers::default());
    w.ui.update(|window, _| assert!(window.try_find("cell-preview").is_none()));
}

#[test]
fn copy_selected_rows_shows_its_shortcut_once_and_copies_the_rows() {
    let mut w = window();
    w.click(w.cell(0, 0), Modifiers::default());
    let position = w.cell(0, 0);
    w.ui.simulate_event(gpui_kit::MouseDownEvent {
        button: gpui_kit::MouseButton::Right,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    w.settle();
    w.ui.update(|window, cx| {
        let binding = gpui_kit::component::kbd::Kbd::format(
            &gpui_kit::Keystroke::parse_with_os("secondary-c", cx.platform_info().os).unwrap(),
        );
        assert_eq!(menu_hints(window, "Copy Selected Rows"), [binding]);
        assert!(menu_hints(window, "Copy Cell").is_empty());
    });
    click_open_item(&mut w.ui, "Copy Selected Rows");
    w.settle();
    assert_eq!(w.clipboard().as_deref(), Some("keep\t2\tplain\r\n"));
}

#[test]
fn context_menus_never_come_closer_to_a_window_edge_than_the_margin() {
    use gpui_kit::{Bounds, point, px, size};

    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("columns.csv");
    std::fs::write(&path, "a,b,c,d,e,f,g,h\n1,2,3,4,5,6,7,8\n").unwrap();
    let mut w = TableWindow::open(&path);
    let window_size = size(px(640.), px(480.));
    w.ui.simulate_resize(window_size);
    w.settle();
    let row = w.cell(0, 0).y;
    let open_menu = |w: &mut TableWindow, x| {
        w.ui.simulate_event(gpui_kit::MouseDownEvent {
            button: gpui_kit::MouseButton::Right,
            position: point(x, row),
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        w.settle();
        let menu = w.ui.update(|window, _| window.find("popup-menu").bounds());
        w.keys("escape");
        menu
    };
    let inside = Bounds::new(Default::default(), window_size).inset(px(6.));
    let menu = open_menu(&mut w, px(120.));
    let offset = menu.right() - px(120.);
    // The menu's natural position stops short of the right edge, meets it or crosses it.
    for overflow in [-3., 0., 3., 60.] {
        let menu = open_menu(&mut w, window_size.width - offset + px(overflow));
        assert_eq!(menu.union(&inside), inside, "overflow {overflow}: {menu:?}");
    }
}

fn open_header_menu(w: &mut TableWindow) {
    open_header_menu_at(w, 0);
}

fn open_header_menu_at(w: &mut TableWindow, column: usize) {
    let point = w.header(column);
    w.ui.simulate_event(gpui_kit::MouseDownEvent {
        button: gpui_kit::MouseButton::Right,
        position: point,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    w.settle();
}

#[test]
fn header_menu_commands_apply_to_the_column_under_the_pointer_not_the_selection() {
    let mut w = window();
    w.click(w.cell(0, 0), Modifiers::default());
    let score = w.read(|t| t.columns()[col(1)].id);
    let choose = |w: &mut TableWindow, label: &str| {
        open_header_menu_at(w, 1);
        click_open_item(&mut w.ui, label);
        w.settle();
    };
    choose(&mut w, "Sort Descending");
    assert_eq!(
        w.read(|t| t
            .applied_query()
            .sorts()
            .iter()
            .map(|s| (s.column, s.descending))
            .collect::<Vec<_>>()),
        [(score, true)]
    );
    choose(&mut w, "Clear Column Sort");
    assert!(w.read(|t| t.applied_query().sorts().is_empty()));
    choose(&mut w, "Analyze Column");
    w.ui.update(|window, _| assert_eq!(window.find("Inspect column").value(), Some("score")));
    choose(&mut w, "Hide Column");
    assert!(w.read(|t| t.columns().position(score).is_none()));
    w.ui.update(|window, cx| {
        assert!(window.try_find("table-dialog").is_none());
        assert!(w.table.read(cx).focus.is_focused(window));
    });
}

#[test]
fn hiding_a_sorted_column_from_its_header_returns_to_the_grid() {
    let mut w = window();
    let group = w.read(|t| t.columns()[col(0)].id);
    w.click(w.header(0), Modifiers::default());
    for key in ["escape", "enter"] {
        open_header_menu(&mut w);
        click_open_item(&mut w.ui, "Hide Column");
        w.settle();
        w.ui.update(|window, _| {
            assert_eq!(window.find("dialog-title").label(), Some("Hide “group”?"));
        });
        w.keys(key);
        w.ui.update(|window, cx| {
            assert!(window.try_find("table-dialog").is_none());
            let table = w.table.read(cx);
            assert!(table.focus.is_focused(window));
            assert_eq!(table.columns().position(group).is_none(), key == "enter");
            assert_eq!(table.applied_query().sorts().is_empty(), key == "enter");
        });
    }
}

#[test]
fn unavailable_menu_commands_keep_their_names_and_are_skipped_by_keyboard_navigation() {
    let mut w = window();
    open_header_menu(&mut w);
    let header_bottom = w.read(|table| {
        table.layouts.drawn().bounds.top() + gpui_kit::px(crate::table::HEADER_HEIGHT)
    });
    w.ui.update(|window, cx| {
        assert!(window.find("popup-menu").bounds().top() >= header_bottom);
        let binding = gpui_kit::component::kbd::Kbd::format(
            &gpui_kit::Keystroke::parse_with_os("secondary-alt-f", cx.platform_info().os).unwrap(),
        );
        let hints = gpui_kit::base::test_support::texts(window);
        let filter = window.within("popup-menu").find(5usize).bounds();
        assert!(
            hints
                .iter()
                .any(|hint| hint.text() == binding && filter.contains(&hint.bounds().center())),
            "Filter Column must display its document shortcut"
        );
        let label = window
            .within("popup-menu")
            .within(2usize)
            .find("menu-content");
        assert_eq!(label.role(), Some(gpui_kit::Role::Label));
        assert_eq!(label.value(), Some("Clear Column Sort"));
    });
    // The first two rows offer sorting. The next available command is Filter Column,
    // beyond both unavailable clear commands and the separator.
    w.keys("down down down enter");
    w.ui.update(|window, _| assert!(window.find("filter-editor").visible()));
    assert!(w.read(|table| table.session.requested().sorts().is_empty()));
}

#[test]
fn leaving_the_window_dismisses_a_context_menu_and_restores_its_action_context() {
    let mut w = window();
    w.ui.update(|window, _| window.activate_window());
    w.settle();
    w.ui.update(|window, _| assert!(window.is_window_active()));
    open_header_menu(&mut w);
    w.ui.update(|window, _| assert!(window.find("popup-menu").visible()));
    w.ui.deactivate_window();
    w.settle();
    w.ui.update(|window, _| assert!(!window.is_window_active()));
    w.ui.update(|window, _| assert!(window.try_find("popup-menu").is_none()));
    w.ui.update(|window, _| window.activate_window());
    w.settle();
    let grid = w.read(|t| t.focus.clone());
    w.ui.update(|window, _| assert!(grid.is_focused(window)));
}
