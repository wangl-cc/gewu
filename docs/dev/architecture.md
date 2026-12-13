# Architecture

Gewu decodes an opened table into immutable Arrow arrays. Filters select source rows and sorting orders that selection. The UI formats only requested cells from the displayed result. Dependency direction is `gewu-gpui → gewu-app → gewu-core`; the UI also uses Core types directly.

| Owner | State and responsibility |
| --- | --- |
| `gewu-core` | `Dataset`, `FilteredView` and `OrderedView`, typed filtering and Find, sorting, formatting, analysis kernels, file readers and writers. |
| `gewu-app` | `AppliedView` ties a query to its dataset, filtered analyses and ordered rows. `QuerySession` compares filters in column-ID order and preserves sort-key priority. It coalesces edits while a job runs. An unchanged query retains its view, and a sort-only change retains its analyses. `FindSession` searches one captured display order: it coalesces navigation while a step runs, counts matches, caches highlights for the visible rows and decides which match spans a displayed cell shows. |
| `gewu-gpui` | File windows, asynchronous tasks, visible column order, focus, selection, filter drafts, chart controls, canvas painting, unified JSON settings/state persistence and platform interaction. |

The `gewu-gpui` crate lives under `crates/gewu-gpui` and isolates its small macOS AppKit/Foundation FFI surface (`platform::macos`) under `#![deny(unsafe_code, clippy::undocumented_unsafe_blocks)]`, handling the native open panel and its selection delegate, the export save panel with its format menu, pasteboard writes, system display contrast observation, and AppKit recent-document notifications. `platform` also stores `settings.json` and `state.json` and runs the bundled update helper; the update menu, checks and window belong to the shell. The open panel shows header options for eligible selections and passes the paths and header choice back to the window layer. `gewu-app` forbids unsafe Rust, while `crates/gewu-update` verifies and installs signed macOS releases via native macOS frameworks.

Each update to recent documents or the last update check takes a nonblocking lock on `state.json.lock`, reads the latest state and atomically replaces `state.json`. Lock contention or an I/O error leaves the previous state intact.

Filtering always starts with the full dataset. The editor for one column describes rows that pass the other columns' filters. Specs define literal precision and missing-value policy. When hiding a column requires clearing a filter or sort, the window waits for the query to settle. A failed edit or a restored condition keeps the column visible.

An export captures the displayed view and column order at initiation. Superseding a table copy or dropping its request cancels the Core TSV writer. A completed copy must still check the pasteboard for intervening writes before publishing.

The Inspector retains the marked scatter point by column ID and source row across chart rebuilds. The table resolves a scatter point’s source row against the current ordered view and converts its stable column ID through the visible column order. Display styling and unit conversion for a chart belong to its consumer.

The grid prepares one layout for painting, accessibility and anchored popovers. A frame captures the source rows for its viewport once. The row-number gutter and accessible cells use those same identities. The table accepts the painted geometry after drawing or before its next input, then updates Find when the visible row blocks or columns change.

Read the [Core API](../../crates/gewu-core/README.md), the [product specification](../spec/interface.md) and the [engineering guide](guide.md) when extending a layer.
