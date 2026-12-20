<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/icon-dark.png">
    <img src="assets/icon-light.png" width="112" height="112" alt="Gewu app icon">
  </picture>
</p>

<h1 align="center">gewu 格物</h1>

<p align="center">A Rust table viewer for large datasets.</p>

Open downloaded data, explore its values and distributions, and find the rows that matter before moving to Python for deeper analysis.

## Features

- Browse, sort, find and filter your data in a native desktop interface on macOS, Linux and Windows.
- Keep a column's statistics and distribution in view while filtering other columns, or explore a sampled scatter plot.
- Switch between XLSX worksheets in the same window.
- Read Parquet, CSV, TSV and XLSX files, including nested Parquet data.
- Copy selected rows or export filtered results. Browsing leaves the source file unchanged.

## Get started on macOS

Requires **macOS 15 or later**.

1. Download the [latest stable release](https://github.com/wangl-cc/gewu/releases/latest). Choose `arm64` for Apple Silicon or `x86_64` for Intel.
2. Unzip the download. You can keep **Gewu.app** in that folder or move it to **Applications**.
3. Launch Gewu and choose a file, or use **File → Open…** (`⌘O`).

Use **Gewu → Settings…** (`⌘,`) for display and copy preferences. Adjust histogram bins and scatter point limits beside their charts.

For files without column headers, use **File → Import Options…**. Save the current results with **File → Export…** (`⇧⌘E`); the initial default is Parquet with Zstd compression. See [file formats](docs/spec/file-formats.md) for import and export details.

## Install and update

On macOS and Linux, download the [installer](https://gewu-updates.loongw.cc/install.sh) and review it before running it.

```sh
curl -fsSL https://gewu-updates.loongw.cc/install.sh -o install.sh
less install.sh
sh install.sh
```

The installer defaults to Stable. For Nightly, run `GEWU_CHANNEL=nightly sh install.sh` instead. On Linux, the installer puts `gewu` in `~/.local/bin` and adds a desktop launcher.

For manual installation, choose a package from the [stable releases](https://github.com/wangl-cc/gewu/releases/latest) or the [Nightly prerelease](https://github.com/wangl-cc/gewu/releases/tag/nightly). The Nightly page can include two builds. Match the version in the release title.

| Platform | Package |
| --- | --- |
| macOS 15 or later | Extract the `macos-arm64.zip` or `macos-x86_64.zip` package and move **Gewu.app** to Applications. Builds without Developer ID notarization may be blocked by macOS. |
| Windows x64 | Extract the `windows-x86_64.zip` package to a writable folder and launch **Gewu.exe**. Keep the executable name when moving the folder. |
| Linux | Extract the `linux-x86_64.tar.gz` or `linux-aarch64.tar.gz` package and run `gewu`. |

Gewu checks its own release channel. Open **Gewu → Updates** on macOS or **File → Updates** on Windows and Linux. Automatic checks and downloads are opt-in. Select **Download Update** to save an update manually. Only **Install Update** starts installation. On Windows, quit Gewu to finish installation. Reopen the application to use the new version.

See the [installation and signing guide](docs/dev/app-updates.md) for details and the [development guide](DEVELOPMENT.md#build-and-run) for local builds.

## Windows and Linux shortcuts

Open files with **Ctrl+O** or drag them onto a document window. Use **File > Import Options** to change the header row and **Ctrl+Shift+E** to export. The filename extension selects the export format. In narrow windows, open **Menu** to reach the same commands.

## File formats and limits

Gewu decodes the opened table into memory, so the dataset size you can explore depends on available RAM. Compressed file size can be much smaller than the memory required; for XLSX, only the selected worksheet is loaded as a table.

| Format | Read and export | Main considerations |
| --- | --- | --- |
| Parquet | Typed tables, including lists and structs. | Preferred for preserving types, nested values and nulls. |
| CSV / TSV | Flat tables with inferred column types. | Types can change on import. Identifiers read as numbers lose leading zeros. Empty strings and nulls read as null. Nested values export as display text. |
| XLSX | Read individual worksheets; export one worksheet. | Dates/times and high-precision numbers export as text. Nested values export as display text; workbook formatting and formulas are not preserved. |

See [format details](docs/spec/file-formats.md) for type inference, date handling and conversion rules.

> [!IMPORTANT]
> XLSX worksheets support up to **1,048,576 rows × 16,384 columns**. Gewu reserves one row for headers, allowing **1,048,575 data rows** per export.

## Documentation

- [Development](DEVELOPMENT.md) — build, run, test and package Gewu for each desktop.
- [Data types](docs/spec/data-types.md) — values, precision and typed input.
- [Find and filtering](docs/spec/search-and-filter.md) — typed cell navigation and filter conditions.
- [File formats](docs/spec/file-formats.md) — reading, exporting and format limits.

## License

Copyright (c) 2026 The gewu contributors.

Gewu is free software: you can redistribute it and/or modify it under the terms of the [GNU General Public License](LICENSE) as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version (`GPL-3.0-or-later`).

Gewu is distributed without any warranty; without even the implied warranty of merchantability or fitness for a particular purpose. See the license for details.

Built-in Catppuccin themes use the [Catppuccin](https://github.com/catppuccin/catppuccin) palette (MIT License, Copyright (c) 2021 Catppuccin).

<!-- markdownlint-disable-file MD033 MD041 -->
