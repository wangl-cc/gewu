# Benchmarks

Run from the repository root. Generate the two-million-row, 28-column Parquet sample once for Core, UI benchmarks and the [large capture scene](visual-review.md#capture-locally). Regenerate it when the [data generator](../../tools/data-gen) changes.

```sh
mkdir -p target/bench
cargo run --locked --release -p gewu-data-gen -- target/bench/sample.parquet 2000000
```

## Core

```sh
cargo bench --locked -p gewu-core --bench engine
cargo bench --locked -p gewu-core --bench find
```

The engine expects the generated schema. Find builds its own scan inputs and uses the shared file for `find_full_count`, skipping that group if the default sample is missing. Set `GEWU_BENCH_FILE` to an absolute path to override the sample.

Criterion writes reports to `target/criterion/`. To compare revisions, run the first command before the change and the second afterwards.

```sh
cargo bench --locked -p gewu-core --bench engine -- --save-baseline before
cargo bench --locked -p gewu-core --bench engine -- --baseline before
```

## Native UI on macOS

Use an unlocked Mac with the benchmark window active, visible and unobstructed. Keep the machine, file, file cache conditions, grid size and display mode consistent. Record the revision, local changes, macOS version, hardware and display refresh rate with the results.

Use a dedicated shell for these build settings. Cargo runs the benchmark from `crates/gewu-gpui`, so pass an absolute sample path.

```sh
export MACOSX_DEPLOYMENT_TARGET=15.0 CARGO_BUILD_TARGET=aarch64-apple-darwin RUSTFLAGS=-Ctarget-cpu=apple-m1
sample="$PWD/target/bench/sample.parquet"
cargo bench --locked -p gewu-gpui --bench ui --no-run
```

On Intel use `CARGO_BUILD_TARGET=x86_64-apple-darwin` and `RUSTFLAGS=-Ctarget-cpu=x86-64`. To compare GPUI Pre, add `--no-default-features --features gpui-pre,native-updates` before `--bench ui`.

### Document interactions

```sh
for scenario in open sort filter find inspect reload; do
  cargo bench --locked -p gewu-gpui --bench ui -- "$scenario" "$sample"
done
cargo bench --locked -p gewu-gpui --bench ui -- sheet tests/fixtures/unicode-sheets.xlsx
```

Each invocation opens a fresh window with the Inspector hidden. Times include frame scheduling and exclude process startup and GPU presentation. The display refresh rate limits their resolution.

| Scenario | Start | End |
| --- | --- | --- |
| `open` (all runs) | Request a document | First painted grid |
| `sort` | Click the price header | Sorted grid and sort indicator |
| `filter` | Apply the first city value | Grid showing a nonempty subset |
| `find` | Enter `city-` | First hit and final count, both including the typing delay |
| `inspect` | Analyze a price cell | First visible histogram bins |
| `reload` / `sheet` | Reload or select the second sheet | First paint of the new grid and release of the previous dataset, timed separately |

The allocator may retain memory after the previous dataset is released.

### Scrolling

```sh
cargo bench --locked -p gewu-gpui --bench ui -- scroll "$sample" 10 1280 800
cargo bench --locked -p gewu-gpui --bench ui -- scroll "$sample" 10 fullscreen
```

The first number is seconds per workload. Width and height describe the grid in logical pixels, including its header and scrollbars. After five seconds to settle and one idle phase, each workload warms up for one second. Each display callback advances one row, 37 rows or a seeded random jump.

Report FPS and p50/p95/p99/max in milliseconds for paint intervals and render time from render start through canvas paint.

### Check for blank cells

```sh
cargo bench --locked -p gewu-gpui --bench ui -- verify "$sample" 600 1280 800 "$PWD/target/bench/table.png"
cargo bench --locked -p gewu-gpui --bench ui -- verify "$sample" 600 fullscreen
```

Replay checks fully visible cells and row numbers for missing text, skipping empty and whitespace-only values. Use the largest `submitted` frame count from a timed run to cover its scroll positions, including warmup. The optional PNG path saves the first frame, first jump and drag selection. `forced_draw_ms` excludes pixel readback. Use `scroll` for frame timings.

### Process resources

Run the [sampler](../../crates/gewu-gpui/benches/resources.py) through Cargo. On Intel, use `CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER`.

```sh
CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER="python3 benches/resources.py" \
  cargo bench --locked -p gewu-gpui --bench ui -- open "$sample"
CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER="python3 benches/resources.py" \
  cargo bench --locked -p gewu-gpui --bench ui -- scroll "$sample" 10 1280 800
```

Interaction runs report CPU time and peak resident memory including loading. Scroll runs report Gewu and WindowServer CPU time, mean and peak resident memory in MiB, and GPU busy time when available. The benchmark marks the idle and measured scrolling intervals so the sampler excludes setup and warmup. Allow at least five seconds per phase.

### Performance targets

| Workload | Target |
| --- | --- |
| 1280 × 800 grid, GPUI Fast | 60 fps in all three modes with no blank cells. Slow-scroll p50 ≤ 2 ms and random-jump p50 ≤ 4 ms. |
| M4, 4K fullscreen | Steady 60 fps with no blank cells. Random-jump p95 ≤ 6 ms. |
| 120 Hz MacBook Pro, fullscreen | Random-jump p95 ≤ 8.3 ms. |
| Base M1 | 60 fps. |
| Idle | 0% CPU and GPU. |
