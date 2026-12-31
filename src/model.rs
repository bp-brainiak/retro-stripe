//! Persistent data and the operations on it. No Win32 here, so all of it is unit-testable.

use crate::lang::tr;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Spanish if Windows is in any kind of Spanish, else English.
    #[default]
    Auto,
    Spanish,
    English,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::Auto, Language::Spanish, Language::English];

    /// The languages go by their own names, so anyone can find theirs.
    pub fn label(self) -> &'static str {
        match self {
            Language::Auto => tr("Automático (idioma de Windows)", "Automatic (Windows language)"),
            Language::Spanish => "Español",
            Language::English => "English",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Control Strip bar with Windows 3.11 windows.
    #[default]
    Classic,
    Win95,
    MacOs9,
    Xp,
    /// Flat, with the colours the user chose in Windows.
    System,
}

impl Theme {
    pub const ALL: [Theme; 5] =
        [Theme::Classic, Theme::Win95, Theme::MacOs9, Theme::Xp, Theme::System];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Classic => tr("&Clásico (Windows 3.11)", "&Classic (Windows 3.11)"),
            Theme::Win95 => "Windows &95",
            Theme::MacOs9 => "&Mac OS 9",
            Theme::Xp => "Windows &XP",
            Theme::System => tr("&Sistema (Windows actual)", "&System (current Windows)"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconRef {
    pub path: String,
    #[serde(default)]
    pub index: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Program {
    pub name: String,
    /// Anything ShellExecute accepts: exe, document, folder, URL, .lnk, `shell:` name.
    pub target: String,
    pub args: String,
    pub dir: String,
    /// Overrides the icon the shell gives `target`.
    pub icon: Option<IconRef>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    /// Runtime identity (indices shift when the strip is reordered). Assigned on load.
    #[serde(skip)]
    pub id: u64,
    pub name: String,
    pub icon: Option<IconRef>,
    pub open: bool,
    /// Window rectangle: x, y, width, height in physical pixels.
    pub window: Option<[i32; 4]>,
    pub items: Vec<Program>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Entry {
    Program(Program),
    Group(Group),
}

impl Entry {
    pub fn name(&self) -> &str {
        match self {
            Entry::Program(p) => &p.name,
            Entry::Group(g) => &g.name,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Strip,
    Group(u64),
}

/// Where an item lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loc {
    pub container: Container,
    pub index: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub side: Side,
    /// A screen point on the strip's monitor; its y is the strip's top. None: bottom of primary.
    pub anchor: Option<[i32; 2]>,
    pub collapsed: bool,
    /// Number of tiles shown; None shows all.
    pub visible: Option<usize>,
    pub small_icons: bool,
    pub theme: Theme,
    /// Dark version of the theme. `Theme::System` is also dark when Windows is.
    pub dark: bool,
    pub language: Language,
    pub entries: Vec<Entry>,
    #[serde(skip)]
    next_id: u64,
}

fn program(name: &str, target: &str) -> Program {
    Program { name: name.into(), target: target.into(), ..Default::default() }
}

impl Config {
    /// What a first run shows: the two groups Program Manager shipped with.
    pub fn starter() -> Self {
        let group = |name: &str, items| {
            Entry::Group(Group { name: name.into(), items, ..Default::default() })
        };
        let mut c = Config {
            entries: vec![
                group(
                    tr("Principal", "Main"),
                    vec![
                        program(tr("Explorador de archivos", "File Explorer"), "explorer.exe"),
                        program(tr("Panel de control", "Control Panel"), "control.exe"),
                        program(tr("Símbolo del sistema", "Command Prompt"), "cmd.exe"),
                        program(tr("Administrador de tareas", "Task Manager"), "taskmgr.exe"),
                    ],
                ),
                group(
                    tr("Accesorios", "Accessories"),
                    vec![
                        program(tr("Bloc de notas", "Notepad"), "notepad.exe"),
                        program(tr("Calculadora", "Calculator"), "calc.exe"),
                    ],
                ),
            ],
            ..Default::default()
        };
        c.assign_ids();
        c
    }

    fn assign_ids(&mut self) {
        for e in &mut self.entries {
            if let Entry::Group(g) = e {
                self.next_id += 1;
                g.id = self.next_id;
            }
        }
    }

    pub fn parse(json: &str) -> serde_json::Result<Self> {
        let mut c: Config = serde_json::from_str(json)?;
        c.assign_ids();
        Ok(c)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("config is always serializable")
    }

    pub fn group(&self, id: u64) -> Option<&Group> {
        self.entries.iter().find_map(|e| match e {
            Entry::Group(g) if g.id == id => Some(g),
            _ => None,
        })
    }

    pub fn group_mut(&mut self, id: u64) -> Option<&mut Group> {
        self.entries.iter_mut().find_map(|e| match e {
            Entry::Group(g) if g.id == id => Some(g),
            _ => None,
        })
    }

    pub fn len(&self, c: Container) -> usize {
        match c {
            Container::Strip => self.entries.len(),
            Container::Group(id) => self.group(id).map_or(0, |g| g.items.len()),
        }
    }

    pub fn get(&self, loc: Loc) -> Option<Entry> {
        match loc.container {
            Container::Strip => self.entries.get(loc.index).cloned(),
            Container::Group(id) => self.group(id)?.items.get(loc.index).cloned().map(Entry::Program),
        }
    }

    /// Inserts at `at` (clamped). Returns false, dropping nothing in, for a group inside a group.
    pub fn insert(&mut self, c: Container, at: usize, mut entry: Entry) -> bool {
        let at = at.min(self.len(c));
        match c {
            Container::Strip => {
                if let Entry::Group(g) = &mut entry
                    && g.id == 0
                {
                    self.next_id += 1;
                    g.id = self.next_id;
                }
                // A strip that shows everything keeps doing so; a shortened one keeps its length.
                self.entries.insert(at, entry);
                true
            }
            Container::Group(id) => match (self.group_mut(id), entry) {
                (Some(g), Entry::Program(p)) => {
                    g.items.insert(at, p);
                    true
                }
                _ => false,
            },
        }
    }

    pub fn remove(&mut self, loc: Loc) -> Option<Entry> {
        self.get(loc)?;
        match loc.container {
            Container::Strip => Some(self.entries.remove(loc.index)),
            Container::Group(id) => {
                Some(Entry::Program(self.group_mut(id)?.items.remove(loc.index)))
            }
        }
    }

    /// Moves an item so it lands before what is now at `at` in `to`. Returns whether it changed.
    pub fn relocate(&mut self, from: Loc, to: Container, mut at: usize) -> bool {
        let Some(entry) = self.get(from) else { return false };
        if let Container::Group(id) = to
            && (matches!(entry, Entry::Group(_)) || self.group(id).is_none())
        {
            return false;
        }
        if from.container == to {
            if at > from.index {
                at -= 1;
            }
            if at == from.index {
                return false;
            }
        }
        self.remove(from);
        self.insert(to, at, entry)
    }
}

/// Name for a dropped file, as Program Manager did it: the file name without extension.
pub fn name_from_path(path: &str) -> String {
    let p = Path::new(path);
    let name = if p.is_dir() { p.file_name() } else { p.file_stem() };
    name.map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Writes through a temporary file so a crash cannot leave half a config.
pub fn save(path: &Path, json: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prog(n: &str) -> Entry {
        Entry::Program(program(n, n))
    }
    fn strip(index: usize) -> Loc {
        Loc { container: Container::Strip, index }
    }
    fn names(c: &Config) -> Vec<&str> {
        c.entries.iter().map(Entry::name).collect()
    }
    /// Strip: a, b, c, G[x, y]
    fn sample() -> (Config, u64) {
        let mut c = Config::default();
        for n in ["a", "b", "c"] {
            c.insert(Container::Strip, 99, prog(n));
        }
        let g = Group {
            name: "G".into(),
            items: vec![program("x", "x"), program("y", "y")],
            ..Default::default()
        };
        c.insert(Container::Strip, 99, Entry::Group(g));
        let Entry::Group(g) = &c.entries[3] else { panic!() };
        let id = g.id;
        (c, id)
    }

    #[test]
    fn reorder_within_strip() {
        let (mut c, _) = sample();
        assert!(c.relocate(strip(0), Container::Strip, 3));
        assert_eq!(names(&c), ["b", "c", "a", "G"]);
        assert!(c.relocate(strip(2), Container::Strip, 0));
        assert_eq!(names(&c), ["a", "b", "c", "G"]);
        // Both gaps next to an item leave it where it is.
        assert!(!c.relocate(strip(1), Container::Strip, 1));
        assert!(!c.relocate(strip(1), Container::Strip, 2));
    }

    #[test]
    fn move_in_and_out_of_group() {
        let (mut c, id) = sample();
        assert!(c.relocate(strip(0), Container::Group(id), 1));
        assert_eq!(names(&c), ["b", "c", "G"]);
        let items: Vec<_> = c.group(id).unwrap().items.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(items, ["x", "a", "y"]);
        assert!(c.relocate(Loc { container: Container::Group(id), index: 0 }, Container::Strip, 0));
        assert_eq!(names(&c), ["x", "b", "c", "G"]);
    }

    #[test]
    fn groups_do_not_nest_or_vanish() {
        let (mut c, id) = sample();
        let before = c.clone();
        assert!(!c.relocate(strip(3), Container::Group(id), 0));
        assert!(!c.relocate(strip(0), Container::Group(999), 0));
        assert_eq!(c, before);
    }

    #[test]
    fn json_round_trip_and_defaults() {
        let (c, _) = sample();
        let back = Config::parse(&c.to_json()).unwrap();
        assert_eq!(back.to_json(), c.to_json());
        assert!(matches!(&back.entries[3], Entry::Group(g) if g.id != 0));
        assert_eq!(Config::parse("{}").unwrap(), Config::default());
        assert!(Config::parse("{oops").is_err());
    }

    #[test]
    fn themes_and_languages_round_trip() {
        for theme in Theme::ALL {
            let c = Config { theme, ..Default::default() };
            assert_eq!(Config::parse(&c.to_json()).unwrap().theme, theme);
        }
        for language in Language::ALL {
            let c = Config { language, ..Default::default() };
            assert_eq!(Config::parse(&c.to_json()).unwrap().language, language);
        }
        assert_eq!(Config::parse(r#"{"theme":"win95"}"#).unwrap().theme, Theme::Win95);
    }
}
