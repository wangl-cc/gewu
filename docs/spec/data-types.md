# Data types

A column's type determines how Gewu displays values and interprets Find and filter inputs. The type comes from the file or its reader's inference; text that looks like a date does not automatically receive date semantics from Find. See [file formats](file-formats.md) for import and export rules, and [Find and filtering](search-and-filter.md) for how operations differ and filters combine.

## Text

Find uses case-insensitive substring matching. Text filters can vary [how they match](search-and-filter.md#conditions). Case-insensitive comparisons use Unicode simple case folding, so the Kelvin sign `K` matches `k` and `ς` matches `Σ`. Selecting a value requires an exact, case-sensitive match. Empty strings are distinct from nulls. Dictionary-encoded text follows the same rules.

## Integers

Signed and unsigned 8-, 16-, 32- and 64-bit integer columns compare in their original type. Finding `170` matches 170, not 1700. Equality and range inputs are parsed without widening source integers to floating point. Fractional range endpoints round inward; out-of-domain endpoints remain outside the domain instead of saturating to a matching value.

## Floating-point numbers

Float16, Float32 and Float64 Find uses the precision of the input:

| Find | Matching interval |
| --- | --- |
| `3.14` | `[3.135, 3.145)` |
| `3` | `[2.5, 3.5)` |
| `1e3` | `[500, 1500)` |

Find computes both edges in decimal and converts them to the column's floating-point type. The lower edge is included and the upper edge is excluded. For example, the stored value of `0.35` matches `0.4` and is excluded from `0.3`. Find also includes the target parsed in the column's type, even when the interval collapses at that resolution. Only an explicit infinity query matches infinity. Find accepts `nan` and `inf`.

Value selection groups `-0.0` with `0.0` and every NaN payload into one NaN option, so a column never shows duplicate zero or NaN choices.

Selecting a floating-point value compares its stored value, including the precision of the column. Range filters use inclusive endpoints. A finite limit such as `1e999` still excludes positive infinity at the upper end. Enter `inf` to include it.

Statistics count NaNs separately from nulls. The Inspector rounds floating-point statistics from the stored values and keeps the original labels in tooltips. Histograms omit NaNs. The two endpoint labels describe the selected values even when the plotting coordinates are rounded or logarithmic. With at least one finite value, a linear histogram places infinities in the outer bins. Logarithmic histograms exclude infinities and report their count.

Numeric charts offer Linear and Log10 scales. Scatter X and Y scales are independent; logarithmic axes omit nonpositive values before sampling. Distribution and range-filter charts can use logarithmic binning, with a separate Linear/Log10 frequency scale. Zero-count bins remain empty. Omission counts are shown explicitly, and tooltips and filters keep original values. Displaying a chart with logarithmic scales does not modify the document's rows, values or filters.

## Decimals

Decimal32, Decimal64, Decimal128 and Decimal256 store an integer coefficient with a decimal scale. For example, coefficient 123 with scale 2 represents 1.23. Find uses the same input-precision intervals as floating-point Find, but comparisons retain exact decimal coefficients, including Decimal256. Equality and range bounds also retain decimal precision.

The sample standard deviation uses differences between integer or decimal coefficients before converting them to floating point. Two prices one cent apart retain that difference even when their absolute values round to the same floating-point number. The resulting statistics and plot coordinates are approximate. Use the displayed extrema and supplied exact endpoint text when exact values matter.

## Dates, times and timestamps

Dates describe calendar days; times describe a time of day; timestamps describe date and time, with a time zone where the column specifies one. Scatter plots label dates as calendar days without a time zone, including when all points fall on one day. Timestamp axes use UTC. Time-of-day axes show clock times without a date or time zone. Scatter plots express elapsed time in seconds regardless of its storage unit. Hovering a point shows the original value. Duration histograms show their time unit. The Inspector omits a temporal mean when it cannot be represented in the column’s unit.

Find interprets a prefix as a period:

| Column | Find | Meaning |
| --- | --- | --- |
| Date or timestamp | `2024` | The year 2024. |
| Date or timestamp | `2024-03` | March 2024. |
| Date or timestamp | `2024-03-15` | That whole day. |
| Timestamp | `2024-03-15 10:30` | That minute, in the column's time zone where present. |
| Time | `10:30` | That minute of the day. |

Timestamp Find accepts a space or `T` between the date and time. When the local clock repeats a minute, Find matches both occurrences. A skipped minute matches no rows. Explicit equality and range endpoints are individual values, not the periods used by Find. File readers have their own recognition rules: see [CSV/TSV](file-formats.md#csv-and-tsv) and [XLSX](file-formats.md#xlsx).

Durations represent elapsed time rather than calendar instants. Duration Find accepts an integer in the column's stored unit. Calendar intervals are a separate kind and are not treated as ordered scalar values for range filtering.

## Booleans

Find and equality accept `true` or `false`, ignoring ASCII case. They compare the boolean value rather than its displayed substring.

## Nested and other values

Find follows dictionary values, list elements and struct fields, applying each child's own type rules. A matching child can match the cell; null parents do not match. Nested types currently support only null/non-null filtering, not content filters. An empty list or a list/struct with null children is not itself null; filtering checks the parent cell.

Binary columns are excluded from Find, and map columns are not searched. Binary and interval columns also support only null/non-null filtering. Available filter operations follow the Arrow value type: dictionary-encoded columns inherit their value type's operations, including Text filters for text. Display formatting never defines Text filter semantics. A file whose column has an Arrow type without Gewu semantics is rejected when it is opened rather than shown with reduced behavior.

## Nulls

Null is a missing value, distinct from an empty string, zero, false and NaN. Filters select missing values explicitly; see [combining filters](search-and-filter.md#combining-filters) and [conditions](search-and-filter.md#conditions).
