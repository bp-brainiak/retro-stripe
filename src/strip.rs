//! The Control Strip: a floating bar stuck to the left or right edge of a monitor.

use crate::app::{self, with};
use crate::draw::*;
use crate::lang::tr;
use crate::layout::{R, Strip, StripHit, StripParams, px};
use crate::model::{Container, Entry, Group, Loc, Side, Theme};
use crate::{group, options, skin};
use crate::theme::Palette;
use crate::win::{self, Row, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::DragAcceptFiles;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "RetroStripeStrip";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Button down, not moved far enough to be a drag.
    Click,
    /// Dragging the tab along the bar: changes how many tiles show.
    Resize,
    /// Dragging the bar to another height, side or monitor. Holds the grab offset.
    Move(i32),
    Item,
}

#[derive(Clone, Copy)]
pub struct Press {
    hit: StripHit,
    start: (i32, i32),
    mode: Mode,
    /// The pointer is still over what was pressed.
    inside: bool,
}

pub struct Place {
    pub layout: Strip,
    x: i32,
    y: i32,
    work: RECT,
    dpi: u32,
}

/// Where the strip belongs now, from the configuration and the current monitors.
pub fn place() -> Place {
    let (anchor, side, mut params) = with(|a| {
        let c = &a.cfg;
        let p = StripParams {
            dpi: 96,
            small: c.small_icons,
            side: c.side,
            collapsed: c.collapsed,
            count: c.entries.len(),
            visible: c.visible,
            scroll: a.scroll,
            max_width: 0,
        };
        (c.anchor, c.side, p)
    });
    let m = win::monitor(anchor);
    params.dpi = m.dpi;
    params.max_width = m.work.right - m.work.left;
    let layout = Strip::new(params);
    let bottom = m.work.bottom - layout.h;
    let y = anchor.map_or(bottom - px(40, m.dpi), |a| a[1]).min(bottom).max(m.work.top);
    let x = if side == Side::Left { m.work.left } else { m.work.right - layout.w };
    Place { layout, x, y, work: m.work, dpi: m.dpi }
}

pub fn create() {
    win::register(CLASS, Some(proc), 0);
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide(CLASS).as_ptr(), wide("Retro-Stripe").as_ptr(), WS_POPUP,
            0, 0, 1, 1, null_mut(), null_mut(), win::instance(), null(),
        );
        DragAcceptFiles(hwnd, 1);
        let tip = CreateWindowExW(
            WS_EX_TOPMOST, TOOLTIPS_CLASSW, null(), WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            0, 0, 0, 0, hwnd, null_mut(), win::instance(), null(),
        );
        with(|a| (a.strip, a.tip) = (hwnd, tip));
        relayout();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// The bar's outline: rounded at the tab end, square against the screen edge.
fn outline(l: &Strip, side: Side, theme: Theme, dpi: u32) -> HRGN {
    let d = px(skin::strip_corner(theme), dpi);
    let (x0, x1) = if side == Side::Left { (-d, l.w) } else { (0, l.w + d) };
    unsafe { CreateRoundRectRgn(x0, 0, x1 + 1, l.h + 1, d, d) }
}

/// Moves and resizes the window to match the state, and redraws it.
pub fn relayout() {
    let p = place();
    let (hwnd, side, theme) = with(|a| {
        a.scroll = p.layout.scroll;
        (a.strip, a.cfg.side, a.cfg.theme)
    });
    unsafe {
        SetWindowPos(
            hwnd, HWND_TOPMOST, p.x, p.y, p.layout.w, p.layout.h, SWP_NOACTIVATE,
        );
        SetWindowRgn(hwnd, outline(&p.layout, side, theme, p.dpi), 1); // The window owns it now.
    }
    update_tips(&p.layout);
    repaint();
}

pub fn repaint() {
    invalidate(with(|a| a.strip));
}

fn update_tips(l: &Strip) {
    let (hwnd, tip, names) = with(|a| {
        let names: Vec<_> = a.cfg.entries.iter().map(|e| wide(e.name())).collect();
        (a.strip, a.tip, names)
    });
    let tool = |id| TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_SUBCLASS,
        hwnd,
        uId: id,
        ..unsafe { std::mem::zeroed() }
    };
    unsafe {
        while SendMessageW(tip, TTM_GETTOOLCOUNT, 0, 0) > 0 {
            let mut t = tool(0);
            if SendMessageW(tip, TTM_ENUMTOOLSW, 0, &mut t as *mut _ as LPARAM) == 0 {
                break;
            }
            SendMessageW(tip, TTM_DELTOOLW, 0, &t as *const _ as LPARAM);
        }
        for (i, r) in l.tiles.iter().enumerate() {
            let mut t = tool(i);
            t.rect = to_rect(*r);
            t.lpszText = names[l.scroll + i].as_ptr() as _;
            SendMessageW(tip, TTM_ADDTOOLW, 0, &t as *const _ as LPARAM);
        }
    }
}

/// The group symbol, with the group's own first icons inside.
fn group_icon(c: &Canvas, pal: &Palette, g: &Group, x: i32, y: i32, size: i32) {
    if let Some(i) = &g.icon {
        c.icon(win::icon("", Some(i), size), x, y, size);
        return;
    }
    let title = skin::group_glyph(c, pal, R::new(x, y, size, size));
    let cell = (size - 2) / 2;
    let row_h = (size - title - 1) / 2;
    let mini = row_h - size / 16;
    for i in 0..4 {
        let (col, row) = (i as i32 % 2, i as i32 / 2);
        let mx = x + 1 + col * cell + (cell - mini) / 2;
        let my = y + title + row * row_h + (row_h - mini) / 2;
        if let Some(p) = g.items.get(i) {
            c.icon(win::icon(&p.target, p.icon.as_ref(), mini), mx, my, mini);
        } else if g.items.is_empty() {
            c.frame(R::new(mx, my, mini, mini).inset(size / 16), pal.hint);
        }
    }
}

fn paint(hwnd: HWND) {
    let p = place();
    let l = &p.layout;
    let (entries, press, drop, side) =
        with(|a| (a.cfg.entries.clone(), a.press, a.drop, a.cfg.side));
    let pal = app::palette();
    let theme = pal.theme;
    let c = Canvas::begin(hwnd, p.dpi, pal.font);
    let down = |hit| press.is_some_and(|p| p.hit == hit && p.inside && p.mode == Mode::Click);
    let cell = |r: R, pressed: bool| skin::cell(&c, &pal, r, pressed);
    c.fill(R::new(0, 0, c.w, c.h), pal.face);

    if l.well.w > 0 {
        cell(l.close, down(StripHit::Close));
        skin::strip_close(&c, &pal, l.close);
        for (r, hit, dir, on) in [
            (l.left, StripHit::ScrollLeft, Arrow::Left, l.scroll > 0),
            (l.right, StripHit::ScrollRight, Arrow::Right, l.scroll < l.max_scroll),
        ] {
            cell(r, on && down(hit));
            c.arrow(r, c.px(4), dir, if on { pal.ink } else { pal.ink_off });
        }
        if l.tiles.is_empty() {
            cell(l.well, false);
        }
    }
    for (i, r) in l.tiles.iter().enumerate() {
        let index = l.scroll + i;
        let into = drop.is_some_and(|d| d.tile == Some(index));
        cell(*r, into || down(StripHit::Tile(index)));
        let y = (l.h - l.icon) / 2;
        match &entries[index] {
            Entry::Program(p) => {
                let h = win::icon(&p.target, p.icon.as_ref(), l.icon);
                c.icon(h, r.x + (r.w - l.icon) / 2, y, l.icon);
            }
            Entry::Group(g) => {
                group_icon(&c, &pal, g, r.x + c.px(3), y, l.icon);
                let a = R::new(r.x + r.w - c.px(10), 0, c.px(8), l.h);
                c.arrow(a, c.px(2), Arrow::Right, pal.ink);
            }
        }
    }
    if let Some(d) = drop.filter(|d| d.to == Container::Strip) {
        let n = d.at.saturating_sub(l.scroll) as i32;
        let pitch = l.tiles.first().map_or(0, |r| r.w);
        c.fill(R::new(l.well.x + n * pitch - c.px(2), 0, c.px(3), l.h), pal.marker);
    }

    skin::strip_tab(&c, &pal, l.tab, down(StripHit::Tab));
    // Windows 95's raised edges are outline enough.
    if theme != Theme::Win95 {
        let rgn = outline(l, side, theme, p.dpi);
        c.outline(rgn, pal.line);
        unsafe { DeleteObject(rgn) };
    }
}

fn scroll_by(d: isize) {
    with(|a| a.scroll = a.scroll.saturating_add_signed(d));
    relayout();
}

fn set_collapsed(on: bool) {
    with(|a| a.cfg.collapsed = on);
    relayout();
    app::persist();
}

fn mouse_down(hwnd: HWND, x: i32, y: i32) {
    let Some(hit) = place().layout.hit(x, y) else { return };
    let p = win::to_screen(hwnd, x, y);
    with(|a| {
        a.press = Some(Press { hit, start: (p.x, p.y), mode: Mode::Click, inside: true })
    });
    unsafe { SetCapture(hwnd) };
    repaint();
}

fn mouse_move(hwnd: HWND, x: i32, y: i32) {
    let Some(mut press) = with(|a| a.press) else { return };
    let here = place();
    let p = win::to_screen(hwnd, x, y);
    let (dx, dy) = ((p.x - press.start.0).abs(), (p.y - press.start.1).abs());
    press.inside = here.layout.hit(x, y) == Some(press.hit);
    if press.mode == Mode::Click && dx.max(dy) > px(5, here.dpi) {
        press.mode = match press.hit {
            StripHit::Tab => {
                let alt = unsafe { GetKeyState(VK_MENU as i32) } < 0;
                if alt || dy > dx || with(|a| a.cfg.collapsed) {
                    Mode::Move(press.start.1 - here.y)
                } else {
                    Mode::Resize
                }
            }
            StripHit::Tile(_) => Mode::Item,
            _ => Mode::Click,
        };
    }
    with(|a| a.press = Some(press));
    match press.mode {
        Mode::Click => repaint(),
        Mode::Item => {
            if let StripHit::Tile(index) = press.hit {
                app::drag_over(Loc { container: Container::Strip, index }, p);
            }
        }
        Mode::Resize => {
            with(|a| {
                let width = match a.cfg.side {
                    Side::Left => p.x - here.work.left,
                    Side::Right => here.work.right - p.x,
                };
                let n = here.layout.tiles_for_width(width + here.layout.tab.w / 2);
                // Full length means "all", so tiles added later show up too.
                a.cfg.visible = (n < a.cfg.entries.len()).then_some(n);
            });
            relayout();
        }
        Mode::Move(grab) => {
            let work = win::monitor(Some([p.x, p.y])).work;
            with(|a| {
                let left = p.x < (work.left + work.right) / 2;
                a.cfg.side = if left { Side::Left } else { Side::Right };
                let y = (p.y - grab).clamp(work.top, work.bottom - 1);
                a.cfg.anchor = Some([p.x.clamp(work.left, work.right - 1), y]);
            });
            relayout();
        }
    }
}

fn mouse_up(hwnd: HWND) {
    // Taken before ReleaseCapture, whose WM_CAPTURECHANGED would treat it as a cancelled drag.
    let Some(press) = with(|a| a.press.take()) else { return };
    unsafe { ReleaseCapture() };
    repaint();
    match (press.mode, press.hit) {
        (Mode::Click, _) if !press.inside => {}
        (Mode::Click, StripHit::Tab) => set_collapsed(!with(|a| a.cfg.collapsed)),
        (Mode::Click, StripHit::Close) => set_collapsed(true),
        (Mode::Click, StripHit::ScrollLeft) => scroll_by(-1),
        (Mode::Click, StripHit::ScrollRight) => scroll_by(1),
        (Mode::Click, StripHit::Tile(index)) => {
            app::open(hwnd, Loc { container: Container::Strip, index });
        }
        (Mode::Item, StripHit::Tile(index)) => {
            app::drag_end(Loc { container: Container::Strip, index }, true);
        }
        _ => app::persist(),
    }
}

fn context_menu(hwnd: HWND, x: i32, y: i32) {
    const OPEN: u32 = 1;
    const PROPS: u32 = 2;
    const DELETE: u32 = 3;
    const ADD_TO_GROUP: u32 = 4;
    const NEW_PROGRAM: u32 = 5;
    const NEW_GROUP: u32 = 6;
    const SMALL: u32 = 7;
    const COLLAPSE: u32 = 8;
    const QUIT: u32 = 9;
    const OPTIONS: u32 = 10;
    const ABOUT: u32 = 11;

    let index = match place().layout.hit(x, y) {
        Some(StripHit::Tile(i)) => Some(i),
        _ => None,
    };
    let loc = index.map(|index| Loc { container: Container::Strip, index });
    let entry = loc.and_then(|l| with(|a| a.cfg.get(l)));
    let (small, collapsed, count) =
        with(|a| (a.cfg.small_icons, a.cfg.collapsed, a.cfg.entries.len()));
    let mut rows = vec![];
    if let Some(e) = &entry {
        rows.push(Row::Cmd(OPEN, tr("&Abrir", "&Open")));
        if matches!(e, Entry::Group(_)) {
            rows.push(Row::Cmd(ADD_TO_GROUP, tr("Agregar programa al gr&upo...", "Add program to gro&up...")));
        }
        rows.push(Row::Cmd(PROPS, tr("&Propiedades...", "&Properties...")));
        rows.push(Row::Cmd(DELETE, tr("&Eliminar", "&Delete")));
        rows.push(Row::Line);
    }
    rows.extend([
        Row::Cmd(NEW_PROGRAM, tr("&Nuevo programa...", "&New program...")),
        Row::Cmd(NEW_GROUP, tr("Nuevo &grupo...", "New &group...")),
        Row::Line,
        Row::Check(SMALL, tr("&Iconos pequeños", "Small &icons"), small),
        Row::Cmd(COLLAPSE, if collapsed { tr("E&xpandir", "E&xpand") } else { tr("&Contraer", "&Collapse") }),
        Row::Cmd(OPTIONS, tr("&Opciones...", "Op&tions...")),
        Row::Cmd(ABOUT, tr("Acerca &de...", "&About...")),
        Row::Line,
        Row::Cmd(QUIT, tr("&Salir", "&Quit")),
    ]);
    let at = index.map_or(count, |i| i + 1);
    match (win::popup(hwnd, &rows, entry.is_some()), loc) {
        (Some(OPEN), Some(l)) => app::open(hwnd, l),
        (Some(PROPS), Some(l)) => app::edit(hwnd, l),
        (Some(DELETE), Some(l)) => app::delete(hwnd, l),
        (Some(ADD_TO_GROUP), _) => {
            if let Some(Entry::Group(g)) = entry {
                app::new_program(hwnd, Container::Group(g.id), g.items.len());
            }
        }
        (Some(NEW_PROGRAM), _) => app::new_program(hwnd, Container::Strip, at),
        (Some(NEW_GROUP), _) => app::new_group(hwnd, at),
        (Some(SMALL), _) => {
            with(|a| a.cfg.small_icons = !small);
            relayout();
            app::persist();
        }
        (Some(COLLAPSE), _) => set_collapsed(!collapsed),
        (Some(OPTIONS), _) => options::show(hwnd),
        (Some(ABOUT), _) => app::modal(hwnd, win::about),
        (Some(QUIT), _) => unsafe {
            DestroyWindow(hwnd);
        },
        _ => {}
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Messages sent during CreateWindowExW arrive before the handle is stored.
    if with(|a| a.strip) != hwnd {
        return unsafe { DefWindowProcW(hwnd, msg, w, l) };
    }
    let (x, y) = win::point(l);
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => mouse_down(hwnd, x, y),
        WM_MOUSEMOVE => mouse_move(hwnd, x, y),
        WM_LBUTTONUP => mouse_up(hwnd),
        WM_RBUTTONUP => context_menu(hwnd, x, y),
        WM_CAPTURECHANGED => {
            if let Some(p) = with(|a| a.press.take()) {
                if let (Mode::Item, StripHit::Tile(index)) = (p.mode, p.hit) {
                    app::drag_end(Loc { container: Container::Strip, index }, false);
                }
                repaint();
            }
        }
        WM_MOUSEWHEEL => scroll_by(if (w >> 16) as i16 > 0 { -1 } else { 1 }),
        WM_DROPFILES => app::files_dropped(win::dropped_files(w as _)),
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            relayout();
            group::repaint_all(); // The system theme's colours may have changed.
        }
        WM_DPICHANGED => {} // `place` already uses the target monitor's DPI.
        // The strip gets the focus after a menu; Alt+F4 there must not quit it.
        WM_SYSCOMMAND if w as u32 & 0xfff0 == SC_CLOSE => {}
        // An installer needs our file. Quit, but leave the groups marked as open.
        WM_ENDSESSION if w != 0 && l as u32 & ENDSESSION_CLOSEAPP != 0 => unsafe {
            DestroyWindow(hwnd);
        },
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    0
}
