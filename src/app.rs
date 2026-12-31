//! Shared state and the actions that both the strip and the group windows trigger.
//!
//! The state lives in a thread-local `RefCell`. Many Win32 calls (SetWindowPos, DestroyWindow,
//! menus, dialogs, shell calls) re-enter our window procedures, which borrow it again. So:
//! borrow only through `with`, and never make such a call inside it.

use crate::lang::tr;
use crate::layout::StripHit;
use crate::model::{Config, Container, Entry, Group, Loc, Program, name_from_path, save};
use crate::theme::Palette;
use crate::{group, props, strip, win};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Where a dragged item would land; also what the windows draw as a marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    pub to: Container,
    pub at: usize,
    /// Set when hovering a group's tile on the strip: the tile to highlight.
    pub tile: Option<usize>,
}

pub struct App {
    pub path: PathBuf,
    pub cfg: Config,
    pub strip: HWND,
    pub tip: HWND,
    pub scroll: usize,
    pub press: Option<strip::Press>,
    pub groups: HashMap<u64, group::Win>,
    pub drop: Option<Drop>,
    /// A dialog is up; our windows are disabled and ignore drops.
    pub modal: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn init(path: PathBuf, cfg: Config) {
    APP.set(Some(App {
        path,
        cfg,
        strip: null_mut(),
        tip: null_mut(),
        scroll: 0,
        press: None,
        groups: HashMap::new(),
        drop: None,
        modal: false,
    }));
}

/// Short access to the state. See the module comment for the rule.
pub fn with<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(|a| f(a.as_mut().expect("app::init runs first")))
}

/// Colours of the theme in use.
pub fn palette() -> Palette {
    let (theme, dark) = with(|a| (a.cfg.theme, a.cfg.dark));
    Palette::of(theme, dark)
}

/// Writes the configuration, telling the user if that fails.
pub fn persist() {
    let (path, json) = with(|a| (a.path.clone(), a.cfg.to_json()));
    if let Err(e) = save(&path, &json) {
        let file = path.display();
        let text = tf!(
            "No se pudo guardar la configuración en\n{file}\n\n{e}",
            "The settings could not be saved to\n{file}\n\n{e}"
        );
        modal(null_mut(), |o| win::message(o, &text, MB_ICONWARNING));
    }
}

/// After any change to the entries: save and redraw everything.
pub fn commit() {
    strip::relayout();
    group::refresh_all();
    persist();
}

/// Runs a dialog with all our windows disabled, so the item it is about cannot change under it.
pub fn modal<T>(owner: HWND, f: impl FnOnce(HWND) -> T) -> T {
    let (outer, windows) = with(|a| {
        let list: Vec<HWND> = a.groups.values().map(|g| g.hwnd).chain([a.strip]).collect();
        (std::mem::replace(&mut a.modal, true), list)
    });
    let enable = |on: i32| {
        for &h in windows.iter().filter(|h| !h.is_null()) {
            unsafe { EnableWindow(h, on) };
        }
    };
    enable(0);
    let out = f(owner);
    with(|a| a.modal = outer);
    if !outer {
        enable(1);
        if !owner.is_null() {
            unsafe { SetForegroundWindow(owner) };
        }
    }
    out
}

pub fn open(owner: HWND, loc: Loc) {
    match with(|a| a.cfg.get(loc)) {
        Some(Entry::Program(p)) => {
            if let Err(e) = win::launch(&p) {
                modal(owner, |o| win::message(o, &e, MB_ICONERROR));
            }
        }
        Some(Entry::Group(g)) => group::toggle(g.id),
        None => {}
    }
}

pub fn edit(owner: HWND, loc: Loc) {
    let Some(entry) = with(|a| a.cfg.get(loc)) else { return };
    let title = match entry {
        Entry::Program(_) => tr("Propiedades del elemento de programa", "Program item properties"),
        Entry::Group(_) => tr("Propiedades del grupo de programas", "Program group properties"),
    };
    let Some(new) = modal(owner, |o| props::edit(o, title, entry)) else { return };
    with(|a| match (new, loc.container) {
        (new, Container::Strip) => a.cfg.entries[loc.index] = new,
        (Entry::Program(p), Container::Group(id)) => {
            if let Some(g) = a.cfg.group_mut(id) {
                g.items[loc.index] = p;
            }
        }
        _ => {}
    });
    commit();
}

pub fn delete(owner: HWND, loc: Loc) {
    let Some(entry) = with(|a| a.cfg.get(loc)) else { return };
    let name = entry.name();
    let text = match &entry {
        Entry::Program(_) => tf!("¿Eliminar el elemento «{name}»?", "Delete the item “{name}”?"),
        Entry::Group(g) if g.items.is_empty() => {
            tf!("¿Eliminar el grupo «{name}»?", "Delete the group “{name}”?")
        }
        Entry::Group(g) => {
            let n = g.items.len();
            tf!(
                "¿Eliminar el grupo «{name}» y sus elementos ({n})?",
                "Delete the group “{name}” and its items ({n})?"
            )
        }
    };
    if modal(owner, |o| win::message(o, &text, MB_YESNO | MB_ICONQUESTION)) != IDYES {
        return;
    }
    if let Entry::Group(g) = &entry {
        group::close(g.id);
    }
    with(|a| a.cfg.remove(loc));
    commit();
}

pub fn new_program(owner: HWND, to: Container, at: usize) {
    let blank = Entry::Program(Program::default());
    let title = tr("Nuevo elemento de programa", "New program item");
    if let Some(e) = modal(owner, |o| props::edit(o, title, blank)) {
        with(|a| a.cfg.insert(to, at, e));
        commit();
    }
}

pub fn new_group(owner: HWND, at: usize) {
    let blank = Entry::Group(Group::default());
    let title = tr("Nuevo grupo de programas", "New program group");
    if let Some(e) = modal(owner, |o| props::edit(o, title, blank)) {
        let id = with(|a| {
            a.cfg.insert(Container::Strip, at, e);
            match a.cfg.entries.get(at.min(a.cfg.entries.len() - 1)) {
                Some(Entry::Group(g)) => Some(g.id),
                _ => None,
            }
        });
        commit();
        if let Some(id) = id {
            group::toggle(id);
        }
    }
}

pub fn add_files(to: Container, at: usize, files: Vec<String>) {
    with(|a| {
        for (i, target) in files.into_iter().enumerate() {
            let p = Program { name: name_from_path(&target), target, ..Default::default() };
            a.cfg.insert(to, at + i, Entry::Program(p));
        }
    });
    commit();
}

/// Resolves a screen point to a drop position. `dragged` is None for files from outside.
fn drop_target(p: POINT, dragged: Option<Loc>) -> Option<Drop> {
    let hwnd = unsafe { WindowFromPoint(p) };
    let mut c = p;
    unsafe { ScreenToClient(hwnd, &mut c) };
    let (is_strip, group) = with(|a| {
        let id = a.groups.iter().find(|(_, g)| g.hwnd == hwnd).map(|(id, _)| *id);
        (hwnd == a.strip, id)
    });
    let dragging_group =
        dragged.is_some_and(|d| matches!(with(|a| a.cfg.get(d)), Some(Entry::Group(_))));
    if let Some(id) = group {
        let at = group::layout(hwnd, id).insert_at(c.x, c.y);
        return (!dragging_group).then_some(Drop { to: Container::Group(id), at, tile: None });
    }
    if !is_strip || with(|a| a.cfg.collapsed) {
        return None;
    }
    let l = strip::place().layout;
    if let Some(StripHit::Tile(i)) = l.hit(c.x, c.y)
        && !dragging_group
        && (dragged.is_none() || l.over_middle(i, c.x))
        && let Some(Entry::Group(g)) = with(|a| a.cfg.entries.get(i).cloned())
    {
        return Some(Drop { to: Container::Group(g.id), at: g.items.len(), tile: Some(i) });
    }
    Some(Drop { to: Container::Strip, at: l.insert_at(c.x), tile: None })
}

/// Handles WM_DROPFILES for any of our windows.
pub fn files_dropped(files: Vec<String>) {
    if with(|a| a.modal) {
        return;
    }
    let d = drop_target(win::cursor(), None).unwrap_or_else(|| Drop {
        to: Container::Strip,
        at: with(|a| a.cfg.entries.len()),
        tile: None,
    });
    add_files(d.to, d.at, files);
}

/// Updates the marker while an item is dragged.
pub fn drag_over(from: Loc, at: POINT) {
    let d = drop_target(at, Some(from));
    let cursor = if d.is_some() { IDC_HAND } else { IDC_NO };
    unsafe { SetCursor(LoadCursorW(null_mut(), cursor)) };
    if with(|a| std::mem::replace(&mut a.drop, d)) != d {
        strip::repaint();
        group::repaint_all();
    }
}

/// Ends a drag, moving the item if `apply`.
pub fn drag_end(from: Loc, apply: bool) {
    let Some(d) = with(|a| a.drop.take()) else { return };
    if apply && with(|a| a.cfg.relocate(from, d.to, d.at)) {
        with(|a| {
            for g in a.groups.values_mut() {
                g.selected = None;
            }
        });
        commit();
    } else {
        strip::repaint();
        group::repaint_all();
    }
}
