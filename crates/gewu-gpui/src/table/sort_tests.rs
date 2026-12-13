use super::*;
use crate::table::columns::fixture::columns;

#[test]
fn cycling_the_primary_sort_preserves_other_rules_only_in_multi_sort() {
    let ids = columns(2, 80.).ids();
    let mut rules = Vec::new();
    for &column in &ids {
        SortEdit::Cycle {
            column,
            multiple: true,
        }
        .apply(&mut rules);
    }
    let first = ids[0];
    SortEdit::Cycle {
        column: first,
        multiple: true,
    }
    .apply(&mut rules);
    assert_eq!(rules, [
        ColumnSort {
            column: first,
            descending: true
        },
        ColumnSort {
            column: ids[1],
            descending: false
        },
    ]);
    SortEdit::Cycle {
        column: first,
        multiple: false,
    }
    .apply(&mut rules);
    assert!(rules.is_empty());
}

#[test]
fn replacement_keeps_direction_and_cannot_duplicate_a_column() {
    let ids = columns(3, 80.).ids();
    let mut rules = vec![
        ColumnSort {
            column: ids[0],
            descending: false,
        },
        ColumnSort {
            column: ids[1],
            descending: true,
        },
    ];
    let replace = |column| SortEdit::Choose {
        priority: Some(1),
        column,
    };
    replace(ids[0]).apply(&mut rules);
    assert_eq!(rules[1].column, ids[1]);
    replace(ids[2]).apply(&mut rules);
    assert_eq!(rules[1], ColumnSort {
        column: ids[2],
        descending: true
    });
}
