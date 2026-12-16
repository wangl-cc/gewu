use gpui_kit::{Modifiers, test::TestWindowExt};

use super::{TableWindow, click, window};
use crate::table::{
    columns::fixture::col,
    controls::{Panel, menus::menu_item},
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
        assert!((gpui_kit::px(24.)..=gpui_kit::px(26.)).contains(&first.bounds().size.height));
    });
    w.keys("down enter");
    assert_eq!(w.clipboard().as_deref(), Some(text.as_str()));

    open_menu(&mut w);
    w.ui.update(|window, cx| window.within("popup-menu").click(2usize, cx));
    w.settle();
    assert!(w.read(|table| matches!(
        &table.controls.panel,
        Some(Panel::Cell { value: Some(value), .. }) if value.as_ref() == text
    )));
    assert_eq!(w.selection().unwrap().head.column, col(1));
    let row_bottom = w.read(|table| {
        table.layout.bounds.top()
            + gpui_kit::px(crate::table::HEADER_HEIGHT + table.layout.vertical.row_top(1) as f32)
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
    assert!(w.read(|table| table.controls.panel.is_none()));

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
    assert!(w.read(|table| table.controls.panel.is_none()));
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
fn pressing_anywhere_in_a_menu_row_paints_the_full_row() {
    use std::{cell::Cell, rc::Rc};

    use gpui_kit::{
        MouseButton, MouseMoveEvent, TestAppContext, VisualTestContext, WindowOptions,
        component::menu::PopupMenu, point, px,
    };

    // Mount the production PopupMenu without the document's rounded clipping layer.
    // Fast's painted_quads() exposes the top-level scene only.
    let app = TestAppContext::single();
    let activations = Rc::new(Cell::new(0));
    let (handle, _) = app.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let activations = activations.clone();
            PopupMenu::build(window, cx, |menu, _, _| {
                menu.max_w(px(194.)).item(
                    menu_item("Sort Ascending", true, None)
                        .on_click(move |_, _, _| activations.set(activations.get() + 1)),
                )
            })
        })
        .unwrap()
    });
    let mut ui = VisualTestContext::from_window(handle, &app);
    for (i, inset) in [2., 18.].into_iter().enumerate() {
        let bounds = ui.update(|window, cx| {
            window.render_frame(cx);
            window.within("popup-menu").find(0usize).bounds()
        });
        let press = point(bounds.left() + px(inset), bounds.center().y);
        ui.simulate_event(MouseMoveEvent {
            position: press,
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        ui.run_until_parked();
        ui.simulate_mouse_down(press, MouseButton::Left, Modifiers::default());
        ui.update(|window, cx| {
            window.render_frame(cx);
            let fill = crate::theme::GewuPalette::get(cx).menu_pressed;
            let row = bounds.scale(window.scale_factor());
            assert!(
                window
                    .painted_quads()
                    .iter()
                    .any(|q| q.bounds == row && q.background.as_solid() == Some(fill)),
                "press {inset}pt from the row's left edge"
            );
        });
        ui.simulate_mouse_up(press, MouseButton::Left, Modifiers::default());
        ui.run_until_parked();
        assert_eq!(activations.get(), i + 1);
    }
    app.quit();
}

#[test]
fn header_menu_commands_apply_to_the_column_under_the_pointer_not_the_selection() {
    let mut w = window();
    w.click(w.cell(0, 0), Modifiers::default());
    let score = w.read(|t| t.data.columns[col(1)].id);
    // Rows in the header menu, counting separators.
    let choose = |w: &mut TableWindow, row: usize, label: &str| {
        open_header_menu_at(w, 1);
        w.ui.update(|window, cx| {
            let item = window.within("popup-menu").within(row).find("menu-content");
            assert_eq!(item.value(), Some(label));
            window.within("popup-menu").click(row, cx);
        });
        w.settle();
    };
    choose(&mut w, 1, "Sort Descending");
    assert_eq!(
        w.read(|t| t
            .data
            .applied_query()
            .sorts
            .iter()
            .map(|s| (s.column, s.descending))
            .collect::<Vec<_>>()),
        [(score, true)]
    );
    choose(&mut w, 2, "Clear Column Sort");
    assert!(w.read(|t| t.data.applied_query().sorts.is_empty()));
    choose(&mut w, 7, "Analyze Column");
    w.ui.update(|window, _| assert_eq!(window.find("Inspect column").value(), Some("score")));
    choose(&mut w, 10, "Hide Column");
    assert!(w.read(|t| t.data.columns.position(score).is_none()));
    w.ui.update(|window, cx| {
        assert!(window.try_find("table-dialog").is_none());
        assert!(w.table.read(cx).focus.is_focused(window));
    });
}

#[test]
fn hiding_a_sorted_column_from_its_header_returns_to_the_grid() {
    let mut w = window();
    let group = w.read(|t| t.data.columns[col(0)].id);
    w.click(w.header(0), Modifiers::default());
    for key in ["escape", "enter"] {
        open_header_menu(&mut w);
        w.ui.update(|window, cx| window.within("popup-menu").click(10usize, cx));
        w.settle();
        w.ui.update(|window, _| {
            assert_eq!(window.find("dialog-title").label(), Some("Hide “group”?"));
        });
        w.keys(key);
        w.ui.update(|window, cx| {
            assert!(window.try_find("table-dialog").is_none());
            let table = w.table.read(cx);
            assert!(table.focus.is_focused(window));
            assert_eq!(table.data.columns.position(group).is_none(), key == "enter");
            assert_eq!(table.data.applied_query().sorts.is_empty(), key == "enter");
        });
    }
}

#[test]
fn unavailable_menu_commands_keep_their_names_and_are_skipped_by_keyboard_navigation() {
    let mut w = window();
    open_header_menu(&mut w);
    let header_bottom =
        w.read(|table| table.layout.bounds.top() + gpui_kit::px(crate::table::HEADER_HEIGHT));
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
    assert!(w.read(|table| matches!(table.controls.panel, Some(Panel::Filter { .. }))));
    assert!(w.read(|table| table.data.requested_query().sorts.is_empty()));
}

#[test]
fn leaving_the_window_dismisses_a_context_menu_and_restores_its_action_context() {
    let mut w = window();
    w.ui.update(|window, _| window.activate_window());
    w.settle();
    w.ui.update(|window, _| assert!(window.is_window_active()));
    open_header_menu(&mut w);
    assert!(w.read(|t| t.controls.menu.is_some()));
    w.ui.deactivate_window();
    w.settle();
    w.ui.update(|window, _| assert!(!window.is_window_active()));
    assert!(w.read(|t| t.controls.menu.is_none()));
    w.ui.update(|window, _| window.activate_window());
    w.settle();
    let grid = w.read(|t| t.focus.clone());
    w.ui.update(|window, _| assert!(grid.is_focused(window)));
}
