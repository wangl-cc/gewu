use super::*;

#[test]
fn replacing_and_removing_conditions_preserves_filter_order_and_sort_priority() {
    let [a, b, c] = [0, 1, 2].map(ColumnId::from_raw);
    let mut query = TableQuery::default();
    for column in [c, a, b] {
        query.set_filter(column, Filter::OnlyNulls);
    }
    for column in [b, a, b] {
        query.edit_sort(SortEdit::SetDirection(ColumnSort {
            column,
            descending: true,
        }));
    }
    query.set_filter(b, Filter::NotNull);
    assert_eq!(query.filter(b), Some(&Filter::NotNull));
    assert_eq!(
        query.filters().iter().map(|f| f.column).collect::<Vec<_>>(),
        [a, b, c]
    );
    query.remove_filter(b);
    query.remove_filter(b);
    assert_eq!(query.filter(b), None);
    assert_eq!(
        query.filters().iter().map(|f| f.column).collect::<Vec<_>>(),
        [a, c]
    );
    query.clear_filters();
    assert_eq!(query.filters(), []);
    assert_eq!(
        query.sorts().iter().map(|s| s.column).collect::<Vec<_>>(),
        [b, a]
    );
}
