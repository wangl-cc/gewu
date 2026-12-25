# Find and filtering

Filters choose rows, sorting orders them and Find navigates cells in that result. See [data types](data-types.md) for parsing and comparison rules and the [interface](interface.md#filter-editors) for editing a condition.

## Find

Find searches all visible columns of the displayed rows, including cells outside the viewport. Matches follow display-row order, then visible-column order. Each matching cell counts once, even if it contains several hits. Next and Previous start after or before the current cell, wrap at either end and reveal the matching cell. Navigation has no hit-count limit. While a step is running, additional steps in the same direction add up and opposite steps cancel each other. Counting does not block navigation.

Find leaves filters, sorting, exports and Inspector statistics unchanged. Applying a new row order, filter or column visibility restarts the search. A failed or withdrawn query preserves the current match. Choosing a cell while a search is running keeps that selection until the next explicit Find command. Reordering columns retains the current match when possible. Closing the document ends the search.

## Filtering and sorting

Filters apply to the whole source table, so relaxing one can bring rows back. A sort-only change preserves the filtered rows and their statistics.

Sort keys apply in priority order. Each successive key breaks ties from the preceding keys. Nulls sort last in both directions. Rows tied on all keys stay in source order. Clearing the sort restores source order.

Moving or showing columns leaves the rows unchanged. Hiding a column removes its filter and sort key. The column stays visible until that change succeeds. Showing it later does not restore the discarded conditions.

## Combining filters

- Each column has at most one filter. Filters on different columns combine with **AND**.
- Every condition has its own option to include missing values. It never bypasses another column's filter.
- Invalid filter input is reported as an error, and the displayed rows stay as they were.

## Conditions

| Condition | Meaning |
| --- | --- |
| Range | Inclusive minimum and maximum, each optional. A minimum above the maximum is an error. |
| Text | For text values, Contains matches a substring. Equals matches the whole string, so `A1` does not match `A10`. Both support case-sensitive and case-insensitive matching. |
| Values | Includes or excludes a row if the cell equals any selected value in the column’s type. |

A filter can select only missing or only present values. Selecting nothing matches no present values. Excluding nothing matches every present value. The missing-value option applies independently in both cases.

Find’s period and precision expansion does not apply to filters. Selected values and range bounds retain their exact stored values even when labels or plot coordinates are approximate.

## Values and counts in an editor

Editor counts and choices use rows passing the filters on **other** columns. They ignore sorting and the edited column’s own filter. For example, after selecting `bj`, the city editor still lists every city allowed by the other filters.

Previously selected values absent from those rows stay in the filter but disappear from the list. Missing values are counted separately. Searching the list is case-insensitive and leaves the table unchanged. Selecting text preserves case and leading zeros, so `001` and `1` are distinct.

Range charts take their domain and counts from the same rows, on linear and logarithmic scales. Only other columns’ filters can narrow the axis. An empty result stays empty. Selecting bins applies their exact inclusive bounds. Each cut belongs to the bin on its right. The bin on its left uses the exact representable value immediately below the cut as its inclusive maximum.

Linear bins all cover the same number of the column’s possible values, so evenly spread rows give bars of equal height. The chosen number of bins is an upper limit. Widths are whole multiples of round numbers, or of clock and calendar units for dates and times. Whole dollars stored in cents and daily timestamps stored in microseconds therefore spread evenly as well. The first bin starts at the minimum. If the values have more digits than the cuts, it starts at the round decimal just below. The last bin can extend past the maximum. When a floating-point maximum lies on the last cut and the limit leaves no room for another bin, the last bin includes it.

Selecting all bins on a linear chart leaves both ends open. On a floating-point column this excludes `NaN` and includes both infinities. On other columns it leaves no range condition. Selecting all bins on a Log10 chart keeps the exact minimum and maximum positive finite values shown, excluding zero, negative values, infinities and `NaN`.

The missing-value setting applies separately in both cases. With no range condition, excluding missing values keeps only present values and including them removes the filter. Reset clears the range and restores all values.

## Inspector statistics

Inspector statistics use **all** filters. They can differ from editor counts for a filtered column. The Inspector’s estimated value frequencies can omit values that rank highly across the full table.
