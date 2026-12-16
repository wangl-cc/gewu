# Development

Run commands from the repository root. The workspace uses one Cargo lockfile. Building the macOS application requires stable Rust and Xcode with Metal Toolchain support. The minimum deployment target is macOS 15. The Core and application model crates can be built and tested independently on Linux.

## Build and run

```sh
cargo run --locked -p gewu-gpui -- path/to/data.parquet
cargo build --locked --release -p gewu-gpui
```

The default app uses gpui-fast. To build the gpui-pre backend, pass `--no-default-features` to the app's command. Run without a file argument to use the file picker.

## Test and lint

```sh
cargo test --locked --workspace
cargo test --locked -p gewu-gpui --example scroll
cargo check --locked -p gewu-gpui --no-default-features --all-targets
scripts/check-clippy.sh --workspace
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

The Clippy script checks both GPUI backends with warnings denied. Use `cargo +nightly fmt --all` to apply the repository’s unstable rustfmt rules. After Markdown edits, run `pnx markdownlint-cli2 --config .markdownlint.yaml <changed-files>`.

## Visual review

Follow the [visual review guide](tools/ui-capture/README.md) to capture scenes, [compare a change](tools/ui-capture/README.md#review-a-change) or record findings. Check the rendered images against the [visual design](docs/dev/visual-design.md). Linux CI provides a subset as `Gewu-linux-visual-review`.

## Windows x64

Use stable Rust for `x86_64-pc-windows-msvc`, the Visual Studio C++ build tools, a Windows SDK with `rc.exe` and `fxc.exe`, and PowerShell 7.4 or later. Run these commands on Windows from the repository root.

```powershell
cargo run --locked -p gewu-gpui -- "tools/ui-capture/fixtures/Harbor observations.csv"
pwsh -File scripts/package-windows.ps1
```

The [packaging script](scripts/package-windows.ps1) checks the release executable and verifies `Gewu.exe` and `LICENSE` in `build/windows/Gewu-windows-x86_64.zip`. The portable build uses the static MSVC runtime and stores preferences and recent documents in the user profile. It has no installer, signature, file associations or update service.

The [Windows workflow](.github/workflows/windows.yml) runs the workspace tests, checks both GPUI backends and builds the ZIP on a Windows runner. A manual run with `visual_review` also requests [native window captures](tools/ui-capture/README.md#windows-desktop-capture).

## Linux Flatpak

On x86-64 or ARM64 Linux, enter the project shell with `nix develop .#flatpak`. It provides the packaging tools. Without Nix, install Cargo, Rust, Flatpak, flatpak-builder, desktop-file-utils, AppStream and D-Bus. The host must allow unprivileged user namespaces. A desktop environment is optional for building.

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
dbus-run-session -- scripts/package-flatpak.sh
```

The first command adds the Flathub remote to the current user's Flatpak installation. The [build script](scripts/package-flatpak.sh) vendors the locked Cargo dependencies under `build/flatpak`. Flatpak Builder installs or updates the matching Freedesktop SDK, Rust extension and runtime from Flathub for this user. They remain installed after leaving the Nix shell. Compilation runs offline inside the SDK. The script produces `build/flatpak/cc.loongw.Gewu.flatpak` without installing or publishing Gewu.

To try the bundle in a graphical session with a working FileChooser portal, run the following from the repository root.

```sh
flatpak install --user --bundle build/flatpak/cc.loongw.Gewu.flatpak
flatpak run --user --file-forwarding cc.loongw.Gewu @@ "$PWD/crates/gewu-gpui/tests/workflow.csv" @@
```

After installing the bundle, run `dbus-run-session -- scripts/capture-flatpak.sh build/flatpak/gewu-x11.png` in the Flatpak shell to capture the CSV fixture on a private Xvfb display. Outside Nix this additionally requires Xvfb, xauth, xdotool and ImageMagick with X11 support. The script isolates preferences and history inside the sandbox. Add the screenshot to a visual report with `--flatpak build/flatpak/gewu-x11.png`.

The [Flatpak workflow](.github/workflows/flatpak.yml) checks an installed x86-64 build under Xvfb and uploads `Gewu-flatpak-x11`. Check file forwarding, Open and Save dialogs, and reopening exports separately on Wayland and X11. Include a path with spaces and cancel each dialog once. The manifest grants no host directories or network access.

## Package and verify

Assemble an ad-hoc signed local app on a Mac with Xcode, Icon Composer support and `jq` for reading the version from Cargo. Use the distribution CPU target so the binary also runs on older supported machines. The Apple Silicon example uses M1 instructions. Intel builds use `-Ctarget-cpu=x86-64`. Choose an output directory without an existing `Gewu.app`.

```sh
MACOSX_DEPLOYMENT_TARGET=15.0 RUSTFLAGS=-Ctarget-cpu=apple-m1 scripts/build-macos.sh release 1 build/native
open build/native/Gewu.app
```

Check release builds with the [signing and update guide](docs/dev/app-updates.md).

## Measure scrolling

Follow the [macOS scrolling procedure](crates/gewu-gpui/README.md#measure-scrolling-on-macos) to time a release build, check for blank cells and sample resources. Use a real display for the [performance targets](crates/gewu-gpui/README.md#performance-targets). Window tests simulate drawing and input.
