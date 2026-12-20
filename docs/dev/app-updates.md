# Distribution and updates

[Release](../../.github/workflows/release.yml) builds macOS ZIPs, a portable Windows ZIP and Linux tarballs. GitHub Releases stores versioned packages and signed records. A dedicated [Cloudflare Worker](../../distribution/wrangler.toml) serves `install.sh`, `stable.json` and `nightly.json` as static assets. Clients only fetch their own channel and the selected package. [CI (Packaging)](../../.github/workflows/ci-packaging.yml) checks release inputs without building packages or using signing keys.

## Release identity

The [release tool](../../scripts/release.py) reads the workspace version and the original Actions run creation time once for all five builds. Stable uses a matching `vX.Y.Z` tag. Nightly uses the fixed `nightly` prerelease tag and versioned assets such as `Gewu-v1.2.0-nightly-20261218021700-macos-arm64.zip`. The timestamp is UTC. Unix seconds from the same instant supply the build number. Reruns keep the same identity. Both version and build must advance within a channel.

Every package embeds `GEWU_VERSION` without the leading `v`, `GEWU_BUILD`, `GEWU_CHANNEL` and `GEWU_COMMIT`. macOS uses the numeric base version and build in Info.plist. Windows retains the full version in its string resources. The internal `--gewu-build-info` probe and the native updater read the same [build identity](../../crates/gewu-build-info/src/lib.rs).

## First publication

Bind `gewu-updates.loongw.cc` to `gewu-updates` as a Cloudflare custom domain before publishing. Manage the domain separately so GitHub Actions only needs permission to deploy the Worker. Each deployment replaces the complete set of static assets. The installer is trusted on first use, so restrict write access to the Worker as carefully as access to release signing. Protect the default branch, release tags and the workflow.

| Actions setting | Kind | Purpose |
| --- | --- | --- |
| `GEWU_UPDATE_BASE` | Variable | Public HTTPS origin of the update Worker, without a trailing slash |
| `CLOUDFLARE_ACCOUNT_ID` | Variable | Cloudflare account that owns the Worker |
| `CLOUDFLARE_API_TOKEN` | Secret | Workers Scripts Edit permission scoped to that account |
| `STABLE_UPDATE_KEYS`, `NIGHTLY_UPDATE_KEYS` | Variables | Distinct per-channel lists of base64 raw Ed25519 public keys, comma-separated |
| `STABLE_UPDATE_SIGNING_KEY`, `NIGHTLY_UPDATE_SIGNING_KEY` | Secrets | The active base64 32-byte Ed25519 private seed for each channel |

Generate key pairs independently in a protected environment. Retain a separate backup. The build only receives public information. The signing step receives the active channel’s private seed and verifies its own output against the configured public keys. To rotate a key, first publish an application that includes both public keys and sign it with the existing key. Clients that skip that release need a manual install when the signing key changes.

macOS builds use ad-hoc signing by default. To sign Stable builds with Developer ID, set `APPLE_TEAM_ID` and `SIGNING_IDENTITY` as variables and provide `SIGNING_CERTIFICATE` (base64 PKCS#12), `SIGNING_CERTIFICATE_PASSWORD`, `NOTARY_APPLE_ID` and `NOTARY_APP_PASSWORD` as secrets. The workflow signs, notarizes, staples and checks the application. Platform code signing and update authentication are independent.

## Installation

The generated POSIX installer selects the platform and uses URLs and SHA-256 digests from verified records. Download [install.sh](https://gewu-updates.loongw.cc/install.sh), review it and run it with `sh install.sh` for Stable or `GEWU_CHANNEL=nightly sh install.sh` for Nightly. The [source template](../../distribution/install.sh.in) has no download locations until Release fills them in.

macOS installs Gewu.app in Applications or the user’s Applications directory. Linux installs the executable at `~/.local/bin/gewu` and puts the desktop entry, icon and licenses under `XDG_DATA_HOME` (default `~/.local/share`). Rerun the script to refresh desktop integration. On Windows, extract the portable ZIP and run Gewu.exe. None of these installers elevates privileges.

## Update transaction

The [library](../../crates/gewu-update/src/lib.rs) verifies each selected record’s Ed25519 signature over the exact decoded payload bytes before reading the offer. The payload binds the version, build, commit, channel, OS, architecture, minimum OS where applicable, HTTPS URL, size and SHA-256 digest. The client rejects mismatched channels or targets and checks both version and build. Authentication does not guarantee that a server has offered the latest release.

The shell schedules blocking work off the UI thread. It checks every 24 hours when enabled and retries transient network failures after one hour while running. Automatic downloads require a separate opt-in. Both manual and automatic downloads stop at the same confirmation window.

The [cache](../../crates/gewu-update/src/cache.rs) holds one download per channel and platform in the user's cache directory. Gewu publishes the signed feed and archive together after verifying the length and SHA-256 digest. On launch it authenticates the cached offer against the installed build and current keys, then checks the archive again. The window tracks the saved offer independently of the current check or download. A replacement becomes ready only after verification and cache publication. This allows offline installation. **Check Again** requests a fresh offer.

Only **Install Update** starts installation. Gewu verifies a private copy against the offer the user confirmed before passing it to the platform installer. The installation must be writable and still refer to the executable captured at startup. A failed installation leaves the download available for another attempt. Unix removes the cached download after replacement. Windows retires it when the updated application next starts.

- macOS stages and validates the bundle beside the installation and atomically exchanges directories.
- Linux stages the executable on the destination filesystem and replaces it with a rename. Both Unix installers run the staged build probe before replacement.
- Windows starts a temporary copy of the running executable, transfers the verified executable over a private pipe and waits for the application to exit before replacement. The UI reports the pending installation separately. Close other instances if the executable is locked.

Local development builds leave the update service inactive.

## Publication and recovery

Release tests the built packages on temporary installations, signs the records and verifies a signed archive using the Rust client. It uploads packages before their signed record and verifies the GitHub asset digests before generating the site. Both channels share one deployment. Only after verifying the public site does it retire Nightly packages older than the previous batch.

Rerun a failed workflow to resume deployment of an already published batch. A repeat run skips deployment only when the public installer and every published channel feed match the expected site. A mismatch redeploys the site without rebuilding or signing packages again. A new scheduled run can rebuild a Nightly with missing assets. If a published Stable asset is damaged, restore the exact signed bytes or publish a higher Stable version. A damaged channel must be repaired before deploying a site that points to it. Never replace a published Stable package with different bytes under the same version.
