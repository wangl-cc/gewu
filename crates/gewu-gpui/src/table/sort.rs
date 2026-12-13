//! Edits to the requested sort priority list, shared by the header, menus and sort editor.
use gewu_core::{ColumnId, ColumnSort};

pub(super) enum SortEdit {
    Cycle {
        column: ColumnId,
        multiple: bool,
    },
    SetDirection(ColumnSort),
    Choose {
        priority: Option<usize>,
        column: ColumnId,
    },
    MoveBy {
        column: ColumnId,
        step: isize,
    },
    MoveTo {
        column: ColumnId,
        target: ColumnId,
    },
    Remove(ColumnId),
    Clear,
}

impl SortEdit {
    pub(super) fn apply(self, rules: &mut Vec<ColumnSort>) {
        let position = |id| rules.iter().position(|rule| rule.column == id);
        match self {
            Self::Cycle { column, multiple } => {
                // Read the previous direction before a single-column click drops other rules.
                let next = match position(column).map(|i| rules[i].descending) {
                    None => Some(false),
                    Some(false) => Some(true),
                    Some(true) => None,
                };
                if !multiple {
                    rules.clear();
                }
                if let Some(descending) = next {
                    set_direction(rules, ColumnSort { column, descending });
                } else {
                    rules.retain(|rule| rule.column != column);
                }
            }
            Self::SetDirection(rule) => set_direction(rules, rule),
            Self::Choose { priority, column } => {
                if position(column).is_some() {
                    return;
                }
                if let Some(index) = priority {
                    if let Some(rule) = rules.get_mut(index) {
                        rule.column = column;
                    }
                } else {
                    rules.push(ColumnSort {
                        column,
                        descending: false,
                    });
                }
            }
            Self::MoveBy { column, step } => {
                if let Some(from) = position(column)
                    && let Some(to) = from.checked_add_signed(step).filter(|&i| i < rules.len())
                {
                    rules.swap(from, to);
                }
            }
            Self::MoveTo { column, target } => {
                if let (Some(from), Some(to)) = (position(column), position(target)) {
                    let rule = rules.remove(from);
                    rules.insert(to, rule);
                }
            }
            Self::Remove(column) => rules.retain(|rule| rule.column != column),
            Self::Clear => rules.clear(),
        }
    }
}

fn set_direction(rules: &mut Vec<ColumnSort>, rule: ColumnSort) {
    if let Some(existing) = rules.iter_mut().find(|r| r.column == rule.column) {
        *existing = rule;
    } else {
        rules.push(rule);
    }
}

#[cfg(test)]
#[path = "sort_tests.rs"]
mod tests;
