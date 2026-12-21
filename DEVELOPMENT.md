# Development

Run commands from the repository root with stable Rust. macOS builds require Xcode with the Metal toolchain and target macOS 15 or later. See the [architecture](docs/dev/architecture.md) for crate responsibilities.

## Build and run

```sh
cargo run --locked -p gewu-gpui -- path/to/data.parquet
cargo build --locked --release -p gewu-gpui
```

Omit the path to open the file picker. The default app enables `gpui-fast` and `native-updates`. For upstream GPUI, add `--no-default-features --features gpui-pre,native-updates` before `--`.

For the Core API and a query example, run `cargo doc --locked -p gewu-core --no-deps --open`.

## Test and lint

```sh
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p gewu-gpui -p gewu-ui-capture --no-default-features --features gpui-pre,native-updates --all-targets -- -D warnings
cargo build --locked -p gewu-gpui --no-default-features --features gpui-pre,native-updates --bin gewu
cargo +nightly fmt --all --check
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
cargo deny --locked check
```

Run `cargo test --locked -p <package>` for a single crate. For codec changes, also test file formats with no codecs and each codec alone.

```sh
for codec in '' csv parquet xlsx; do
  cargo test --locked -p gewu-core --test file_formats --no-default-features --features "$codec"
done
```

Use `cargo +nightly fmt --all` to apply formatting and `pnx markdownlint-cli2 --config .markdownlint.yaml <changed-files>` to check Markdown.

## Review and measure

- [Visual review](docs/dev/visual-review.md) covers screenshots from [CI](.github/workflows/ci.yml), local captures and comparisons against a baseline.
- The [benchmark guide](docs/dev/benchmarks.md) covers Core queries, UI latency, scrolling, blank cells and resource use.

## Package and verify

See [Distribution and updates](docs/dev/app-updates.md) for publishing Stable and Nightly releases. To package locally, build the app by itself so the capture tool's GPUI test features stay out of the binary. Adjust the paths below if you use a custom Cargo target directory.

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

Run `./scripts/rehearse-windows.ps1 build/Gewu-windows-x86_64.zip` to check the temporary update worker after the parent exits. Use [desktop capture](docs/dev/visual-review.md#desktop-capture) to inspect the app in a real window.
