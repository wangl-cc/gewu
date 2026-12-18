use super::{action, window};
use crate::actions::ExportTable;

#[test]
fn export_uses_the_displayed_snapshot_from_before_the_save_panel() {
    let mut w = window();
    w.filter_by_cell(0, 0);
    w.click_header_before_settling(1, 2);
    w.settle();
    assert_eq!(w.source_rows(), [4, 2, 0]);
    action(&mut w, ExportTable);
    assert!(w.app.did_prompt_for_new_path());
    w.ui.update(|window, cx| assert!(!window.is_action_available(&ExportTable, cx)));
    w.app.update(|cx| {
        w.table.update(cx, |t, cx| {
            assert!(t.edit_columns(gewu_app::ColumnEdit::Move { from: 2, to: 0 }, cx));
        })
    });
    w.keys("secondary-shift-l");
    assert_eq!(w.source_rows(), [1, 3, 4, 2, 0]);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("filtered.csv");
    w.app.simulate_new_path_selection(|_| Some(dest.clone()));
    w.settle();
    w.ui.update(|window, cx| assert!(window.is_action_available(&ExportTable, cx)));
    assert_eq!(
        std::fs::read_to_string(dest)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "group,score,note",
            "keep,9,marker-high",
            "keep,5,marker-low",
            "keep,2,plain"
        ]
    );
}

#[test]
fn export_writes_the_format_of_the_chosen_name_and_the_remembered_parquet_codec() {
    use gewu_core::ParquetCompression;

    let mut w = window();
    w.filter_by_cell(0, 0);
    let directory = tempfile::tempdir().unwrap();
    for (format, option) in [
        ("csv", None),
        ("tsv", None),
        ("xlsx", None),
        ("parquet", Some((ParquetCompression::Zstd, "ZSTD"))),
        ("parquet", Some((ParquetCompression::Snappy, "SNAPPY"))),
        ("parquet", Some((ParquetCompression::Gzip, "GZIP"))),
        ("parquet", Some((ParquetCompression::Brotli, "BROTLI"))),
        ("parquet", Some((ParquetCompression::Lz4, "LZ4_RAW"))),
        (
            "parquet",
            Some((ParquetCompression::Uncompressed, "UNCOMPRESSED")),
        ),
    ] {
        if let Some((codec, _)) = option {
            w.app.update(|cx| {
                crate::preferences::Preferences::update(cx, |p| p.parquet_compression = codec)
            });
        }
        w.keys("secondary-shift-e");
        assert!(w.app.did_prompt_for_new_path());
        let dest = directory.path().join(format!(
            "filtered-{}.{format}",
            option.map_or("rows", |o| o.1)
        ));
        w.app.simulate_new_path_selection(|_| Some(dest.clone()));
        w.settle();
        let result = gewu_core::Dataset::open(dest).unwrap();
        assert_eq!(result.n_rows(), 3);
        assert_eq!(result.column_infos().len(), 3);
        assert_eq!(result.format().extension(), format);
        if let Some((_, expected)) = option {
            let gewu_core::FileMetadata::Parquet { compression, .. } = result.metadata() else {
                panic!("missing Parquet metadata");
            };
            assert_eq!(compression.len(), 1);
            assert_eq!(compression[0].split('(').next(), Some(expected));
        }
    }
}
