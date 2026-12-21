# Architecture

Gewu’s crates are internal to the desktop application. Core defines what a query means. App decides which result is current. GPUI schedules the work and displays one consistent snapshot.

## Ownership

| Layer | Owns |
| --- | --- |
| [gewu-core](../../crates/gewu-core/src) | In-memory Arrow data, [file formats](../spec/file-formats.md), [value semantics](../spec/data-types.md), query execution, Find, statistics and output encoding |
| [gewu-app](../../crates/gewu-app/src) | Import and query sessions, applied snapshots, column labels and order, analysis reuse and Find navigation |
| [gewu-gpui](../../crates/gewu-gpui/src) | Windows, task execution, input, selection, editor drafts, layout and desktop services |

GPUI uses App and Core directly. App depends on Core. Both model crates run without GPUI.

## Publishing a result

A document window owns one canonical path. Its [import session](../../crates/gewu-app/src/import.rs) identifies a read by options and source revision. Reloading or exporting to that path invalidates older reads. A successful import replaces the table and its session together.

A filter editor owns its draft. Applying an edit changes the request in [TableSession](../../crates/gewu-app/src/table.rs). The grid, Inspector, Find, copy and export read from the same committed `TableSnapshot`, which pairs the applied query and rows with the visible column IDs in display order.

A document runs at most one import and one table query at a time. Each session coalesces pending requests. Only the current request can publish a result or error. A failed replacement keeps the displayed data. A superseded query can still supply filtered rows for a subsequent sort.

The foreground session alone writes the column order. Workers return rows, so they cannot undo a column move. If a column in a group has a filter or sort key, the entire hide operation waits for that condition to be removed. See [filtering and sorting](../spec/search-and-filter.md#filtering-and-sorting).

## Identity and lifetime

- **Data.** An `OrderedView` retains its `FilteredView`, which retains the `Dataset`. Filtering selects source rows. Sorting changes their order. A source row or column ID belongs to a dataset, while a display position belongs to a particular ordering.
- **Analysis.** The [analysis cache](../../crates/gewu-app/src/analysis.rs) belongs to the filtered result. Inspector and filter workers can share a scan without retaining an obsolete sort order. Find depends on both row and column order and resumes against the settled snapshot.
- **Rendering.** Painting, input and accessibility use the same [grid layout](../../crates/gewu-gpui/src/table/layout.rs). Changing rows or columns invalidates painted and queued hit targets. Previews are bounded. Operations that need complete values read the source column.
- **Output.** Copy and export capture the projected columns and row order up front. Clipboard requests compete across windows, with the latest taking priority. A file export belongs to the document and can outlive its table. It pins the original file and serializes cancellation with the final rename.

## Desktop services

The [platform layer](../../crates/gewu-gpui/src/platform) isolates native calls. Tests and capture tools use portable services. The [update library](app-updates.md) verifies and installs releases. The shell owns scheduling and user decisions.

Settings and application state have separate file locks. Writers read the latest file under lock, merge the intended edits and replace it atomically. Failed saves preserve the previous file and working settings.
