# Architecture

Gewu decodes an opened table into immutable Arrow arrays. Filters select source rows and sorting orders that selection. The UI formats only requested cells from the displayed result. Dependency direction is `gewu-gpui → gewu-app → gewu-core`; the UI also uses Core types directly.

| Owner | State and responsibility |
| --- | --- |
| `gewu-core` | `Dataset`, `FilteredView` and `OrderedView`, typed filtering and Find, sorting, formatting, analysis kernels, file readers and writers. |
| `gewu-app` | `AppliedView` ties a query to its dataset, filtered analyses and ordered rows. `QuerySession` compares filters in column-ID order and preserves sort-key priority. It coalesces edits while a job runs. An unchanged query retains its view, and a sort-only change retains its analyses. `FindSession` searches one captured display order: it coalesces navigation while a step runs, counts matches, caches highlights for the visible rows and decides which match spans a displayed cell shows. |
| `gewu-gpui` | File windows, asynchronous tasks, visible column order, focus, selection, filter drafts, chart controls, canvas painting, unified JSON settings/state persistence and platform interaction. |

## Reviewing a change

Follow one operation from the model to its UI and tests.

| Review area | Start here | Check against |
| --- | --- | --- |
| Data semantics | [Core views](../../crates/gewu-core/src/view/mod.rs) and [native histogram bounds](../../crates/gewu-core/src/stats/histogram/mod.rs) | [Core contracts](../../crates/gewu-core/README.md) and [filter tests](../../crates/gewu-core/src/view/filter_tests.rs) |
| Snapshot reuse and background work | [AppliedView](../../crates/gewu-app/src/lib.rs), [QuerySession](../../crates/gewu-app/src/query.rs) and [FindSession](../../crates/gewu-app/src/find.rs) | [Query coalescing](../../crates/gewu-app/src/query_tests.rs) and [Find navigation](../../crates/gewu-app/src/find_tests.rs) |
| Grid and interaction | [Input](../../crates/gewu-gpui/src/table/input.rs), [GridModel](../../crates/gewu-gpui/src/table/grid.rs), [layout](../../crates/gewu-gpui/src/table/layout.rs) and [frame](../../crates/gewu-gpui/src/table/frame.rs) | [Gestures](../../crates/gewu-gpui/src/table/gesture_tests.rs) and [selection](../../crates/gewu-gpui/src/table/selection_tests.rs) |
| Editing the displayed table | [Filter draft](../../crates/gewu-gpui/src/panels/draft.rs), [sort edits](../../crates/gewu-gpui/src/table/sort.rs), [TableData](../../crates/gewu-gpui/src/table/data.rs) and [Inspector](../../crates/gewu-gpui/src/panels/inspector/mod.rs) | [Panel workflows](../../crates/gewu-gpui/src/panels/tests.rs) and [table controls](../../crates/gewu-gpui/src/table/controls/tests.rs) |
| Documents and desktop integration | [Document](../../crates/gewu-gpui/src/shell/document/mod.rs), [import decisions](../../crates/gewu-gpui/src/shell/import.rs), [platform](../../crates/gewu-gpui/src/platform/mod.rs) and [update helper](../../crates/gewu-update/src/macos.rs) | [Document workflows](../../crates/gewu-gpui/src/shell/document/tests.rs) and [signing and updates](app-updates.md) |
| Packaging and acceptance | [macOS build](../../scripts/build-macos.sh) and [bundle assembly](../../scripts/package-macos.sh), [Windows ZIP](../../scripts/package-windows.ps1), [CI](../../.github/workflows/ci-rust.yml) and [capture tool](../../tools/ui-capture/README.md) | [Build commands](../../DEVELOPMENT.md) and [performance targets](../../crates/gewu-gpui/README.md#performance-targets) |

## Document windows and platform integration

The [shell](../../crates/gewu-gpui/src/shell/mod.rs) opens and registers document windows for the app, UI capture and benchmarks. Callers can supply bounds and wrap the document for measurement. The [platform defaults](../../crates/gewu-gpui/src/platform/mod.rs) keep the macOS title and document controls in one row. The [menu definitions](../../crates/gewu-gpui/src/shell/menus.rs) feed the system menu bar on macOS and in-window menus on Linux and Windows. The latter preserve the focused control as the target for Edit commands.

The shell passes datasets to tables and connects Inspector events to table actions. The table hosts the filter editor. Panels receive snapshots, column metadata and source row IDs without depending on table internals. Shared [choice fields](../../crates/gewu-gpui/src/ui/choice.rs), [menu rows](../../crates/gewu-gpui/src/ui/menu.rs) and [value previews](../../crates/gewu-gpui/src/ui/preview.rs) take data from their callers. The shared UI translates Core and platform errors. Feature-specific errors stay with the feature that defines them.

[Table overlays](../../crates/gewu-gpui/src/table/controls/overlays.rs) own the current panel, its focus handle and any open menu. A document dismissal closes one level. A menu returns focus to its command target, and a hide confirmation opened from Columns retains the list and its search while awaiting a decision.

The [keymap](../../crates/gewu-gpui/src/keymap/mod.rs) owns key contexts and bindings. Its [command table](../../crates/gewu-gpui/src/keymap/commands.rs) maps configuration names to actions, contexts and platform defaults, including supported commands without a default on a given desktop. The table omits unsupported commands. Grid navigation stays fixed. Document Find and dismissal have distinct actions from text editing, and the grid masks the inherited Copy binding before installing its own shortcuts. Only the app reads `keymap.json` at launch. Tools, examples and tests use defaults unless a test supplies overrides in memory.

The [Windows integration](../../crates/gewu-gpui/src/platform/windows.rs) reads the clipboard sequence number and system contrast flag through Win32. The shell sets the application identity before reporting startup problems. Settings and key bindings live under `%APPDATA%\gewu`, and recent files under `%LOCALAPPDATA%\gewu`. The shell keeps canonical paths for document identity and simplifies Windows paths when safe for display and desktop dialogs.

Window conventions, labels and shortcuts follow the session’s `cx.platform_info().os`. The application calls `platform::init_system` to install system services. Tools and tests use portable GPUI prompts and clipboard, session-only recent files and explicit display preferences. The [dialog adapter](../../crates/gewu-gpui/src/platform/dialogs.rs) returns the chosen paths and header policy for Open, or the destination, format and compression for Export.

`gewu-gpui` denies unsafe code outside its platform FFI. The macOS adapter uses AppKit and Foundation for file panels, pasteboard writes, display contrast observation and recent documents. The Windows adapter handles the Win32 calls above. The platform layer also stores settings and state and runs the bundled update helper. The shell owns the update menu, checks and window. `gewu-app` forbids unsafe Rust. `gewu-update` verifies and installs signed macOS releases through native frameworks.

Settings and application state use separate nonblocking locks, `settings.json.lock` and `state.json.lock`. Each writer reads the latest file under its lock and atomically replaces it. Settings controls resolve the user’s choice against the displayed value and apply it to the latest file, even when the choice matches the local value. This lets a second instance remember an export format without reverting a theme change. A failed save retains the last working settings in memory. Lock contention or an I/O error leaves the previous file intact. Gewu also refuses to overwrite malformed settings.

## From an edit to displayed rows

Filtering always starts with the full dataset. The editor for one column describes rows that pass the other columns' filters. The [search and filter specification](../spec/search-and-filter.md) defines literal precision and missing-value policy.

| State | Owner | Readers |
| --- | --- | --- |
| Applied | `TableData::applied_query()` comes from the displayed `AppliedView`. | Grid headers, counts, the filter summary and the editor's applied condition. |
| Requested | `TableData::requested_query()` follows the latest submission to `QuerySession`. | The sort editor, the starting condition of a newly opened filter editor and subsequent edits. |
| Draft | [FilterEditor](../../crates/gewu-gpui/src/panels/filter/mod.rs) owns the live fields, the value search task and its results. `Draft` owns the facet, row labels, value selections, mode and missing-value policy. | Apply calls `current_filter` with the live inputs. Closing the editor discards them. All Matching applies only to the facet and search results that produced the displayed list. |

The [table query handler](../../crates/gewu-gpui/src/table/query.rs) suspends Find when a job starts. A superseded result can launch another job without publishing an intermediate view. Once the request settles, Find resumes on the displayed order. The [pending sort test](../../crates/gewu-gpui/src/table/controls/sorting_tests.rs) checks both versions while a job runs.

### Hiding a column with a filter or sort

1. The [Columns dialog](../../crates/gewu-gpui/src/table/controls/columns.rs) uses `TableData::conditions_on` to explain what hiding would clear. Both applied and requested conditions count.
2. `TableData::edit_columns` records the pending IDs and removes their conditions from the request. Showing a column again withdraws its pending hide.
3. `TableData::finish_query` discards pending hides on failure. Installing a result or returning to the displayed query commits only the hides whose conditions remain cleared. [Model tests](../../crates/gewu-gpui/src/table/data_tests.rs) cover the difference.
4. [TableColumns](../../crates/gewu-gpui/src/table/columns.rs) remaps selection endpoints by column ID when the row order survives. Installing new rows clears the selection. `TableView::publish_grid_change` updates Find when columns change, dismisses stale overlays and emits one context change for the document's Inspector.

## Copy, charts and drawing

An export captures the displayed view and column order at initiation. [Table copy](../../crates/gewu-gpui/src/table/copy.rs) also captures the selected row ranges. The [clipboard](../../crates/gewu-gpui/src/platform/clipboard.rs) tracks the latest request across windows. Superseding a copy or dropping its request prevents a queued writer from registering or cancels an active writer. Before writing, Gewu checks the macOS pasteboard change count or Windows clipboard sequence number to detect intervening copies. Linux and Windows sessions with an unavailable counter can only order Gewu’s own copy requests.

The Inspector retains the marked scatter point by column ID and source row across chart rebuilds. The table resolves a scatter point’s source row against the current ordered view and converts its stable column ID through the visible column order. The Inspector and Range editor share [histogram drawing](../../crates/gewu-gpui/src/panels/charts/histogram.rs) and [display options](../../crates/gewu-gpui/src/panels/charts/options.rs). The editor owns the brush and the typed bounds.

The grid prepares one layout for painting, accessibility and anchored popovers. A frame captures the source rows for its viewport once. The row-number gutter and accessible cells use those same identities. `TableView::layout` commits any painted frame before input reads its geometry, even when input precedes the deferred frame callback. A change in visible row blocks or columns updates Find.

Read the [Core API](../../crates/gewu-core/README.md), the [product specification](../spec/interface.md) and the [engineering guide](guide.md) when extending a layer.
