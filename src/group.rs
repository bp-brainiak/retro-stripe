//! Group windows, modelled on Program Manager's in Windows 3.11.

use crate::app::{self, with};
use crate::draw::*;
use crate::lang::tr;
use crate::layout::{Chrome, GroupHit, GroupLayout, R, px};
use crate::model::{Container, Group, Loc, Theme};
use crate::skin::{self, Held};
use crate::theme::Palette;
use crate::options;
use crate::win::{self, Row, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::DragAcceptFiles;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "RetroStripeGroup";

#[derive(Clone, Copy)]
struct Press {
    hit: GroupHit,
    start: (i32, i32),
    /// Pointer offset inside the scrollbar thumb.
    grab: i32,
    dragging: bool,
    inside: bool,
}

pub struct Win {
    pub hwnd: HWND,
    pub selected: Option<usize>,
    scroll: i32,
    press: Option<Press>,
}

pub fn register() {
    win::register(CLASS, Some(proc), CS_DBLCLKS);
}

fn dpi(hwnd: HWND) -> u32 {
    unsafe { GetDpiForWindow(hwnd) }.max(96)
}

pub fn layout(hwnd: HWND, id: u64) -> GroupLayout {
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let (chrome, count, scroll) = with(|a| {
        let scroll = a.groups.get(&id).map_or(0, |g| g.scroll);
        (Chrome::of(a.cfg.theme), a.cfg.len(Container::Group(id)), scroll)
    });
    GroupLayout::new(rc.right, rc.bottom, dpi(hwnd), chrome, count, scroll)
}

/// Runs `f` on the window's state, if the window is still registered.
fn update(id: u64, f: impl FnOnce(&mut Win)) {
    with(|a| {
        if let Some(g) = a.groups.get_mut(&id) {
            f(g);
        }
    });
}

/// Saved position if it is still on some monitor, else cascaded near the screen centre.
fn initial_rect(g: &Group) -> [i32; 4] {
    if let Some(r @ [x, y, w, h]) = g.window
        && win::on_screen(&RECT { left: x, top: y, right: x + w, bottom: y + h })
    {
        return r;
    }
    let (anchor, step, theme) =
        with(|a| (a.cfg.anchor, a.groups.len() as i32, a.cfg.theme));
    let f = Chrome::of(theme);
    let m = win::monitor(anchor);
    let s = |v| px(v, m.dpi);
    let (w, h) = (
        s(4 * 88 + 2 * f.border) + 2 * f.pad,
        s(2 * 74 + 2 * f.border + f.title + 1) + 2 * f.pad,
    );
    let shift = s(26) * (step % 8);
    let x = (m.work.left + m.work.right - w) / 2 + shift;
    let y = (m.work.top + m.work.bottom - h) / 2 + shift;
    [x, y, w, h]
}

pub fn show(id: u64, activate: bool) {
    let Some(g) = with(|a| a.cfg.group(id).cloned()) else { return };
    let [x, y, w, h] = initial_rect(&g);
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW, wide(CLASS).as_ptr(), wide(&g.name).as_ptr(), WS_POPUP,
            x, y, w, h, null_mut(), null_mut(), win::instance(), null(),
        );
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, id as isize);
        with(|a| {
            a.groups.insert(id, Win { hwnd, selected: None, scroll: 0, press: None });
            if let Some(g) = a.cfg.group_mut(id) {
                g.open = true;
            }
        });
        shape(hwnd);
        DragAcceptFiles(hwnd, 1);
        ShowWindow(hwnd, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if activate {
            SetForegroundWindow(hwnd);
        }
    }
}

/// Gives the window the outline of the current theme.
fn shape(hwnd: HWND) {
    let theme = with(|a| a.cfg.theme);
    win::round_corners(hwnd, theme == Theme::System);
    let mut rc = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut rc);
        let rgn = if theme == Theme::Xp {
            // Only the top is round: the region goes on below the window.
            let d = px(14, dpi(hwnd));
            CreateRoundRectRgn(0, 0, rc.right + 1, rc.bottom + d, d, d)
        } else {
            null_mut()
        };
        SetWindowRgn(hwnd, rgn, 1); // The window owns it now.
    }
}

/// The theme changed.
pub fn restyle_all() {
    for h in with(|a| a.groups.values().map(|g| g.hwnd).collect::<Vec<_>>()) {
        shape(h);
        invalidate(h);
    }
}

pub fn close(id: u64) {
    let Some(g) = with(|a| a.groups.remove(&id)) else { return };
    with(|a| {
        if let Some(g) = a.cfg.group_mut(id) {
            g.open = false;
        }
    });
    unsafe { DestroyWindow(g.hwnd) };
}

/// A click on the group's tile: open it, bring it forward, or close it if already in front.
pub fn toggle(id: u64) {
    match with(|a| a.groups.get(&id).map(|g| g.hwnd)) {
        Some(h) if unsafe { GetForegroundWindow() } == h => close(id),
        Some(h) => unsafe {
            SetForegroundWindow(h);
        },
        None => show(id, true),
    }
    app::persist();
}

pub fn restore_open() {
    let ids: Vec<u64> = with(|a| {
        let groups = a.cfg.entries.iter().filter_map(|e| match e {
            crate::model::Entry::Group(g) if g.open => Some(g.id),
            _ => None,
        });
        groups.collect()
    });
    for id in ids {
        show(id, false);
    }
}

pub fn repaint_all() {
    for h in with(|a| a.groups.values().map(|g| g.hwnd).collect::<Vec<_>>()) {
        invalidate(h);
    }
}

/// Names or contents changed.
pub fn refresh_all() {
    with(|a| {
        for (id, g) in &mut a.groups {
            let n = a.cfg.len(Container::Group(*id));
            g.selected = g.selected.filter(|&i| i < n);
        }
    });
    repaint_all();
}

/// The passing state that `draw` shows.
#[derive(Clone, Copy, Default)]
pub struct Look {
    pub selected: Option<usize>,
    pub active: bool,
    /// The part held down with the mouse.
    pub down: Option<GroupHit>,
    /// Where a dragged item would be inserted.
    pub marker: Option<usize>,
}

fn paint(hwnd: HWND, id: u64) {
    let Some((g, mut look)) = with(|a| {
        let w = a.groups.get(&id)?;
        let marker = a.drop.filter(|d| d.to == Container::Group(id) && d.tile.is_none());
        let look = Look {
            selected: w.selected,
            active: false,
            down: w.press.filter(|p| p.inside).map(|p| p.hit),
            marker: marker.map(|d| d.at),
        };
        Some((a.cfg.group(id)?.clone(), look))
    }) else {
        unsafe { ValidateRect(hwnd, null()) };
        return;
    };
    look.active = unsafe { GetForegroundWindow() } == hwnd;
    let p = app::palette();
    let l = layout(hwnd, id);
    draw(&Canvas::begin(hwnd, dpi(hwnd), p.font), &p, &l, &g, &look);
}

pub fn draw(c: &Canvas, p: &Palette, l: &GroupLayout, g: &Group, look: &Look) {
    let down = |hit| look.down == Some(hit);
    let held = Held { menu: down(GroupHit::Menu), close: down(GroupHit::Minimize) };
    skin::window(c, p, l, &g.name, look.active, held);
    c.clip(l.body);
    if g.items.is_empty() {
        let hint = tr("Arrastre aquí programas o archivos", "Drag programs or files here");
        c.text(hint, l.body, DT_CENTER | DT_VCENTER | DT_SINGLELINE, p.hint, false);
    }
    let size = c.px(32);
    for (i, item) in g.items.iter().enumerate() {
        let r = l.item(i);
        if r.y >= l.body.y + l.body.h || r.y + r.h <= l.body.y {
            continue;
        }
        let icon = win::icon(&item.target, item.icon.as_ref(), size);
        c.icon(icon, r.x + (r.w - size) / 2, r.y + c.px(6), size);
        let flags = DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS;
        // Tall enough for two lines of every theme's font.
        let room = R::new(r.x + c.px(4), r.y + c.px(42), r.w - c.px(8), c.px(32));
        let mut color = p.text;
        if look.selected == Some(i) {
            let (tw, th) = c.text(&item.name, room, flags | DT_CALCRECT, p.text, false);
            let (tw, th) = (tw.min(room.w), th.min(room.h));
            let back = R::new(r.x + (r.w - tw) / 2 - 2, room.y - 1, tw + 4, th + 2);
            c.fill(back, if look.active { p.accent } else { GRAY });
            color = if look.active { p.on_accent } else { WHITE };
        }
        c.text(&item.name, room, flags, color, false);
    }
    if let Some(at) = look.marker {
        // Past the end of a row, the marker goes at that row's end rather than the next one's start.
        let r = if at > 0 && (at == g.items.len() || at % l.cols == 0) {
            let r = l.item(at - 1);
            R::new(r.x + r.w, r.y, r.w, r.h)
        } else {
            l.item(at)
        };
        let x = (r.x - c.px(1)).clamp(l.body.x, l.body.x + l.body.w - c.px(3));
        c.fill(R::new(x, r.y + c.px(4), c.px(3), r.h - c.px(8)), p.accent);
    }
    c.unclip();
    if let Some(b) = l.bar {
        skin::track(c, p, R::new(b.track.x, l.body.y, b.track.w, l.body.h));
        skin::scroll_part(c, p, b.up, Some(Arrow::Up), down(GroupHit::LineUp));
        skin::scroll_part(c, p, b.down, Some(Arrow::Down), down(GroupHit::LineDown));
        skin::scroll_part(c, p, b.thumb, None, false);
    }
}

fn set_scroll(hwnd: HWND, id: u64, to: i32) {
    let to = to.clamp(0, layout(hwnd, id).max_scroll);
    update(id, |g| g.scroll = to);
    invalidate(hwnd);
}

fn mouse_down(hwnd: HWND, id: u64, x: i32, y: i32) {
    let l = layout(hwnd, id);
    let Some(hit) = l.hit(x, y) else { return };
    let grab = l.bar.map_or(0, |b| y - b.thumb.y);
    update(id, |g| {
        g.press = Some(Press { hit, start: (x, y), grab, dragging: false, inside: true });
        match hit {
            GroupHit::Item(i) => g.selected = Some(i),
            GroupHit::Body => g.selected = None,
            _ => {}
        }
    });
    unsafe { SetCapture(hwnd) };
    let page = (l.body.h - l.cell.1 / 2).max(l.cell.1 / 2);
    match hit {
        GroupHit::LineUp => set_scroll(hwnd, id, l.scroll - l.cell.1 / 2),
        GroupHit::LineDown => set_scroll(hwnd, id, l.scroll + l.cell.1 / 2),
        GroupHit::PageUp => set_scroll(hwnd, id, l.scroll - page),
        GroupHit::PageDown => set_scroll(hwnd, id, l.scroll + page),
        _ => invalidate(hwnd),
    }
}

fn mouse_move(hwnd: HWND, id: u64, x: i32, y: i32) {
    let Some(mut p) = with(|a| a.groups.get(&id).and_then(|g| g.press)) else { return };
    let l = layout(hwnd, id);
    let inside = l.hit(x, y) == Some(p.hit);
    let far = (x - p.start.0).abs().max((y - p.start.1).abs()) > px(5, dpi(hwnd));
    let changed = inside != p.inside;
    p.inside = inside;
    p.dragging |= far;
    update(id, |g| g.press = Some(p));
    match p.hit {
        GroupHit::Thumb => set_scroll(hwnd, id, l.scroll_for_thumb(y - p.grab)),
        GroupHit::Item(index) if p.dragging => {
            let at = win::to_screen(hwnd, x, y);
            app::drag_over(Loc { container: Container::Group(id), index }, at);
        }
        _ if changed => invalidate(hwnd),
        _ => {}
    }
}

/// Clears the press and gives back what it was. Must run before ReleaseCapture.
fn take_press(id: u64) -> Option<Press> {
    with(|a| a.groups.get_mut(&id).and_then(|g| g.press.take()))
}

fn mouse_up(hwnd: HWND, id: u64) {
    let Some(p) = take_press(id) else { return };
    unsafe { ReleaseCapture() };
    invalidate(hwnd);
    match p.hit {
        GroupHit::Item(index) if p.dragging => {
            app::drag_end(Loc { container: Container::Group(id), index }, true);
        }
        GroupHit::Minimize if p.inside => {
            close(id);
            app::persist();
        }
        GroupHit::Menu if p.inside => menu(hwnd, id, None),
        _ => {}
    }
}

fn menu(hwnd: HWND, id: u64, item: Option<usize>) {
    const OPEN: u32 = 1;
    const PROPS: u32 = 2;
    const DELETE: u32 = 3;
    const NEW: u32 = 4;
    const GROUP_PROPS: u32 = 5;
    const CLOSE: u32 = 6;
    const OPTIONS: u32 = 7;
    const ABOUT: u32 = 8;
    let mut rows = vec![];
    if item.is_some() {
        rows.extend([
            Row::Cmd(OPEN, tr("&Abrir", "&Open")),
            Row::Cmd(PROPS, tr("&Propiedades...", "&Properties...")),
            Row::Cmd(DELETE, tr("&Eliminar", "&Delete")),
            Row::Line,
        ]);
    }
    rows.extend([
        Row::Cmd(NEW, tr("&Nuevo programa...", "&New program...")),
        Row::Cmd(GROUP_PROPS, tr("Propiedades del &grupo...", "&Group properties...")),
        Row::Cmd(OPTIONS, tr("&Opciones...", "Op&tions...")),
        Row::Cmd(ABOUT, tr("Acerca &de...", "&About...")),
        Row::Line,
        Row::Cmd(CLOSE, tr("&Cerrar", "&Close")),
    ]);
    let container = Container::Group(id);
    let loc = item.map(|index| Loc { container, index });
    match (win::popup(hwnd, &rows, item.is_some()), loc) {
        (Some(OPEN), Some(l)) => app::open(hwnd, l),
        (Some(PROPS), Some(l)) => app::edit(hwnd, l),
        (Some(DELETE), Some(l)) => app::delete(hwnd, l),
        (Some(NEW), _) => {
            let end = with(|a| a.cfg.len(container));
            app::new_program(hwnd, container, item.map_or(end, |i| i + 1));
        }
        (Some(GROUP_PROPS), _) => {
            let index = with(|a| {
                a.cfg.entries.iter().position(
                    |e| matches!(e, crate::model::Entry::Group(g) if g.id == id),
                )
            });
            if let Some(index) = index {
                app::edit(hwnd, Loc { container: Container::Strip, index });
            }
        }
        (Some(OPTIONS), _) => options::show(hwnd),
        (Some(ABOUT), _) => app::modal(hwnd, win::about),
        (Some(CLOSE), _) => {
            close(id);
            app::persist();
        }
        _ => {}
    }
}

fn key(hwnd: HWND, id: u64, vk: u16) {
    let l = layout(hwnd, id);
    let (n, sel) = with(|a| {
        (a.cfg.len(Container::Group(id)), a.groups.get(&id).and_then(|g| g.selected))
    });
    let loc = sel.map(|index| Loc { container: Container::Group(id), index });
    let step = match vk {
        VK_ESCAPE => {
            close(id);
            return app::persist();
        }
        VK_RETURN => return loc.map_or((), |l| app::open(hwnd, l)),
        VK_DELETE => return loc.map_or((), |l| app::delete(hwnd, l)),
        VK_LEFT => -1,
        VK_RIGHT => 1,
        VK_UP => -(l.cols as isize),
        VK_DOWN => l.cols as isize,
        VK_HOME => -(n as isize),
        VK_END => n as isize,
        _ => return,
    };
    if n == 0 {
        return;
    }
    let to = match (sel, vk) {
        (_, VK_HOME) => 0,
        (_, VK_END) => n - 1,
        (None, _) => 0,
        // Up and down stop at the edge instead of jumping to the first or last item.
        (Some(i), _) => i.checked_add_signed(step).filter(|&i| i < n).unwrap_or(i),
    };
    update(id, |g| g.selected = Some(to));
    set_scroll(hwnd, id, l.scroll_to_show(to));
}

/// Makes the borderless window movable and resizable by its drawn frame.
fn hit_test(hwnd: HWND, id: u64, l: LPARAM) -> u32 {
    let (sx, sy) = win::point(l);
    let mut p = POINT { x: sx, y: sy };
    let mut rc = RECT::default();
    unsafe {
        ScreenToClient(hwnd, &mut p);
        GetClientRect(hwnd, &mut rc);
    }
    let g = layout(hwnd, id);
    let corner = g.border + g.title.h;
    let on_edge = p.x < g.border
        || p.y < g.border
        || p.x >= rc.right - g.border
        || p.y >= rc.bottom - g.border;
    if on_edge {
        let (left, right) = (p.x < corner, p.x >= rc.right - corner);
        let (top, bottom) = (p.y < corner, p.y >= rc.bottom - corner);
        return match (left, right, top, bottom) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, ..) => HTLEFT,
            (_, true, ..) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            _ => HTBOTTOM,
        };
    }
    let buttons = g.menu.contains(p.x, p.y) || g.minimize.contains(p.x, p.y);
    if g.title.contains(p.x, p.y) && !buttons { HTCAPTION } else { HTCLIENT }
}

fn remember_rect(hwnd: HWND, id: u64) {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) };
    with(|a| {
        if let Some(g) = a.cfg.group_mut(id) {
            g.window = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
        }
    });
    app::persist();
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let id = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as u64;
    if id == 0 {
        return unsafe { DefWindowProcW(hwnd, msg, w, l) };
    }
    let (x, y) = win::point(l);
    match msg {
        WM_PAINT => paint(hwnd, id),
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST => return hit_test(hwnd, id, l) as LRESULT,
        WM_ACTIVATE => invalidate(hwnd),
        WM_SIZE => {
            shape(hwnd);
            invalidate(hwnd);
        }
        WM_LBUTTONDOWN => mouse_down(hwnd, id, x, y),
        WM_LBUTTONDBLCLK => match layout(hwnd, id).hit(x, y) {
            Some(GroupHit::Item(index)) => {
                app::open(hwnd, Loc { container: Container::Group(id), index });
            }
            // Fast clicking on the scrollbar arrives as double clicks.
            _ => mouse_down(hwnd, id, x, y),
        },
        WM_MOUSEMOVE => mouse_move(hwnd, id, x, y),
        WM_LBUTTONUP => mouse_up(hwnd, id),
        WM_RBUTTONUP => {
            let item = match layout(hwnd, id).hit(x, y) {
                Some(GroupHit::Item(i)) => Some(i),
                _ => None,
            };
            update(id, |g| g.selected = item);
            invalidate(hwnd);
            menu(hwnd, id, item);
        }
        WM_CAPTURECHANGED => {
            if let Some(p) = take_press(id) {
                if let (GroupHit::Item(index), true) = (p.hit, p.dragging) {
                    app::drag_end(Loc { container: Container::Group(id), index }, false);
                }
                invalidate(hwnd);
            }
        }
        WM_MOUSEWHEEL => {
            let g = layout(hwnd, id);
            let notches = (w >> 16) as i16 as i32;
            set_scroll(hwnd, id, g.scroll - notches * g.cell.1 / 120);
        }
        WM_KEYDOWN => key(hwnd, id, w as u16),
        WM_DROPFILES => app::files_dropped(win::dropped_files(w as _)),
        WM_GETMINMAXINFO => {
            let d = dpi(hwnd);
            let info = unsafe { &mut *(l as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT { x: px(140, d), y: px(110, d) };
        }
        WM_EXITSIZEMOVE => remember_rect(hwnd, id),
        WM_DPICHANGED => {
            let r = unsafe { &*(l as *const RECT) };
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            unsafe { SetWindowPos(hwnd, null_mut(), r.left, r.top, w, h, flags) };
        }
        WM_CLOSE => {
            close(id);
            app::persist();
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    0
}
