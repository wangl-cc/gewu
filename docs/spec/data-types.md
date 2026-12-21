# Data types

The [file reader](file-formats.md) determines each column’s type. Find interprets your input for that type. [Filters](search-and-filter.md#conditions) use selected values or explicit bounds. A date stored as text follows the text rules.

## Text

Find, column name search and value list search match literal substrings regardless of case. Text filters offer Contains and Equals with optional case sensitivity. All case-insensitive searches use Unicode simple case folding, so `K` matches `k` and `ς` matches `Σ`. Selecting a value preserves case and leading zeros.

## Integers

Find matches whole numbers exactly. Searching for `170` skips `1700`. Comparisons preserve all digits of signed and unsigned integers through 64 bits.

Fractional range bounds round inward. A range of `1.2` through `3.8` selects 2 and 3. A range entirely outside the column’s type selects nothing.

## Floating-point numbers

For Float16, Float32 and Float64, the last digit you enter sets the precision of Find.

| Find | Matching interval |
| --- | --- |
| `3.14` | `[3.135, 3.145)` |
| `3` | `[2.5, 3.5)` |
| `1e3` | `[500, 1500)` |

The lower edge is inclusive and the upper edge exclusive at the column’s precision. For example, `0.35` matches `0.4` and falls outside the interval for `0.3`. Find still includes the stored target if the two edges round to the same value.

Find accepts `nan`, `inf` and `-inf`. Only explicit infinity searches match infinities. Range filters include both endpoints, so an upper bound of `inf` includes positive infinity while `1e999` excludes it.

Value selection compares stored values, groups both signs of zero together and offers one NaN choice. Statistics count NaNs separately from nulls. Histograms omit NaNs. A linear histogram with finite values includes infinities in its outer bins.

## Decimals

Decimal32 through Decimal256 use the same Find intervals as floating-point numbers. Comparisons and range bounds retain decimal precision. Even at large magnitudes, prices one cent apart remain distinct for sample standard deviation.

## Numeric charts

Statistics and plot positions can be approximate. Use the displayed extrema, point tooltips and exact filter bounds to read original values.

Scatter axes can use Linear or Log10 independently. Log10 excludes nonpositive values. Charts report missing or non-finite pairs separately from logarithmic exclusions. Histograms report omitted infinities on a logarithmic axis. Changing the frequency scale leaves empty bins empty. Display settings leave the rows and filters unchanged.

## Dates, times and timestamps

Find treats a date or time prefix as a period. Range endpoints specify individual values.

| Column | Find | Meaning |
| --- | --- | --- |
| Date or timestamp | `2024` | The year 2024 |
| Date or timestamp | `2024-03` | March 2024 |
| Date or timestamp | `2024-03-15` | That whole day |
| Timestamp | `2024-03-15 10:30` | That minute in the column’s time zone, if specified |
| Time | `10:30` | That minute of the day |

A space or `T` can separate date and time. Find matches both occurrences of a repeated local minute. A skipped minute matches no rows.

Scatter plots show dates as calendar days, times as clock readings, timestamps in UTC and durations in seconds. Hover for the original value. Duration histograms show the unit. The Inspector omits a mean it cannot represent in the column’s unit.

For durations, enter an integer in the stored unit. Calendar intervals have no range filter.

## Booleans

Find accepts `true` and `false` in any ASCII letter case. Partial words do not match.

## Nested and other values

Find searches list elements and struct fields using each child’s type. One matching child is enough. A null parent never matches. Find skips binary and map columns.

Nested, binary and interval columns support only missing-value filters. An empty list or a parent with null children still counts as present. Dictionary-encoded columns follow their value type. Gewu rejects unsupported column types when opening the file.

## Nulls

Null means missing. An empty string, zero, false and NaN are all present values. See [combining filters](search-and-filter.md#combining-filters) for how each condition handles missing values.
