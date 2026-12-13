use super::column_labels;

#[test]
fn generated_labels_avoid_real_names_even_after_reordering() {
    let mut columns = crate::panels::tests::dataset().dataset().column_infos();
    columns[0].name = "Source row".into();
    columns[1].name = "Source row · column 1".into();
    columns[2].name = "Source row · column 1 (2)".into();
    let labels: Vec<_> = column_labels(columns.iter(), Some("Source row")).collect();
    let mut names = std::collections::HashSet::from(["Source row"]);
    for (_, label) in &labels {
        assert!(names.insert(label.as_ref()), "duplicate label {label}");
    }
    assert_eq!(labels[1].1.as_ref(), columns[1].name);
    assert_eq!(labels[2].1.as_ref(), columns[2].name);
    assert!(column_labels(columns.iter().rev(), Some("Source row")).eq(labels.into_iter().rev()));
}
