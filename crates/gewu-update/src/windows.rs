//! Run a temporary copy of the installed executable. Both ends of this private
//! handoff are the same build, even when an update skips several releases.
use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{self, BufRead, Read, Write},
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Stdio},
};

use same_file::Handle;
use tempfile::NamedTempFile;
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    Storage::FileSystem::{
        DELETE, FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
        FILE_DISPOSITION_INFO_EX, FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_READ,
        FileDispositionInfoEx, SetFileInformationByHandle,
    },
    System::{
        Pipes::GetNamedPipeServerProcessId,
        Threading::{
            INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
    UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
};

const WORKER: &str = "GEWU_FINISH_UPDATE";
const EXECUTABLE: &str = "Gewu.exe";

pub(crate) fn install(archive: &Path, executable: &Path, original: &Handle) -> io::Result<()> {
    let directory = executable.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut source = pin(executable)?;
    if *original != Handle::from_file(source.try_clone()?)? {
        return Err(io::Error::other("The installed application changed."));
    }

    let mut worker = staging_file(directory, ".exe")?;
    io::copy(&mut source, worker.as_file_mut())?;
    let worker = worker.into_temp_path();
    hand_off(archive, &worker)?;
    unlink_worker(&worker);
    Ok(())
}

fn staging_file(directory: &Path, suffix: &str) -> io::Result<NamedTempFile> {
    tempfile::Builder::new()
        .prefix(".gewu-update-")
        .suffix(suffix)
        .make_in(directory, |path| {
            File::options()
                .write(true)
                .create_new(true)
                .share_mode(0)
                .open(path)
        })
}

fn hand_off(archive: &Path, worker: &Path) -> io::Result<Child> {
    let mut zip = zip::ZipArchive::new(File::open(archive)?)?;
    let mut entry = zip.by_name(EXECUTABLE)?;
    let mut child = Command::new(worker)
        .env(WORKER, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;

    // Only authorize installation after ZIP decoding (including CRC) succeeds.
    let transfer = (|| -> io::Result<()> {
        let mut pipe = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        pipe.write_all(&entry.size().to_le_bytes())?;
        io::copy(&mut entry, &mut pipe)?;
        pipe.write_all(b"!")?;
        Ok(())
    })();
    let mut response = String::new();
    let mut output = io::BufReader::new(child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?);
    output.read_line(&mut response)?;
    if response != "ready\n" {
        child.wait()?;
        if !response.is_empty() {
            return Err(io::Error::other(response.trim().to_owned()));
        }
        transfer?;
        return Err(io::Error::other("The update worker failed to start."));
    }
    Ok(child)
}

// Deny other writers and renames until the worker is ready to commit.
fn pin(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
}

pub(crate) fn finish_pending() -> Option<ExitCode> {
    env::var_os(WORKER)?;
    let mut ready = false;
    Some(match replace_after_exit(&mut ready) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if ready {
                report_error(&error);
            } else {
                let _ = writeln!(io::stdout(), "{error}");
            }
            ExitCode::FAILURE
        }
    })
}

#[expect(
    unsafe_code,
    reason = "Wait on the original process handle to avoid PID reuse"
)]
fn replace_after_exit(ready: &mut bool) -> io::Result<()> {
    let (parent, executable) = update_source()?;
    let directory = executable.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let _lock = File::options()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(directory.join(".gewu-update.lock"))?;
    let installed = Handle::from_file(pin(&executable)?)?;
    let mut candidate = staging_file(directory, ".new")?;
    let mut input = io::stdin().lock();
    let mut size = [0; 8];
    input.read_exact(&mut size)?;
    let size = u64::from_le_bytes(size);
    let copied = io::copy(&mut input.by_ref().take(size), candidate.as_file_mut())?;
    let mut commit = [0];
    input.read_exact(&mut commit)?;
    if size == 0 || copied != size || commit != *b"!" {
        return Err(io::Error::other("Incomplete application update."));
    }
    candidate.as_file().sync_all()?;
    io::stdout().write_all(b"ready\n")?;
    io::stdout().flush()?;
    *ready = true;

    // SAFETY: The owned process handle has SYNCHRONIZE access and outlives the wait.
    if unsafe { WaitForSingleObject(parent.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
        return Err(io::Error::last_os_error());
    }
    if installed != Handle::from_path(&executable)? {
        return Err(io::Error::other("The installed application changed."));
    }
    drop(installed);
    // One same-directory replacement. A failure leaves the old executable in place.
    candidate
        .into_temp_path()
        .persist(executable)
        .map_err(|e| e.error)?;
    Ok(())
}

// Neither the installation path nor a process ID is accepted from a command line.
// Only a pipe from the adjacent portable application can supply the new executable.
#[expect(
    unsafe_code,
    reason = "Identify the process that created the updater pipe"
)]
fn update_source() -> io::Result<(OwnedHandle, PathBuf)> {
    let mut pid = 0;
    // SAFETY: The stream handle is borrowed and pid is a writable DWORD.
    if unsafe { GetNamedPipeServerProcessId(io::stdin().as_raw_handle(), &mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: OpenProcess returns a new process handle or NULL on failure.
    let raw = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: This is the only owner of the newly opened handle.
    let parent = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut path = vec![0; 32768];
    let mut count = path.len() as u32;
    // SAFETY: The buffer contains count writable UTF-16 code units and parent is live.
    if unsafe { QueryFullProcessImageNameW(raw, 0, path.as_mut_ptr(), &mut count) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let source = PathBuf::from(OsString::from_wide(&path[..count as usize]));
    let expected = env::current_exe()?.with_file_name(EXECUTABLE);
    if source.canonicalize()? != expected.canonicalize()? {
        return Err(io::Error::other(
            "Expected an update from the installed Gewu.exe.",
        ));
    }
    Ok((parent, expected))
}

#[expect(
    unsafe_code,
    reason = "Release the temporary executable while it is still mapped"
)]
fn unlink_worker(worker: &Path) {
    let Ok(file) = File::options().access_mode(DELETE).open(worker) else {
        return;
    };
    let info = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    };
    // SAFETY: The handle has DELETE access and the payload matches the selected class.
    unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfoEx,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        );
    }
}

#[expect(
    unsafe_code,
    reason = "The GUI process has already exited when replacement fails"
)]
fn report_error(error: &io::Error) {
    let message: Vec<u16> = format!("Could not install the update. {error}\0")
        .encode_utf16()
        .collect();
    // SAFETY: Both strings are NUL-terminated and alive until the dialog returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            windows_sys::w!("Gewu Updates"),
            MB_ICONERROR,
        );
    }
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
