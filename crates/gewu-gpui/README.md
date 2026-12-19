# Gewu GPUI table

Gewu’s native window displays the grid and Inspector. See the development guide to [run the app](../../DEVELOPMENT.md#build-and-run) or [test window workflows](../../DEVELOPMENT.md#test-and-lint). The product specifications cover [window controls](../../docs/spec/interface.md) and [keyboard shortcuts by platform](../../docs/spec/shortcuts.md).

## Measure scrolling on macOS

Run from the repository root on an unlocked display. Use the same generated Parquet file, grid area, display mode and hardware for every comparison. Build before collecting samples. Record the Git revision, any local changes, macOS version and the output of `system_profiler SPDisplaysDataType`.

```sh
cargo run --locked --release -p gewu-data-gen -- sample.parquet 2000000
MACOSX_DEPLOYMENT_TARGET=15.0 RUSTFLAGS=-Ctarget-cpu=apple-m1 cargo build --locked --release --target aarch64-apple-darwin -p gewu-gpui --features dev-tools --example scroll
target/aarch64-apple-darwin/release/examples/scroll sample.parquet 10 1280 800
target/aarch64-apple-darwin/release/examples/scroll sample.parquet 10 fullscreen
```

The arguments after the dataset are seconds per workload and either the grid width and height in logical pixels or `fullscreen`. The example uses the distribution CPU target for Apple Silicon. On Intel use the `x86_64-apple-darwin` target and `-Ctarget-cpu=x86-64` and run the corresponding binary on an Intel Mac.

Keep the benchmark window active, visible and unobstructed. The windowed dimensions refer to the grid, including its header and scrollbars. The driver fits the production document into a whole-point native window and places any fractional-point remainder outside the document. It checks the resulting grid size from the painted scene. Fullscreen covers the display with a borderless native window and checks the content size against the display bounds. The driver reports the grid and outer content sizes, backing scale, display period, row height and fully visible rows and columns. The application uses its default table style and fitted widths.

The driver allows five seconds for the window to settle before sampling the idle grid for the specified duration. It then scrolls once per native display callback. Each workload starts at row zero and gets one second of warmup. The steps are +1 row, +37 rows and seeded random jumps. The report gives paint cadence in frames per second, intervals between paint completions, and time from render start through canvas paint. Both time series report p50/p95/p99/max in milliseconds. GPU presentation time is outside the render measurement.

Replay the workloads separately to check rasterized cells and their row numbers. The count is frames per workload. To cover every scroll position from a particular timed run, pass the largest `submitted` count in its output. This includes warmup. The optional final path saves the first frame, the first seeded jump and the result of a pointer drag as PNGs (`table.png`, `table.jump.png` and `table.selection.png` in the example).

```sh
target/aarch64-apple-darwin/release/examples/scroll --verify sample.parquet 600 1280 800 table.png
target/aarch64-apple-darwin/release/examples/scroll --verify sample.parquet 600 fullscreen
```

For each immediate post-scroll frame the verifier renders the window's completed scene into a texture. It compares foreground pixels in every fully visible data cell and row-number gutter with the expected presence of text in the corresponding Core value. Legitimately empty or whitespace-only values and clipped cells are excluded from the ink check. This pass provides a cell count and exits with an error on an unexpected blank. Its `forced_draw_ms` measures the synchronous scroll update and forced GPUI draw before texture readback. Use the separate display-paced run for release frame timings.

To sample process resources under the same workload, run the example through the macOS sampler. It records CPU time deltas for Gewu and WindowServer, mean and peak resident size in MiB, and per-process GPU busy time when the driver publishes a counter. Use at least five seconds per phase.

```sh
python3 crates/gewu-gpui/examples/scroll/resources.py target/aarch64-apple-darwin/release/examples/scroll sample.parquet 10 1280 800
```

Use `--no-default-features --features gpui-pre,native-updates` on the Cargo build command to repeat with upstream GPUI.

## Performance targets

Targets use the two-million-row, 28-column Parquet file from `gewu-data-gen` and the scroll driver above. Frame time is render start to canvas paint. Report the revision, machine, display and percentiles of a run in its commit or pull request.

| Check | Target |
| --- | --- |
| 1280×800 grid, gpui-fast | 60 fps in all three workloads with no blank cells. Slow-scroll p50 ≤ 2 ms, random-jump p50 ≤ 4 ms. |
| M4, 4K fullscreen | Steady 60 fps in all three workloads with no blank cells. Random-jump p95 ≤ 6 ms. |
| 120 Hz MacBook Pro, fullscreen | Random-jump p95 ≤ 8.3 ms. |
| Slower Mac, such as a base M1 | 60 fps. |
| Resources at rest | 0% CPU and GPU. |
