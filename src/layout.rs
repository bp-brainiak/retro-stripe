//! Pure geometry for the strip and the group windows: rectangles, hit tests, drop positions.

use crate::model::{Side, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct R {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl R {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        R { x, y, w, h }
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn inset(&self, d: i32) -> Self {
        R::new(self.x + d, self.y + d, self.w - 2 * d, self.h - 2 * d)
    }
}

/// Scales a 96-dpi length.
pub fn px(v: i32, dpi: u32) -> i32 {
    (v * dpi as i32 + 48) / 96
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripHit {
    Close,
    ScrollLeft,
    ScrollRight,
    Tab,
    Tile(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct StripParams {
    pub dpi: u32,
    pub small: bool,
    pub side: Side,
    pub collapsed: bool,
    pub count: usize,
    pub visible: Option<usize>,
    pub scroll: usize,
    pub max_width: i32,
}

#[derive(Clone, Debug)]
pub struct Strip {
    pub w: i32,
    pub h: i32,
    pub icon: i32,
    pub close: R,
    pub left: R,
    pub right: R,
    pub tab: R,
    /// The whole tile area, also present when there are no tiles.
    pub well: R,
    /// Visible tiles; the first is entry number `scroll`.
    pub tiles: Vec<R>,
    pub scroll: usize,
    pub max_scroll: usize,
    pitch: i32,
    chrome: i32,
}

impl Strip {
    pub fn new(p: StripParams) -> Self {
        let s = |v| px(v, p.dpi);
        let icon = s(if p.small { 16 } else { 32 });
        let h = icon + s(10);
        let (pitch, tab_w, small_w) = (icon + s(14), s(16), s(13));
        let chrome = tab_w + 3 * small_w;
        let fit = ((p.max_width - chrome) / pitch).max(1) as usize;
        let shown = p.visible.unwrap_or(p.count).max(1).min(p.count).min(fit);
        let max_scroll = p.count - shown;
        let scroll = p.scroll.min(max_scroll);
        let mut out = Strip {
            w: tab_w,
            h,
            icon,
            close: R::default(),
            left: R::default(),
            right: R::default(),
            tab: R::new(0, 0, tab_w, h),
            well: R::default(),
            tiles: vec![],
            scroll,
            max_scroll,
            pitch,
            chrome,
        };
        if p.collapsed {
            return out;
        }
        let mut x = 0;
        let mut take = |w| {
            x += w;
            R::new(x - w, 0, w, h)
        };
        // The tab is always at the free end and the close box against the screen edge.
        let first = take(if p.side == Side::Left { small_w } else { tab_w });
        out.left = take(small_w);
        out.well = take(pitch * shown.max(1) as i32);
        out.right = take(small_w);
        let last = take(if p.side == Side::Left { tab_w } else { small_w });
        (out.close, out.tab) = if p.side == Side::Left { (first, last) } else { (last, first) };
        out.w = x;
        out.tiles =
            (0..shown as i32).map(|i| R::new(out.well.x + i * pitch, 0, pitch, h)).collect();
        out
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<StripHit> {
        if let Some(i) = self.tiles.iter().position(|r| r.contains(x, y)) {
            return Some(StripHit::Tile(self.scroll + i));
        }
        [
            (self.tab, StripHit::Tab),
            (self.close, StripHit::Close),
            (self.left, StripHit::ScrollLeft),
            (self.right, StripHit::ScrollRight),
        ]
        .into_iter()
        .find_map(|(r, hit)| r.contains(x, y).then_some(hit))
    }

    pub fn tile(&self, index: usize) -> Option<R> {
        self.tiles.get(index.checked_sub(self.scroll)?).copied()
    }

    /// Entry index that something dropped at `x` should be inserted before.
    pub fn insert_at(&self, x: i32) -> usize {
        self.scroll + self.tiles.iter().filter(|r| x >= r.x + r.w / 2).count()
    }

    /// Whether `x` is over the middle of tile `index`, meaning "into it" rather than "beside it".
    pub fn over_middle(&self, index: usize, x: i32) -> bool {
        self.tile(index).is_some_and(|r| x >= r.x + r.w / 4 && x < r.x + r.w * 3 / 4)
    }

    /// Tile count for a strip whose tab was dragged to make it `width` long.
    pub fn tiles_for_width(&self, width: i32) -> usize {
        ((width - self.chrome + self.pitch / 2) / self.pitch).max(1) as usize
    }
}

/// Measures of a theme's window frame, in 96-dpi pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chrome {
    pub border: i32,
    pub title: i32,
    /// Edge drawn around the contents. In physical pixels, like all lines.
    pub pad: i32,
    /// Mac windows close at the left and have no menu button.
    pub close_left: bool,
}

impl Chrome {
    pub const fn of(theme: Theme) -> Self {
        let (border, title, pad) = match theme {
            Theme::Classic => (4, 20, 0),
            Theme::Win95 => (4, 20, 2),
            Theme::MacOs9 => (5, 20, 1),
            Theme::Xp => (4, 26, 0),
            Theme::System => (4, 28, 0),
        };
        Chrome { border, title, pad, close_left: matches!(theme, Theme::MacOs9) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupHit {
    Menu,
    /// Closes the window. Only Program Manager's look calls it minimizing.
    Minimize,
    Item(usize),
    Body,
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    Thumb,
}

#[derive(Clone, Copy, Debug)]
pub struct Scrollbar {
    pub up: R,
    pub down: R,
    pub track: R,
    pub thumb: R,
}

#[derive(Clone, Debug)]
pub struct GroupLayout {
    pub border: i32,
    pub title: R,
    pub menu: R,
    pub minimize: R,
    pub body: R,
    pub bar: Option<Scrollbar>,
    pub cols: usize,
    pub cell: (i32, i32),
    pub scroll: i32,
    pub max_scroll: i32,
    count: usize,
}

impl GroupLayout {
    pub fn new(w: i32, h: i32, dpi: u32, chrome: Chrome, count: usize, scroll: i32) -> Self {
        let s = |v| px(v, dpi);
        let (border, title_h, bar_w) = (s(chrome.border), s(chrome.title), s(17));
        let cell = (s(88), s(74));
        let title = R::new(border, border, w - 2 * border, title_h);
        let (side, top) = (border + chrome.pad, border + title_h + 1 + chrome.pad);
        let mut body = R::new(side, top, w - 2 * side, (h - top - side).max(0));
        let cols_in = |w: i32| (w / cell.0).max(1) as usize;
        let content = |cols: usize| count.div_ceil(cols) as i32 * cell.1;
        let mut cols = cols_in(body.w);
        let has_bar = content(cols) > body.h;
        if has_bar {
            body.w -= bar_w;
            cols = cols_in(body.w);
        }
        let max_scroll = (content(cols) - body.h).max(0);
        let scroll = scroll.clamp(0, max_scroll);
        let bar = has_bar.then(|| {
            let x = body.x + body.w;
            let track = R::new(x, top + bar_w, bar_w, (body.h - 2 * bar_w).max(0));
            let travel = (track.h - bar_w).max(0);
            let y = if max_scroll > 0 {
                (travel as i64 * scroll as i64 / max_scroll as i64) as i32
            } else {
                0
            };
            Scrollbar {
                up: R::new(x, top, bar_w, bar_w),
                down: R::new(x, top + body.h - bar_w, bar_w, bar_w),
                track,
                thumb: R::new(x, track.y + y, bar_w, bar_w.min(track.h)),
            }
        });
        let left = R::new(title.x, title.y, title_h, title_h);
        let right = R::new(title.x + title.w - title_h, title.y, title_h, title_h);
        let (menu, minimize) =
            if chrome.close_left { (R::default(), left) } else { (left, right) };
        GroupLayout {
            border,
            title,
            menu,
            minimize,
            body,
            bar,
            cols,
            cell,
            scroll,
            max_scroll,
            count,
        }
    }

    pub fn item(&self, i: usize) -> R {
        let (c, r) = ((i % self.cols) as i32, (i / self.cols) as i32);
        R::new(
            self.body.x + c * self.cell.0,
            self.body.y + r * self.cell.1 - self.scroll,
            self.cell.0,
            self.cell.1,
        )
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<GroupHit> {
        use GroupHit::*;
        if self.menu.contains(x, y) {
            return Some(Menu);
        }
        if self.minimize.contains(x, y) {
            return Some(Minimize);
        }
        if self.body.contains(x, y) {
            let i = (0..self.count).find(|&i| self.item(i).contains(x, y));
            return Some(i.map_or(Body, Item));
        }
        let b = self.bar?;
        if b.up.contains(x, y) {
            Some(LineUp)
        } else if b.down.contains(x, y) {
            Some(LineDown)
        } else if b.thumb.contains(x, y) {
            Some(Thumb)
        } else if b.track.contains(x, y) {
            Some(if y < b.thumb.y { PageUp } else { PageDown })
        } else {
            None
        }
    }

    pub fn insert_at(&self, x: i32, y: i32) -> usize {
        let row = ((y - self.body.y + self.scroll) / self.cell.1).max(0) as usize;
        let col = (x - self.body.x + self.cell.0 / 2) / self.cell.0;
        (row * self.cols + (col.max(0) as usize).min(self.cols)).min(self.count)
    }

    /// Scroll offset that puts the thumb's top at `y`.
    pub fn scroll_for_thumb(&self, y: i32) -> i32 {
        let Some(b) = self.bar else { return 0 };
        let travel = b.track.h - b.thumb.h;
        if travel <= 0 {
            return 0;
        }
        let pos = (y - b.track.y).clamp(0, travel);
        (pos as i64 * self.max_scroll as i64 / travel as i64) as i32
    }

    /// Scroll offset that brings item `i` fully into view.
    pub fn scroll_to_show(&self, i: usize) -> i32 {
        let r = self.item(i);
        if r.y < self.body.y {
            self.scroll + r.y - self.body.y
        } else {
            self.scroll + (r.y + r.h - self.body.y - self.body.h).max(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> StripParams {
        StripParams {
            dpi: 96,
            small: false,
            side: Side::Left,
            collapsed: false,
            count: 5,
            visible: None,
            scroll: 0,
            max_width: 1920,
        }
    }

    #[test]
    fn tab_is_at_the_free_end_on_both_sides() {
        let l = Strip::new(params());
        assert_eq!((l.close.x, l.tab.x + l.tab.w), (0, l.w));
        let r = Strip::new(StripParams { side: Side::Right, ..params() });
        assert_eq!((r.tab.x, r.close.x + r.close.w), (0, r.w));
        assert_eq!(l.w, r.w);
    }

    #[test]
    fn collapsed_is_only_the_tab() {
        let s = Strip::new(StripParams { collapsed: true, ..params() });
        assert_eq!(s.w, s.tab.w);
        assert_eq!(s.hit(1, 1), Some(StripHit::Tab));
        assert!(s.tiles.is_empty());
    }

    #[test]
    fn shortened_strip_scrolls_and_clamps() {
        let s = Strip::new(StripParams { visible: Some(2), scroll: 99, ..params() });
        assert_eq!((s.tiles.len(), s.scroll, s.max_scroll), (2, 3, 3));
        assert_eq!(s.hit(s.well.x, 5), Some(StripHit::Tile(3)));
        assert_eq!(s.insert_at(s.well.x), 3);
        assert_eq!(s.insert_at(s.w), 5);
    }

    #[test]
    fn never_wider_than_the_monitor_and_width_round_trips() {
        let s = Strip::new(StripParams { count: 200, max_width: 800, ..params() });
        assert!(s.w <= 800);
        assert_eq!(s.tiles_for_width(s.w), s.tiles.len());
        assert_eq!(s.tiles_for_width(0), 1);
    }

    #[test]
    fn empty_strip_still_has_a_drop_area() {
        let s = Strip::new(StripParams { count: 0, ..params() });
        assert!(s.tiles.is_empty() && s.well.w > 0);
        assert_eq!(s.insert_at(s.well.x + 5), 0);
    }

    #[test]
    fn group_grid_hits_and_drops() {
        let g = GroupLayout::new(300, 300, 96, Chrome::of(Theme::Classic), 5, 0);
        assert_eq!(g.cols, 3);
        assert!(g.bar.is_none());
        let r = g.item(4);
        assert_eq!(g.hit(r.x + 5, r.y + 5), Some(GroupHit::Item(4)));
        assert_eq!(g.insert_at(r.x + 5, r.y + 5), 4);
        assert_eq!(g.insert_at(r.x + r.w - 5, r.y + 5), 5);
        assert_eq!(g.hit(g.body.x + 5, g.body.y + g.body.h - 1), Some(GroupHit::Body));
    }

    #[test]
    fn group_scrollbar_reaches_both_ends() {
        let g = GroupLayout::new(200, 200, 96, Chrome::of(Theme::Classic), 20, 0);
        let b = g.bar.unwrap();
        assert_eq!(g.scroll_for_thumb(b.track.y), 0);
        assert_eq!(g.scroll_for_thumb(9999), g.max_scroll);
        let end = GroupLayout::new(200, 200, 96, Chrome::of(Theme::Classic), 20, 99999);
        let b = end.bar.unwrap();
        assert_eq!(b.thumb.y + b.thumb.h, b.track.y + b.track.h);
        let last = end.item(19);
        assert!(last.y + last.h <= end.body.y + end.body.h);
        assert_eq!(g.scroll_to_show(19), g.max_scroll);
    }

    #[test]
    fn tiny_group_window_does_not_panic() {
        for theme in Theme::ALL {
            for n in 0..60 {
                GroupLayout::new(n, n, 96, Chrome::of(theme), 7, 10).hit(1, 1);
            }
        }
    }

    #[test]
    fn every_theme_can_close_and_mac_does_it_at_the_left() {
        for theme in Theme::ALL {
            let g = GroupLayout::new(300, 300, 96, Chrome::of(theme), 5, 0);
            let m = g.minimize;
            assert_eq!(g.hit(m.x + 1, m.y + 1), Some(GroupHit::Minimize));
            assert_eq!(m.x == g.title.x, theme == Theme::MacOs9);
            assert!(g.body.y > g.title.y + g.title.h);
        }
    }
}
