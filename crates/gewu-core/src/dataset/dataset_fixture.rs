use std::sync::Arc;

use arrow::array::{ArrayRef, Float64Array, Int64Array, RecordBatch, StringArray};

use super::{Dataset, FileMetadata, FileType, file};

/// Exercise dataset validation and view semantics without invoking a file codec.
/// Tests that depend on file identity or metadata must open a real file.
pub(crate) fn from_columns(columns: Vec<(&str, ArrayRef)>) -> Arc<Dataset> {
    let batch = RecordBatch::try_from_iter(columns).unwrap();
    Arc::new(
        Dataset::from_loaded(
            file::Source::capture(Default::default(), &tempfile::tempfile().unwrap()).unwrap(),
            FileType::Csv,
            file::LoadedFile {
                batch,
                metadata: FileMetadata::Delimited,
            },
        )
        .unwrap(),
    )
}

pub(crate) fn sample() -> Arc<Dataset> {
    let names: ArrayRef = Arc::new(StringArray::from(vec!["a", "b", "c", "d", "e", "f"]));
    let labels: ArrayRef = Arc::new(StringArray::from(vec![
        Some("cat"),
        Some("dog"),
        None,
        Some("cat"),
        Some("bird"),
        Some("dog"),
    ]));
    let prices: ArrayRef = Arc::new(Float64Array::from(vec![
        Some(3.5),
        Some(1.0),
        Some(9.0),
        None,
        Some(2.25),
        Some(7.0),
    ]));
    let ids: ArrayRef = Arc::new(Int64Array::from(vec![10, 20, 30, 40, 50, 60]));
    from_columns(vec![
        ("name", names),
        ("label", labels),
        ("price", prices),
        ("id", ids),
    ])
}
