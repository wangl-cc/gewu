//! Package identity shared by the executable's build probe and the native updater.
#![forbid(unsafe_code)]

use semver::Version;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildInfo {
    pub version: Version,
    pub build: u64,
    pub channel: String,
    pub commit: String,
}

impl BuildInfo {
    /// The identity embedded at compile time. Invalid release versions or build numbers
    /// panic so a misconfigured package fails its build probe.
    pub fn current() -> Self {
        Self {
            version: Version::parse(
                option_env!("GEWU_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")),
            )
            .unwrap_or_else(|_| panic!("Invalid build version")),
            build: option_env!("GEWU_BUILD")
                .unwrap_or("0")
                .parse()
                .unwrap_or_else(|_| panic!("Invalid build number")),
            channel: option_env!("GEWU_CHANNEL").unwrap_or("development").into(),
            commit: option_env!("GEWU_COMMIT").unwrap_or("unknown").into(),
        }
    }
}
