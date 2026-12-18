use std::env::consts::OS;

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

use super::*;

#[test]
fn offer_binds_the_platform_channel_version_and_archive() {
    let key = Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
    let public = STANDARD.encode(key.public_key());
    let mut current = BuildInfo {
        version: Version::new(1, 0, 0),
        build: 1,
        channel: "stable".into(),
        commit: "old".into(),
    };
    let arch = release::arch();
    let bytes = json!({
        "version":"1.1.0", "build":2, "channel":"stable", "commit":"new",
        "os":OS, "arch":arch, "url":"https://example.org/app", "size":3,
        "sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    })
    .to_string();
    let feed = json!({"schema":1, "artifacts": {format!("{OS}-{arch}"): {
        "payload":STANDARD.encode(&bytes), "signature":STANDARD.encode(key.sign(bytes.as_bytes()))
    }}})
    .to_string();
    let select = |current: &BuildInfo, keys: &str| release::select(feed.as_bytes(), current, keys);
    assert!(select(&current, &STANDARD.encode([0; 32])).is_err());
    let executable = std::env::current_exe().unwrap();
    let update = AvailableUpdate {
        record: select(&current, &public).unwrap().unwrap(),
        installation: Arc::new(Installation {
            original: Handle::from_path(&executable).unwrap(),
            executable,
        }),
    };
    assert!(update.clone().verify(&b"abc"[..], |_| {}).is_ok());
    assert!(update.verify(&b"abd"[..], |_| {}).is_err());
    current.build = 2;
    assert!(select(&current, &public).unwrap().is_none());
    current.channel = "nightly".into();
    assert!(select(&current, &public).is_err());
}

#[cfg(unix)]
#[test]
#[ignore = "requires a native package from Release"]
fn install_package() {
    let dir = tempfile::tempdir().unwrap();
    let archive = PathBuf::from(std::env::var_os("GEWU_ARCHIVE").unwrap());
    #[cfg(target_os = "macos")]
    let executable = dir.path().join("Gewu.app/Contents/MacOS/Gewu");
    #[cfg(target_os = "linux")]
    let executable = dir.path().join("gewu");
    std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
    std::fs::write(&executable, b"original").unwrap();
    let installed = Installation {
        original: Handle::from_path(&executable).unwrap(),
        executable,
    };
    let info = BuildInfo::current();
    unix::install(&archive, &installed, &info).unwrap();
    assert_ne!(
        installed.original,
        Handle::from_path(&installed.executable).unwrap()
    );
    assert!(unix::install(&archive, &installed, &info).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

/// Verify the signing tool's output with the client before publishing it.
#[test]
#[ignore = "requires the release job's signed feed and archives"]
fn verify_release() {
    let channel = std::env::var("GEWU_CHANNEL").unwrap();
    let version = std::env::var("GEWU_VERSION").unwrap();
    let keys = std::env::var("GEWU_UPDATE_KEYS").unwrap();
    let dir = PathBuf::from(std::env::var_os("GEWU_DIST").unwrap());
    let feed = std::fs::read(dir.join(format!("Gewu-v{version}.json"))).unwrap();
    let current = BuildInfo {
        version: Version::parse("0.0.0-0").unwrap(),
        build: 0,
        channel,
        commit: String::new(),
    };
    let record = release::select(&feed, &current, &keys).unwrap().unwrap();
    assert_eq!(record.info.version.to_string(), version);
    let executable = std::env::current_exe().unwrap();
    let file = File::open(dir.join(record.url.rsplit('/').next().unwrap())).unwrap();
    let offer = AvailableUpdate {
        installation: Arc::new(Installation {
            original: Handle::from_path(&executable).unwrap(),
            executable,
        }),
        record,
    };
    offer.verify(file, |_| {}).unwrap();
}
