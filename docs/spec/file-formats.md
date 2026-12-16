# File formats

Gewu reads and exports Parquet, CSV, TSV and XLSX. Extensions are recognized case-insensitively, with a Parquet magic fallback for unconventional filenames. Browsing leaves the source file unchanged; export writes the current result rows and selected column order.

The whole file is decoded into memory when opened. Compressed file size does not indicate the memory needed to explore it. Format support does not guarantee lossless preservation of types: see [data types](data-types.md) for the behavior of a column after loading.

The macOS Open panel offers **Use first row as column names** when its selection includes CSV, TSV or XLSX files. It starts checked and applies to those formats in a mixed selection. Finder, recent documents and drag-and-drop open directly with headers enabled. Parquet reads names from its schema.

In an open CSV, TSV or XLSX document, **File → Import Options…** changes header interpretation, including when the initial open fails. Changing the option reloads the document and resets Find, filters and sorting. The dialog warns about this reset when filters or sorts are active. For XLSX, the header is the first occupied row, and the chosen policy also applies when switching worksheets.

**File → Export…** remembers the last successful export format unless **Remember last export format** is disabled in Settings. The initial default is Parquet with Zstd compression.

On macOS, the filename extension follows the format chosen in the save panel. Choosing Parquet shows its compression options below the menu. On Linux and Windows, the filename extension selects the format. A missing or unsupported extension stops the export before writing and prompts you to use `.parquet`, `.csv`, `.tsv` or `.xlsx`.

## Parquet

Parquet preserves nested types and nulls and is the preferred format for typed round trips. Export writes the displayed rows and visible columns.

Export defaults to Zstd compression. The export dialog also offers Snappy, Gzip, Brotli, LZ4 and uncompressed output. Compression affects storage, not the exported values or types.

## CSV and TSV

Both formats use the first record as column names by default. Import Options also supports headerless input.

Type inference examines the entire input before decoding. Mixed types can become text; mixed integer/fractional columns become text if floating-point promotion would round an integer literal.

Gewu displays, copies and exports the values it decoded, so the original spelling of a field can change. For example, if Gewu reads an identifier column as integers, both `00123` and `123` appear as `123`. Find and filters treat them as the same value, and CSV or TSV export writes `123` for both. If leading zeros distinguish identifiers, store them as text in the source data, for example in a Parquet string column.

Empty fields, including quoted empty strings, read as null. Export uses UTF-8, CRLF line endings and CSV quoting; empty strings and nulls both use empty fields. CSV/TSV do not preserve Arrow schemas. Nested columns are written as their display text. Copying a selection produces exactly a TSV export of the selected rows.

Dates such as `2026-10-30` and ISO-style timestamps such as `2026-10-30T14:30:00.123` can be inferred as temporal types. Locale-specific date strings and standalone times are not automatically recognized as temporal types. Unsupported formats remain text; mixing date values with ordinary text can make the whole column text. There is no user-selectable date parsing pattern. A value that looks like a supported date but is invalid can fail decoding rather than falling back to text.

## XLSX

The default is the first worksheet with its first row used as column names. For workbooks with multiple sheets, select a worksheet in the strip below the table. Switching loads only the requested sheet and resets its Find, filters, sorting and analysis selections. If loading fails, the current sheet stays open; the sheet list remains available even if the first sheet cannot be read. Reading uses the occupied worksheet range, trimming blank edges including trailing all-null rows. Formula results come from cached values; Gewu does not recalculate formulas and rejects cells containing Excel errors.

Export writes one worksheet with a header. Boolean values and ordinary finite numbers use native cells. Integers exceeding 15 digits, decimals, dates/times and non-finite numbers use literal text to preserve displayed values. Nested columns are written as their display text under the same option. This is table export, not workbook, styling or formula round-trip editing.

Date/time cells recognized by the workbook reader become timezone-free, millisecond timestamps; recognized elapsed durations become millisecond durations. Ordinary text cells are not inferred as dates. ISO date cells are handled separately, with timezone-bearing or higher-precision values retained as text rather than losing information. Invalid Excel dates that cannot be converted faithfully also remain text. The original workbook's date display formatting is not retained.

> [!IMPORTANT]
> An XLSX worksheet allows **1,048,576 rows and 16,384 columns**. Gewu reserves a header row when exporting, leaving **1,048,575 data rows**. Date/time exports are text, not native Excel date cells.
