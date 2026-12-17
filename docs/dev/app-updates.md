# macOS packaging and updates

Local builds use an ad-hoc signature. Use the [development guide](../../DEVELOPMENT.md#package-and-verify) to package one. Release builds use a single macOS code-signing layer: a persistent self-signed code-signing certificate by default, or an Apple Developer ID Application certificate with Apple notarization when configured. The application identifier is `cc.loongw.Gewu`.

## Release configuration

The release workflow uses the following GitHub Actions configuration. Installed bundles verify updates against their own code-signing designated requirement via macOS `Security.framework`, so keeping the signing certificate consistent across releases preserves automatic updates.

| Setting | Kind | Purpose |
| --- | --- | --- |
| `SIGNING_IDENTITY` | Variable | Common name or signing identity of the code-signing certificate in the `.p12` bundle |
| `SIGNING_CERTIFICATE`, `SIGNING_CERTIFICATE_PASSWORD` | Secrets | Base64 PKCS#12 code-signing certificate with private key and its import password |
| `APPLE_TEAM_ID` | Variable (optional) | Set to enable Apple notarization, stapling, and Gatekeeper checks during release |
| `NOTARY_APPLE_ID`, `NOTARY_APP_PASSWORD` | Secrets (optional) | Apple ID and app-specific password when `APPLE_TEAM_ID` is set |

To create a persistent self-signed macOS code-signing `.p12` certificate locally without an Apple Developer account:

```sh
cat > codesign.cnf <<'EOF'
[req]
distinguished_name = dn
prompt = no
x509_extensions = codesign
[dn]
CN = Gewu Self-Signed Code Signing
[codesign]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
EOF

openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout gewu-signing.key -out gewu-signing.crt -config codesign.cnf
openssl pkcs12 -export -legacy -inkey gewu-signing.key -in gewu-signing.crt \
  -out gewu-signing.p12 -name "Gewu Self-Signed Code Signing"
base64 -i gewu-signing.p12 | pbcopy
```

Back up `gewu-signing.p12` in a password manager before discarding the temporary key files.

The [Release workflow](../../.github/workflows/release.yml) builds `gewu-gpui` and `gewu-update` per architecture, signs the helper and the application bundle with Hardened Runtime, and notarizes and staples when `APPLE_TEAM_ID` is configured. It extracts each ZIP, verifies the signature, resources and executable architectures, and compares the two sets of update metadata. The manual `macos-signed` rehearsal uses the release credentials and stops after verification.

Only a stable `vX.Y.Z` tag matching the workspace version publishes the signed ZIPs and `update.json` with `version`, `build`, and `minimum_macos`. The [nightly builds](../../DEVELOPMENT.md#package-and-verify) use a separate prerelease. Nightly and local macOS bundles omit `gewu-update`.

## Update authentication

The application ships the [Rust helper](../../crates/gewu-update/src/main.rs) at `Contents/Helpers/gewu-update`. It queries `update.json` and downloads the matching `Gewu-v<version>-macos-<arch>.zip` over HTTPS via `NSURLSession`, extracts it with `/usr/bin/ditto`, reads `Info.plist` and the running macOS version via Foundation APIs, checks 64-bit Mach-O architectures directly, and validates the staged bundle against the installed application's designated signing requirement via `Security.framework`. It rejects ad-hoc signed installations, checks `version`, `build`, and `minimum_macos`, and atomically exchanges the bundles in the installation directory. The installer locks the enclosing directory before reading the installed identity and version, then keeps it locked through exchange and staging cleanup. Installation requires write access beside the bundle; reopen Gewu to run the update.

When migrating later from a self-signed certificate to an Apple Developer ID certificate, publish a bridge release signed with the existing self-signed certificate whose `EXTRA_TRUSTED_REQUIREMENTS` in [security.rs](../../crates/gewu-update/src/security.rs) includes the Apple Team requirement (`identifier "cc.loongw.Gewu" and anchor apple generic and certificate leaf[subject.OU] = "<TEAM_ID>"`), then cut subsequent releases with the Developer ID certificate.

The Updates menu stores `automatic_update_checks` and `automatic_update_install` in `settings.json`, and `last_update_check` in `state.json`. Automatic checks run at most once every 24 hours after a successful check, and retry after one hour if a check fails while Gewu is running. Manual checks are available immediately. The app calls `gewu-update check APP` to find the available version and passes that version to `gewu-update install APP EXPECTED_VERSION`. An empty successful response means there is no compatible update. Installation prints the confirmed version only after the bundle exchange succeeds. A changed offer requires another check.

Helper failures use process exit codes. Code 2 means the installation directory is busy, 3 indicates a transfer failure, 4 an invalid or changed offer, 5 a rejected candidate and 6 a local installation failure. Code 1, unknown codes and signals are unclassified. Standard error carries diagnostic text. The app ignores standard output on failure.

Stable releases run serially. The workflow selects the latest published stable release with update metadata, checks that the new version is higher and chooses the larger of the workflow run number and the previous build plus one. Each architecture rehearses an offline upgrade of a temporary installation from the previous signed ZIP using the current installer, including signature verification and atomic exchange. The first release uses a signed fixture with an older version. The rehearsal never launches the downloaded application.

Before shipping, test the running app’s download, restart and update prompts on a clean installation.
