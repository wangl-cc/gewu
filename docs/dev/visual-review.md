# Visual review

Download a `Gewu-<OS>-visual-review` artifact from [CI](../../.github/workflows/ci.yml) or capture locally. CI includes the overview, facets and chart groups in the default light and dark themes.

Open the extracted `index.html` for the review queue or `gallery.html` for all screenshots. Keep the report directory together. The queue samples one variant per scene on a full review, so check other themes and window states in the gallery as needed. Review the images against the [visual design](visual-design.md). Automated checks alone cannot confirm readability or layout.

## Capture locally

For a full capture, [prepare the benchmark sample](benchmarks.md) once, then run `cargo run --locked -p gewu-ui-capture` from the repository root. The default output is `target/ui-capture`. Choose a fresh `--output DIR` for each capture or import.

| Platform | Rendering requirements |
| --- | --- |
| macOS | Xcode with the Metal toolchain and access to a Metal device |
| Linux | `nix develop .#ui-capture` supplies DejaVu fonts and software Vulkan for headless rendering |
| Windows | [Windows build environment](../../DEVELOPMENT.md#windows-x64) with Direct3D 11 and WARP |

Default captures render offscreen with GPUI Fast. For GPUI Pre on macOS or Linux, add `--no-default-features --features gpui-pre` before `--`.

Choose scenes with `--group` and palettes with `--theme` (both repeatable). Omit them for all scenes and themes, or use `--mode standard` or `--mode high-contrast` for a light/dark pair. Run with `--help` for supported options, including `--demo` for animations.

| Group | What to inspect |
| --- | --- |
| `overview` | Selection, Inspector tabs and Find highlights |
| `facets`, `range` | Filter controls, mixed selections, keyboard focus, empty results and histogram brushing |
| `chart` | Linear and logarithmic axes, selected points, point limits and bins |
| `columns`, `conditions` | Reordering, hiding, sorting and filter summaries |
| `cell`, `preferences` | Cell menus, full values, settings and keyboard focus |
| `corrupt`, `workbook` | Open errors, retry and worksheet tabs |
| `large`, `truncated` | Find across two million rows and highlighting on a clipped ellipsis |

Most [scenes](../../tools/ui-capture/src/scenes.rs) use the [harbor fixture](../../tools/ui-capture/fixtures/Harbor%20observations.csv). Only `large` needs the benchmark sample. It uses `--sample FILE`, then `GEWU_BENCH_FILE`, then `target/bench/sample.parquet` in the repository.

## Review a change

Run the first command before the change and the second afterwards. Keep the platform, fonts, renderer and display scale consistent.

```sh
cargo run --locked -p gewu-ui-capture -- --mode standard --group overview --group chart --output target/before
cargo run --locked -p gewu-ui-capture -- --mode standard --group overview --group chart --output target/after --baseline target/before
```

With `--baseline`, the queue shows additions, removals and changed regions. Expand a scene to compare whole frames. Use `--review full` to include unchanged scenes. Live comparisons cover only the groups and themes captured.

Combine existing reports without a renderer by passing each directory once. Inputs must contain distinct frames. With `--baseline`, include the complete current set because missing frames count as removals.

```sh
cargo run --locked -p gewu-ui-capture -- --report target/macos --report target/linux --output target/combined
```

## Record a review

Use paths from `manifest.json`. The review queue in `review.json` lists variants, paired regions and identical frames. Record only inspected frames. Use `issue` for defects or `question` for decisions. Optional crops give left, top, width and height in original pixels. Save an empty `findings` array if there are no findings.

Save a file such as `target/notes.json` with paths from your report.

```json
{
  "inspected": ["screenshots/linux/default-dark/active/30c-disclosure-focus.png"],
  "findings": [{
    "frame": "screenshots/linux/default-dark/active/30c-disclosure-focus.png",
    "kind": "issue",
    "title": "Linux error screen refers to Finder",
    "detail": "Use Show in File Manager on Linux.",
    "crop": [826, 700, 900, 242]
  }]
}
```

```sh
cargo run --locked -p gewu-ui-capture -- --output target/ui-capture --findings target/notes.json
```

This replaces the notes in the selected report without changing the baseline. A new capture or import starts with no notes.

## Desktop capture

On an interactive Windows or macOS desktop, capture the sample table in a real window. Windows also captures the open File menu.

```sh
cargo run --locked -p gewu-ui-capture -- --native --mode standard --output target/native
```

The screenshots contain GPUI content only. Check native title bars, system dialogs and window activation on the target desktop.
