//! A Mac OS 9 style Control Strip whose groups open as Windows 3.11 Program Manager windows.
#![windows_subsystem = "windows"]

#[macro_use]
mod lang;

mod app;
mod dialog;
mod draw;
mod group;
mod layout;
mod model;
mod options;
mod props;
mod skin;
mod startup;
mod strip;
mod theme;
mod win;

use model::Config;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Reads the configuration. A damaged file is set aside, never overwritten.
fn load(path: &Path) -> Result<Config, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::starter()),
        Err(e) => {
            let file = path.display();
            return Err(tf!("No se puede leer {file}\n\n{e}", "Cannot read {file}\n\n{e}"));
        }
    };
    Config::parse(&text).or_else(|e| {
        let bad = path.with_extension("json.bad");
        std::fs::rename(path, &bad).map_err(|e| format!("{}: {e}", path.display()))?;
        let copy = bad.display();
        let text = tf!(
            "La configuración estaba dañada ({e}).\nSe guardó una copia en {copy} y se empieza de nuevo.",
            "The settings were damaged ({e}).\nA copy was kept in {copy} and Toobar starts afresh."
        );
        win::message(null_mut(), &text, MB_ICONWARNING);
        Ok(Config::starter())
    })
}

fn main() {
    lang::apply(model::Language::Auto); // Until the configuration says otherwise.
    // For scripts and the uninstaller: change the startup entry and leave.
    let on = match std::env::args().nth(1).as_deref() {
        Some("--register-startup") => Some(true),
        Some("--unregister-startup") => Some(false),
        _ => None,
    };
    if let Some(on) = on {
        std::process::exit(startup::set(on).is_err() as i32);
    }
    let custom = std::env::var_os("TOOBAR_CONFIG").map(PathBuf::from);
    if custom.is_none() {
        // Two instances would overwrite each other's file. The handle lives until exit.
        unsafe { CreateMutexW(null(), 0, win::wide("Local\\ToobarSingleInstance").as_ptr()) };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    let path = custom.unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("toobar/config.json")
    });
    // There is no console, so leave a trace of a crash next to the configuration.
    let log = path.with_file_name("panic.log");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&log, info.to_string());
    }));
    let cfg = match load(&path) {
        Ok(c) => c,
        Err(e) => {
            win::message(null_mut(), &e, MB_ICONERROR);
            return;
        }
    };
    unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
    lang::apply(cfg.language);
    app::init(path, cfg);
    group::register();
    options::register();
    strip::create();
    group::restore_open();

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
