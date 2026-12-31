//! Options dialog. Choices show at once on the real windows; cancelling puts them back.
//! Starting with Windows is the exception: it changes only on accepting.

use crate::app::{self, with};
use crate::draw::{Canvas, invalidate};
use crate::layout::{Chrome, GroupLayout};
use crate::lang::{self, tr};
use crate::model::{Group, Language, Program, Theme};
use crate::win::wide;
use crate::{dialog, group, startup, strip, win};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::{CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const PREVIEW_CLASS: &str = "RetroStripePreview";
const SMALL: i32 = 100;
const PREVIEW: i32 = 101;
const DARK: i32 = 102;
const STARTUP: i32 = 103;
const TITLE: i32 = 104;
const LANGUAGE_LABEL: i32 = 105;
const LANGUAGE: i32 = 106;
/// First of the theme buttons, in the order of `Theme::ALL`.
const THEME: i32 = 200;
const LAST_THEME: i32 = THEME + Theme::ALL.len() as i32 - 1;

pub fn register() {
    win::register(PREVIEW_CLASS, Some(preview_proc), 0);
}

/// The settings this dialog edits.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Choice {
    theme: Theme,
    dark: bool,
    small: bool,
    language: Language,
}

fn current() -> Choice {
    with(|a| Choice {
        theme: a.cfg.theme,
        dark: a.cfg.dark,
        small: a.cfg.small_icons,
        language: a.cfg.language,
    })
}

pub fn show(owner: HWND) {
    let before = current();
    if app::modal(owner, |o| dialog::run(o, Some(proc), 0)) {
        app::persist();
    } else {
        set(before);
    }
}

fn set(new: Choice) {
    if current() == new {
        return;
    }
    with(|a| {
        (a.cfg.theme, a.cfg.dark, a.cfg.small_icons) = (new.theme, new.dark, new.small);
        a.cfg.language = new.language;
    });
    lang::apply(new.language);
    strip::relayout();
    group::restyle_all();
}

fn build(dlg: HWND) {
    let font = dialog::font(dlg);
    unsafe { SetWindowLongPtrW(dlg, GWLP_USERDATA, font as isize) };
    let add = |class, label, id, style, r| dialog::control(dlg, font, class, label, id, style, r);
    let now = current();

    // `label` fills in the texts.
    add("BUTTON", "", TITLE, BS_GROUPBOX as u32, [14, 10, 536, 208]);
    for i in 0..Theme::ALL.len() as i32 {
        // The first of each group is the tab stop and starts what the arrow keys go through.
        let first = if i == 0 { WS_GROUP | WS_TABSTOP } else { 0 };
        let style = BS_AUTORADIOBUTTON as u32 | first;
        add("BUTTON", "", THEME + i, style, [28, 36 + 28 * i, 190, 22]);
    }
    let check = BS_AUTOCHECKBOX as u32 | WS_TABSTOP | WS_GROUP;
    add("BUTTON", "", DARK, check, [28, 184, 190, 22]);
    add(PREVIEW_CLASS, "", PREVIEW, WS_GROUP, [226, 32, 310, 174]);
    add("BUTTON", "", SMALL, check, [14, 230, 280, 22]);
    add("BUTTON", "", STARTUP, check, [14, 256, 280, 22]);
    add("STATIC", "", LANGUAGE_LABEL, WS_GROUP, [14, 289, 66, 20]);
    let list = CBS_DROPDOWNLIST as u32 | WS_TABSTOP | WS_VSCROLL;
    add("COMBOBOX", "", LANGUAGE, list, [82, 285, 212, 200]);
    let ok = WS_TABSTOP | WS_GROUP | BS_DEFPUSHBUTTON as u32;
    add("BUTTON", "", IDOK, ok, [310, 284, 116, 26]);
    add("BUTTON", "", IDCANCEL, WS_TABSTOP | BS_PUSHBUTTON as u32, [434, 284, 116, 26]);

    dialog::fit(dlg, "", 564, 322);
    label(dlg);
    let chosen = THEME + Theme::ALL.iter().position(|&t| t == now.theme).unwrap_or(0) as i32;
    unsafe {
        CheckRadioButton(dlg, THEME, LAST_THEME, chosen);
        CheckDlgButton(dlg, DARK, now.dark as u32);
        CheckDlgButton(dlg, SMALL, now.small as u32);
        CheckDlgButton(dlg, STARTUP, startup::enabled() as u32);
        SetForegroundWindow(dlg);
        SetFocus(GetDlgItem(dlg, chosen));
    }
}

/// Writes every text in the language in use; again when the user changes it.
fn label(dlg: HWND) {
    let set = |id, text: &str| unsafe { SetDlgItemTextW(dlg, id, wide(text).as_ptr()) };
    set(TITLE, tr("Tema visual", "Visual theme"));
    for (i, t) in Theme::ALL.iter().enumerate() {
        set(THEME + i as i32, t.label());
    }
    set(DARK, tr("Modo &oscuro", "&Dark mode"));
    set(SMALL, tr("&Iconos pequeños en la barra", "Small &icons on the bar"));
    set(STARTUP, tr("Iniciar con &Windows", "Start with &Windows"));
    set(LANGUAGE_LABEL, tr("I&dioma:", "&Language:"));
    set(IDOK, tr("Aceptar", "OK"));
    set(IDCANCEL, tr("Cancelar", "Cancel"));
    let chosen = Language::ALL.iter().position(|&l| l == current().language).unwrap_or(0);
    unsafe {
        SetWindowTextW(dlg, wide(tr("Opciones de Retro-Stripe", "Retro-Stripe options")).as_ptr());
        let list = GetDlgItem(dlg, LANGUAGE);
        SendMessageW(list, CB_RESETCONTENT, 0, 0);
        for l in Language::ALL {
            SendMessageW(list, CB_ADDSTRING, 0, wide(l.label()).as_ptr() as LPARAM);
        }
        SendMessageW(list, CB_SETCURSEL, chosen, 0);
    }
}

unsafe extern "system" fn proc(dlg: HWND, msg: u32, w: WPARAM, _: LPARAM) -> isize {
    match msg {
        WM_INITDIALOG => {
            build(dlg);
            return 0; // Focus is already set.
        }
        WM_NCDESTROY => unsafe {
            DeleteObject(GetWindowLongPtrW(dlg, GWLP_USERDATA) as _);
        },
        WM_COMMAND => {
            let now = current();
            let checked = |id| unsafe { IsDlgButtonChecked(dlg, id) } != 0;
            match (w & 0xffff) as i32 {
                IDOK if checked(STARTUP) != startup::enabled()
                    && let Err(e) = startup::set(checked(STARTUP)) =>
                {
                    let text = tf!(
                        "No se pudo cambiar el inicio con Windows.\n\n{e}",
                        "Starting with Windows could not be changed.\n\n{e}"
                    );
                    win::message(dlg, &text, MB_ICONWARNING);
                }
                id @ (IDOK | IDCANCEL) => unsafe {
                    EndDialog(dlg, id as isize);
                },
                LANGUAGE => {
                    if (w >> 16) as u32 != CBN_SELCHANGE {
                        return 0;
                    }
                    let i = unsafe { SendDlgItemMessageW(dlg, LANGUAGE, CB_GETCURSEL, 0, 0) };
                    if let Some(&language) = Language::ALL.get(i as usize) {
                        set(Choice { language, ..now });
                        label(dlg);
                    }
                }
                SMALL => set(Choice { small: checked(SMALL), ..now }),
                DARK => set(Choice { dark: checked(DARK), ..now }),
                id @ THEME..=LAST_THEME => {
                    // Focus changes notify too; only a checked button counts.
                    if checked(id) {
                        set(Choice { theme: Theme::ALL[(id - THEME) as usize], ..now });
                    }
                }
                _ => return 0,
            }
            invalidate(unsafe { GetDlgItem(dlg, PREVIEW) });
            return 1;
        }
        _ => {}
    }
    0
}

/// A sample group window in the current theme.
fn preview(hwnd: HWND) {
    let program = |name: &str, target: &str| Program {
        name: name.into(),
        target: target.into(),
        ..Default::default()
    };
    let g = Group {
        name: tr("Accesorios", "Accessories").into(),
        items: vec![
            program(tr("Bloc de notas", "Notepad"), "notepad.exe"),
            program(tr("Calculadora", "Calculator"), "calc.exe"),
            program(tr("Explorador de archivos", "File Explorer"), "explorer.exe"),
        ],
        ..Default::default()
    };
    let p = app::palette();
    let c = Canvas::begin(hwnd, unsafe { GetDpiForWindow(hwnd) }, p.font);
    let l = GroupLayout::new(c.w, c.h, c.dpi, Chrome::of(p.theme), g.items.len(), 0);
    group::draw(&c, &p, &l, &g, &group::Look { selected: Some(0), active: true, ..Default::default() });
}

unsafe extern "system" fn preview_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => preview(hwnd),
        WM_ERASEBKGND => return 1,
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    0
}
