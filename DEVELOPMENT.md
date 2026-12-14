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
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p gewu-gpui --no-default-features --all-targets -- -D warnings
cargo +nightly fmt --all --check
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
cargo deny --locked check
```

Use `cargo test --locked -p gewu-gpui` for its GPUI test-support window workflows and `cargo test --locked -p gewu-app` for the application model. On changes to a codec, run Core tests with no default features and again with only the affected feature enabled, for example `cargo test --locked -p gewu-core --no-default-features --features csv`. The [Core README](crates/gewu-core/README.md) describes engine APIs and benchmarks. Apply the repository's unstable rustfmt rules with `cargo +nightly fmt --all`. Run `pnx markdownlint-cli2 --config .markdownlint.yaml <changed-files>` after editing Markdown.

## Visual review

On macOS with Metal or on Linux in `nix develop .#ui-capture`, run `cargo run --locked -p gewu-ui-capture` and open `target/ui-capture/index.html`. The default run checks every theme and group and queues one example per scene. Add `-- --mode standard --group overview` for a quick check or `-- --baseline DIR` to review changes. The Linux Rust CI job uploads a subset as `Gewu-linux-visual-review`. See the [visual review guide](tools/ui-capture/README.md) for cross-platform reports, agent review with `visual-qa` and recording findings for a human decision.

## Windows x64

Use stable Rust for `x86_64-pc-windows-msvc`, the Visual Studio C++ build tools, a Windows SDK with `rc.exe` and `fxc.exe`, and PowerShell 7.4 or later. Run these commands on Windows from the repository root.

```powershell
cargo run --locked -p gewu-gpui -- "tools/ui-capture/fixtures/Harbor observations.csv"
pwsh -File scripts/package-windows.ps1
```

The [packaging script](scripts/package-windows.ps1) builds the release GUI with the static MSVC runtime. It checks the executable architecture, subsystem, per-monitor DPI declaration, icon and version, then verifies the archived copies of `Gewu.exe` and `LICENSE` in `build/windows/Gewu-windows-x86_64.zip`. The executable uses the Windows user profile for preferences and recent documents. No installer, signing, file associations or update service are included.

The [Windows workflow](.github/workflows/windows.yml) runs the workspace tests, checks both GPUI backends and builds the ZIP on a Windows runner. A manual run with `visual_review` also requests [native window captures](tools/ui-capture/README.md#windows-desktop-capture). Verify the [Windows acceptance checklist](docs/dev/native-acceptance.md#windows-x64-preview) on a desktop before distributing the preview.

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

The [Flatpak workflow](.github/workflows/flatpak.yml) builds an x86-64 bundle, installs it and opens a CSV inside the sandbox under Xvfb with software rendering. It checks the recent file entry that Gewu writes after loading the table, checks for rendered content in the table body and uploads the window PNG as `Gewu-flatpak-x11`. Check file forwarding, the Open and Save dialogs, and reopening exported files separately on Wayland and X11. Include a path with spaces and cancel each dialog once. The manifest grants no host directories or network access.

## Package and verify

Assemble an ad-hoc signed local app on a Mac with Xcode and Icon Composer support. Use the distribution CPU target so the binary also runs on older supported machines. The Apple Silicon example uses M1 instructions. Intel builds use `-Ctarget-cpu=x86-64`. Choose an output directory without an existing `Gewu.app`.

```sh
MACOSX_DEPLOYMENT_TARGET=15.0 RUSTFLAGS=-Ctarget-cpu=apple-m1 cargo build --locked --release -p gewu-gpui -p gewu-update
scripts/package-macos.sh target/release/gewu-gpui 0.1.0 1 build/native
open build/native/Gewu.app
```

Check release builds with the [signing and update guide](docs/dev/app-updates.md). The [native acceptance checklist](docs/dev/native-acceptance.md) identifies which behaviors need a real window, VoiceOver, published update artifacts or physical display measurements. The test platform uses simulated drawing and input; measure rendering in a release application on the target display.

## Measure scrolling

Generate the standard two-million-row dataset, then run the three scrolling workloads in an active window on an unlocked display. Arguments following the dataset are seconds per workload, width and height in logical pixels.

```sh
cargo run --locked --release -p gewu-data-gen -- sample.parquet 2000000
cargo run --locked --release -p gewu-gpui --example scroll -- sample.parquet 10 1280 800
```
