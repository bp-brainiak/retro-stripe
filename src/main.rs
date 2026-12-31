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
            "The settings were damaged ({e}).\nA copy was kept in {copy} and Retro-Stripe starts afresh."
        );
        win::message(null_mut(), &text, MB_ICONWARNING);
        Ok(Config::starter())
    })
}

/// Version 0.1.0 was called Toobar. Copies its configuration, unless there is a new one already.
fn adopt_old_config(old: &Path, new: &Path) {
    if !new.exists()
        && let Ok(json) = std::fs::read_to_string(old)
    {
        let _ = model::save(new, &json); // On failure this is just a first run.
    }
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
    let custom = std::env::var_os("RETRO_STRIPE_CONFIG").map(PathBuf::from);
    if custom.is_none() {
        // Two instances would overwrite each other's file. The handle lives until exit.
        unsafe { CreateMutexW(null(), 0, win::wide("Local\\RetroStripeSingleInstance").as_ptr()) };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    let path = custom.unwrap_or_else(|| {
        let appdata = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default());
        let path = appdata.join("retro-stripe/config.json");
        adopt_old_config(&appdata.join("toobar/config.json"), &path);
        path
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_is_copied_once_and_kept() {
        let dir = std::env::temp_dir().join(format!("retro-stripe-test-{}", std::process::id()));
        let (old, new) = (dir.join("toobar/config.json"), dir.join("retro-stripe/config.json"));
        adopt_old_config(&old, &new);
        assert!(!new.exists());
        model::save(&old, "first").unwrap();
        adopt_old_config(&old, &new);
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "first");
        model::save(&old, "second").unwrap();
        adopt_old_config(&old, &new);
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "first");
        assert!(old.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
