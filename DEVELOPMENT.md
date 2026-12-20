# Development

Run commands from the repository root. The workspace uses one Cargo lockfile. Building the macOS application requires stable Rust and Xcode with Metal Toolchain support. The minimum deployment target is macOS 15. The Core and application model crates can be built and tested independently on Linux.

## Build and run

```sh
cargo run --locked -p gewu-gpui -- path/to/data.parquet
cargo build --locked --release -p gewu-gpui
```

The `gewu-gpui` package builds the `gewu` executable. The default app enables `gpui-fast` and `native-updates`. To build with upstream GPUI, pass `--no-default-features --features gpui-pre,native-updates` to the app's command. Run without a file argument to use the file picker.

Cargo unifies features across selected packages. The capture tool enables `gewu-gpui/dev-tools` and GPUI test support. Build the application on its own for distribution. Both the `scroll` and `scatter_hover` examples require `--features dev-tools`.

## Test and lint

```sh
cargo test --locked --workspace --exclude gewu-ui-capture
cargo test --locked -p gewu-ui-capture
cargo test --locked -p gewu-gpui --features dev-tools --example scroll
cargo clippy --locked -p gewu-gpui --lib --bin gewu -- -D warnings
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p gewu-gpui -p gewu-ui-capture --no-default-features --features gpui-pre,native-updates --all-targets -- -D warnings
cargo build --locked -p gewu-gpui --no-default-features --features gpui-pre,native-updates --bin gewu
cargo +nightly fmt --all --check
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
cargo deny --locked check
```

For a focused check, run `cargo test --locked -p gewu-gpui` for window workflows or `cargo test --locked -p gewu-app` for the application model. The [Core README](crates/gewu-core/README.md) includes a query example and [benchmarks](crates/gewu-core/README.md#benchmarks). For codec changes, test Core with no codecs and each codec alone.

```sh
cargo test --locked -p gewu-core --no-default-features
for codec in csv parquet xlsx; do
  cargo test --locked -p gewu-core --no-default-features --features "$codec"
done
```

[CI](.github/workflows/ci.yml) tests the default backend on Linux, macOS and Windows. The separate GPUI Pre job on Ubuntu lints the app and the capture tool together, then links the application alone in the dev profile. Both packages forward the same backend selection. Building the app separately keeps capture hooks and toolkit test support out of the executable.

Use `cargo +nightly fmt --all` to apply the repository’s unstable rustfmt rules. [CI (Docs)](.github/workflows/ci-docs.yml) checks Markdown independently. After Markdown edits, run `pnx markdownlint-cli2 --config .markdownlint.yaml <changed-files>`.

## Visual review

Each desktop CI job uploads a [visual review report](tools/ui-capture/README.md) for its platform. Check the rendered images against the [visual design](docs/dev/visual-design.md). Follow the guide to [compare a change](tools/ui-capture/README.md#review-a-change) or record findings.

## Package and verify

[CI (Packaging)](.github/workflows/ci-packaging.yml) checks workflows, scripts, desktop metadata and icons when their inputs change on pull requests or pushes to `main`. Run `uv run --no-project --with pillow scripts/check-release-inputs.py` to check packaging metadata and artwork locally.

The [Release workflow](.github/workflows/release.yml) builds Gewu with LTO on native runners for macOS (Apple Silicon and Intel), Linux (x86-64 and ARM64) and Windows (x64). Each job verifies the package with the native updater. The publication job requires all five packages.

- **Stable** — After CI passes on `main`, push a `vX.Y.Z` tag matching the workspace version at that commit.
- **Scheduled Nightly** — At 02:17 UTC, publish changes from the default branch. A complete Nightly for the same commit skips compilation. An incomplete site deployment can retry independently.
- **Manual Nightly** — Run Release to build all five Actions artifacts. Select `publish` on the default branch to update the public Nightly.

Configure the [signing keys and update site](docs/dev/app-updates.md) before publishing. For local packages, run the commands for your platform from the repository root. Pass the executable’s actual path if you use a custom Cargo target directory.

### macOS

Use Xcode with Icon Composer support and `jq`. The [packaging script](scripts/package-macos.sh) reads the executable’s build information to populate the ad-hoc signed bundle. Choose an output directory without an existing `Gewu.app`. This example targets Apple Silicon. On Intel, use `-Ctarget-cpu=x86-64`.

```sh
MACOSX_DEPLOYMENT_TARGET=15.0 RUSTFLAGS=-Ctarget-cpu=apple-m1 GEWU_BUILD=1 cargo build --locked --release --bin gewu
scripts/package-macos.sh target/release/gewu build/native
open build/native/Gewu.app
```

### Linux

Install the [Ubuntu desktop dependencies](.github/linux-packages.txt), Rust, a C compiler and CMake. Build on the target architecture. The archive contains the executable, desktop entry, icon and licenses.

```sh
cargo build --locked --release --bin gewu
scripts/package-linux.sh target/release/gewu "build/Gewu-linux-$(uname -m).tar.gz"
```

### Windows x64

Use stable Rust for `x86_64-pc-windows-msvc`, the Visual Studio C++ build tools, a Windows SDK with `rc.exe` and `fxc.exe`, and PowerShell 7.4 or later. The portable build links the static MSVC runtime. The [packaging script](scripts/package-windows.ps1) checks the executable’s resources and verifies both files in the ZIP.

```powershell
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-Ctarget-feature=+crt-static'
cargo build --locked --release --bin gewu --target x86_64-pc-windows-msvc
./scripts/package-windows.ps1 target/x86_64-pc-windows-msvc/release/gewu.exe build/Gewu-windows-x86_64.zip
```

Run `./scripts/rehearse-windows.ps1 build/Gewu-windows-x86_64.zip` to check the temporary update worker after the parent exits. Use [desktop capture](tools/ui-capture/README.md#windows-desktop-capture) to inspect the app in a real window.

## Measure scrolling

Follow the [macOS scrolling procedure](crates/gewu-gpui/README.md#measure-scrolling-on-macos) to time a release build, check for blank cells and sample resources. Use a real display for the [performance targets](crates/gewu-gpui/README.md#performance-targets). Window tests simulate drawing and input.
