//! What the dialogs share: they are built in code on an empty dialog template.

use crate::layout::px;
use crate::win::{self, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Shows a modal dialog; `param` reaches its WM_INITDIALOG. Returns whether it was accepted.
pub fn run(owner: HWND, proc: DLGPROC, param: LPARAM) -> bool {
    // DLGTEMPLATE, then empty menu, class and title. u32 storage gives the required alignment.
    let mut template = [0u32; 8];
    template[0] = WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME as u32;
    template[1] = WS_EX_TOPMOST;
    let end = unsafe {
        DialogBoxIndirectParamW(win::instance(), template.as_ptr() as _, owner, proc, param)
    };
    end == IDOK as isize
}

/// The dialogs' font; the caller deletes it.
pub fn font(dlg: HWND) -> HFONT {
    unsafe {
        CreateFontW(
            -px(12, GetDpiForWindow(dlg)), 0, 0, 0, FW_NORMAL as _, 0, 0, 0,
            DEFAULT_CHARSET as _, 0, 0, CLEARTYPE_QUALITY as _, 0, wide("Segoe UI").as_ptr(),
        )
    }
}

/// Adds a control at `r` (x, y, width, height at 96 dpi).
pub fn control(
    dlg: HWND, font: HFONT, class: &str, label: &str, id: i32, style: u32, r: [i32; 4],
) -> HWND {
    let ex = if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 };
    unsafe {
        let [x, y, w, h] = r.map(|v| px(v, GetDpiForWindow(dlg)));
        let hwnd = CreateWindowExW(
            ex, wide(class).as_ptr(), wide(label).as_ptr(), WS_CHILD | WS_VISIBLE | style,
            x, y, w, h, dlg, id as usize as _, win::instance(), null(),
        );
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        hwnd
    }
}

/// Titles the dialog, sizes it for a client area and centres it on the cursor's monitor.
pub fn fit(dlg: HWND, title: &str, w: i32, h: i32) {
    unsafe {
        let dpi = GetDpiForWindow(dlg);
        let mut rc = RECT { left: 0, top: 0, right: px(w, dpi), bottom: px(h, dpi) };
        AdjustWindowRectEx(&mut rc, GetWindowLongW(dlg, GWL_STYLE) as u32, 0, 0);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let p = win::cursor();
        let work = win::monitor(Some([p.x, p.y])).work;
        SetWindowPos(
            dlg, null_mut(), (work.left + work.right - w) / 2, (work.top + work.bottom - h) / 2,
            w, h, SWP_NOZORDER | SWP_NOACTIVATE,
        );
        SetWindowTextW(dlg, wide(title).as_ptr());
    }
}
