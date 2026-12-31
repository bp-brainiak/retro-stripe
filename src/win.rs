//! Small wrappers over the Win32 and shell calls the rest of the program needs.

use crate::lang::tr;
use crate::model::{IconRef, Program};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::SearchPathW;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

/// Signed coordinates packed in an LPARAM.
pub fn point(l: LPARAM) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}

pub fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) };
    p
}

/// Screen position of a mouse message. Drags use this, not `cursor`: by the time a message is
/// handled the pointer may already be elsewhere.
pub fn to_screen(hwnd: HWND, x: i32, y: i32) -> POINT {
    let mut p = POINT { x, y };
    unsafe { ClientToScreen(hwnd, &mut p) };
    p
}

pub fn register(class: &str, proc: WNDPROC, style: WNDCLASS_STYLES) {
    let name = wide(class);
    unsafe {
        RegisterClassW(&WNDCLASSW {
            style,
            lpfnWndProc: proc,
            hInstance: instance(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: name.as_ptr(),
            ..std::mem::zeroed()
        });
    }
}

pub struct Monitor {
    pub work: RECT,
    pub dpi: u32,
}

/// The monitor at or nearest to a point; the primary one without a point.
pub fn monitor(at: Option<[i32; 2]>) -> Monitor {
    unsafe {
        let h = match at {
            Some([x, y]) => MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST),
            None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
        };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(h, &mut mi);
        let (mut dpi, mut dpi_y) = (96, 96);
        GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        Monitor { work: mi.rcWork, dpi }
    }
}

/// The user's Windows colours: whether apps are light, and the accent colour.
pub fn system_colors() -> (bool, u32) {
    let read = |key: &str, value: &str| {
        let (mut data, mut size) = (0u32, 4u32);
        let err = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER, wide(key).as_ptr(), wide(value).as_ptr(), RRF_RT_REG_DWORD,
                null_mut(), &mut data as *mut u32 as _, &mut size,
            )
        };
        (err == ERROR_SUCCESS).then_some(data)
    };
    let themes = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let light = read(themes, "AppsUseLightTheme") != Some(0);
    // Stored as ABGR, which without the alpha is a COLORREF.
    let accent = read(r"Software\Microsoft\Windows\DWM", "AccentColor").unwrap_or(0xb85f00);
    (light, accent & 0xff_ffff)
}

/// Asks Windows 11 for rounded corners and a shadow, or for none. Older versions ignore it.
pub fn round_corners(hwnd: HWND, on: bool) {
    let v = if on { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
    unsafe {
        DwmSetWindowAttribute(
            hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as _, &v as *const _ as _, size_of_val(&v) as u32,
        )
    };
}

pub fn on_screen(rc: &RECT) -> bool {
    unsafe { !MonitorFromRect(rc, MONITOR_DEFAULTTONULL).is_null() }
}

pub fn expand(s: &str) -> String {
    let src = wide(s);
    unsafe {
        let n = ExpandEnvironmentStringsW(src.as_ptr(), null_mut(), 0);
        let mut buf = vec![0u16; n as usize + 1];
        ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), buf.len() as u32);
        from_wide(&buf)
    }
}

/// Full path for a bare name such as `notepad.exe`; anything else comes back unchanged.
fn search_path(s: String) -> String {
    let mut buf = vec![0u16; 1024];
    let n = unsafe {
        SearchPathW(
            null(), wide(&s).as_ptr(), wide(".exe").as_ptr(), buf.len() as u32,
            buf.as_mut_ptr(), null_mut(),
        )
    };
    if n == 0 || n as usize >= buf.len() { s } else { from_wide(&buf) }
}

/// Starts a program or opens a document. The error is ready to show.
pub fn launch(p: &Program) -> Result<(), String> {
    let target = expand(&p.target);
    let args = wide(&expand(&p.args));
    let mut dir = expand(&p.dir);
    if dir.is_empty()
        && let Some(parent) = Path::new(&target).parent().filter(|d| d.is_dir())
    {
        dir = parent.to_string_lossy().into_owned();
    }
    let dir = wide(&dir);
    let opt = |s: &[u16]| if s.len() > 1 { s.as_ptr() } else { null() };
    let code = unsafe {
        ShellExecuteW(
            null_mut(), null(), wide(&target).as_ptr(), opt(&args), opt(&dir), SW_SHOWNORMAL,
        )
    } as usize;
    if code > 32 {
        return Ok(());
    }
    let why = match code as u32 {
        2 | 3 => tr("No se encuentra el archivo o la carpeta.", "The file or folder cannot be found.").to_string(),
        // Also what a cancelled elevation prompt returns, which needs no message.
        5 if unsafe { GetLastError() } == ERROR_CANCELLED => return Ok(()),
        5 => tr("Acceso denegado.", "Access denied.").to_string(),
        31 => tr("No hay ningún programa asociado a este tipo de archivo.", "No program is associated with this type of file.").to_string(),
        n => tf!("Error {n} de Windows.", "Windows error {n}."),
    };
    let name = &p.name;
    Err(tf!(
        "No se puede abrir «{name}».\n{target}\n\n{why}",
        "Cannot open “{name}”.\n{target}\n\n{why}"
    ))
}

thread_local! {
    static ICONS: RefCell<HashMap<(String, i32, i32), HICON>> = RefCell::default();
}

/// Icon at `size` pixels, cached for the life of the process. Loading can pump messages, so
/// callers must not hold the app state.
pub fn icon(target: &str, custom: Option<&IconRef>, size: i32) -> HICON {
    let key = match custom {
        Some(i) => (i.path.clone(), i.index, size),
        // An index no icon file uses marks "whatever the shell shows".
        None => (target.to_string(), i32::MIN, size),
    };
    if let Some(h) = ICONS.with_borrow(|m| m.get(&key).copied()) {
        return h;
    }
    let h = load_icon(target, custom, size);
    ICONS.with_borrow_mut(|m| m.insert(key, h));
    h
}

fn load_icon(target: &str, custom: Option<&IconRef>, size: i32) -> HICON {
    if let Some(i) = custom
        && let Some(h) = extract(&search_path(expand(&i.path)), i.index, size)
    {
        return h;
    }
    let path = search_path(expand(target));
    let lower = path.to_lowercase();
    if (lower.ends_with(".exe") || lower.ends_with(".ico"))
        && let Some(h) = extract(&path, 0, size)
    {
        return h;
    }
    shell_icon(&path, size)
        .unwrap_or_else(|| unsafe { LoadIconW(null_mut(), IDI_APPLICATION) })
}

fn extract(path: &str, index: i32, size: i32) -> Option<HICON> {
    let mut buf = [0u16; 260];
    let src = wide(path);
    if src.len() > buf.len() {
        return None;
    }
    buf[..src.len()].copy_from_slice(&src);
    let mut h: HICON = null_mut();
    let n = unsafe {
        PrivateExtractIconsW(buf.as_ptr(), index, size, size, &mut h, null_mut(), 1, 0)
    };
    (n != 0 && n != u32::MAX && !h.is_null()).then_some(h)
}

/// Goes through a PIDL so `shell:AppsFolder\…` names work as well as files.
fn shell_icon(path: &str, size: i32) -> Option<HICON> {
    unsafe {
        let mut pidl = null_mut();
        if SHParseDisplayName(wide(path).as_ptr(), null_mut(), &mut pidl, 0, null_mut()) < 0 {
            return None;
        }
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let which = if size <= 16 { SHGFI_SMALLICON } else { SHGFI_LARGEICON };
        let ok = SHGetFileInfoW(
            pidl as _, 0, &mut info, size_of::<SHFILEINFOW>() as u32,
            SHGFI_PIDL | SHGFI_ICON | which,
        );
        CoTaskMemFree(pidl as _);
        (ok != 0 && !info.hIcon.is_null()).then_some(info.hIcon)
    }
}

/// Paths in a WM_DROPFILES message, and frees it.
pub fn dropped_files(drop: HDROP) -> Vec<String> {
    unsafe {
        let n = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
        let files = (0..n)
            .map(|i| {
                let mut buf = vec![0u16; DragQueryFileW(drop, i, null_mut(), 0) as usize + 1];
                DragQueryFileW(drop, i, buf.as_mut_ptr(), buf.len() as u32);
                from_wide(&buf)
            })
            .collect();
        DragFinish(drop);
        files
    }
}

pub fn pick_file(owner: HWND) -> Option<String> {
    let (programs, all) = (tr("Programas", "Programs"), tr("Todos los archivos", "All files"));
    let filter = format!("{programs}\0*.exe;*.lnk;*.bat;*.cmd;*.com;*.msc\0{all}\0*.*\0\0");
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let title = wide(tr("Examinar", "Browse"));
    let mut buf = vec![0u16; 4096];
    let ok = unsafe {
        GetOpenFileNameW(&mut OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: filter.as_ptr(),
            lpstrFile: buf.as_mut_ptr(),
            nMaxFile: buf.len() as u32,
            lpstrTitle: title.as_ptr(),
            // Keep the .lnk itself: it carries arguments and folder that its target does not.
            Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_NODEREFERENCELINKS | OFN_HIDEREADONLY,
            ..std::mem::zeroed()
        })
    };
    (ok != 0).then(|| from_wide(&buf))
}

pub fn pick_icon(owner: HWND, start: &IconRef) -> Option<IconRef> {
    let mut buf = vec![0u16; 1024];
    let src = wide(&start.path);
    let n = src.len().min(buf.len() - 1);
    buf[..n].copy_from_slice(&src[..n]);
    let mut index = start.index;
    let ok = unsafe { PickIconDlg(owner, buf.as_mut_ptr(), buf.len() as u32, &mut index) };
    (ok != 0).then(|| IconRef { path: from_wide(&buf), index })
}

pub fn message(owner: HWND, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let style = style | MB_SETFOREGROUND | MB_TOPMOST;
    unsafe { MessageBoxW(owner, wide(text).as_ptr(), wide("Retro-Stripe").as_ptr(), style) }
}

/// About box, with the program's own icon.
pub fn about(owner: HWND) {
    let version = env!("CARGO_PKG_VERSION");
    let text = wide(&tf!(
        "Retro-Stripe {version}\n\
         Barra lanzadora de programas para Windows\n\n\
         (c) 2026 Ulises Ruz Puga\n\n\
         Licencia: GNU General Public License, versión 3 (GPL v3).\n\
         Este programa es software libre: puede redistribuirlo y modificarlo según los términos \
         de esa licencia. Se ofrece SIN NINGUNA GARANTÍA.\n\n\
         https://www.gnu.org/licenses/gpl-3.0.html",
        "Retro-Stripe {version}\n\
         Program launcher bar for Windows\n\n\
         (c) 2026 Ulises Ruz Puga\n\n\
         License: GNU General Public License, version 3 (GPL v3).\n\
         This program is free software: you may redistribute and modify it under the terms of \
         that license. It comes with ABSOLUTELY NO WARRANTY.\n\n\
         https://www.gnu.org/licenses/gpl-3.0.html"
    ));
    let title = wide(tr("Acerca de Retro-Stripe", "About Retro-Stripe"));
    unsafe {
        MessageBoxIndirectW(&MSGBOXPARAMSW {
            cbSize: size_of::<MSGBOXPARAMSW>() as u32,
            hwndOwner: owner,
            hInstance: instance(),
            lpszText: text.as_ptr(),
            lpszCaption: title.as_ptr(),
            dwStyle: MB_USERICON | MB_SETFOREGROUND | MB_TOPMOST,
            lpszIcon: 1 as _, // The number `winresource` gives the icon set in build.rs.
            ..std::mem::zeroed()
        });
    }
}

/// One row of a popup menu.
pub enum Row {
    Cmd(u32, &'static str),
    Check(u32, &'static str, bool),
    Line,
}

/// Shows a menu at the cursor and returns the chosen command. The first row is the default one
/// when `default` is set.
pub fn popup(owner: HWND, rows: &[Row], default: bool) -> Option<u32> {
    unsafe {
        let menu = CreatePopupMenu();
        for row in rows {
            match *row {
                Row::Cmd(id, text) => {
                    AppendMenuW(menu, MF_STRING, id as usize, wide(text).as_ptr());
                }
                Row::Check(id, text, on) => {
                    let flag = if on { MF_CHECKED } else { MF_UNCHECKED };
                    AppendMenuW(menu, MF_STRING | flag, id as usize, wide(text).as_ptr());
                }
                Row::Line => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
            }
        }
        if default {
            SetMenuDefaultItem(menu, 0, 1);
        }
        let p = cursor();
        // Without the foreground, a click elsewhere would not dismiss the menu.
        SetForegroundWindow(owner);
        let id = TrackPopupMenu(
            menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, owner, null(),
        );
        DestroyMenu(menu);
        (id != 0).then_some(id as u32)
    }
}
