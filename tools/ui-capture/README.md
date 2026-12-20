# Gewu visual review

Run the following from the workspace root. GPUI Fast renders the same scenes offscreen on all three platforms.

- On macOS, use Xcode with the Metal toolchain and allow access to a Metal device.
- On Linux, enter `nix develop .#ui-capture` first. This shell supplies DejaVu fonts and Mesa's Lavapipe software Vulkan driver. No display server or GPU is required.
- On Windows, use the [Windows build environment](../../DEVELOPMENT.md#windows-x64). Capture uses DirectWrite and Direct3D 11, with WARP for software rendering.

```sh
cargo run --locked -p gewu-ui-capture
```

On macOS and Linux, add `--no-default-features --features gpui-pre` to the Cargo command before `--` to capture with GPUI Pre.

Open `target/ui-capture/index.html` in a browser. It shows findings first, then a compact queue grouped by scene. The default full review selects one example per scene, preferring active windows and rotating through available themes and platforms. This samples the matrix and can miss issues specific to a variant. Open `gallery.html` for all images. Keep the directory together to use the report offline. Capture and import publish the complete report in one rename. The destination must not exist. For another run, choose a new path with `--output DIR`.

The capture command runs deterministic checks and prepares images. Ask an agent with image support to use the [visual-qa skill](../../.agents/skills/visual-qa/SKILL.md) for the visual pass, or inspect the queue yourself. Neither capture nor CI calls a model or approves changes. A human decides which findings to act on and when to adopt a new baseline.

[Desktop CI](../../.github/workflows/ci.yml) captures `overview`, `facets` and `chart` in the standard light and dark themes. Download `Gewu-Linux-visual-review`, `Gewu-macOS-visual-review` or `Gewu-Windows-visual-review` from the run and open the extracted `index.html`.

## Windows desktop capture

To check actual window activation and the File menu on an interactive Windows desktop, run the following command.

```powershell
cargo run --locked -p gewu-ui-capture -- --native --mode standard --output target/native
```

This opens the 96-row CSV fixture with session-only preferences and recent files. It checks the loaded shape, palette, toolbar layout, frame size and rendered content, then captures the table and the open File menu. The report records actual window activation and includes only GPUI content. Use `--theme`, `--mode high-contrast`, `--output` and `--baseline` as for headless reports. On macOS this mode captures just the table because File belongs to the system menu bar.

## Review a change

For a quick pass, capture the same subset before and after making a change. The baseline and output must be separate directories.

```sh
cargo run --locked -p gewu-ui-capture -- --mode standard --group overview --group chart --output target/before
cargo run --locked -p gewu-ui-capture -- --mode standard --group overview --group chart --output target/after --baseline target/before
```

With `--baseline`, the default is `--review incremental`. It skips unchanged frames, lists additions and removals and pairs changed regions with their previous appearance. Widespread changes and resizes show both complete frames. Identical pairs within a scene share one entry. Expand a scene to inspect the evidence. Use `--review full` to sample every current scene even when the pixels match.

Frames match by platform, scene, theme and window state. The comparison checks decoded pixels and backing scale. Keep fonts, rendering drivers and scaling consistent across runs. A live capture compares only the platform, theme and group combinations it captured. When comparing imported reports, supply the complete current set because absent frames count as removals.

In the gallery, use the scene selector or ← and → to navigate. Filter by platform, theme or window activation. Pair images by theme, platform, window state or revision. Click a screenshot to inspect it, switch between fit and 1:1, use the arrow keys to step through images and press Escape to return.

To assemble a report from two machines, copy both report directories to one machine and run the following. This step needs no renderer. Each input must contribute distinct frames.

```sh
cargo run --locked -p gewu-ui-capture -- --report target/macos --report target/linux --output target/combined
```

For automated review, read `items[].variants[]` in `review.json`. Each variant includes its frame metadata, any paired `regions` under `review/` and paths of identical `duplicates`. The complete `frames` array in `manifest.json` records `platform`, `group`, `scene`, `theme`, `appearance`, `active`, `scale`, pixel `width` and `height`, and the relative PNG `path`. A comparison adds a `status` of `added`, `removed`, `changed` or `unchanged`, and a relative `baseline` path when available. A removed frame points to its previous image. Importing a comparison uses its current frames only.

## Record a review

List only the manifest paths actually inspected, including any extra variants checked outside the queue. Use `issue` for visible defects and `question` for decisions. An optional `crop` gives the left, top, width and height in original image pixels. A review with no findings uses an empty `findings` array. For example, save the following as `target/notes.json` after inspecting this frame.

```json
{
  "inspected": ["screenshots/linux/default-dark/active/30c-disclosure-focus.png"],
  "findings": [{
    "frame": "screenshots/linux/default-dark/active/30c-disclosure-focus.png",
    "kind": "issue",
    "title": "Linux error screen refers to Finder",
    "detail": "Opening a damaged Parquet file shows Show in Finder beside Retry. Use platform-appropriate wording.",
    "crop": [826, 700, 900, 242]
  }]
}
```

```sh
cargo run --locked -p gewu-ui-capture -- --output target/ui-capture --findings target/notes.json
```

This replaces the existing report's review notes in `review.json` and `index.html`. Each finding must cite an inspected frame. A fresh capture or import starts with no notes. The baseline is never updated.

## Capture options

By default the tool runs every scene group in every built-in theme. Use `--mode standard` for Default light and dark, `--mode high-contrast` for the high-contrast pair or repeat `--theme` to choose individual palettes. Run with `--help` to list the available identifiers. The tool also supports recording README animations with `--demo` and an optional `--width`.

```sh
cargo run --locked -p gewu-ui-capture -- --group range --theme catppuccin-latte --theme catppuccin-mocha
```

| Group | States to inspect |
| --- | --- |
| overview | Selection, Inspector tabs, Find highlights and current match |
| facets | Text and value filters, mixed selection, keyboard focus, no rows, narrow summary |
| range | Brushed and unbrushed histograms, handle hover, single bin and keyboard selection |
| chart | Linear and logarithmic axes, selected scatter point, point limits and histogram options |
| columns | Sorting, column search, menus and hide confirmation |
| conditions | Filter and sort summaries, tooltips and reorder handles |
| cell | Context menu and full value preview |
| preferences | Settings and keyboard focus |
| corrupt | Open error, disclosure and retry in progress |
| workbook | Worksheet tab focus |
| large | Find across two million matching rows |
| truncated | Find highlight on a clipped ellipsis |

The [scenes](src/scenes.rs) drive the same document view as the app through GPUI's headless context, with session-local preferences and history. They check the expected controls, installed palette, window state and image size. Targeted assertions cover keyboard focus, title bar and filter control placement, mixed and applied selection, empty results and retry state. Visual review still needs to check the rendered focus ring, readability and composition. Most groups use the 96-row [CSV fixture](fixtures/Harbor%20observations.csv). The large group generates a seeded Parquet file under `target/ui-capture-work/` on first use. Pass `--sample FILE` to reuse an existing two-million-row file from `gewu-data-gen`.

High-contrast themes and transient interactions capture only the active window. Other scenes include an inactive view where applicable. For example, the header and cell menus must disappear on deactivation. Headless images show the GPUI content. Verify native title bars, desktop integration and platform dialogs separately on the target desktop.
