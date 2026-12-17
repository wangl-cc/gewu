# Architecture

Gewu separates the meaning of a query from the decision to display its result. Multiple windows can share immutable data while keeping independent selections, drafts and outstanding requests.

## Ownership

| Layer | Owns |
| --- | --- |
| [gewu-core](../../crates/gewu-core/README.md) | Arrow data, file formats, typed comparisons, filtering, sorting, Find, statistics and export. Each operation works on a fixed snapshot. |
| [gewu-app](../../crates/gewu-app/src) | Import requests, sort rules, the applied query and its views, reuse of analyses, coalescing of edits and Find navigation, counts and highlight caching. It decides which results are current. |
| [gewu-gpui](../../crates/gewu-gpui/src) | Windows, background task execution, visible columns, selection, editor drafts, layout, input and desktop services. It decides when to schedule work and how to present the result. |

Dependencies run from GPUI to App to Core. GPUI also uses Core types directly. Both model crates can run without a window or a GPUI dependency. The shell connects table and Inspector actions through snapshots and stable identities. Shared controls accept data and events from their callers, keeping them independent of document and panel internals.

## From an edit to displayed rows

A document can have three versions of a condition at once.

| State | Meaning | Consumers |
| --- | --- | --- |
| Draft | Local, unsubmitted changes in a filter editor. | The editor keeps each mode’s inputs until Apply or dismissal. |
| Requested | The latest submitted query, including edits made while a job runs. | The sort editor, a newly opened filter editor and the next edit. |
| Applied | The last successful query together with its filtered and ordered views. | The grid, counts, filter summary and Inspector. |

The window runs one query job at a time. The worker takes the latest request when it starts and runs it to completion. Superseded results and errors never reach the grid. If the latest request still differs from the displayed query, the next sort can reuse matching filtered rows from either the completed job or the displayed view. A current failure leaves the table intact and restores the applied query as the starting point for edits.

The window edits a `TableQuery` through the model. It stores one filter per column in column order and one sort key per column in priority order. Editing the same filters in a different order produces the same query. Cell selections, value choices and histogram endpoints carry native values into Core. Only manually entered literals need parsing. Editing one endpoint preserves the other.

A sort-only change reuses the filtered rows and their analyses. Only the latest parameters for each analysis and column keep a cached result. Callers can still join any running scan with matching parameters, even after requesting different ones. Failed scans remain retryable. Find depends on display order, so the window suspends it during a query and resumes it against the settled result. App combines navigation requests into a signed distance. Core seeks the destination in display order without collecting intervening hits.

Hiding a column illustrates why the distinction matters. A column with an applied or requested condition stays visible while the query removes that condition. The query session returns the column IDs to hide only when the condition has cleared. The grid applies the committed IDs and row order together. A failure, a restored condition or a request to show the column again prevents the pending hide.

## Identity and lifetime

- **Snapshots.** An `OrderedView` retains its `FilteredView`, which retains the `Dataset`. The dataset owns the in-memory Arrow columns and their lazy dictionaries. Filtering owns the condition masks and membership. Ordering changes only the sequence of row IDs. All rows in source order need no index buffer. Explicit indices are shared once built.
- **Rows and columns.** A source row identifies a record within a dataset. A display row belongs to one ordering. A scatter sample keeps source rows and native values so the chart can format exact labels on demand. The grid and Inspector share column metadata. Visibility and order edits copy only the list of positions when shared. Column edits remap selection by column ID while the row order survives. Installing a new row order clears the selection.
- **Cell text.** A column reader borrows the order and column, returning string slices or formatting into reusable scratch space. The grid retains one frame of bounded single-line previews keyed by source row and column within the document. Reordering can reuse the same cells. A confirmed Find hit can read through the end of a crossing match. Details and accessibility can read complete values even before a cell has been painted.
- **Frames.** Painting, accessibility and anchored controls share one layout. Input reads the latest painted geometry even if it arrives before the deferred frame callback. Changing the row order or visible columns retires both committed and queued hit targets until the new grid paints. A viewport change tells Find which highlights are needed.
- **Copy and export.** A job shares the projected columns, row order and original file identity. It stores clipped display ranges and visits them in batches, preserving overlap and order. A later edit cannot change the output. The job keeps the source handle alive without retaining the full query or its analyses. The newest copy across windows takes precedence. The window root checks the focused selection before toolkit Copy and Cut actions so empty commands leave the pending copy alone. Native clipboard change counters also detect intervening writes from other applications where available.

## Desktop boundaries

Window conventions and shortcuts follow the session’s platform. The application installs system services at startup. Tools and tests use portable prompts and clipboard with session-local preferences and recent files. Native calls stay in the platform layer. The [macOS update helper](app-updates.md) verifies and installs signed bundles.

Settings and application state have separate nonblocking locks. A writer reads the latest file under its lock, applies only the intended change and atomically replaces the file. This preserves unrelated edits from other instances and fields written by newer versions. A failed save keeps the previous file and working settings intact. Malformed settings must survive a failed write so the user can recover them.
