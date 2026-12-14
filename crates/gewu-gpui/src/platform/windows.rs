//! Read-only queries for the desktop's clipboard and accessibility settings.
use windows_sys::Win32::{
    System::DataExchange::GetClipboardSequenceNumber,
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    },
};

/// Zero means the window station did not grant clipboard access.
#[expect(
    unsafe_code,
    reason = "Win32 exposes the clipboard sequence number through FFI"
)]
pub(super) fn clipboard_sequence() -> u32 {
    // SAFETY: This query takes no arguments and does not require opening the clipboard.
    unsafe { GetClipboardSequenceNumber() }
}

/// A failed query leaves the normal theme in effect when following the system.
#[expect(
    unsafe_code,
    reason = "Win32 fills a caller-provided HIGHCONTRASTW structure"
)]
pub(super) fn high_contrast() -> bool {
    let mut settings = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: Both sizes match the writable structure, which lives through this synchronous
    // call. Only the flags are read on success, never the system-owned scheme pointer.
    let success = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            settings.cbSize,
            (&raw mut settings).cast(),
            0,
        )
    };
    success != 0 && settings.dwFlags & HCF_HIGHCONTRASTON != 0
}
