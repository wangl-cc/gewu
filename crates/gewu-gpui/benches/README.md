# Native UI benchmarks

Run from the repository root on an unlocked Mac. Keep the benchmark window active, visible and unobstructed. Collect timings on the same hardware with the same file, grid area and display mode. Record the Git revision, local changes, macOS version and the output of `system_profiler SPDisplaysDataType`.

CI checks the scenarios with simulated frames. Run those checks separately with `cargo test --locked -p gewu-gpui --features dev-tools --test ui_bench`.

## Prepare the sample and build

Reuse the [Core benchmark sample](../../gewu-core/README.md#benchmarks). Generate it once if needed.

```sh
mkdir -p target/bench
cargo run --locked --release -p gewu-data-gen -- target/bench/sample.parquet 2000000
```

Use the distribution CPU target in a dedicated shell. Cargo runs the benchmark from `crates/gewu-gpui`, so pass an absolute path for the sample.

```sh
export MACOSX_DEPLOYMENT_TARGET=15.0 CARGO_BUILD_TARGET=aarch64-apple-darwin RUSTFLAGS=-Ctarget-cpu=apple-m1
sample="$PWD/target/bench/sample.parquet"
cargo bench --locked -p gewu-gpui --features dev-tools --bench ui --no-run
```

On Intel use `CARGO_BUILD_TARGET=x86_64-apple-darwin` and `RUSTFLAGS=-Ctarget-cpu=x86-64`. To compare the upstream GPUI backend, replace `--features dev-tools` with `--no-default-features --features gpui-pre,native-updates,dev-tools` in each benchmark command.

## Measure document interactions

Each invocation opens a fresh window with the Inspector hidden. The tool observes completed layouts and visible controls at display frame boundaries. The reported milliseconds include frame scheduling, with resolution limited by the display refresh rate. They exclude GPU presentation. Use several runs and keep the file cache conditions consistent.

```sh
for scenario in open sort filter find inspect reload; do
  cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- "$scenario" "$sample"
done
cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- sheet tests/fixtures/unicode-sheets.xlsx
```

| Scenario | What the tool measures |
| --- | --- |
| `open` | Document open request to the first painted grid, excluding process startup. Each scenario reports this interval. |
| `sort` | Click the price header until the sort indicator and new grid appear. |
| `filter` | Filter by the first city value until the grid shows a nonempty subset of the rows. |
| `find` | Enter `city-` until the first hit, then until the full count appears. Both times start at input and include the typing delay. |
| `inspect` | Analyze the selected price cell until the Inspector shows histogram bins. |
| `reload` | Reload the same file until the replacement grid appears. |
| `sheet` | Click the second worksheet until its grid appears. Use a workbook with two readable sheets. |

Reload and sheet runs also report when the new grid is painted and the previous dataset has no remaining strong references. This checks dataset lifetime. The allocator may retain freed memory.

## Measure scrolling on macOS

```sh
cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- scroll "$sample" 10 1280 800
cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- scroll "$sample" 10 fullscreen
```

The arguments after the dataset are seconds per workload and either the grid width and height in logical pixels or `fullscreen`. The windowed dimensions refer to the grid, including its header and scrollbars. The driver fits the production document into a whole-point native window and places any fractional-point remainder outside the document. It checks the resulting grid size from the painted scene. Fullscreen covers the display with a borderless native window and checks the content size against the display bounds. The driver reports the grid and outer content sizes, backing scale, display period, row height and fully visible rows and columns. The application uses its default table style and fitted widths.

The driver allows five seconds for the window to settle before sampling the idle grid for the specified duration. It then scrolls once per native display callback. Each workload starts at row zero and gets one second of warmup. The steps are +1 row, +37 rows and seeded random jumps. The report gives paint cadence in frames per second, intervals between paint completions, and time from render start through canvas paint. Both time series report p50/p95/p99/max in milliseconds. GPU presentation time is outside the render measurement.

Replay the workloads separately to check rasterized cells and their row numbers. The count is frames per workload. To cover every scroll position from a particular timed run, pass the largest `submitted` count in its output. This includes warmup. The optional final path saves the first frame, the first seeded jump and the result of a pointer drag as PNGs (`table.png`, `table.jump.png` and `table.selection.png` in the example).

```sh
cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- verify "$sample" 600 1280 800 "$PWD/target/bench/table.png"
cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- verify "$sample" 600 fullscreen
```

For each immediate post-scroll frame the verifier renders the window's completed scene into a texture. It compares foreground pixels in every fully visible data cell and row-number gutter with the expected presence of text in the corresponding Core value. Legitimately empty or whitespace-only values and clipped cells are excluded from the ink check. This pass provides a cell count and exits with an error on an unexpected blank. Its `forced_draw_ms` measures the synchronous scroll update and forced GPUI draw before texture readback. Use the separate display-paced run for release frame timings.

## Sample process resources

Use the macOS sampler as Cargo's runner so it measures the benchmark process directly. On Intel, use `CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER`. For document interactions the sampler reports CPU seconds and peak resident memory for the whole process, including loading. For scrolling it records CPU time deltas for Gewu and WindowServer, mean and peak resident size in MiB, and per-process GPU busy time when the driver publishes a counter. Use at least five seconds per phase.

```sh
CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER="python3 benches/resources.py" \
  cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- open "$sample"
CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER="python3 benches/resources.py" \
  cargo bench --locked -p gewu-gpui --features dev-tools --bench ui -- scroll "$sample" 10 1280 800
```

## Performance targets

Targets use the two-million-row, 28-column Parquet file from `gewu-data-gen` and the scroll driver above. Frame time is render start to canvas paint. Report the revision, machine, display and percentiles of a run in its commit or pull request.

| Check | Target |
| --- | --- |
| 1280×800 grid, gpui-fast | 60 fps in all three workloads with no blank cells. Slow-scroll p50 ≤ 2 ms, random-jump p50 ≤ 4 ms. |
| M4, 4K fullscreen | Steady 60 fps in all three workloads with no blank cells. Random-jump p95 ≤ 6 ms. |
| 120 Hz MacBook Pro, fullscreen | Random-jump p95 ≤ 8.3 ms. |
| Slower Mac, such as a base M1 | 60 fps. |
| Resources at rest | 0% CPU and GPU. |
