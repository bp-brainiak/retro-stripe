//! Language of the interface: Spanish or English, each text written with both versions together.
//!
//! The language in use is a global apart from the app state, so any code can ask for a text, also
//! inside `app::with` and before the configuration is loaded.

use crate::model::Language;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

static SPANISH: AtomicBool = AtomicBool::new(false);

pub fn spanish() -> bool {
    SPANISH.load(Relaxed)
}

/// Picks the text for the language in use.
pub fn tr(es: &'static str, en: &'static str) -> &'static str {
    if spanish() { es } else { en }
}

/// `format!` with a Spanish and an English pattern. Values are captured by name.
macro_rules! tf {
    ($es:literal, $en:literal) => {
        if $crate::lang::spanish() { format!($es) } else { format!($en) }
    };
}

/// Puts a language setting into use.
pub fn apply(choice: Language) {
    let system = unsafe { GetUserDefaultUILanguage() };
    SPANISH.store(is_spanish(choice, system), Relaxed);
}

/// `system` is a Windows LANGID. Its low ten bits are the language; the rest is the country.
fn is_spanish(choice: Language, system: u16) -> bool {
    match choice {
        Language::Auto => system & 0x3ff == 0x0a,
        Language::Spanish => true,
        Language::English => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spanish_variant_is_spanish_and_the_rest_english() {
        // Spain (traditional and modern), Mexico, Argentina, Chile, Colombia, Peru, US, Latin America.
        for id in [0x040a, 0x0c0a, 0x080a, 0x2c0a, 0x340a, 0x240a, 0x280a, 0x540a, 0x580a] {
            assert!(is_spanish(Language::Auto, id), "{id:#x}");
        }
        // English, Portuguese (Brazil), French, German, Italian, Catalan, Galician, Japanese.
        for id in [0x0409, 0x0809, 0x0416, 0x040c, 0x0407, 0x0410, 0x0403, 0x0456, 0x0411] {
            assert!(!is_spanish(Language::Auto, id), "{id:#x}");
        }
    }

    #[test]
    fn the_setting_overrides_the_system() {
        assert!(is_spanish(Language::Spanish, 0x0409));
        assert!(!is_spanish(Language::English, 0x340a));
    }
}
