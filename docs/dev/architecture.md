# Architecture

Gewu’s crates are internal to the desktop application. Core defines what a query means. App decides when to display its result. Each table publishes its rows and visible columns together. The grid, Find, Inspector and output operations read from that same snapshot.

## Ownership

| Layer | Owns |
| --- | --- |
| [gewu-core](../../crates/gewu-core/src) | Arrow data, file formats, typed comparisons, filtering, sorting, Find, statistics and export. Each operation works on a fixed snapshot. |
| [gewu-app](../../crates/gewu-app/src) | Import requests, table snapshots, column labels, visible column order, query coalescing, analysis reuse and Find navigation, counts and highlight caching. It decides which results are current. |
| [gewu-gpui](../../crates/gewu-gpui/src) | Windows, background task execution, column widths, selection, editor drafts, layout, input and desktop services. It decides when to schedule work and how to present the result. |

Dependencies run from GPUI to App to Core. GPUI also uses Core types directly. Both model crates can run without a window or a GPUI dependency. The shell connects table and Inspector actions through snapshots and stable identities. Shared controls accept data and events from their callers, keeping them independent of document and panel internals.

A canonical path identifies a window. Its import session distinguishes reads by options and source revision. Reload and a successful export to that path advance the revision, invalidating earlier reads. A document runs one reader. The import session supplies its latest request and commits the resolved worksheet and sheet list only for a current result. A failed replacement keeps the displayed table. If the first worksheet fails, the reader tries to recover the sheet list so another sheet can be opened.

## From an edit to displayed rows

A document can have three versions of a condition at once.

| State | Meaning | Consumers |
| --- | --- | --- |
| Draft | Local, unsubmitted changes in a filter editor. | The editor keeps each mode’s inputs until Apply or dismissal. |
| Requested | The latest submitted query, including edits made while a job runs. | The sort editor, a newly opened filter editor and the next edit. |
| Applied | The last successful query together with its filtered and ordered views. | The grid, counts, filter summary and Inspector. |

The window runs one query job at a time. The worker takes the latest request when it starts and runs it to completion. Superseded results and errors never reach the grid. If the latest request still differs from the displayed query, the next sort can reuse matching filtered rows from either the completed job or the displayed view. A current failure leaves the table intact and restores the applied query as the starting point for edits.

The window sends sort, filter and column edits to a `TableSession`. The session rejects new rules on hidden columns. Its `TableQuery` stores one filter per column in column order and one sort key per column in priority order. Editing the same filters in a different order produces the same query. Cell selections, value choices and histogram endpoints carry native values into Core. Only manually entered literals need parsing. Editing one endpoint preserves the other.

A sort-only change reuses the filtered rows and their analyses. Inspector and the filter editor share the analysis cache with their workers, so pending reads can finish without retaining a superseded row order. Inspector reloads when the filtered result or the active page’s analysis inputs change. The editor keeps the applied condition separate from its draft. Only the latest parameters for each analysis and column keep a cached result. Callers can still join any running scan with matching parameters, even after requesting different ones. Failed scans remain retryable. Find depends on display order, so the window suspends it during a query and resumes it against the settled result. Find retains the cursor across a pause or reorder. Only explicit search input or navigation allows a match to move the selection, and a subsequent grid gesture supersedes that intent. App combines navigation requests into a signed distance. Core seeks the destination in display order without collecting intervening hits.

Each `TableSnapshot` pairs an `AppliedView` with the current `VisibleColumns`. The foreground session owns the only writable column order. It assigns display labels once using the complete source schema. Copy and export use column IDs to read the original field names from Core. Query jobs carry only row-related data, so a completed job cannot overwrite a more recent column move. If any column in a hide request has an applied or requested condition, the entire batch waits for the query to settle. The session hides the columns that still qualify in the latest order, even when the query returns to the original rows. Showing a pending column withdraws its hide. A restored rule keeps its column visible. Failure discards pending hides and preserves independent column edits.

GPUI applies one transition per edit or completion. Requested changes update controls immediately. Only a change to displayed rows or columns retires grid layouts and publishes a context change. Find takes its rows and columns together, retains the current hit on a pure reorder and waits for a new painted viewport before loading highlights.

## Identity and lifetime

- **Snapshots.** An `OrderedView` retains its `FilteredView`, which retains the `Dataset`. The dataset owns the in-memory Arrow columns and their lazy dictionaries. The filtered view owns the condition masks and source row order. Filter editors combine masks directly to omit their own condition without allocating another row index. Ordering changes only the sequence of row IDs. All rows in source order need no index buffer. Explicit indices are shared once built.
- **Rows and columns.** A source row identifies a record within a dataset. A display row belongs to one ordering. A scatter sample keeps source rows and native values so the chart can format exact labels on demand. The grid and Inspector share column metadata. Visibility and order edits copy only the list of positions when shared. Column edits remap selection by column ID while the row order survives. Installing a new row order clears the selection.
- **Numeric domains.** Core classifies native numbers, calendar days, timestamps, clock times and durations once by Arrow type. Statistics, histogram extrema and scatter samples carry this domain. Scatter coordinates convert to plotting units independently of the native values used for hover and filtering.
- **Cell text.** A column reader borrows the order and column, returning string slices or formatting into reusable scratch space. The grid retains one frame of bounded single-line previews keyed by source row and column within the document. Reordering can reuse the same cells. A confirmed Find hit can read through the end of a crossing match. Details and accessibility can read complete values even before a cell has been painted.
- **Frames.** Painting, accessibility and anchored controls share one layout. Input reads the latest painted geometry even if it arrives before the deferred frame callback. Changing the row order or visible columns retires both committed and queued hit targets until the new grid paints. A viewport change tells Find which highlights are needed.
- **Copy and export.** A job shares the projected columns, row order and original file identity. It stores clipped display ranges and visits them in batches, preserving overlap and order. A later edit cannot change the output. The job keeps the source handle alive without retaining the full query or its analyses. The newest copy across windows takes precedence. The window root checks the focused selection before toolkit Copy and Cut actions so empty commands leave the pending copy alone. Native clipboard change counters also detect intervening writes from other applications where available.

## Desktop boundaries

The [window frame](../../crates/gewu-gpui/src/platform/window.rs) manages the native title, appearance and focus recovery. On macOS, documents and dialogs share a draggable region with the system window controls. Documents put their toolbar in that region. Dialogs use it as the top margin above the message. Utility windows such as Settings and Get Info keep the system title bar. Reusing an open window is independent of its layout.

Window conventions and shortcuts follow the session’s platform. The application installs system services at startup. Tools and tests use portable prompts and clipboard with session-local preferences and recent files. Native calls stay in the platform layer. The shell keeps each file picker connected until it reports a result. Opening a file elsewhere requests cancellation where the platform supports it. On macOS the task awaiting a panel also owns its lifetime, so closing the document cancels its pending save panel. The [update library](app-updates.md) authenticates and installs native releases. The shell owns preferences, scheduling, progress and restart prompts.

Settings and application state have separate nonblocking locks. A writer reads the latest file under its lock, applies only the intended change and atomically replaces the file. This preserves unrelated edits from other instances and fields written by newer versions. A failed save keeps the previous file and working settings intact. Malformed settings must survive a failed write so the user can recover them.
