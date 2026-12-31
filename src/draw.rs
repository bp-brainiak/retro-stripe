//! Double-buffered GDI painting with the few primitives the themes need.

use crate::layout::{R, px};
use crate::win::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{DI_NORMAL, DrawIconEx, GetClientRect, HICON};

pub const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
pub const BLACK: u32 = 0;
pub const WHITE: u32 = rgb(255, 255, 255);
pub const PLATINUM: u32 = rgb(204, 204, 204);
pub const PLATINUM_DARK: u32 = rgb(153, 153, 153);
pub const GRAY: u32 = rgb(128, 128, 128);
pub const SILVER: u32 = rgb(192, 192, 192);
pub const NAVY: u32 = rgb(0, 0, 128);

#[derive(Clone, Copy)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

/// A typeface and its height at 96 dpi.
#[derive(Clone, Copy, Debug)]
pub struct Font {
    pub face: &'static str,
    pub size: i32,
}

pub struct Canvas {
    hwnd: HWND,
    ps: PAINTSTRUCT,
    dc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    pub w: i32,
    pub h: i32,
    pub dpi: u32,
    font: Font,
}

impl Canvas {
    /// Starts WM_PAINT handling; dropping the canvas shows the result.
    pub fn begin(hwnd: HWND, dpi: u32, font: Font) -> Self {
        unsafe {
            let mut ps = std::mem::zeroed();
            let screen = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, rc.right.max(1), rc.bottom.max(1));
            let old_bmp = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as _);
            Canvas { hwnd, ps, dc, bmp, old_bmp, w: rc.right, h: rc.bottom, dpi, font }
        }
    }

    pub fn px(&self, v: i32) -> i32 {
        px(v, self.dpi)
    }

    pub fn fill(&self, r: R, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(color);
            FillRect(self.dc, &to_rect(r), brush);
            DeleteObject(brush);
        }
    }

    pub fn frame(&self, r: R, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(color);
            FrameRect(self.dc, &to_rect(r), brush);
            DeleteObject(brush);
        }
    }

    /// One-pixel light and shade just inside `r`.
    pub fn bevel(&self, r: R, light: u32, shade: u32) {
        self.fill(R::new(r.x, r.y + r.h - 1, r.w, 1), shade);
        self.fill(R::new(r.x + r.w - 1, r.y, 1, r.h), shade);
        self.fill(R::new(r.x, r.y, r.w - 1, 1), light);
        self.fill(R::new(r.x, r.y, 1, r.h - 1), light);
    }

    /// Vertical gradient through `stops`: percentages of the height, ascending, and colours.
    pub fn gradient(&self, r: R, stops: &[(i32, u32)]) {
        for y in 0..r.h {
            let at = y * 100 / (r.h - 1).max(1);
            let next = stops.iter().position(|s| s.0 >= at).unwrap_or(stops.len() - 1);
            let ((p0, c0), (p1, c1)) = (stops[next.saturating_sub(1)], stops[next]);
            let mix = |shift: u32| {
                let (a, b) = ((c0 >> shift & 255) as i32, (c1 >> shift & 255) as i32);
                (a + (b - a) * (at - p0) / (p1 - p0).max(1)) as u32
            };
            self.fill(R::new(r.x, r.y + y, r.w, 1), rgb(mix(0), mix(8), mix(16)));
        }
    }

    /// Filled rectangle with corners of diameter `d`.
    pub fn round(&self, r: R, d: i32, fill: u32, line: u32) {
        unsafe {
            let (brush, pen) = (CreateSolidBrush(fill), CreatePen(PS_SOLID, 1, line));
            let old = (SelectObject(self.dc, brush), SelectObject(self.dc, pen));
            RoundRect(self.dc, r.x, r.y, r.x + r.w, r.y + r.h, d, d);
            SelectObject(self.dc, old.0);
            SelectObject(self.dc, old.1);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }

    /// An X centred in `r`, reaching `half` pixels each way.
    pub fn cross(&self, r: R, half: i32, thick: i32, color: u32) {
        let (cx, cy) = (r.x + (r.w - thick) / 2, r.y + r.h / 2);
        for i in -half..=half {
            self.fill(R::new(cx + i, cy + i, thick, 1), color);
            self.fill(R::new(cx - i, cy + i, thick, 1), color);
        }
    }

    /// Triangle of the given half-base centred in `r`.
    pub fn arrow(&self, r: R, half: i32, dir: Arrow, color: u32) {
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        for i in 0..=half {
            let span = 2 * i + 1;
            let near = i - half / 2;
            let line = match dir {
                Arrow::Left => R::new(cx + near, cy - i, 1, span),
                Arrow::Right => R::new(cx - near, cy - i, 1, span),
                Arrow::Up => R::new(cx - i, cy + near, span, 1),
                Arrow::Down => R::new(cx - i, cy - near, span, 1),
            };
            self.fill(line, color);
        }
    }

    pub fn icon(&self, icon: HICON, x: i32, y: i32, size: i32) {
        unsafe { DrawIconEx(self.dc, x, y, icon, size, size, 0, null_mut(), DI_NORMAL) };
    }

    /// Draws text in the theme's font; returns the size it took. `flags` are DT_*.
    pub fn text(&self, s: &str, r: R, flags: u32, color: u32, bold: bool) -> (i32, i32) {
        self.text_in(self.font, s, r, flags, color, bold)
    }

    pub fn text_in(
        &self, font: Font, s: &str, r: R, flags: u32, color: u32, bold: bool,
    ) -> (i32, i32) {
        unsafe {
            let face = wide(font.face);
            let weight = if bold { FW_BOLD } else { FW_NORMAL };
            let font = CreateFontW(
                -self.px(font.size), 0, 0, 0, weight as _, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0,
                CLEARTYPE_QUALITY as _, 0, face.as_ptr(),
            );
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, color);
            let mut rc = to_rect(r);
            DrawTextW(self.dc, wide(s).as_ptr(), -1, &mut rc, flags | DT_NOPREFIX);
            SelectObject(self.dc, old);
            DeleteObject(font);
            (rc.right - rc.left, rc.bottom - rc.top)
        }
    }

    pub fn clip(&self, r: R) {
        unsafe { IntersectClipRect(self.dc, r.x, r.y, r.x + r.w, r.y + r.h) };
    }

    pub fn unclip(&self) {
        unsafe { SelectClipRgn(self.dc, null_mut()) };
    }

    /// Outlines a region without taking ownership of it.
    pub fn outline(&self, rgn: HRGN, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(color);
            FrameRgn(self.dc, rgn, brush, 1, 1);
            DeleteObject(brush);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            self.unclip();
            BitBlt(self.ps.hdc, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY);
            SelectObject(self.dc, self.old_bmp);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
            EndPaint(self.hwnd, &self.ps);
        }
    }
}

pub fn to_rect(r: R) -> RECT {
    RECT { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h }
}

pub fn invalidate(hwnd: HWND) {
    unsafe { InvalidateRect(hwnd, null(), 0) };
}
