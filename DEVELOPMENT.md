# Development

Run commands from the repository root. The workspace uses one Cargo lockfile. Building the macOS application requires stable Rust and Xcode with Metal Toolchain support. The minimum deployment target is macOS 15. The Core and application model crates can be built and tested independently on Linux.

## Build and run

```sh
cargo run --locked -p gewu-gpui -- path/to/data.parquet
cargo build --locked --release -p gewu-gpui
```

The default app enables `gpui-fast` and `native-updates`. To build with upstream GPUI, pass `--no-default-features --features gpui-pre,native-updates` to the app's command. Run without a file argument to use the file picker.

Cargo unifies features across selected packages. The capture tool enables `gewu-gpui/dev-tools` and GPUI test support. Build the application on its own for distribution. Both the `scroll` and `scatter_hover` examples require `--features dev-tools`.

## Test and lint

```sh
cargo test --locked --workspace --exclude gewu-ui-capture
cargo test --locked -p gewu-ui-capture
cargo test --locked -p gewu-gpui --features dev-tools --example scroll
cargo clippy --locked -p gewu-gpui --lib --bin gewu-gpui -- -D warnings
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p gewu-gpui -p gewu-ui-capture --no-default-features --features gpui-pre,native-updates --all-targets -- -D warnings
cargo build --locked -p gewu-gpui --no-default-features --features gpui-pre,native-updates --bin gewu-gpui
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

Use `cargo +nightly fmt --all` to apply the repository’s unstable rustfmt rules. After Markdown edits, run `pnx markdownlint-cli2 --config .markdownlint.yaml <changed-files>`.

## Visual review

Follow the [visual review guide](tools/ui-capture/README.md) to capture scenes, [compare a change](tools/ui-capture/README.md#review-a-change) or record findings. Check the rendered images against the [visual design](docs/dev/visual-design.md). Linux CI provides a subset as `Gewu-linux-visual-review`.

## Windows x64

Use stable Rust for `x86_64-pc-windows-msvc`, the Visual Studio C++ build tools, a Windows SDK with `rc.exe` and `fxc.exe`, and PowerShell 7.4 or later. Run these commands on Windows from the repository root.

```powershell
cargo run --locked -p gewu-gpui -- "tools/ui-capture/fixtures/Harbor observations.csv"
pwsh -File scripts/package-windows.ps1
```

The [packaging script](scripts/package-windows.ps1) checks the release executable and verifies `Gewu.exe` and `LICENSE` in `build/windows/Gewu-windows-x86_64.zip`. The portable build uses the static MSVC runtime and stores preferences and recent documents in the user profile. Published builds authenticate updates with Ed25519. Run `scripts/rehearse-windows.ps1 build/windows/Gewu-windows-x86_64.zip` to exercise the temporary worker and verify the installed executable after the parent exits.

Run CI manually with `visual_review` for [native Windows captures](tools/ui-capture/README.md#windows-desktop-capture). Select `windows-x64` in Release to build just the portable ZIP.

## Native Linux

On x86-64 or ARM64, install the [desktop dependencies](.github/workflows/release.yml), Rust, a C compiler, CMake and jq. Run `scripts/package-linux.sh` on the target architecture. It builds with LTO, extracts the resulting archive and checks the executable’s embedded build information without starting a window. The archive under `build/linux` includes the binary, desktop entry, icon and license.

## Linux Flatpak

On x86-64 or ARM64 Linux, enter the project shell with `nix develop .#flatpak`. It provides the packaging tools. Without Nix, install Cargo, Rust, Flatpak, flatpak-builder, desktop-file-utils, AppStream and D-Bus. The host must allow unprivileged user namespaces. A desktop environment is optional for building.

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
dbus-run-session -- scripts/package-flatpak.sh
```

The first command adds the Flathub remote to the current user's Flatpak installation. The [build script](scripts/package-flatpak.sh) uses the host Cargo to vendor the locked dependencies under `build/flatpak`. Flatpak Builder installs or updates the matching Freedesktop SDK, Rust extension and runtime from Flathub for this user. They remain installed after leaving the Nix shell.

The [manifest](flatpak/cc.loongw.Gewu.yml) builds offline with only `gpui-fast` enabled so Flatpak manages updates. Its SDK branch selects the Rust compiler. When the [desktop app's Rust requirement](crates/gewu-gpui/Cargo.toml) changes, check the Rust extension on that branch. The script produces `build/flatpak/cc.loongw.Gewu.flatpak` without installing or publishing Gewu.

To try the bundle in a graphical session with a working FileChooser portal, run the following from the repository root.

```sh
flatpak install --user --bundle build/flatpak/cc.loongw.Gewu.flatpak
flatpak run --user --file-forwarding cc.loongw.Gewu @@ "$PWD/crates/gewu-gpui/tests/workflow.csv" @@
```

After installing the bundle, run `dbus-run-session -- scripts/capture-flatpak.sh build/flatpak/gewu-x11.png` in the Flatpak shell to capture the CSV fixture on a private Xvfb display. Outside Nix this additionally requires Xvfb, xauth, xdotool and ImageMagick with X11 support. The script isolates preferences and history inside the sandbox. Add the screenshot to a visual report with `--flatpak build/flatpak/gewu-x11.png`.

The `linux-flatpak` target in Release checks an installed x86-64 build under Xvfb and uploads `Gewu-flatpak-x11`. Check file forwarding, Open and Save dialogs, and reopening exports separately on Wayland and X11. Include a path with spaces and cancel each dialog once. The manifest grants no host directories or network access.

## Package and verify

CI checks manifests, desktop metadata, icon files and packaging script syntax on Ubuntu when release inputs change. Run `uv run --no-project --with pyyaml --with pillow scripts/check-release-inputs.py` to check the shared metadata and artwork locally.

The [Release workflow](.github/workflows/release.yml) owns LTO builds, packages, upgrade rehearsals and publication. The default branch is checked at 02:17 UTC. A complete Nightly for the same commit skips compilation. An incomplete static deployment can retry independently.

Run Release manually with `nightly` for the full matrix or select a single platform. Manual runs upload Actions artifacts. To publish, select `nightly` and `publish` on the default branch. Push a `vX.Y.Z` tag matching the workspace version for Stable. Configure the [signing keys and Pages project](docs/dev/app-updates.md) before enabling public builds.

Assemble an ad-hoc signed local app on a Mac with Xcode, Icon Composer support and `jq` for reading the version from Cargo. Use the distribution CPU target so the binary also runs on older supported machines. The Apple Silicon example uses M1 instructions. Intel builds use `-Ctarget-cpu=x86-64`. Choose an output directory without an existing `Gewu.app`.

```sh
MACOSX_DEPLOYMENT_TARGET=15.0 RUSTFLAGS=-Ctarget-cpu=apple-m1 scripts/build-macos.sh release 1 build/native
open build/native/Gewu.app
```

With Developer ID configured, use `macos-signed` on the default branch to rehearse both signed architectures without publishing. See the [signing and update guide](docs/dev/app-updates.md).

## Measure scrolling

Follow the [macOS scrolling procedure](crates/gewu-gpui/README.md#measure-scrolling-on-macos) to time a release build, check for blank cells and sample resources. Use a real display for the [performance targets](crates/gewu-gpui/README.md#performance-targets). Window tests simulate drawing and input.
