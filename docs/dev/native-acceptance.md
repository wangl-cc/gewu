# Native frontend acceptance

These gates decide whether the native frontend is ready for everyday use and distribution. They check behavior against the [product specification](../spec/interface.md). Priorities are, in order: displaying and copying the right data, keeping state across file operations, responsive navigation, accessible controls and reliable upgrades.

Check a box only after observing the result: in an automated test, a real window or a measurement. Put the evidence for a run (revision, machine, display, numbers) in its commit or pull request. When a run changes what a gate or the [latest measurements](#latest-measurements) say, update this page. The former Swift test suites at `9cc7140` hold further regression cases; list them with `git show 9cc7140:app/Tests/` and `git show 9cc7140:app/GewuKit/Tests/`.

## P0

- [x] **Opening files.** Open from the picker, command line, Finder and drag-and-drop. A repeated path activates its existing window, and separate documents keep independent queries. A missing or unreadable file is reported in its window. Worksheets with distinct UTF-8 names can be switched; an unreadable first sheet recovers, a failed replacement keeps the last good sheet, and the latest worksheet or header request wins.
  - Covered by document-window tests with the real file readers, and by a Finder Open With check on macOS.
- [x] **Grid navigation.** Scroll in both directions, drag the scrollbar, resize, and select with pointer and keyboard, following the selection outside the viewport. Source row numbers appear at once after a jump. A new result appears as a complete frame, including while scrolling, changing column visibility or superseding a pending query. Empty results, a zero-column grid and tiny windows work.
  - Covered by window input tests and a sorted-grid regression that checks every value and source number in the first frame after jumps. Rasterized frames are checked with the scroll replay.
- [x] **Sorting and filtering.** Multi-column sorts cycle direction, reorder priorities and replace a key while keeping its direction and priority. Filters use schema order and exact UTF-8 literals, and apply to the entire dataset. A failed query keeps the old result and restores the draft, a reverted edit can never install later, and a sort-only change keeps filtered rows and analyses.
  - Covered by application model and GPUI query tests, and by menu and shortcut workflows in a document window.
- [x] **Filter editors.** An editor describes the rows that pass the other columns' filters. Bounded choices, missing versus empty and literal values, exact range endpoints, inclusive controls, text modes, independent missing-value policies, whole-draft reset, close and apply all behave as specified.
  - Covered by filter editor tests, including integer bounds beyond 2^53 and long values that share a prefix.
- [x] **Find.** Search visible columns in display order, highlight every visible block including a partial tail, wrap in both directions, apply every keypress during a burst, keep the match across column reordering, drop stale searches and report an invalid query.
  - Covered by Find model and window tests.
- [x] **Copy and export.** Copy writes the selected display rows across visible columns in their current order as TSV, with quoting, optional headers, and nested and missing values. Copy enforces the 64 MiB limit and lets the newest request win. Export writes a snapshot taken when it starts, reports progress, never touches the source, and never replaces the destination with failed output. Every file format and Parquet compression option round-trips.
  - Covered by Core export tests, clipboard and copy-cancellation tests, a native pasteboard round trip, and an end-to-end filter, sort, copy and export run checked against an independent CSV reader and DuckDB.
- [x] **Inspector.** Schema, column statistics, frequencies, histogram and scatter describe the filtered rows. A shared analysis survives one waiter's cancellation, and changing columns, rows or parameters discards obsolete results. Typed bounds stay exact, scatter points keep their source rows, and temporal chart coordinates use seconds.
  - Covered by application model tests, GPUI Inspector tests and a native accessibility check of the Inspector tabs and axis pickers.
- [ ] **VoiceOver.** In a real window, navigate headers and cells, hear the source row and current value, and tell missing, empty and selected values apart. The active cell and extended selection are correct after scrolling or sorting.
  - An in-process AppKit probe read headers, cell values and selection help, and moved focus with the selection. Speech and navigation from VoiceOver itself are still unchecked.
- [ ] **Performance.** Measure the three scrolling workloads and scatter hovering against the [release targets](#release-targets) on each listed machine. Check light and dark appearance at 4K.
  - Open: the physical 4K M4, a 120 Hz MacBook Pro and a slower Mac; display-paced timing and resource sampling for the current revision.
- [x] **Release builds.** Build and package arm64 and x86_64 release applications and update helpers as ad-hoc previews. Both bundles pass strict code-signature and architecture checks, target macOS 15.0 and link only system libraries.
  - Intel binaries were cross-compiled and inspected only. They still need to run on Intel hardware.
- [x] **Update manifests.** Signed manifests verify locally for both architectures. A single-byte change, a truncated or oversized archive, an incompatible OS or architecture, and a version rollback are all rejected.
- [ ] **Signed install and update.** Install a Developer ID signed, notarized and stapled app on a clean Mac, and update between two native builds on each architecture feed, including Intel.
  - Automated tests cover the update window, cancellation, version checks and check scheduling. Apple's release identity and a real upgrade are still unchecked.

## P1

- [x] **Columns.** Show, hide and reorder columns, including all search matches at once. Conditions on hidden columns go away, and choices, Find, selection, Inspector and axes stay coherent, including with no visible columns.
- [x] **Cells.** Show complete cell details, copy one cell from its context menu, resize and autofit columns, and show name and type in the header. `null` and Find styling stay legible under selection in every theme.
- [x] **Status bar.** Counts describe the displayed result while a request is pending, including a filter that keeps every row. Individual filters can be located and removed, all can be cleared, and the sort summary opens.
- [ ] **Fresh profile.** The packaged app starts with default settings and an empty recent list, and keeps changed settings and recent files across a relaunch. It uses the identifier `cc.loongw.Gewu`, independent of the Swift application's preferences and history.
  - Automated tests cover `settings.json` and `state.json`. A packaged first launch and relaunch are still unchecked.
- [x] **Inspector choices.** Column choices keep duplicate and sentinel-like names, and chart settings survive worksheet and page changes. Histogram axes and bins, scatter axes, source-row numbering, point limits, tooltips and point-to-table navigation behave as specified.
- [x] **Errors.** Errors display from their structured category. Inaccessible files, unsupported analyses and invalid filters are distinguished, including a filter error raised during analysis. Superseded successes and errors are suppressed.

Final acceptance also requires the maintainer to use the app on real data and confirm it can replace the installed version.

## Windows x64 preview

- [ ] Extract the unsigned ZIP on a clean x64 desktop without developer tools. Launch the GUI without a console, verify its icon and version, cancel the initial picker and confirm the process exits.
- [ ] Open CSV, TSV, XLSX and Parquet by path, picker, recent files and drag-and-drop. Include spaces, non-ASCII names and a network share. Check repeated opens and file manager reveal.
- [ ] Export and reopen a filtered table. Attempt to overwrite a hard link to the source and a file locked by another application. Verify both files are intact and the errors are visible.
- [ ] Check Ctrl shortcuts, custom bindings, Chinese IME composition, Edit commands in Find, and TSV paste into Excel. Copy from another app during a large table copy and verify the newer clipboard contents survive.
- [ ] Check the single filename, compact menus, keyboard focus, Narrator, light and dark themes, system contrast and mixed 100%, 150% and 200% displays. Inspect the native capture report and check native dialogs separately.

## Release targets

All targets use the two-million-row, 28-column Parquet file from `gewu-data-gen` and the scroll driver described in the [GPUI README](../../crates/gewu-gpui/README.md#measure-scrolling-on-macos). Frame time is render start to canvas paint.

| Check | Target |
| --- | --- |
| 1280×800 grid, gpui-fast | 60 fps in all three workloads with no blank cells. Slow-scroll p50 ≤ 2 ms, random-jump p50 ≤ 4 ms. |
| M4, 4K fullscreen | Steady 60 fps in all three workloads with no blank cells. Random-jump p95 ≤ 6 ms. |
| 120 Hz MacBook Pro, fullscreen | Random-jump p95 ≤ 8.3 ms. |
| Slower Mac, such as a base M1 | 60 fps. |
| Resources while scrolling | Gewu plus WindowServer CPU no higher than the AppKit baseline. Memory at most 110% of the AppKit baseline. |
| Resources at rest | 0% CPU and GPU. |

## Latest measurements

Apple M4 Mac mini, 16 GB, macOS 27.2.1. Workloads are slow (+1 row), fast (+37 rows) and random jump. Measurements from before the 2026-11-24 visual review have not been repeated on the current build.

| Measurement | Conditions | Result |
| --- | --- | --- |
| Display-paced scrolling | 2026-11-22; 1920×1080 at 1×, 60 Hz; 1280×800 grid | 59.88 / 60.00 / 59.86 fps. Slow p50 2.03 ms and jump p50 5.07 ms, above the 2 and 4 ms targets. |
| Display-paced scrolling | Same display; 1920×1015 fullscreen grid | 59.86 / 59.86 / 60.00 fps. p95 3.48 / 6.67 / 6.77 ms. |
| Display-paced scrolling | 2026-11-22; 2× at 60 Hz; 1710×955.5 fullscreen grid | 59.32 / 59.86 / 59.86 fps. p95 4.80 / 6.10 / 6.12 ms. |
| Resources while scrolling | Same 2× fullscreen run | Gewu plus WindowServer CPU 56–57%. Gewu GPU about 5%, peak RSS 715 MiB. |
| Resources at rest | 1× display, both grid sizes, after 5 s to settle | 0.00% CPU and GPU. WindowServer 0.15–0.18%. |
| Metal replay | 2026-12-13, based on `02f630a`; 1280×800 at 2× | Zero unexpected blanks. Forced draw p95 0.47 / 0.91 / 0.97 ms. |
| Scatter hover | 2,048 of 8,192 points; 1280×801 at 2×, 60 Hz | All 360 moves resolved to the right source row. Dispatch to draw p50 / p95 / p99 / max 2.27 / 2.79 / 2.89 / 3.84 ms. |
| AppKit baseline | 4K, fixed-width AppKit grid with 32-point rows | App plus WindowServer CPU 88.0 / 136.3 / 114.0%. RSS 749 MiB while jumping, 779 MiB at rest. |
