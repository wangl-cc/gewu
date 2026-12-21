<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/icon-dark.png">
    <img src="assets/icon-light.png" width="112" height="112" alt="Gewu app icon">
  </picture>
</p>

<h1 align="center">gewu 格物</h1>

<p align="center">A native table viewer for macOS, Windows and Linux.</p>

Open Parquet, CSV, TSV or XLSX files to explore large tables. Sort and filter rows, find a value, or inspect a column with summary statistics, histograms and scatter plots. Copy a selection or export the filtered table without changing the source file.

## Install and update

Download [Stable](https://github.com/wangl-cc/gewu/releases/latest) or [Nightly](https://github.com/wangl-cc/gewu/releases/tag/nightly). If Nightly lists two builds, choose the version in the release title.

| Platform | Installation |
| --- | --- |
| macOS 15+ | Choose `macos-arm64.zip` for Apple Silicon or `macos-x86_64.zip` for Intel. Extract **Gewu.app** and move it to Applications. macOS may block builds without notarization. |
| Windows x64 | Extract `windows-x86_64.zip` to a writable folder. Run **Gewu.exe** and keep its name for updates. |
| Linux | Extract `linux-x86_64.tar.gz` or `linux-aarch64.tar.gz` and run `gewu`. |

On macOS and Linux you can also download and review the installer, then run it for Stable. For Nightly, use `GEWU_CHANNEL=nightly sh install.sh` in the last step.

```sh
curl -fsSL https://gewu-updates.loongw.cc/install.sh -o install.sh
less install.sh
sh install.sh
```

On Linux the installer adds a desktop launcher and puts `gewu` in `~/.local/bin`.

Open **Gewu → Updates** on macOS or **File → Updates** elsewhere. Automatic checks and downloads are optional. [Updates](docs/spec/interface.md#updates) install only when you choose **Install Update**. On Windows, quit Gewu to finish.

## Explore a table

Open a file with **⌘O** on macOS or **Ctrl+O** elsewhere. Use **File → Import Options** for files without headers. Click a column header to sort, use [Find and filters](docs/spec/search-and-filter.md) to locate rows, and choose **File → Export** to save the visible result.

## File formats and limits

The decoded table must fit in memory. A compressed file can take much more RAM than its size on disk. For XLSX, Gewu loads one worksheet at a time.

| Format | What to watch for |
| --- | --- |
| [Parquet](docs/spec/file-formats.md#parquet) | Preserves nested values, types and nulls. |
| [CSV and TSV](docs/spec/file-formats.md#csv-and-tsv) | Type inference can remove leading zeros from numeric identifiers. Empty fields read as null. |
| [XLSX](docs/spec/file-formats.md#xlsx) | Exports one sheet with up to 1,048,575 data rows. Formulas and formatting are lost. |

See the [interface guide](docs/spec/interface.md), [keyboard shortcuts](docs/spec/shortcuts.md) and [data types](docs/spec/data-types.md). To build or contribute, start with [Development](DEVELOPMENT.md).

## License

Copyright (c) 2026 The gewu contributors.

Gewu is free software: you can redistribute it and/or modify it under the terms of the [GNU General Public License](LICENSE) as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version (`GPL-3.0-or-later`).

Gewu is distributed without any warranty; without even the implied warranty of merchantability or fitness for a particular purpose. See the license for details.

Built-in Catppuccin themes use the [Catppuccin](https://github.com/catppuccin/catppuccin) palette (MIT License, Copyright (c) 2021 Catppuccin).

<!-- markdownlint-disable-file MD033 MD041 -->
