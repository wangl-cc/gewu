use std::{
    error::Error,
    ffi::OsString,
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    process::Command,
    ptr,
};

use objc2::runtime::AnyObject;
use objc2_foundation::{
    NSData, NSDictionary, NSProcessInfo, NSPropertyListMutabilityOptions,
    NSPropertyListSerialization, NSString,
};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use semver::Version;

use crate::{
    http, macho,
    release::{Release, Result, parse_macos_version},
    security,
};

const REPOSITORY: &str = "https://github.com/wangl-cc/gewu/releases";
const IDENTIFIER: &str = "cc.loongw.Gewu";
const ARCHIVE_LIMIT: u64 = 512 * 1024 * 1024;
#[cfg(target_arch = "aarch64")]
const ARCH: &str = "arm64";
#[cfg(target_arch = "x86_64")]
const ARCH: &str = "x86_64";

pub(crate) struct BundleInfo {
    pub identifier: String,
    pub version: Version,
    pub build: u64,
    pub minimum_macos: Version,
}

#[expect(
    unsafe_code,
    reason = "parses Info.plist via Foundation NSPropertyListSerialization"
)]
fn parse_info_plist(bytes: &[u8]) -> Result<BundleInfo> {
    let data = NSData::with_bytes(bytes);
    // SAFETY: `data` is a valid immutable `NSData`, and passing null for format out-param is
    // documented.
    let object = unsafe {
        NSPropertyListSerialization::propertyListWithData_options_format_error(
            &data,
            NSPropertyListMutabilityOptions::Immutable,
            ptr::null_mut(),
        )
    }
    .map_err(|err| err.localizedDescription().to_string())?;
    let dict = object
        .downcast_ref::<NSDictionary>()
        .ok_or("Info.plist root is not a dictionary.")?;
    let string = |key: &str| -> Result<String> {
        let key: &AnyObject = &NSString::from_str(key);
        let value = dict
            .objectForKey(key)
            .ok_or("Missing required Info.plist key.")?;
        value
            .downcast_ref::<NSString>()
            .map(|s| s.to_string())
            .ok_or_else(|| "Info.plist value is not a string.".into())
    };
    Ok(BundleInfo {
        identifier: string("CFBundleIdentifier")?,
        version: Version::parse(&string("CFBundleShortVersionString")?)?,
        build: string("CFBundleVersion")?.parse()?,
        minimum_macos: parse_macos_version(&string("LSMinimumSystemVersion")?)?,
    })
}

fn read_info_plist(app: &Path) -> Result<BundleInfo> {
    let bytes = fs::read(app.join("Contents/Info.plist"))?;
    parse_info_plist(&bytes)
}

fn os_version() -> Result<Version> {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    Ok(Version::new(
        u64::try_from(version.majorVersion)?,
        u64::try_from(version.minorVersion)?,
        u64::try_from(version.patchVersion)?,
    ))
}

// The application interprets these exit codes. Keep stderr diagnostic and compatible with
// callers that predate the classified failures. See docs/dev/app-updates.md.
#[derive(Debug)]
pub(super) enum Failure {
    Other(Box<dyn Error>),
    Busy,
    Transfer(Box<dyn Error>),
    Offer(Box<dyn Error>),
    Rejected(Box<dyn Error>),
    Install(Box<dyn Error>),
}

impl Failure {
    pub(super) fn report(self) -> (u8, String) {
        match self {
            Self::Other(error) => (1, error.to_string()),
            Self::Busy => (2, "Another update holds the installation directory.".into()),
            Self::Transfer(error) => (3, error.to_string()),
            Self::Offer(error) => (4, error.to_string()),
            Self::Rejected(error) => (5, error.to_string()),
            Self::Install(error) => (6, error.to_string()),
        }
    }
}

type Outcome<T> = std::result::Result<T, Failure>;

fn arguments(mut args: impl Iterator<Item = OsString>) -> Result<(PathBuf, Option<Version>)> {
    let action = args.next();
    let path = args
        .next()
        .ok_or("Usage: gewu-update check APP or gewu-update install APP EXPECTED_VERSION")?;
    let expected = match action.as_deref().and_then(|s| s.to_str()) {
        Some("check") => None,
        Some("install") => {
            let version = args
                .next()
                .ok_or("Install requires the version offered to the user.")?;
            Some(Version::parse(
                version.to_str().ok_or("Invalid expected version.")?,
            )?)
        }
        _ => return Err("Expected check or install.".into()),
    };
    if args.next().is_some() {
        return Err("Unexpected update arguments.".into());
    }
    Ok((fs::canonicalize(path)?, expected))
}

pub(super) fn run(args: impl Iterator<Item = OsString>) -> Outcome<()> {
    let (app, expected) = arguments(args).map_err(Failure::Other)?;
    let executable = std::env::current_exe().map_err(|error| Failure::Other(error.into()))?;
    let os = os_version().map_err(Failure::Other)?;
    let (release, available) = if let Some(expected) = expected {
        let installation = Installation::begin(&app, &executable)?;
        let release = latest()?;
        let available = installation.install(&release, &os, &expected, |archive| {
            let url = format!(
                "{REPOSITORY}/download/v{0}/Gewu-v{0}-macos-{ARCH}.zip",
                release.version
            );
            http::download_to_file(&url, archive, ARCHIVE_LIMIT)
        })?;
        (release, available)
    } else {
        let info = installed_info(&app, &executable).map_err(Failure::Other)?;
        let release = latest()?;
        let available = release
            .available_for(&info.version, info.build, &os, None)
            .map_err(Failure::Offer)?;
        (release, available)
    };
    if available {
        println!("{}", release.version);
    }
    Ok(())
}

fn latest() -> Outcome<Release> {
    let endpoint = format!("{REPOSITORY}/latest/download/update.json");
    let body = http::get_bytes(&endpoint, 16 * 1024).map_err(Failure::Transfer)?;
    Release::parse(&body).map_err(Failure::Offer)
}

fn installed_info(app: &Path, executable: &Path) -> Result<BundleInfo> {
    let info = read_info_plist(app)?;
    let helper = app.join("Contents/Helpers/gewu-update");
    if fs::canonicalize(helper)? != fs::canonicalize(executable)? || info.identifier != IDENTIFIER {
        return Err("Run the update helper from the Gewu bundle being updated.".into());
    }
    Ok(info)
}

/// The installed version and its identity are valid only for the duration of this lock.
struct Installation<'a> {
    app: &'a Path,
    parent: &'a Path,
    info: BundleInfo,
    _lock: File,
}

impl<'a> Installation<'a> {
    fn begin(app: &'a Path, executable: &Path) -> Outcome<Self> {
        let parent = app.parent().ok_or_else(|| {
            Failure::Install("The application has no enclosing directory.".into())
        })?;
        let directory = File::open(parent).map_err(|e| Failure::Install(e.into()))?;
        match directory.try_lock() {
            Ok(()) => (),
            Err(TryLockError::WouldBlock) => return Err(Failure::Busy),
            Err(TryLockError::Error(error)) => return Err(Failure::Install(error.into())),
        }
        let info = installed_info(app, executable).map_err(Failure::Install)?;
        Ok(Self {
            app,
            parent,
            info,
            _lock: directory,
        })
    }

    fn install(
        self,
        release: &Release,
        os: &Version,
        expected: &Version,
        fetch: impl FnOnce(&Path) -> Result<()>,
    ) -> Outcome<bool> {
        if !release
            .available_for(&self.info.version, self.info.build, os, Some(expected))
            .map_err(Failure::Offer)?
        {
            return Ok(false);
        }
        let staging = tempfile::Builder::new()
            .prefix(".gewu-update-")
            .tempdir_in(self.parent)
            .map_err(|error| Failure::Install(error.into()))?;
        let archive = staging.path().join("update.zip");
        fetch(&archive).map_err(Failure::Transfer)?;
        let candidate =
            expand(&archive, &staging.path().join("expanded")).map_err(Failure::Install)?;
        check_candidate(self.app, &candidate, release, os).map_err(Failure::Rejected)?;
        exchange(self.app, &candidate).map_err(Failure::Install)?;
        Ok(true)
    }
}

fn expand(archive: &Path, expanded: &Path) -> Result<PathBuf> {
    let ditto = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(archive)
        .arg(expanded)
        .output()?;
    if !ditto.status.success() {
        let details = String::from_utf8_lossy(&ditto.stderr);
        return Err(format!(
            "/usr/bin/ditto failed ({}): {}",
            ditto.status,
            details.trim()
        )
        .into());
    }
    Ok(expanded.join("Gewu.app"))
}

fn exchange(app: &Path, candidate: &Path) -> Result<()> {
    // One atomic exchange leaves a complete installed bundle even after interruption.
    renameat_with(CWD, candidate, CWD, app, RenameFlags::EXCHANGE)?;
    Ok(())
}

fn check_candidate(
    installed: &Path,
    candidate: &Path,
    release: &Release,
    os: &Version,
) -> Result<()> {
    let info = read_info_plist(candidate)?;
    if info.identifier != IDENTIFIER
        || info.version != release.version
        || info.build != release.build
        || info.minimum_macos != release.minimum_macos
        || &info.minimum_macos > os
        || !candidate.join("Contents/Helpers/gewu-update").is_file()
    {
        return Err("The staged application metadata does not match the expected release.".into());
    }
    for executable in ["Contents/MacOS/Gewu", "Contents/Helpers/gewu-update"] {
        macho::verify_arch(File::open(candidate.join(executable))?, ARCH)?;
    }
    security::verify_candidate(installed, candidate)
}

#[cfg(test)]
#[path = "macos_tests.rs"]
mod tests;
