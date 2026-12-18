use super::column_labels;

#[test]
fn generated_labels_avoid_real_names_even_after_reordering() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("columns.csv");
    std::fs::write(
        &path,
        "Source row,Source row · column 1,Source row · column 1 (2)\n",
    )
    .unwrap();
    let columns = gewu_core::Dataset::open(path).unwrap().column_infos();
    let labels: Vec<_> = column_labels(columns.iter(), Some("Source row")).collect();
    let mut names = std::collections::HashSet::from(["Source row"]);
    for (_, label) in &labels {
        assert!(names.insert(label.as_ref()), "duplicate label {label}");
    }
    assert_eq!(labels[1].1.as_ref(), columns[1].name);
    assert_eq!(labels[2].1.as_ref(), columns[2].name);
    assert!(column_labels(columns.iter().rev(), Some("Source row")).eq(labels.into_iter().rev()));
}
