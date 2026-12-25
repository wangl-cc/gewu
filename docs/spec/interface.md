# Interface

Use the toolbar to find values or open the Inspector. See [keyboard shortcuts](shortcuts.md) for navigation and [file formats](file-formats.md) for opening, reloading and saving tables.

## Workspace

Settings, Updates and Quit are under **Gewu** on macOS and **File** on Windows and Linux. In narrow windows, look under **Menu**. High contrast follows the system by default. Settings can force it on or off. On macOS, Differentiate Without Color also strengthens outlines.

On Windows and Linux, cancelling the initial file picker exits Gewu if no window is open. Linux uses the desktop file chooser portal for Open and Export. If a file fails to open, use **Show in Finder** or **Show in File Manager** on the error screen. Get Info offers the same shortcut.

**File → Open Recent** lists successful opens, newest first. **Clear Menu** also clears Gewu’s Dock entries on macOS. Other instances refresh the list on their next save or restart. If a save fails, the previous list remains available.

## Updates

**Updates → Check for Updates…** checks your release channel. **Release Notes** opens the Stable release on GitHub. For Nightly, **View Changes** compares the installed and offered builds.

Automatic checks and downloads are off by default. Enable checks before opting into downloads, or use **Download Update** manually. Installation always requires **Install Update**.

Choose **Later** to keep a download. **Check for Updates…** reopens it even offline after a restart. **Check Again** looks for a newer version. Declining it or failing to download it leaves the verified copy available.

## Status bar

The status bar shows row and column counts, including the original row count after filtering. Use the tabs to switch worksheets.

Click the filter or sort count to edit conditions. Selecting a filter opens its column editor. If no rows match, the headers remain available to edit or clear filters.

While changes are pending, the grid, counts and filter summary reflect the displayed result. Newly opened filter editors and the sort editor use the latest request. A failed query leaves the previous result in place.

## Column headers and sorting

Click a heading to cycle through ascending, descending and unsorted, clearing other keys. Shift-click to add a key or change its direction without changing its priority. Hover over a filtered header to see the condition.

**View → Sort…** edits [sort rules](search-and-filter.md#filtering-and-sorting). Replacing a column keeps the rule’s direction and priority. The summary and header menu both offer a command to clear all sorting.

Drag headers to move columns. **View → Columns…** controls visibility and order. Its top checkbox affects only matches during a search. The column and sort lists support dragging, context menus, [keyboard shortcuts](shortcuts.md#sort-rules-and-columns-lists) and accessibility actions.

**Restore Default Order** preserves widths, visibility, selection and conditions. Hiding a column removes its filter and sort key. Gewu warns before removing conditions unless you choose **Don’t ask again**.

Repeated names and columns named “Source row” include their original position, as in “Column 2 · Revenue”. These labels survive reordering. Copy and export use the original names.

## Find

Find selects the search text. Return and Shift-Return navigate forward and backward while counting continues. The field reports the current match and total, such as `3/12`, or shows an error or no matches. Screen readers can announce the source row and column.

The current match stays marked when you move the selection. A highlighted ellipsis indicates a match beyond the preview. Use the clear button to return to the grid. The [dismiss command](shortcuts.md#document-window) closes open overlays first. See [search behavior](search-and-filter.md#find).

## Filter editors

**Filter → Filter Column…** edits the selected column. **Filter by Selected Value** uses the active cell’s exact value. Clear one condition in its header menu or use **Clear All Filters** to keep only sorting.

Available modes depend on the column and its existing filter.

- **Values** lists [choices and counts](search-and-filter.md#values-and-counts-in-an-editor). Select All includes Missing. During a search, All Matching leaves hidden selections and Missing unchanged. A dash means partial selection.
- **Text** offers [Contains and Equals](search-and-filter.md#conditions) with optional case sensitivity.
- **Current selection** keeps an exact filter when the full list is unavailable.
- **Range** accepts typed bounds even if the histogram fails to load. Drag across bins to set both ends. Moving one handle preserves the opposite bound. Focus a field marked ≈ to see the exact value that Apply uses.

Some columns support only missing-value filters. Text, Range and Current selection share the choice to exclude, include or show only missing values. Switching modes preserves each draft. Apply submits the active mode, Reset clears the draft and closing without applying discards edits.

## Inspector

Showing or hiding the Inspector sets the default for new windows. Switching pages or columns leaves that default alone. Drag the divider to resize the Inspector. Pickers list visible columns only.

**Column** tracks the column you choose independently of the grid selection. Use the chooser, the header menu or **View → Analyze Selected Column**. Set the [maximum number of bins](search-and-filter.md#values-and-counts-in-an-editor) in the distribution menu and hover over a bin for its interval and count. Display options leave range drafts intact.

**View → Show Chart Inspector** opens **Chart**. Hover over a point to read its values. Click it to select the corresponding Y cell and return focus to the grid. The mark persists until selection changes. Switching pages preserves the axes and display settings.

Hiding the inspected column moves inspection to the first visible column. A hidden X axis falls back to source row and a hidden Y axis to the first plottable column. Hiding every column clears selection.

## Cells, copying and export

Settings controls row height and row numbers across documents. Double-click a column divider to fit nearby values. Manual widths survive hiding and reordering.

Cells preview one line, up to 1,024 UTF-8 bytes before the ellipsis. Empty strings appear blank. Italic `null` marks missing values. Find, copy and accessibility use the complete value. Double-click a cell to read or copy it in full.

Command-click on macOS or Ctrl-click elsewhere toggles rows. Shift-click or Shift-arrow extends a continuous selection. Use the context menu to copy a cell or the selected rows.

Row copy writes visible columns in display order as [TSV](file-formats.md#csv-and-tsv). Column names are included by default. macOS also publishes a TSV clipboard format. A newer copy in any Gewu window supersedes an unfinished copy. If the encoded text exceeds 64 MiB, use export.

**File → Export…** saves all displayed rows and visible columns in order. Each document runs one export at a time. The rows and columns are fixed when the destination chooser opens. Later edits and clipboard header preferences leave the file unchanged. Follow progress in the status bar.
