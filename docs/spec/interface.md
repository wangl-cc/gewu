# Interface

This page describes how to operate the document window. See [Find and filtering](search-and-filter.md) for which rows and values each operation uses, [file formats](file-formats.md) for import and export options, and [keyboard shortcuts](shortcuts.md) for default bindings and customization.

## Workspace

The table stays visible alongside the optional Inspector. On macOS, the title bar keeps the document name, Find and the Inspector toggle in one centered row, with the window controls reachable even at narrow widths. On Windows and Linux the title bar shows the document name. The toolbar adds File, Edit, View, Filter and Window beside Find and the Inspector toggle. These menus collapse into **Menu** at narrow widths. File includes Settings, Updates and Quit. On macOS, Updates appears in the Gewu menu.

Windows uses system file dialogs. The Linux Flatpak accepts files shared through the desktop and uses the file chooser portal for Open and Export. Cancelling the initial picker on either platform exits Gewu if no window is open. On Linux a failure to open the picker or first document window stays visible in a separate window. If that window also fails, Gewu writes the error to standard error and requests a system notification.

Get Info and the open error screen offer **Show in Finder** on macOS and **Show in File Manager** elsewhere. File > Open Recent lists successful opens, newest first. If saving fails, Gewu reports the error and retains the saved list. Clear Menu leaves the list empty across restarts until another document opens. On macOS it also clears the app’s system recents, including Dock entries. Other instances refresh when they next save the list or restart.

Settings offers Follow System (default), On and Off for high contrast. Follow System respects Increase Contrast on macOS and checks Windows contrast on theme changes and window activation. The macOS Differentiate Without Color setting strengthens outlines independently.

## Updates

In native releases, **Updates > Check for Updates…** opens the Gewu Updates window for the current release channel. Automatic checks and downloads are off by default. Enable automatic checks to opt into automatic downloads, or select **Download Update** to save a release manually. Flatpak and development builds have no built-in update service.

Before downloading or installing, select **Release Notes** to open the Stable release on GitHub. For Nightly, **View Changes** compares the installed build with the offered build in your browser.

After verification, select **Install Update** to install or **Later** to close the window and keep the download. **Check for Updates…** reopens the saved update, even offline after restarting Gewu. **Check Again** looks for a newer version. Choosing Later on a newer offer or failing to download it keeps the previously verified version available for installation. Gewu only installs an update when you select **Install Update**.

## Status bar

The status bar shows row and column counts. Workbooks add scrollable worksheet tabs on the left, keeping status on the right. With filters applied, both result and source row counts are visible. Counts in the status bar, Find and the Inspector use thousands separators.

Click the filter or sort count to open its summary. A filter entry scrolls to the column and opens its editor. Filters can be cleared individually or together. Sort rules are editable in place. Removing the last condition closes its summary. An empty result keeps the headers and offers actions to edit or clear filters.

While changes are pending, the grid, headers, counts and filter summary describe the displayed result. A newly opened filter editor and the sort editor use the latest requested conditions. The sort editor shows “Sort changes pending” when its rules differ from the displayed order. A failed query leaves the previous result in place.

## Column headers and sorting

Headers show name, type, sort direction, priority for multiple keys and a funnel for filtering. Hover over a filtered header for its condition. The header menu can sort, filter or clear that column’s conditions. Clicking a title cycles unsorted → ascending → descending → unsorted and clears other keys. Shift-click cycles just that column, appending new keys and preserving priority on direction changes.

Repeated names and columns named “Source row” show their original position first, for example “Column 2 · Revenue”. These labels stay fixed when columns move or become hidden. Copy and export keep the original names.

View > Sort… opens the sort summary, temporarily showing “Not sorted” if empty. Replacing a rule’s column keeps its direction and priority. Clear All Sorting in the summary and Clear Sorting in the header menu remove every key.

Drag a header title to move the column without changing the sort, filters or active cell. **Columns…** in View or the header menu opens Visible columns. Both this list and the sort summary support reordering by drag, context menu, [keyboard](shortcuts.md#sort-rules-and-columns-lists) and accessibility actions.

- The top checkbox changes all columns together, restricted to matches during a search. Visible columns can move up, down, to the top or to the bottom. The list follows the moved column. Restore Default Order preserves widths, visibility, selection, filters and sorting.
- Before hiding columns with [active conditions](search-and-filter.md#filtering-and-sorting), Gewu names the columns that will lose conditions and offers “Don’t ask again”. Confirming or cancelling returns to the list if it was open, or to the grid after **Hide Column** in the header menu.

## Find

Find focuses the fixed-width search field and selects its contents. Return and Shift-Return navigate forward and backward, even while the count shows an ellipsis. The field then shows the current position and total (for example, `3/12`), no matches or an error. The accessibility description identifies the source row and column of the match.

The current result stays marked as the table selection moves. A match hidden by truncation highlights the ellipsis. Find leaves the Inspector page in place. The inline clear button clears Find and returns focus to the grid, closing any open table popover. The [dismiss command](shortcuts.md#document-window) closes the innermost overlay first and clears Find once no overlay remains.

## Filter editors

Filter > Filter Column… opens the selected column’s editor beneath the visible part of its header, shifting inward at window edges. Filter by Selected Value uses the active cell’s exact value. Clear Column Filter in the header menu removes that condition directly. Filter > Clear All Filters keeps sorting.

The editor offers Values first when a complete, bounded list is available. Otherwise ordered columns start in Range and text columns in Text (Contains). A segmented control switches between available modes. Columns without content filters offer only missing-value controls. Existing conditions reopen in their own mode where available.

- **Values** lists [values and counts](search-and-filter.md#values-and-counts-in-an-editor) with a separate Missing checkbox when applicable. Select All includes Missing. During a search, All Matching affects only listed matches, leaving hidden selections and Missing unchanged. It is disabled with no matches. A dash indicates partial selection. Clicking it selects everything in scope.
- **Text** offers [Contains and Equals](search-and-filter.md#conditions) with a case-sensitivity option.
- **Current selection** preserves an existing exact filter when a complete list is unavailable. Apply retains the exact values. Change the missing-value policy, switch modes to replace the condition, or reset it.
- **Range** accepts minimum and maximum bounds as soon as filter choices are ready. The optional histogram loads above the fields. If the preview fails, the fields and other filter modes remain usable. Drag across bins to set both bounds. Moving one handle preserves the opposite bound’s exact text, even between bin edges. Calendar and clock labels at bin edges survive reopening. A brushed floating-point bound marked ≈ reveals its exact text on focus. Apply uses the exact bound.

Text, Range and Current selection offer Exclude, Include and Only missing when the editor counts missing values or a missing-value rule is active. Switching modes keeps separate drafts and a shared missing-value choice. Apply submits only the active mode and that choice. Reset clears the whole draft. Closing without applying discards edits.

## Inspector

The Inspector starts at 300 points wide. Drag its divider to resize between 240 and 420 points when space permits. Narrow windows reserve space for the grid.

**Column** follows an explicitly chosen column independently of selection. Use the chooser, Analyze Column in a header menu or View > Analyze Selected Column. The distribution menu changes bin count. Hovering shows the interval and count, using the next cut as an exclusive upper bound for floating-point bins where available. Length intervals use the column’s length unit. Frequency rows show counts and proportions. Both Inspector and Range histograms center a single tick for identical extrema and retain both endpoints for a single bin spanning distinct values. Display options leave range drafts unchanged.

**Chart** also opens directly from View > Show Chart Inspector. Hover over a scatter point to read its values. Clicking it selects its Y cell in the current result, centers an offscreen row when possible and returns keyboard focus to the grid. The point stays marked until selection changes. Axis choices, display settings and the mark survive page switches. Missing or non-finite pairs are reported separately from logarithmic exclusions, even with no points left.

Column and axis pickers list only visible columns. If a chosen column is hidden, selection and inspection fall back to the first visible column. A hidden X axis falls back to the source row and a hidden Y axis to the first plottable column. With no visible columns, the grid loses selection and the Inspector shows No Columns.

## Cells, copying and export

Settings offers row heights of 24, 28 (default) and 32 points. Show Row Numbers toggles source row numbers across documents. Initial widths of 76–320 points account for names, indicators and a sample of up to 128 rows. Double-click a divider to fit values near the viewport. Manual widths survive hiding and reordering.

Grid cells show one line, limited to 1,024 UTF-8 bytes before the ellipsis. Find, copy, accessibility and the cell detail view use the complete value. Empty strings appear blank. An italic `null` marks a missing value. Double-click a cell to preview its complete, scrollable value. Copy in the preview copies that value alone. Escape or an outside click closes the preview. The context menu can copy the clicked cell or selected rows.

Command-click on macOS or Ctrl-click elsewhere toggles individual rows. Shift-click or Shift-arrow extends a continuous selection from its anchor. Row copy includes only selected rows and visible columns in display order. It uses [TSV encoding](file-formats.md#csv-and-tsv) as plain text. macOS also publishes a TSV clipboard format. **Include column names when copying** is on by default and independent of file export. A newer copy in any Gewu window supersedes an unfinished table copy. Oversized selections prompt the user to export.

File > Export… saves all displayed rows and visible columns in order. Each document runs one export at a time, starting when the destination chooser opens. The status bar shows progress. Later table edits leave the export unchanged.
