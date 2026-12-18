use std::{
    collections::HashMap,
    env::consts::{ARCH, OS},
};

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use base64::{Engine, engine::general_purpose::STANDARD};
use semver::Version;
use serde::Deserialize;

use crate::{BuildInfo, Error};

#[derive(Deserialize)]
struct Feed {
    schema: u32,
    artifacts: HashMap<String, Signed>,
}

#[derive(Deserialize)]
struct Signed {
    payload: String,
    signature: String,
}

#[derive(Clone, Deserialize)]
pub(super) struct Record {
    #[serde(flatten)]
    pub info: BuildInfo,
    os: String,
    arch: String,
    minimum_os: Option<Version>,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

pub(super) fn arch() -> &'static str {
    match (OS, ARCH) {
        ("macos", "aarch64") => "arm64",
        _ => ARCH,
    }
}

pub(super) fn select(
    bytes: &[u8],
    current: &BuildInfo,
    keys: &str,
) -> Result<Option<Record>, Error> {
    let mut feed: Feed = serde_json::from_slice(bytes)?;
    if feed.schema != 1 {
        return Err(Error::Rejected("Unknown update format."));
    }
    let signed = feed
        .artifacts
        .remove(&format!("{OS}-{}", arch()))
        .ok_or(Error::Rejected("No record for this platform."))?;
    let decode = |value| {
        STANDARD
            .decode(value)
            .map_err(|_| Error::Rejected("Invalid base64."))
    };
    let bytes = decode(&signed.payload)?;
    let signature = decode(&signed.signature)?;
    // Authenticate the exact published bytes before interpreting any metadata.
    if !keys.split(',').any(|key| {
        STANDARD.decode(key).is_ok_and(|key| {
            UnparsedPublicKey::new(&ED25519, key)
                .verify(&bytes, &signature)
                .is_ok()
        })
    }) {
        return Err(Error::Rejected("Invalid release signature."));
    }
    let record: Record = serde_json::from_slice(&bytes)?;
    let version = &record.info.version;
    let channel_matches = match current.channel.as_str() {
        "stable" => version.pre.is_empty(),
        "nightly" => version
            .pre
            .as_str()
            .strip_prefix("nightly-")
            .is_some_and(|s| s.len() == 14 && s.bytes().all(|b| b.is_ascii_digit())),
        _ => false,
    };
    if record.os != OS
        || record.arch != arch()
        || record.info.channel != current.channel
        || !channel_matches
        || !version.build.is_empty()
        || !record.url.starts_with("https://")
        || !(1..=512 * 1024 * 1024).contains(&record.size)
    {
        return Err(Error::Rejected(
            "Invalid release for this channel or platform.",
        ));
    }
    if version <= &current.version || record.info.build <= current.build {
        return Ok(None);
    }
    if let Some(minimum) = &record.minimum_os {
        #[cfg(target_os = "macos")]
        if &crate::unix::os_version()? < minimum {
            return Ok(None);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = minimum;
            return Err(Error::Rejected("Unsupported system version requirement."));
        }
    }
    Ok(Some(record))
}
