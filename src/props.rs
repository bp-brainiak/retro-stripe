//! Properties dialog, for programs and groups. 

use crate::dialog;
use crate::lang::tr;
use crate::layout::px;
use crate::model::{Entry, IconRef, Program, name_from_path};
use crate::win::{self, from_wide, wide};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NAME: i32 = 100;
const TARGET: i32 = 101;
const ARGS: i32 = 102;
const DIR: i32 = 103;
const BROWSE: i32 = 110;
const ICON: i32 = 111;
const PREVIEW: i32 = 112;

struct Form {
    title: String,
    entry: Entry,
    font: HFONT,
}

/// Lets the user edit `entry`; None if cancelled.
pub fn edit(owner: HWND, title: &str, entry: Entry) -> Option<Entry> {
    let mut form = Form { title: title.into(), entry, font: null_mut() };
    let ok = dialog::run(owner, Some(proc), &mut form as *mut Form as LPARAM);
    unsafe { DeleteObject(form.font) };
    ok.then_some(form.entry)
}

fn text(dlg: HWND, id: i32) -> String {
    let mut buf = vec![0u16; 4096];
    unsafe { GetDlgItemTextW(dlg, id, buf.as_mut_ptr(), buf.len() as i32) };
    from_wide(&buf).trim().to_string()
}

fn set_text(dlg: HWND, id: i32, s: &str) {
    unsafe { SetDlgItemTextW(dlg, id, wide(s).as_ptr()) };
}

/// Explorer's "copy as path" wraps paths in quotes; ShellExecute wants them bare.
fn unquote(s: String) -> String {
    match s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(t) if !t.contains('"') => t.to_string(),
        _ => s,
    }
}

fn build(dlg: HWND, form: &mut Form) {
    unsafe {
        form.font = dialog::font(dlg);
        let font = form.font;
        let add = |class: &str, label: &str, id: i32, style: u32, r: [i32; 4]| {
            dialog::control(dlg, font, class, label, id, style, r)
        };
        let fields: Vec<(&str, i32, &str)> = match &form.entry {
            Entry::Program(p) => vec![
                (tr("&Descripción:", "&Description:"), NAME, &p.name),
                (tr("&Línea de comando:", "Command &line:"), TARGET, &p.target),
                (tr("&Parámetros:", "&Parameters:"), ARGS, &p.args),
                (tr("Directorio de &trabajo:", "&Working directory:"), DIR, &p.dir),
            ],
            Entry::Group(g) => vec![(tr("&Descripción:", "&Description:"), NAME, &g.name)],
        };
        let is_program = fields.len() > 1;
        let mut y = 14;
        for (label, id, value) in &fields {
            add("STATIC", label, -1, 0, [14, y + 3, 130, 18]);
            let style = WS_TABSTOP | ES_AUTOHSCROLL as u32;
            let h = add("EDIT", value, *id, style, [146, y, 270, 23]);
            SendMessageW(h, EM_SETLIMITTEXT, 4000, 0);
            y += 31;
        }
        let button = WS_TABSTOP | BS_PUSHBUTTON as u32;
        add("BUTTON", tr("Aceptar", "OK"), IDOK, WS_TABSTOP | BS_DEFPUSHBUTTON as u32, [430, 14, 116, 26]);
        add("BUTTON", tr("Cancelar", "Cancel"), IDCANCEL, button, [430, 46, 116, 26]);
        // SS_REALSIZEIMAGE keeps the static from rescaling the icon.
        add("STATIC", "", PREVIEW, 0x3 | 0x800, [146, y + 4, 32, 32]);
        add("BUTTON", tr("Cambiar &icono...", "Change &icon..."), ICON, button, [190, y + 7, 130, 26]);
        if is_program {
            add("BUTTON", tr("E&xaminar...", "&Browse..."), BROWSE, button, [430, 78, 116, 26]);
        }
        y = (y + 50).max(86);

        dialog::fit(dlg, &form.title, 560, y);
        preview(dlg, form);
        SetForegroundWindow(dlg);
        let name = GetDlgItem(dlg, NAME);
        SetFocus(name);
        SendMessageW(name, 0xB1 /* EM_SETSEL */, 0, -1);
    }
}

fn icon_ref(form: &Form) -> Option<&IconRef> {
    match &form.entry {
        Entry::Program(p) => p.icon.as_ref(),
        Entry::Group(g) => g.icon.as_ref(),
    }
}

fn preview(dlg: HWND, form: &Form) {
    let size = px(32, unsafe { GetDpiForWindow(dlg) });
    let icon = match (&form.entry, icon_ref(form)) {
        // A group without its own icon is drawn from its contents; there is nothing to preview.
        (Entry::Group(_), None) => null_mut(),
        (_, custom) => win::icon(&text(dlg, TARGET), custom, size),
    };
    unsafe { SendDlgItemMessageW(dlg, PREVIEW, STM_SETICON, icon as usize, 0) };
}

/// Copies the fields back; false (with focus on the culprit) if something is missing.
fn accept(dlg: HWND, form: &mut Form) -> bool {
    let mut name = text(dlg, NAME);
    let missing = match &mut form.entry {
        Entry::Group(g) => {
            g.name = name;
            g.name.is_empty().then_some(NAME)
        }
        Entry::Program(p) => {
            let target = unquote(text(dlg, TARGET));
            if name.is_empty() {
                name = name_from_path(&target);
            }
            *p = Program {
                name,
                target,
                args: text(dlg, ARGS),
                dir: unquote(text(dlg, DIR)),
                icon: p.icon.take(),
            };
            p.target.is_empty().then_some(TARGET)
        }
    };
    if let Some(id) = missing {
        let text = if id == NAME {
            tr("Escriba una descripción.", "Type a description.")
        } else {
            tr("Escriba la línea de comando.", "Type the command line.")
        };
        win::message(dlg, text, MB_ICONINFORMATION);
        unsafe { SetFocus(GetDlgItem(dlg, id)) };
    }
    missing.is_none()
}

unsafe extern "system" fn proc(dlg: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        if msg == WM_INITDIALOG {
            SetWindowLongPtrW(dlg, GWLP_USERDATA, l);
            build(dlg, &mut *(l as *mut Form));
            return 0; // Focus is already set.
        }
        let form = GetWindowLongPtrW(dlg, GWLP_USERDATA) as *mut Form;
        if form.is_null() || msg != WM_COMMAND {
            return 0;
        }
        let form = &mut *form;
        match (w & 0xffff) as i32 {
            IDOK => {
                if accept(dlg, form) {
                    EndDialog(dlg, IDOK as isize);
                }
            }
            IDCANCEL => {
                EndDialog(dlg, IDCANCEL as isize);
            }
            BROWSE => {
                if let Some(path) = win::pick_file(dlg) {
                    if text(dlg, NAME).is_empty() {
                        set_text(dlg, NAME, &name_from_path(&path));
                    }
                    set_text(dlg, TARGET, &path);
                    preview(dlg, form);
                }
            }
            ICON => {
                let start = icon_ref(form).cloned().unwrap_or_else(|| {
                    let target = win::expand(&unquote(text(dlg, TARGET)));
                    let own = target.to_lowercase().ends_with(".exe") && target.contains('\\');
                    let path = if own { target } else { r"%SystemRoot%\System32\shell32.dll".into() };
                    IconRef { path, index: 0 }
                });
                if let Some(i) = win::pick_icon(dlg, &start) {
                    match &mut form.entry {
                        Entry::Program(p) => p.icon = Some(i),
                        Entry::Group(g) => g.icon = Some(i),
                    }
                    preview(dlg, form);
                }
            }
            _ => return 0,
        }
        1
    }
}
