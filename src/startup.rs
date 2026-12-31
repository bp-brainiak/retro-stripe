//! Starting with the user's session, through the `Run` key of HKEY_CURRENT_USER.
//!
//! The installer writes the same value when asked to (`retro-stripe.wxs`), so keep both in step.

use crate::win::{from_wide, wide};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and Settings note the entries the user switched off there.
const APPROVED: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "Retro-Stripe";

fn command() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    format!("\"{}\"", exe.display())
}

fn check(err: u32) -> Result<(), String> {
    match err {
        ERROR_SUCCESS => Ok(()),
        e => Err(std::io::Error::from_raw_os_error(e as i32).to_string()),
    }
}

fn delete(key: &str) -> Result<(), String> {
    let err =
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(NAME).as_ptr()) };
    if err == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(err) }
}

/// Whether the entry exists and is for this very executable, not another copy.
fn registered() -> bool {
    let mut buf = vec![0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_SZ,
            null_mut(), buf.as_mut_ptr() as _, &mut size,
        )
    };
    err == ERROR_SUCCESS && from_wide(&buf).to_lowercase() == command().to_lowercase()
}

fn switched_off() -> bool {
    let mut data = [0u8; 64];
    let mut size = data.len() as u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_BINARY,
            null_mut(), data.as_mut_ptr() as _, &mut size,
        )
    };
    err == ERROR_SUCCESS && data[0] & 1 == 1
}

/// Whether this executable will start with the session.
pub fn enabled() -> bool {
    registered() && !switched_off()
}

/// Registers or unregisters this executable. Unregistering leaves another copy's entry alone.
pub fn set(on: bool) -> Result<(), String> {
    if !on {
        return if registered() { delete(RUN) } else { Ok(()) };
    }
    let value = wide(&command());
    check(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), REG_SZ,
            value.as_ptr() as _, (value.len() * 2) as u32,
        )
    })?;
    delete(APPROVED)
}
