# Interface

How the window behaves. [Find and filtering](search-and-filter.md) covers what Find, filters and sorting compute; this page covers where they appear and how they are operated.

## Workspace

On Linux, the Flatpak opens files shared through the desktop and uses the system file chooser portal for Open and Export. On Windows, Open and Export use the system file dialogs. On Linux and Windows, shortcuts use Ctrl where this specification names Command and Alt where it names Option, including Ctrl-click to toggle rows. [Keyboard shortcuts](shortcuts.md) lists every shortcut on each platform and how to change them in `keymap.json`.

Get Info and the file opening error screen label the reveal action **Show in Finder** on macOS and **Show in File Manager** on Linux and Windows.

On Windows and Linux the native title bar shows the document name. The toolbar places File, Edit, View, Filter and Window beside Find and the Inspector toggle. These menus collapse into **Menu** when the window is narrow. File includes Settings and Quit. Cancelling the initial file picker exits the app if no window is open.

On Linux, if the initial file picker or first document window fails to open, Gewu keeps the error visible in a separate window until you close it. If the desktop cannot create that window either, Gewu writes the error to standard error and requests a system notification.

View > Show Chart Inspector opens the chart directly. View > Analyze Selected Column (Command-Option-I) opens the Column page for the current table column. Command-Option-R toggles source row numbers across document windows.

On macOS the document name, Find field and Inspector toggle are vertically centered in a single title-bar row. The status bar shows the row and column counts. The native window controls stay reachable at narrow widths. Workbooks show scrollable worksheet tabs on the left of the status bar and document status on the right. For CSV, TSV and XLSX, File > Import Options… lets you change whether the first row supplies the column names, including after opening a file from Finder.

The table is always the main workspace. The right Inspector has Column and Chart pages, so a scatter plot and its source table remain visible together. Column analysis follows an explicitly chosen visible column, independent of table selection; use Analyze Column in the header menu or the Inspector's column chooser to change it. The Inspector column chooser and the scatter X and Y pickers list only visible columns.

When columns are hidden, selection and inspection fall back to the first visible column, the scatter X axis to the source row, and the Y axis to the first visible column that can be plotted. If no columns remain visible, the Inspector shows a No Columns state. Chart axes and display settings survive page changes. The Inspector opens at 300 points wide. Drag its divider to resize it between 240 and 420 points when space permits. Narrow windows keep room for the table.

Hover over a scatter point to read its values. Click the point to select its Y-column cell in the current filtered and sorted result. If the record is outside the viewport, the table brings it near the center when space permits. The plotted point stays marked until the selection changes, including when you switch to Column and back to Chart. The chart reports missing or non-finite pairs separately from pairs excluded by a logarithmic axis, even when no points remain. Focus returns to the grid, so arrow keys continue from that cell.

File > Open Recent lists successfully opened documents in most-recent-first order. If Gewu cannot save a change to the list, it reports the error and keeps the last saved list. On macOS, Clear Menu removes the application’s system recent documents, including entries available to the Dock. After clearing the list, it stays empty across restarts until another document opens. Other running instances refresh their menus when they next save a change to the list or restart.

High contrast in Settings defaults to Follow System and can be switched On or Off. On Windows, Follow System checks the contrast setting when the theme changes and whenever a Gewu window becomes active. Stronger outlines also follow the macOS Differentiate Without Color setting independently.

## Status bar

When filters are active, the status bar shows the result and source row counts, plus clickable counts of filters and sorts. The filter summary lists each column with its condition: clicking one scrolls to the column and opens its filter editor under the header, and filters can be cleared one at a time or all together. The sort summary edits the rules in place. A summary closes with its last condition. While a query is pending, the counts, table headers and filter summary describe the displayed result. The sort editor shows the latest requested rules and marks them “Sort changes pending” while they differ from the applied rules.

Status bar counts, Find counts, and Inspector row and missing-value counts use thousands separators.

When filters match no rows, the table keeps its headers visible and offers actions to edit a condition or clear the filters.

## Column headers and sorting

Headers show the column name and type. Drag a header title onto another header to move the column to that position. An insertion line marks the destination. Reordering keeps the current sort, filters and active cell. Active filters use a highlighted funnel, with condition details in the header tooltip and the filter editor. Unfiltered funnels appear on hover or on the selected column, with space reserved so the header stays stable. Sorting shows its direction and, only for multiple sort keys, priority.

The header menu offers sorting, filtering and clearing for its column. View > Sort… opens the sort summary in the status bar. When no sort is active, the status bar shows a Not sorted entry for as long as the summary stays open. The summary supports ordered rules and reorders them by dragging, with the context menu, with Option-Up and Option-Down while a rule has focus, and with accessibility actions; replacing a rule's column keeps its priority and direction. Clear All Sorting is in the sort summary and, as Clear Sorting, in the header menu; Clear All Filters is in the Filter menu.

**Hide Column** in the header menu returns to the table after hiding or cancelling. **Columns…** in the header menu or View opens the column management sheet. Hiding columns there keeps the sheet open. When hiding requires confirmation, the warning identifies which columns will lose filters or sorting.

One checkbox above the list shows or hides every column in one change, or every search match while a search is active. The list scrolls to keep the moved column in view. Shown columns reorder by dragging, with the context menu (Move Up, Move Down, Move to Top and Move to Bottom), with Option-Up and Option-Down while a column has focus, and with accessibility actions. Restore Default Order returns visible columns to their source order and keeps their widths, visibility, selection, filters and sorting. Columns and Sort have no permanent toolbar buttons.

## Find

Find uses a native search field in the toolbar. Command-F focuses it. Return and Shift-Return move to the next and previous match. The right side of the field shows an ellipsis while the total is being counted and the current match and total once known, such as `3/12`, alongside an inline clear button while a query is present. Matches are counted by cell. Navigation is available while the count is running. The field reports no matches or errors inline. The Find group’s accessibility description includes the source row and column of a match. The field keeps the same width and position whether or not it holds a query. Escape or the inline clear button clears the query and returns focus to the table. Find keeps the displayed rows and Inspector page in view.

Find highlights the matching part of each displayed value. If truncation hides the entire match, the ellipsis carries the highlight. The active cell outline uses the accent color, changing to neutral when the window loses focus; the selected row and column headers use a neutral highlight. The current Find result has its own outline, which stays on that result when the table selection moves. Clearing the search removes these marks.

## Filter editors

Filter > Filter Column… (Command-Option-F) opens the selected column’s editor. The editor is centered beneath the visible portion of its column header and shifts inward at the window edges. Clear All Filters (Command-Shift-L, or Command-Option-L on macOS) restores the unfiltered rows while retaining the sort. Filter by Selected Value (Command-Option-Shift-L) uses the current cell’s exact value.

Filter editors show the available modes in one segmented control when there is more than one choice. The Values editor groups the value checklist with a Select All checkbox above it and, when relevant, a Missing checkbox below. Select All covers every value and whether missing values are included. While a search is set it reads All Matching and covers only the values the search lists, leaving the hidden values and the Missing checkbox as they are; with no match it is unavailable. Either way it shows a dash while only some of what it covers are selected, and clicking it then selects them all. The Range editor shows the distribution above two side-by-side fields for the inclusive minimum and maximum. Dragging across bins highlights the chosen interval and updates the bound fields. Dragging one handle preserves the exact text of the opposite bound, even if it falls between bin edges. Text and Range show the missing-value controls separately from the content condition. Switching modes preserves the shared missing-value choice and each mode’s own draft. Reset clears the whole draft, including missing-value handling; Apply submits it, and closing discards it. Clear Column Filter in the header menu removes the applied filter at once.

Inspector and Range histograms show a single centered tick when the plotted minimum and maximum are identical. A single bin covering distinct values keeps both endpoints.

Inspector distributions keep configurable bin counts in their display menu. Hovering a bar shows its interval and the number of rows in it. For floating-point bins, the tooltip uses the next cut as an exclusive upper bound when available. Length distributions report intervals in the column’s length unit. Frequency rows show counts and proportions.

Chart display options are separate from the range being edited. When a column contains missing values or an active missing-value condition, the Text, Range and Current selection editors offer three missing-value policies: exclude, include, or only missing. Date and time bounds matching a histogram edge show its calendar or clock label, including when the editor reopens. A long floating-point bound set by brushing can show a shorter approximation marked with ≈. Focus the field to see and edit the exact bound. Applying the draft uses the exact text. Integer, decimal and temporal bounds retain their native precision.

## Cells, copying and export

Row height defaults to 28 points, with 24- and 32-point choices in Settings. Initial column widths sample up to 128 rows and range from 76 to 320 points. The initial width also accounts for column names and header indicators. Double-click a header divider to fit values around the current scroll position. Manually resized columns keep their width when reordered or hidden.

Missing values appear as italic `null`; an empty string leaves the cell blank. Double-clicking a loaded cell opens its complete formatted text. The preview shows only the value and a Copy action. Long values scroll within the preview. Escape or a click outside dismisses it. The context menu can copy the clicked cell or the selected rows.

Command-click toggles individual rows, including rows outside the current selection. Shift-click or Shift-arrow starts a continuous selection from the active anchor. Copy follows display order, skipping unselected rows.

Copy puts the selected rows and visible columns on the pasteboard as plain text and TSV, exactly as a TSV export of those rows would write them, with nested values as display text. If the selection exceeds the copy size limit, Gewu suggests using File > Export… instead. A newer copy in any Gewu window supersedes an unfinished table copy.

File > Export… (Shift-Command-E) saves the displayed rows and visible columns. Progress appears in the status bar, and the export continues after the table changes. See [file formats](file-formats.md) for what each format preserves.
