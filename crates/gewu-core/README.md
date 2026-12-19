# gewu-core

Gewu's in-memory Rust engine reads a table into Arrow arrays. Callers can share immutable snapshots across threads and decide when a completed query should replace the displayed result.

## Working with a table

1. Open a `Dataset` and keep it in an `Arc`. Column IDs belong to that dataset.
2. Apply the complete set of filters to the dataset. The resulting `FilteredView` determines membership and owns the inputs to order-independent analyses. Relaxing a filter can bring back previously hidden rows.
3. Sort the filtered rows to get an `OrderedView` for display, Find and export. Changing only the sort lets you reuse the filtered view and its analyses. A `ViewRow` is a position in that order. Use a `SourceRow` to follow the same record across order changes.

For example, save these scores as `scores.csv` and run the Rust example from the same directory with the `csv` feature enabled.

```csv
name,score
Alex,4
Sam,8
Lee,9
```

```rust
use std::sync::Arc;

use gewu_core::{ColumnFilter, ColumnSort, Dataset, Filter, SourceRow, ViewRow};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = Arc::new(Dataset::open("scores.csv")?);
    let score = data.column_id("score").ok_or("missing score column")?;
    let passing = data.filter(&[ColumnFilter {
        column: score,
        filter: Filter::range(Some("5".into()), None, false),
    }])?;
    let ranked = passing.sort(&[ColumnSort {
        column: score,
        descending: true,
    }])?;

    assert_eq!(ranked.row_count(), 2);
    assert_eq!(ranked.source_row_at(ViewRow(0)), Some(SourceRow(2)));
    let name = data.column_id("name").ok_or("missing name column")?;
    let mut names = ranked.reader(name)?;
    assert_eq!(names.text(ViewRow(0))?, Some("Lee"));
    let preview = names.preview(ViewRow(1), 2)?;
    assert_eq!(preview.text, Some("Sa"));
    assert!(preview.truncated);
    Ok(())
}
```

Use `unfiltered()` or `unsorted()` to skip a step. Both share the existing data without allocating row indices. File reads and scans are synchronous. In a desktop application, run them off the UI thread and publish results only if the request is still current.

Reuse a reader for a column. Text borrows the source string or the reader’s formatting buffer until the next read. A null returns `None`, an empty string returns `Some("")` and an invalid row returns an error. Previews stop at a UTF-8 boundary and report truncation separately. Use `exact_filter_for_cell`, `ValueChoice::value` or the histogram’s native endpoints to filter by a selection. A rendered label can lose precision.

## Formats and reference

The default features are `parquet`, `csv` (CSV and TSV) and `xlsx`. Enable only the codecs you need. For example, a dependency declared at the workspace root can select just delimited text.

```toml
gewu-core = { path = "crates/gewu-core", default-features = false, features = ["csv"] }
```

Run `cargo doc --locked -p gewu-core --no-deps --open` for the Rust API. See [data types](../../docs/spec/data-types.md) for precision, [Find and filtering](../../docs/spec/search-and-filter.md) for query semantics and [file formats](../../docs/spec/file-formats.md) for conversion rules. The [development guide](../../DEVELOPMENT.md#test-and-lint) covers testing each codec independently.

## Benchmarks

From the repository root, generate the fixed-seed two-million-row sample once. Reuse it across runs and regenerate it when the [data generator](../../tools/data-gen) changes.

```sh
mkdir -p target/bench
cargo run --locked --release -p gewu-data-gen -- target/bench/sample.parquet 2000000
cargo bench --locked -p gewu-core --bench engine
cargo bench --locked -p gewu-core --bench find -- find_full_count
```

Set `GEWU_BENCH_FILE` to an absolute path to use another Parquet file. The engine benchmarks expect the generated schema. The Find full-count group searches every column and skips the default sample when it is absent.

Criterion writes reports to `target/criterion/`. To compare revisions, save a baseline before the change and repeat the run afterwards.

```sh
cargo bench --locked -p gewu-core --bench engine -- --save-baseline before
cargo bench --locked -p gewu-core --bench engine -- --baseline before
```
