//! The visible cells of the canvas share their geometry and data with the accessibility tree.
//! Keeping keyboard focus on the grid lets the same selection drive keyboard and AX navigation.

use gpui_kit::*;

use super::{
    Cell, Frame, HEADER_HEIGHT, Selection, TableView, cache::CellValue, layout::LaidColumn,
};

pub(super) fn grid(table: &TableView, window: &Window) -> Stateful<Div> {
    let grid = div()
        .id("data-table")
        .relative()
        .role(Role::Grid)
        .aria_label("Data table");
    if !window.is_a11y_active() {
        return grid;
    }

    let row_count = table.data.row_count();
    let mut grid = grid
        .aria_column_count(table.data.columns().len())
        .aria_description(format!(
            "{}, {}",
            crate::counted(row_count, "row"),
            crate::counted(table.data.columns().len() as u64, "column")
        ));
    // AccessKit indices are zero-based. The column-header row occupies index zero.
    if let Some(count) = usize::try_from(row_count)
        .ok()
        .and_then(|n| n.checked_add(1))
    {
        grid = grid.aria_row_count(count);
    }

    grid
}

pub(super) fn rows(table: &mut TableView, frame: &Frame, cx: &Context<TableView>) -> AnyElement {
    let layout = &frame.layout;
    let mut headers = div()
        .id("column-headers")
        .role(Role::Row)
        .aria_row_index(0)
        .absolute()
        .top_0()
        .w_full()
        .h(px(HEADER_HEIGHT.min(layout.body_bottom()).max(0.)));
    for LaidColumn {
        column: index,
        x: left,
        width,
    } in layout.clipped_columns()
    {
        let column = &table.data.columns()[index];
        let id = column.id;
        let entity = cx.weak_entity();
        let mut header = div()
            .id(("column", id.into_raw()))
            .role(Role::ColumnHeader)
            .aria_column_index(index.index())
            .aria_label(table.data.columns().entry(index).label.clone())
            .absolute()
            .left(px(left))
            .w(px(width))
            .h_full()
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                _ = entity.update(cx, |table, cx| {
                    if table.data.columns().get(index).is_some_and(|c| c.id == id) {
                        window.focus(&table.focus, cx);
                        table.cycle_sort(index, false, cx);
                    }
                });
            });
        if let Some(sort) = table
            .data
            .applied_query()
            .sorts()
            .iter()
            .find(|s| s.column == id)
        {
            header = header.aria_description(if sort.descending {
                "Sorted descending"
            } else {
                "Sorted ascending"
            });
        }
        headers = headers.child(header);
    }
    let mut overlay = div().relative().size_full().child(headers);

    for frame_row in &frame.rows {
        let bottom = (frame_row.y + frame.style.row_height).min(layout.body_bottom());
        let top = frame_row.y.max(HEADER_HEIGHT);
        if top >= bottom {
            continue;
        }
        let row = frame_row.display;
        let source = frame_row.source;
        let mut row_node = div()
            .id(("source-row", source.0))
            .role(Role::Row)
            .aria_label(format!("Row {}", frame_row.label))
            .absolute()
            .top(px(top))
            .h(px(bottom - top))
            .w_full();
        if let Some(index) = usize::try_from(row.0).ok().and_then(|n| n.checked_add(1)) {
            row_node = row_node.aria_row_index(index);
        }
        for LaidColumn {
            column,
            x: left,
            width,
        } in layout.clipped_columns()
        {
            let cell = Cell { row, column };
            let text = match table.data.cell(cell) {
                Err(_) => continue,
                Ok(CellValue::Null) => SharedString::new_static("Missing value"),
                Ok(CellValue::Text(text)) if text.is_empty() => {
                    SharedString::new_static("Empty string")
                }
                Ok(CellValue::Text(text)) => text,
            };
            let id = table.data.columns()[column].id;
            let selected = table
                .grid
                .selection()
                .filter(|s| s.contains_row(row) && s.columns().contains(&column));
            let mut node = div()
                .id(("column", id.into_raw()))
                .role(Role::GridCell)
                .aria_column_index(column.index())
                .aria_label(format!(
                    "{}, row {}",
                    table.data.columns().entry(column).label,
                    frame_row.label
                ))
                .aria_value(text)
                .aria_selected(selected.is_some())
                .absolute()
                .left(px(left))
                .w(px(width))
                .h_full();
            if let Some(selection) = selected {
                if selection.head == cell {
                    node = node
                        .aria_active_descendant()
                        .aria_description(selection_description(selection));
                } else {
                    node = node.aria_description("Selected");
                }
            }
            for action in [AccessibleAction::Focus, AccessibleAction::Click] {
                let entity = cx.weak_entity();
                node = node.on_a11y_action(action, move |_, window, cx| {
                    _ = entity.update(cx, |table, cx| {
                        if table.data.view().source_row_at(row) == Some(source)
                            && table.data.columns().get(column).is_some_and(|c| c.id == id)
                        {
                            let layout = table.layout(cx);
                            table.set_selection(Some(Selection::single(cell)), cx);
                            table.reveal(cell, &layout);
                            window.focus(&table.focus, cx);
                            cx.notify();
                        }
                    });
                });
            }
            row_node = row_node.child(node);
        }
        overlay = overlay.child(row_node);
    }
    overlay.into_any_element()
}

fn selection_description(selection: &Selection) -> SharedString {
    if selection.is_single() {
        return SharedString::new_static("Selected");
    }
    if selection.anchor == selection.head {
        return format!("{} rows selected", selection.row_count()).into();
    }
    let rows = selection.rectangle_rows();
    let columns = selection.columns();
    format!(
        "Selected display rows {} through {}, columns {} through {}",
        rows.start + 1,
        rows.end,
        columns.start.index() + 1,
        columns.end.index(),
    )
    .into()
}
