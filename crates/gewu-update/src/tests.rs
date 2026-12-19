use std::{
    env::consts::OS,
    fs::{self, File},
};

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

use super::*;

fn client(dir: &std::path::Path, current: BuildInfo, keys: String) -> Updater {
    let executable = std::env::current_exe().unwrap();
    Updater {
        installation: Arc::new(Installation {
            original: Handle::from_path(&executable).unwrap(),
            executable,
        }),
        cache: dir.join("download"),
        current,
        keys,
        base: "https://example.org",
    }
}

fn signed_feed() -> (BuildInfo, String, String) {
    let key = Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
    let public = STANDARD.encode(key.public_key());
    let current = BuildInfo {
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
    (current, public, feed)
}

#[test]
fn offer_binds_the_platform_channel_version_and_archive() {
    let (mut current, public, feed) = signed_feed();
    let select = |current: &BuildInfo, keys: &str| release::select(feed.as_bytes(), current, keys);
    assert!(select(&current, &STANDARD.encode([0; 32])).is_err());
    let dir = tempfile::tempdir().unwrap();
    let updater = client(dir.path(), current.clone(), public.clone());
    let offer = updater.offer(feed.as_bytes().to_vec()).unwrap().unwrap();
    assert!(offer.save(&b"abd"[..], |_| {}).is_err());
    assert!(!updater.cache.exists());
    current.build = 2;
    assert!(select(&current, &public).unwrap().is_none());
    current.channel = "nightly".into();
    assert!(select(&current, &public).is_err());
}

#[test]
fn cached_download_is_reauthenticated_on_reopen_and_rechecked_for_installation() {
    let (mut current, public, feed) = signed_feed();
    let dir = tempfile::tempdir().unwrap();
    let updater = client(dir.path(), current.clone(), public.clone());
    let offer = updater.offer(feed.as_bytes().to_vec()).unwrap().unwrap();
    offer.save(&b"abc"[..], |_| {}).unwrap();

    let reopened = client(dir.path(), current.clone(), public.clone());
    let ready = reopened.cached().unwrap();
    // A republished feed can have different formatting or other platforms' records.
    let refreshed = format!("{feed}\n").into_bytes();
    assert!(matches!(
        reopened.select(refreshed),
        Ok(Some(Update::Ready(_)))
    ));
    let archive = dir.path().join("staged");
    ready.stage(&archive).unwrap();
    assert_eq!(fs::read(&archive).unwrap(), b"abc");
    assert!(
        client(dir.path(), current.clone(), STANDARD.encode([0; 32]))
            .cached()
            .is_none()
    );
    let mut altered = fs::read(&reopened.cache).unwrap();
    *altered.last_mut().unwrap() ^= 1;
    fs::write(&reopened.cache, altered).unwrap();
    assert!(ready.stage(&archive).is_err());
    assert!(matches!(
        reopened.select(feed.as_bytes().to_vec()),
        Ok(Some(Update::Available(_)))
    ));
    current.build = 2;
    assert!(client(dir.path(), current, public).cached().is_none());
    assert!(!updater.cache.exists());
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
    let cache = tempfile::tempdir().unwrap();
    let updater = client(cache.path(), current, keys);
    let offer = updater.offer(feed).unwrap().unwrap();
    assert_eq!(offer.info().version.to_string(), version);
    let info = offer.info().clone();
    let file = File::open(dir.join(offer.record.url.rsplit('/').next().unwrap())).unwrap();
    offer.save(file, |_| {}).unwrap();
    assert_eq!(updater.cached().unwrap().info(), &info);
}
