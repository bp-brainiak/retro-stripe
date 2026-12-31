//! How each theme draws the parts of the strip and of the group windows.

use crate::draw::*;
use crate::layout::{GroupLayout, R};
use crate::model::Theme;
use crate::theme::Palette;
use windows_sys::Win32::Graphics::Gdi::*;

const LIGHT_SILVER: u32 = rgb(223, 223, 223);
const ONE_LINE: u32 = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;

/// Corner diameter of the strip's free end, in 96-dpi pixels.
pub fn strip_corner(theme: Theme) -> i32 {
    if theme == Theme::Win95 { 0 } else { 12 }
}

/// Windows 3.x push button: black outline, white and grey edges.
fn button_311(c: &Canvas, p: &Palette, r: R, pressed: bool) {
    c.fill(r, p.tone(SILVER));
    c.frame(r, p.tone(BLACK));
    let (light, shade) = if pressed { (GRAY, SILVER) } else { (WHITE, GRAY) };
    c.bevel(r.inset(1), p.tone(light), p.tone(shade));
}

/// Windows 95 raised control.
fn raised(c: &Canvas, p: &Palette, r: R, pressed: bool) {
    c.fill(r, p.tone(SILVER));
    if pressed {
        c.frame(r, p.tone(BLACK));
        c.frame(r.inset(1), p.tone(GRAY));
    } else {
        c.bevel(r, p.tone(WHITE), p.tone(BLACK));
        c.bevel(r.inset(1), p.tone(LIGHT_SILVER), p.tone(GRAY));
    }
}

/// Square of side `size` in the middle of `r`.
fn centred(r: R, size: i32) -> R {
    R::new(r.x + (r.w - size) / 2, r.y + (r.h - size) / 2, size, size)
}

/// One section of the strip: a tile, the close box or a scroll arrow.
pub fn cell(c: &Canvas, p: &Palette, r: R, pressed: bool) {
    match p.theme {
        Theme::Classic | Theme::MacOs9 => {
            c.fill(r, if pressed { p.face_down } else { p.face });
            let (light, shade) = if pressed { (p.shade, p.face) } else { (p.light, p.shade) };
            c.bevel(R::new(r.x, r.y + 1, r.w - 1, r.h - 2), light, shade);
            c.fill(R::new(r.x + r.w - 1, r.y, 1, r.h), p.line);
        }
        Theme::Win95 => raised(c, p, r, pressed),
        Theme::Xp => {
            if pressed {
                c.fill(r, p.face_down);
            } else {
                let top = p.tone(rgb(89, 150, 240));
                c.gradient(r, &[(0, top), (12, p.face), (88, p.face), (100, p.shade)]);
            }
            c.fill(R::new(r.x, r.y, 1, r.h), p.light);
            c.fill(R::new(r.x + r.w - 1, r.y, 1, r.h), p.shade);
        }
        Theme::System => {
            c.fill(r, p.face);
            if pressed {
                c.round(r.inset(c.px(2)), c.px(8), p.face_down, p.face_down);
            }
        }
    }
}

pub fn strip_close(c: &Canvas, p: &Palette, r: R) {
    match p.theme {
        Theme::Classic | Theme::MacOs9 => {
            let b = centred(r, c.px(7));
            c.fill(b, p.tone(WHITE));
            c.frame(b, p.tone(BLACK));
        }
        Theme::Win95 | Theme::Xp => c.cross(r, c.px(3), 2, p.ink),
        Theme::System => c.cross(r, c.px(3), c.px(1), p.ink),
    }
}

/// The handle at the strip's free end.
pub fn strip_tab(c: &Canvas, p: &Palette, t: R, pressed: bool) {
    let (mut light, mut shade) = (p.light, p.shade);
    match p.theme {
        Theme::Classic | Theme::MacOs9 => {
            c.fill(t, if pressed { p.face_down } else { p.face });
            c.bevel(R::new(t.x, 1, t.w - 1, t.h - 2), p.light, p.shade);
        }
        Theme::Win95 => raised(c, p, t, pressed),
        // The green of the Start button.
        Theme::Xp => {
            let (mid, low) = (p.tone(rgb(60, 148, 60)), p.tone(rgb(38, 98, 38)));
            if pressed {
                c.fill(t, low);
            } else {
                c.gradient(t, &[(0, p.tone(rgb(120, 200, 120))), (15, mid), (85, mid), (100, low)]);
            }
            (light, shade) = (p.tone(rgb(170, 225, 170)), low);
        }
        Theme::System => {
            c.fill(t, if pressed { p.face_down } else { p.face });
            light = p.shade;
            shade = p.shade;
        }
    }
    let step = c.px(3).max(3);
    for i in 0..3 {
        let x = t.x + t.w / 2 - step - 1 + i * step;
        c.fill(R::new(x, t.h / 4, 1, t.h / 2), light);
        if light != shade {
            c.fill(R::new(x + 1, t.h / 4, 1, t.h / 2), shade);
        }
    }
}

/// Empty group symbol: a little window. Returns the height of its title band.
pub fn group_glyph(c: &Canvas, p: &Palette, r: R) -> i32 {
    let title = (r.h / 6).max(3);
    c.fill(r, p.body);
    c.fill(R::new(r.x, r.y, r.w, title), p.glyph_band);
    c.frame(r, p.glyph_line);
    title
}

/// Which title buttons of a window are held down.
#[derive(Clone, Copy, Default)]
pub struct Held {
    pub menu: bool,
    pub close: bool,
}

/// Everything of a group window except its contents and scrollbar.
pub fn window(c: &Canvas, p: &Palette, l: &GroupLayout, name: &str, active: bool, held: Held) {
    match p.theme {
        Theme::Classic => window_311(c, p, l, name, active, held),
        Theme::Win95 => window_95(c, p, l, name, active, held),
        Theme::MacOs9 => window_mac(c, p, l, name, active, held),
        Theme::Xp => window_xp(c, p, l, name, active, held),
        Theme::System => window_system(c, p, l, name, active, held),
    }
    c.fill(l.body, p.body);
}

fn whole(c: &Canvas) -> R {
    R::new(0, 0, c.w, c.h)
}

/// Title text area between the menu symbol and the close button.
fn left_title(c: &Canvas, l: &GroupLayout) -> R {
    let x = l.menu.x + l.menu.w + c.px(2);
    R::new(x, l.title.y, l.minimize.x - x - c.px(4), l.title.h)
}

/// The area inside the frame that holds the contents, with the scrollbar.
fn well(l: &GroupLayout) -> R {
    R::new(l.body.x, l.body.y, l.body.w + l.bar.map_or(0, |b| b.track.w), l.body.h)
}

fn window_311(c: &Canvas, p: &Palette, l: &GroupLayout, name: &str, active: bool, held: Held) {
    let all = whole(c);
    c.fill(all, p.tone(SILVER));
    c.frame(all, p.tone(BLACK));
    c.frame(all.inset(l.border - 1), p.tone(BLACK));
    // The notches that mark the resize corners.
    let notch = l.border + l.title.h;
    for (x, y, w, h) in [
        (notch, 0, 1, l.border),
        (c.w - notch - 1, 0, 1, l.border),
        (notch, c.h - l.border, 1, l.border),
        (c.w - notch - 1, c.h - l.border, 1, l.border),
        (0, notch, l.border, 1),
        (c.w - l.border, notch, l.border, 1),
        (0, c.h - notch - 1, l.border, 1),
        (c.w - l.border, c.h - notch - 1, l.border, 1),
    ] {
        c.fill(R::new(x, y, w, h), p.tone(BLACK));
    }
    let (bg, fg) = if active { (NAVY, WHITE) } else { (p.tone(WHITE), p.text) };
    c.fill(l.title, bg);
    c.fill(R::new(l.title.x, l.title.y + l.title.h, l.title.w, 1), p.tone(BLACK));
    let room = R::new(l.title.x + l.menu.w, l.title.y, l.title.w - 2 * l.menu.w, l.title.h);
    c.text(name, room, DT_CENTER | ONE_LINE, fg, true);
    c.fill(l.menu, if held.menu { p.tone(GRAY) } else { p.tone(SILVER) });
    c.fill(R::new(l.menu.x + l.menu.w - 1, l.menu.y, 1, l.menu.h), p.tone(BLACK));
    let (dw, dh) = (c.px(11), c.px(3).max(3));
    let dash = R::new(l.menu.x + (l.menu.w - dw) / 2, l.menu.y + (l.menu.h - dh) / 2, dw, dh);
    c.fill(R::new(dash.x + 1, dash.y + 1, dw, dh), p.tone(GRAY));
    c.fill(dash, p.tone(WHITE));
    c.frame(dash, p.tone(BLACK));
    button_311(c, p, l.minimize, held.close);
    c.arrow(l.minimize, c.px(3), Arrow::Down, p.ink);
}

fn window_95(c: &Canvas, p: &Palette, l: &GroupLayout, name: &str, active: bool, held: Held) {
    let all = whole(c);
    c.fill(all, p.tone(SILVER));
    c.bevel(all, p.tone(LIGHT_SILVER), p.tone(BLACK));
    c.bevel(all.inset(1), p.tone(WHITE), p.tone(GRAY));
    let (bg, fg) = if active { (NAVY, WHITE) } else { (p.tone(GRAY), SILVER) };
    c.fill(l.title, bg);
    group_glyph(c, p, centred(l.menu, c.px(14)));
    c.text(name, left_title(c, l), DT_LEFT | ONE_LINE, fg, true);
    let b = l.minimize.inset(c.px(2));
    raised(c, p, b, held.close);
    c.cross(b, c.px(3), 2, p.ink);
    let sunken = well(l).inset(-2);
    c.bevel(sunken, p.tone(GRAY), p.tone(WHITE));
    c.bevel(sunken.inset(1), p.tone(BLACK), p.tone(LIGHT_SILVER));
}

fn window_mac(c: &Canvas, p: &Palette, l: &GroupLayout, name: &str, active: bool, held: Held) {
    let all = whole(c);
    let (line, ink) = if active { (p.tone(BLACK), p.text) } else { (p.tone(GRAY), p.hint) };
    c.fill(all, p.face);
    c.frame(all, line);
    c.frame(well(l).inset(-1), line);
    if active {
        c.bevel(all.inset(1), p.tone(WHITE), p.tone(PLATINUM_DARK));
    }
    let side = l.minimize.w + c.px(4);
    let room = R::new(l.title.x + side, l.title.y, (l.title.w - 2 * side).max(0), l.title.h);
    if active {
        let (tw, _) = c.text(name, room, DT_CALCRECT | DT_SINGLELINE, ink, true);
        let tw = tw.min(room.w) + c.px(12);
        let left = l.minimize.x + l.minimize.w;
        let right = l.title.x + l.title.w - c.px(4);
        let (t0, t1) = (room.x + (room.w - tw) / 2, room.x + (room.w + tw) / 2);
        let y0 = l.title.y + (l.title.h - c.px(12)) / 2;
        for y in (0..c.px(12) - 1).step_by(2) {
            for (a, b) in [(left, t0), (t1, right)] {
                if b > a {
                    c.fill(R::new(a, y0 + y, b - a, 1), p.tone(WHITE));
                    c.fill(R::new(a + 1, y0 + y + 1, b - a, 1), p.tone(rgb(119, 119, 119)));
                }
            }
        }
        let b = centred(l.minimize, c.px(13));
        c.bevel(b, p.tone(GRAY), p.tone(WHITE));
        c.fill(b.inset(1), if held.close { p.tone(GRAY) } else { p.face });
        c.frame(b.inset(1), p.tone(BLACK));
        if !held.close {
            c.bevel(b.inset(2), p.tone(WHITE), p.tone(PLATINUM_DARK));
        }
    }
    c.text(name, room, DT_CENTER | ONE_LINE, ink, true);
}

fn window_xp(c: &Canvas, p: &Palette, l: &GroupLayout, name: &str, active: bool, held: Held) {
    let all = whole(c);
    let edge = if active { p.tone(rgb(0, 80, 220)) } else { p.tone(rgb(122, 150, 223)) };
    c.fill(all, edge);
    c.frame(all, if active { p.tone(rgb(0, 40, 160)) } else { p.tone(rgb(100, 128, 205)) });
    let bar = R::new(0, 0, c.w, l.title.y + l.title.h + 1);
    if active {
        let mid = p.tone(rgb(0, 88, 238));
        let stops = [(0, p.tone(rgb(9, 80, 210))), (10, p.tone(rgb(60, 150, 255))), (25, mid), (80, p.tone(rgb(0, 100, 250)))];
        c.gradient(bar, &[stops[0], stops[1], stops[2], stops[3], (100, p.tone(rgb(0, 60, 200)))]);
    } else {
        c.gradient(bar, &[(0, p.tone(rgb(140, 170, 230))), (12, p.tone(rgb(170, 195, 240))), (100, edge)]);
    }
    group_glyph(c, p, centred(l.menu, c.px(16)));
    let font = Font { face: "Trebuchet MS", size: 13 };
    let room = left_title(c, l);
    if active {
        let shadow = R::new(room.x + 1, room.y + 1, room.w, room.h);
        c.text_in(font, name, shadow, DT_LEFT | ONE_LINE, rgb(10, 24, 131), true);
    }
    let fg = if active { WHITE } else { rgb(216, 228, 248) };
    c.text_in(font, name, room, DT_LEFT | ONE_LINE, fg, true);
    let red = match (held.close, active) {
        (true, _) => p.tone(rgb(160, 45, 20)),
        (_, true) => p.tone(rgb(224, 82, 48)),
        _ => p.tone(rgb(200, 130, 125)),
    };
    let b = centred(l.minimize, c.px(21));
    c.round(b, c.px(6), red, WHITE);
    c.cross(b, c.px(4), c.px(2), WHITE);
}

fn window_system(c: &Canvas, p: &Palette, l: &GroupLayout, name: &str, active: bool, held: Held) {
    let all = whole(c);
    c.fill(all, p.face);
    c.frame(all, p.line);
    group_glyph(c, p, centred(l.menu, c.px(16)));
    let fg = if active { p.text } else { p.hint };
    c.text(name, left_title(c, l), DT_LEFT | ONE_LINE, fg, false);
    if held.close {
        c.fill(l.minimize, rgb(196, 43, 28));
    }
    c.cross(l.minimize, c.px(5), c.px(1), if held.close { WHITE } else { fg });
}

/// Background of the scrollbar.
pub fn track(c: &Canvas, p: &Palette, r: R) {
    match p.theme {
        Theme::Classic => {
            c.fill(r, p.tone(SILVER));
            c.fill(R::new(r.x, r.y, 1, r.h), p.tone(BLACK));
        }
        Theme::Win95 => c.fill(r, p.tone(LIGHT_SILVER)),
        Theme::MacOs9 => {
            c.fill(r, p.tone(rgb(170, 170, 170)));
            c.fill(R::new(r.x, r.y, 1, r.h), p.tone(BLACK));
        }
        Theme::Xp => c.fill(r, p.tone(rgb(243, 241, 236))),
        Theme::System => c.fill(r, p.body),
    }
}

/// Scrollbar arrow, or its thumb when `dir` is None.
pub fn scroll_part(c: &Canvas, p: &Palette, r: R, dir: Option<Arrow>, pressed: bool) {
    let mut ink = p.ink;
    match p.theme {
        Theme::Classic => button_311(c, p, r, pressed),
        Theme::Win95 => raised(c, p, r, pressed),
        Theme::MacOs9 => {
            let thumb = if dir.is_none() { p.tone(rgb(153, 153, 255)) } else { p.face };
            c.fill(r, if pressed { p.face_down } else { thumb });
            c.frame(r, p.tone(BLACK));
            let (light, shade) = if pressed { (p.tone(GRAY), p.face) } else { (p.tone(WHITE), p.tone(GRAY)) };
            c.bevel(r.inset(1), light, shade);
        }
        Theme::Xp => {
            let face = if pressed { p.tone(rgb(152, 177, 240)) } else { p.tone(rgb(200, 214, 251)) };
            c.round(r, c.px(4), face, p.tone(rgb(152, 177, 228)));
            ink = if p.tone(WHITE) == WHITE { rgb(77, 97, 133) } else { p.ink };
        }
        Theme::System => {
            if dir.is_none() {
                let w = c.px(6);
                let bar = R::new(r.x + (r.w - w) / 2, r.y, w, r.h);
                c.round(bar, w, p.shade, p.shade);
            } else if pressed {
                c.fill(r, p.face_down);
            }
            ink = p.hint;
        }
    }
    if let Some(dir) = dir {
        c.arrow(r, c.px(3), dir, ink);
    }
}
