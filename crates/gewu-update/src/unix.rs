use std::{fs::File, io, path::Path, process::Command};

use same_file::Handle;

use crate::{BuildInfo, Error, Installation};

// Stage on the installation filesystem. Hold the directory lock only while
// checking the installed identity and committing the replacement.
pub(super) fn install(
    archive: &Path,
    installed: &Installation,
    info: &BuildInfo,
) -> Result<(), Error> {
    let executable = &installed.executable;
    #[cfg(target_os = "macos")]
    let target = executable
        .ancestors()
        .nth(3)
        .filter(|p| {
            p.extension().is_some_and(|ext| ext == "app")
                && executable.ends_with("Contents/MacOS/Gewu")
        })
        .ok_or(Error::Rejected(
            "Expected an installed Gewu application bundle.",
        ))?;
    #[cfg(target_os = "linux")]
    let target = executable.as_path();
    let parent = target
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)
        .map_err(io::Error::from)?;
    let staging = tempfile::Builder::new()
        .prefix(".gewu-update-")
        .tempdir_in(parent)?;
    #[cfg(target_os = "macos")]
    let (candidate, binary) = {
        let app = staging.path().join("Gewu.app");
        let binary = app.join("Contents/MacOS/Gewu");
        let plist = app.join("Contents/Info.plist");
        let status = Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(archive)
            .arg(staging.path())
            .output()?;
        if !status.status.success() {
            return Err(
                io::Error::other(String::from_utf8_lossy(&status.stderr).into_owned()).into(),
            );
        }
        let identifier = Command::new("/usr/bin/plutil")
            .args(["-extract", "CFBundleIdentifier", "raw"])
            .arg(plist)
            .output()?;
        if !identifier.status.success()
            || identifier.stdout != b"cc.loongw.Gewu\n"
            || !Command::new("/usr/bin/codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(&app)
                .status()?
                .success()
        {
            return Err(Error::Rejected("Invalid application bundle."));
        }
        (app, binary)
    };
    #[cfg(target_os = "linux")]
    let (candidate, binary) = {
        use std::{fs, os::unix::fs::PermissionsExt};
        let binary = staging.path().join("gewu");
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive)?));
        for entry in tar.entries()? {
            let mut entry = entry?;
            if entry.path()?.as_ref() == Path::new("gewu") && entry.header().entry_type().is_file()
            {
                let mut out = File::create_new(&binary)?;
                io::copy(&mut entry, &mut out)?;
                out.set_permissions(fs::Permissions::from_mode(0o755))?;
                out.sync_all()?;
                break;
            }
        }
        (binary.clone(), binary)
    };

    // The signed executable must actually load on this host and identify itself
    // as this build. A missing shared library leaves the working app intact.
    let probe = Command::new(binary).arg("--gewu-build-info").output()?;
    if !probe.status.success() || &serde_json::from_slice::<BuildInfo>(&probe.stdout)? != info {
        return Err(Error::Rejected(
            "The candidate cannot run or has the wrong build identity.",
        ));
    }
    let directory = File::open(parent)?;
    directory.try_lock().map_err(io::Error::from)?;
    if Handle::from_path(executable)? != installed.original {
        return Err(Error::Rejected(
            "The installation changed. Reopen Gewu before updating.",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        renameat_with(CWD, &candidate, CWD, target, RenameFlags::EXCHANGE)
            .map_err(io::Error::from)?;
    }
    #[cfg(target_os = "linux")]
    std::fs::rename(candidate, target)?;
    Ok(())
}

#[cfg(target_os = "macos")]
pub(super) fn os_version() -> Result<semver::Version, Error> {
    let output = Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()?;
    let mut version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    while version.matches('.').count() < 2 {
        version.push_str(".0");
    }
    semver::Version::parse(&version).map_err(|_| Error::Rejected("Cannot determine macOS version."))
}
