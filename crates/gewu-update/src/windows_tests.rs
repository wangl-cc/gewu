use std::{
    env,
    fs::File,
    io::{self, Write},
    path::Path,
};

use same_file::Handle;

use super::hand_off;

/// The Release script runs this test as Gewu.exe in a fresh temporary directory.
/// The worker is the actual packaged GUI executable.
#[test]
#[ignore = "requires the Windows release ZIP and a disposable installation"]
fn hand_off_before_exit() -> io::Result<()> {
    let archive = env::var_os("GEWU_REHEARSAL_ARCHIVE").ok_or(io::ErrorKind::NotFound)?;
    let installed = env::current_exe()?;
    let original = Handle::from_path(&installed)?;
    let worker = installed.with_file_name(".gewu-update-rehearsal.exe");
    let child = hand_off(Path::new(&archive), &worker)?;
    File::create_new(installed.with_file_name("worker.pid"))?
        .write_all(child.id().to_string().as_bytes())?;
    assert_eq!(original, Handle::from_path(installed)?);
    Ok(())
}
