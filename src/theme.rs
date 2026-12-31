//! Colours and fonts of each visual theme. The shapes are in `skin`, the measures in `layout`.

use crate::draw::{BLACK, Font, GRAY, NAVY, PLATINUM, PLATINUM_DARK, SILVER, WHITE, rgb};
use crate::model::Theme;
use crate::win;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub theme: Theme,
    dark: bool,
    /// Surface of the strip and of window frames, and the same when pressed.
    pub face: u32,
    pub face_down: u32,
    pub light: u32,
    pub shade: u32,
    pub line: u32,
    /// Symbols drawn on `face`, enabled and disabled.
    pub ink: u32,
    pub ink_off: u32,
    /// Where a dragged item would land on the strip.
    pub marker: u32,
    /// Selected item, and the drop marker inside windows.
    pub accent: u32,
    pub on_accent: u32,
    pub body: u32,
    pub text: u32,
    pub hint: u32,
    /// Outline and title band of the group symbol.
    pub glyph_line: u32,
    pub glyph_band: u32,
    pub font: Font,
}

impl Palette {
    pub fn of(theme: Theme, dark: bool) -> Self {
        let p = Self::light(theme, dark);
        if dark && theme != Theme::System { p.darkened() } else { p }
    }

    /// The theme's own colours; only the system theme uses `dark` here.
    fn light(theme: Theme, dark: bool) -> Self {
        let classic = Palette {
            theme,
            dark: false,
            face: PLATINUM,
            face_down: PLATINUM_DARK,
            light: WHITE,
            shade: GRAY,
            line: BLACK,
            ink: BLACK,
            ink_off: PLATINUM_DARK,
            marker: NAVY,
            accent: NAVY,
            on_accent: WHITE,
            body: WHITE,
            text: BLACK,
            hint: GRAY,
            glyph_line: BLACK,
            glyph_band: NAVY,
            font: Font { face: "Microsoft Sans Serif", size: 11 },
        };
        match theme {
            Theme::Classic => classic,
            Theme::Win95 => Palette { face: SILVER, face_down: SILVER, ink_off: GRAY, ..classic },
            Theme::MacOs9 => Palette {
                accent: rgb(51, 51, 153),
                glyph_band: PLATINUM_DARK,
                font: Font { face: "Verdana", size: 11 },
                ..classic
            },
            Theme::Xp => Palette {
                face: rgb(36, 94, 219),
                face_down: rgb(24, 68, 168),
                light: rgb(90, 146, 240),
                shade: rgb(22, 62, 160),
                line: rgb(16, 48, 130),
                ink: WHITE,
                ink_off: rgb(110, 152, 232),
                marker: rgb(255, 190, 60),
                accent: rgb(49, 106, 197),
                glyph_line: rgb(0, 60, 165),
                glyph_band: rgb(0, 85, 229),
                font: Font { face: "Tahoma", size: 11 },
                ..classic
            },
            Theme::System => {
                let (light, accent) = win::system_colors();
                system(light && !dark, accent)
            }
        }
    }

    fn darkened(self) -> Self {
        let p = Palette { dark: true, ..self };
        // Navy would vanish on a dark background.
        let lift = |c| if c == NAVY { rgb(58, 84, 190) } else { c };
        Palette {
            face: p.tone(p.face),
            face_down: p.tone(p.face_down),
            light: p.tone(p.light),
            shade: p.tone(p.shade),
            line: p.tone(p.line),
            ink: rgb(230, 230, 230),
            ink_off: rgb(118, 118, 118),
            marker: if p.marker == NAVY { rgb(120, 160, 255) } else { p.marker },
            accent: lift(p.accent),
            body: rgb(30, 30, 30),
            text: rgb(230, 230, 230),
            hint: rgb(150, 150, 150),
            glyph_line: rgb(150, 150, 150),
            glyph_band: lift(p.glyph_band),
            ..p
        }
    }

    /// A surface or edge colour as this palette shows it: unchanged, or darker in dark mode.
    /// Not for text or symbols, which get lighter instead.
    pub fn tone(&self, color: u32) -> u32 {
        if !self.dark {
            return color;
        }
        let (r, g, b) = (color & 255, color >> 8 & 255, color >> 16 & 255);
        // Greys go further down than colours, which would lose their hue.
        let grey = r.max(g).max(b) - r.min(g).min(b) < 16;
        let percent = if grey { 40 } else { 55 };
        rgb(r * percent / 100, g * percent / 100, b * percent / 100)
    }
}

fn system(light: bool, accent: u32) -> Palette {
    let g = |v| rgb(v, v, v);
    // Dark mode gets the second value of each pair.
    let c = |l, d| g(if light { l } else { d });
    Palette {
        theme: Theme::System,
        dark: !light,
        face: c(243, 32),
        face_down: c(214, 62),
        light: c(243, 32),
        shade: c(190, 90),
        line: c(200, 70),
        ink: c(26, 255),
        ink_off: c(170, 100),
        marker: accent,
        accent,
        on_accent: readable_on(accent),
        body: c(255, 43),
        text: c(26, 255),
        hint: c(110, 160),
        glyph_line: c(110, 160),
        glyph_band: accent,
        font: Font { face: "Segoe UI", size: 12 },
    }
}

/// Black or white, whichever stands out more on `color`.
fn readable_on(color: u32) -> u32 {
    let (r, g, b) = (color & 255, color >> 8 & 255, color >> 16 & 255);
    if r * 299 + g * 587 + b * 114 > 150_000 { BLACK } else { WHITE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_on_accent_is_readable() {
        assert_eq!(readable_on(rgb(255, 185, 0)), BLACK);
        assert_eq!(readable_on(rgb(0, 95, 184)), WHITE);
    }

    #[test]
    fn dark_mode_is_dark_in_every_theme() {
        let sum = |c: u32| (c & 255) + (c >> 8 & 255) + (c >> 16 & 255);
        for theme in Theme::ALL {
            let p = Palette::of(theme, true);
            for (back, front) in [(p.face, p.ink), (p.body, p.text)] {
                assert!(sum(front) > sum(back) + 300, "{theme:?}");
            }
            assert!(sum(p.body) < 200);
        }
    }

    #[test]
    fn light_mode_keeps_the_original_colours() {
        let p = Palette::of(Theme::Classic, false);
        assert_eq!((p.face, p.body, p.text, p.tone(SILVER)), (PLATINUM, WHITE, BLACK, SILVER));
    }

    #[test]
    fn system_follows_light_and_dark() {
        let (l, d) = (system(true, NAVY), system(false, NAVY));
        assert!(l.body > l.text && d.body < d.text);
    }
}
