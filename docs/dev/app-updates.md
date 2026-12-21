# Distribution and updates

The [Release workflow](../../.github/workflows/release.yml) builds and verifies all five native packages. GitHub Releases hosts the packages and signed records. A [Cloudflare Worker](../../distribution/wrangler.toml) serves `install.sh`, `stable.json` and `nightly.json`.

- **Stable** — After CI passes on `main`, push a `vX.Y.Z` tag matching the workspace version at that commit.
- **Scheduled Nightly** — At 02:17 UTC, publish new builds from the default branch under the `nightly` tag. A complete build for the same commit skips compilation.
- **Manual Nightly** — Run Release for all five artifacts. Select `publish` on the default branch to update the public Nightly.

## Release identity

The [release tool](../../scripts/release.py) uses the original workflow run's creation time for the build number (Unix seconds) and Nightly version suffix (UTC). Reruns keep the same identity. Both version and build must advance within a channel. Run a packaged binary with `--gewu-build-info` to inspect its [build identity](../../crates/gewu-build-info/src/lib.rs).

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

See [Install and update](../../README.md#install-and-update) for user instructions. Release fills the [installer template](../../distribution/install.sh.in) with verified download URLs and SHA-256 digests. The script runs without privilege elevation.

On macOS the script uses Applications or the user’s Applications directory. On Linux it installs the launcher, icon and licenses under `XDG_DATA_HOME` (default `~/.local/share`). Rerun it to refresh desktop integration.

## Update transaction

The [updater](../../crates/gewu-update/src/lib.rs) checks the Ed25519 signature on the exact payload bytes, then validates the channel, platform, minimum OS, version and build. A valid signature authenticates an offer but cannot prove it is the latest release.

When enabled, automatic checks run every 24 hours and retry transient network failures after one hour. [Downloads and installation](../spec/interface.md#updates) require separate user choices. Development builds disable updates.

The [cache](../../crates/gewu-update/src/cache.rs) holds one verified download per channel and platform. A new download replaces the previous one only after its length and digest match the signed record. On launch, Gewu rechecks cached updates against the installed build and current keys.

Installation requires a writable destination that still identifies the original executable. Gewu verifies a private copy of the selected update before replacing the installation. A failed attempt keeps the download available for retry.

- macOS and Linux run the staged build probe, then atomically exchange app bundles or rename the executable on the same filesystem. Successful installation removes the cached download.
- Windows waits for the app to exit before replacement and clears the download on the next launch. Close other instances if the executable is locked.

## Publication and recovery

Release tests the built packages on temporary installations, signs the records and verifies a signed archive using the Rust client. It uploads packages before their signed record and verifies the GitHub asset digests before generating the site. Both channels share one deployment. Only after verifying the public site does it retire Nightly packages older than the previous batch.

Rerun a failed workflow to resume deployment of an already published batch. A repeat run skips deployment only when the public installer and every published channel feed match the expected site. A mismatch redeploys the site without rebuilding or signing packages again. A new scheduled run can rebuild a Nightly with missing assets. If a published Stable asset is damaged, restore the exact signed bytes or publish a higher Stable version. A damaged channel must be repaired before deploying a site that points to it. Never replace a published Stable package with different bytes under the same version.
