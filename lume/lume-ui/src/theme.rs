//! Declarative themes (lume-launcher D11, docs/lume-launcher/formato-de-tema.md): a TOML file
//! with a display name, tokens (colors, shapes, sizes) and an optional parent (`extends`).
//! The engine knows no theme and no token value: the image brings
//! themes/base.toml, with the default theme and the base value of every token (which also
//! says which tokens exist and their types). A new theme is only a folder with a file.
//!
//! ```toml
//! [theme]
//! id = "material-light"
//! name = { en = "Light", pt = "Claro", es = "Claro" }
//! extends = "material-dark"     # only what changes
//! [tokens]
//! bg = "#FEF7FF"
//! ```
//!
//! Themes live in /usr/share/lume/themes/<id>/theme.toml and on the card in
//! ROMS/system/lume/themes/<id>/theme.toml (the card wins). A card theme may bring
//! icons/<system>.png (a mask) or icons/<system>.color.png (a colored logo) for the Dock;
//! the distro brings none. An invalid theme is logged and the default one is used.
//!
//! Per-system Dock colors (launcher-adjustments D6): a `[systems.<id>]` table with any of
//! the four [`SYSTEM_TOKENS`]. Each key resolves on its own: the system's key in the theme,
//! then in each theme of its `extends` chain, then the general token (see
//! [`Theme::system_color`]). A bad entry never refuses the theme: an unknown system or key
//! is a warning, an invalid color is an error and that key keeps the inherited value.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::canvas::Color;

/// The base of every theme, in the image's themes folder.
pub const BASE_FILE: &str = "base.toml";

/// The tokens a theme may set per system in `[systems.<id>]` (the Dock item's colors).
pub const SYSTEM_TOKENS: [&str; 4] = ["icon_bg", "icon_fg", "icon_sel_bg", "icon_sel_fg"];

/// Per-system colors: system id -> token -> color (only the keys some theme of the chain set).
pub type SystemColors = BTreeMap<String, BTreeMap<String, Color>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

/// A problem found while loading a theme that does not refuse it (logged on load).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub severity: Severity,
    pub text: String,
}

/// The Dock logo of a system in a theme: a colored RGBA image (`icons/<system>.color.png`,
/// drawn with its own colors) or a mask (`icons/<system>.png`, painted in the icon color).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconFile {
    Color(PathBuf),
    Mask(PathBuf),
}

impl IconFile {
    pub fn path(&self) -> &Path {
        match self {
            IconFile::Color(p) | IconFile::Mask(p) => p,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub id: String,
    pub colors: BTreeMap<String, Color>,
    pub nums: BTreeMap<String, f64>,
    /// Folder of the theme (for icons/<system>.png)
    pub dir: Option<PathBuf>,
    /// `[systems.<id>]` colors of the theme and its chain, already merged key by key
    pub systems: SystemColors,
    /// warnings and errors of the load that did not refuse the theme
    pub notes: Vec<Note>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    theme: ThemeHead,
    #[serde(default)]
    tokens: toml::Table,
    #[serde(default)]
    systems: toml::Table,
}

/// A theme file with its chain applied, before the tokens are checked.
struct Resolved {
    table: toml::Table,
    dir: PathBuf,
    systems: SystemColors,
    notes: Vec<Note>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeHead {
    id: String,
    /// display name per language (en, pt, es); missing: the id
    #[serde(default)]
    name: BTreeMap<String, String>,
    #[serde(default)]
    extends: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseFile {
    /// id of the theme used when none is chosen or the chosen one is invalid
    default: String,
    tokens: toml::Table,
}

impl Theme {
    pub fn color(&self, k: &str) -> Color {
        self.colors.get(k).copied().unwrap_or(Color::rgb(255, 0, 255))
    }

    /// A Dock color of a system: `systems.<system>.<token>` of the theme or of its chain,
    /// else the general `<token>`. `token` is one of [`SYSTEM_TOKENS`]; any other token is
    /// the general one.
    pub fn system_color(&self, system: &str, token: &str) -> Color {
        self.systems.get(system).and_then(|m| m.get(token)).copied().unwrap_or_else(|| self.color(token))
    }

    pub fn num(&self, k: &str) -> f64 {
        self.nums.get(k).copied().unwrap_or(0.0)
    }

    /// Pixels of a size token for a screen `width` (1 em = width / 40).
    pub fn em(&self, k: &str, width: i32) -> i32 {
        (self.num(k) * width as f64 / 40.0).round() as i32
    }

    /// A theme from its resolved tokens, checked against the base (the known tokens and
    /// their types).
    fn from_table(id: &str, base: &toml::Table, table: &toml::Table, dir: Option<PathBuf>) -> Result<Theme, String> {
        let mut colors = BTreeMap::new();
        let mut nums = BTreeMap::new();
        for (k, v) in table {
            let Some(default) = base.get(k) else {
                return Err(format!("unknown token {k}"));
            };
            match (default, v) {
                (toml::Value::String(_), toml::Value::String(s)) => {
                    colors.insert(k.clone(), Color::parse(s).ok_or_else(|| format!("{k}: bad color {s:?}"))?);
                }
                (toml::Value::Integer(_) | toml::Value::Float(_), toml::Value::Integer(i)) => {
                    nums.insert(k.clone(), *i as f64);
                }
                (toml::Value::Integer(_) | toml::Value::Float(_), toml::Value::Float(f)) => {
                    nums.insert(k.clone(), *f);
                }
                _ => return Err(format!("{k}: wrong type")),
            }
        }
        for (k, n) in &nums {
            if *n < 0.0 || (["cols", "rows"].contains(&k.as_str()) && !(1.0..=8.0).contains(n)) {
                return Err(format!("{k}: out of range"));
            }
        }
        Ok(Theme { id: id.to_string(), colors, nums, dir, systems: SystemColors::new(), notes: Vec::new() })
    }
}

/// Merges the `[systems]` of one theme file (`src`, for the notes) over the inherited ones,
/// key by key. `known`: the catalog's system ids (None: not checked).
fn merge_systems(into: &mut SystemColors, raw: &toml::Table, known: Option<&BTreeSet<String>>, src: &str, notes: &mut Vec<Note>) {
    let mut note = |severity, text: String| notes.push(Note { severity, text: format!("{src}: {text}") });
    for (sys, v) in raw {
        if known.is_some_and(|k| !k.contains(sys)) {
            note(Severity::Warning, format!("system {sys} is not in the catalog"));
        }
        let Some(keys) = v.as_table() else {
            note(Severity::Error, format!("systems.{sys} is not a table; ignored"));
            continue;
        };
        for (k, v) in keys {
            if !SYSTEM_TOKENS.contains(&k.as_str()) {
                note(Severity::Warning, format!("systems.{sys}.{k} is not a system token; ignored"));
                continue;
            }
            match v.as_str().and_then(Color::parse) {
                Some(c) => {
                    into.entry(sys.clone()).or_default().insert(k.clone(), c);
                }
                None => note(Severity::Error, format!("systems.{sys}.{k}: bad color {v}; using the inherited value")),
            }
        }
    }
}

/// Where themes are looked up (the card first, then the image) and the image's base.
pub struct Themes {
    pub dirs: Vec<PathBuf>,
    /// base value of every token (themes/base.toml of the image)
    pub base: toml::Table,
    /// the default theme id (themes/base.toml of the image)
    pub default: String,
    /// system ids of the catalog, to warn about `[systems.<id>]` of an unknown system
    /// (None: not checked)
    pub catalog: Option<BTreeSet<String>>,
}

impl Themes {
    /// Checks `[systems.<id>]` against these catalog system ids from now on.
    pub fn with_catalog<I: IntoIterator<Item = String>>(mut self, ids: I) -> Themes {
        self.catalog = Some(ids.into_iter().collect());
        self
    }

    pub fn new(card: &Path, share: &Path) -> Themes {
        Themes::from_dirs(vec![card.join("themes"), share.join("themes")], &share.join("themes").join(BASE_FILE))
    }

    /// Themes in `dirs`, with the base file `base`. Without a valid base (a broken image)
    /// the error is logged: no token is known and every color shows as magenta.
    pub fn from_dirs(dirs: Vec<PathBuf>, base: &Path) -> Themes {
        let parsed = std::fs::read_to_string(base)
            .map_err(|e| e.to_string())
            .and_then(|t| toml::from_str::<BaseFile>(&t).map_err(|e| e.message().to_string()));
        match parsed {
            Ok(b) => Themes { dirs, base: b.tokens, default: b.default, catalog: None },
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("theme base {} not loaded: {e}", base.display()));
                Themes { dirs, base: toml::Table::new(), default: String::new(), catalog: None }
            }
        }
    }

    /// A folder whose name starts with "_" is not a theme: the card's model of the original
    /// theme (`_lume-original`) lives there for the user to copy.
    fn ignored(id: &str) -> bool {
        id.starts_with('_')
    }

    fn file(&self, id: &str) -> Option<PathBuf> {
        if id.is_empty() || id.contains(['/', '.']) || Themes::ignored(id) {
            return None;
        }
        self.dirs.iter().map(|d| d.join(id).join("theme.toml")).find(|p| p.exists())
    }

    /// Every theme id available, sorted.
    pub fn list(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .dirs
            .iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flatten()
            .flatten()
            .filter(|e| e.path().join("theme.toml").exists())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|id| !Themes::ignored(id))
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// The chosen theme, or the default one when none is chosen (empty).
    pub fn chosen<'a>(&'a self, id: &'a str) -> &'a str {
        if id.is_empty() {
            &self.default
        } else {
            id
        }
    }

    /// Where the Dock icons of a theme are looked up, in order: `<dir>/<id>/icons` of the
    /// theme and then of each parent (`extends`), the card before the image, and last the
    /// default theme's own (the logos are part of each theme, user's choice 2026-11-15: a
    /// theme made from the `_lume-original` model, which extends nothing, still shows the
    /// default theme's logos until it brings its own `icons/`). A card folder
    /// themes/<id>/icons/ gives icons to that theme even without a theme.toml there (the
    /// image's own themes bring none: no manufacturer logo in the distro).
    pub fn icon_dirs(&self, id: &str) -> Vec<PathBuf> {
        self.icon_dir_groups(id).into_iter().flatten().collect()
    }

    /// [`Themes::icon_dirs`] grouped per theme (its card and image folders).
    fn icon_dir_groups(&self, id: &str) -> Vec<Vec<PathBuf>> {
        let mut out = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        let mut cur = Some(self.chosen(id).to_string());
        let mut depth = 0;
        while let Some(id) = cur.take() {
            if depth > 8 || id.is_empty() || id.contains(['/', '.']) {
                break;
            }
            depth += 1;
            seen.push(id.clone());
            out.push(self.dirs.iter().map(|d| d.join(&id).join("icons")).collect());
            cur = self
                .file(&id)
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| toml::from_str::<ThemeFile>(&t).ok())
                .and_then(|f| f.theme.extends);
        }
        if !out.is_empty() && !self.default.is_empty() && !seen.contains(&self.default) {
            out.push(self.dirs.iter().map(|d| d.join(&self.default).join("icons")).collect());
        }
        out
    }

    /// The Dock logo of `system` in the theme `id` (launcher-adjustments D7): per theme of
    /// the [`Themes::icon_dirs`] order (the theme, its `extends` chain, the default theme),
    /// `icons/<system>.color.png` first and then `icons/<system>.png`, card before image.
    /// A colored logo of a theme wins over its mask, never over a mask of a theme that comes
    /// earlier in the order. None: no logo (the Dock shows the abbreviation).
    pub fn icon_file(&self, id: &str, system: &str) -> Option<IconFile> {
        if system.is_empty() || system.contains(['/', '\\']) || system.starts_with('.') {
            return None;
        }
        let color = format!("{system}.color.png");
        let mask = format!("{system}.png");
        self.icon_dir_groups(id).into_iter().find_map(|group| {
            group
                .iter()
                .map(|d| d.join(&color))
                .find(|p| p.is_file())
                .map(IconFile::Color)
                .or_else(|| group.iter().map(|d| d.join(&mask)).find(|p| p.is_file()).map(IconFile::Mask))
        })
    }

    /// Display name of a theme in `lang` (then English, then the id).
    pub fn name(&self, id: &str, lang: &str) -> String {
        let id = self.chosen(id);
        let head = self
            .file(id)
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| toml::from_str::<ThemeFile>(&t).ok())
            .map(|f| f.theme.name)
            .unwrap_or_default();
        head.get(lang).or_else(|| head.get("en")).cloned().unwrap_or_else(|| id.to_string())
    }

    fn resolve(&self, id: &str, depth: u32) -> Result<Resolved, String> {
        if depth > 8 {
            return Err("circular extends".into());
        }
        let path = self.file(id).ok_or_else(|| format!("theme {id} not found"))?;
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let file: ThemeFile = toml::from_str(&text).map_err(|e| format!("{}: {}", path.display(), e.message()))?;
        if file.theme.id != id {
            return Err(format!("{}: id {} does not match the folder", path.display(), file.theme.id));
        }
        let mut r = match &file.theme.extends {
            Some(parent) => self.resolve(parent, depth + 1)?,
            None => Resolved { table: self.base.clone(), dir: PathBuf::new(), systems: SystemColors::new(), notes: Vec::new() },
        };
        for (k, v) in file.tokens {
            r.table.insert(k, v);
        }
        merge_systems(&mut r.systems, &file.systems, self.catalog.as_ref(), &path.display().to_string(), &mut r.notes);
        r.dir = path.parent().unwrap().to_path_buf();
        Ok(r)
    }

    /// The theme `id` (empty: the default one). Its warnings and errors that do not refuse
    /// it (in `[systems]`) go to the log and stay in [`Theme::notes`].
    pub fn load(&self, id: &str) -> Result<Theme, String> {
        let id = self.chosen(id);
        let r = self.resolve(id, 0)?;
        let mut theme = Theme::from_table(id, &self.base, &r.table, Some(r.dir))?;
        for n in &r.notes {
            let level = match n.severity {
                Severity::Warning => "warning",
                Severity::Error => "error",
            };
            lume_core::log::line("lume-ui", &format!("theme {id}: {level}: {}", n.text));
        }
        theme.systems = r.systems;
        theme.notes = r.notes;
        Ok(theme)
    }

    /// The theme `id` (empty: the default one), or the default one when it is invalid
    /// (logged), or the bare base tokens when even that one is missing.
    pub fn load_or_default(&self, id: &str) -> Theme {
        match self.load(id) {
            Ok(t) => t,
            Err(e) => {
                lume_core::log::line("lume-ui", &format!("theme {id} refused: {e}; using {}", self.default));
                self.load(&self.default).unwrap_or_else(|_| Theme::from_table("base", &self.base, &self.base, None).unwrap_or(Theme {
                    id: "base".into(),
                    colors: BTreeMap::new(),
                    nums: BTreeMap::new(),
                    dir: None,
                    systems: SystemColors::new(),
                    notes: Vec::new(),
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-launcher-data/files/usr/share/lume")
    }

    fn image_themes() -> Themes {
        Themes::from_dirs(vec![share().join("themes")], &share().join("themes").join(BASE_FILE))
    }

    #[test]
    fn image_themes_load_and_inherit() {
        let t = image_themes();
        assert_eq!(t.default, "lume");
        assert_eq!(t.list(), ["lume", "lume-marcas", "material-dark", "material-light"]);
        // no choice is the default theme
        let lume = t.load("").unwrap();
        assert_eq!(lume.id, "lume");
        let dark = t.load("material-dark").unwrap();
        let light = t.load("material-light").unwrap();
        assert_eq!(lume.color("bg"), Color::rgb(0x0F, 0x17, 0x1E));
        assert_eq!(lume.color("accent"), Color::rgb(0x4D, 0xB3, 0xFF));
        assert_eq!(dark.color("bg"), Color::rgb(0x14, 0x12, 0x18));
        assert_eq!(light.color("bg"), Color::rgb(0xFE, 0xF7, 0xFF));
        // shapes and positions come from the dark theme
        assert_eq!(light.num("mag_peak"), dark.num("mag_peak"));
        assert_eq!(lume.num("mag_peak"), dark.num("mag_peak"));
        assert_eq!(light.num("cols"), 4.0);
        assert_eq!(dark.em("icon", 640), 96);
        // a token no theme sets comes from the base file
        assert_eq!(dark.num("cache_bytes"), 4194304.0);
    }

    #[test]
    fn every_image_theme_has_a_name_in_each_language() {
        let t = image_themes();
        for id in t.list() {
            for lang in crate::i18n::LANGUAGES {
                assert_ne!(t.name(&id, lang), id, "{id} has no {lang} name");
            }
        }
        assert_eq!(t.name("material-dark", "pt"), "Escuro");
        assert_eq!(t.name("", "en"), "Lume");
        assert_eq!(t.name("lume-marcas", "en"), "Lume Brands");
        assert_eq!(t.name("lume-marcas", "pt"), "Lume Marcas");
        assert_eq!(t.name("lume-marcas", "es"), "Lume Marcas");
    }

    /// The general Lume pair of the Dock (unfocused tile, focus) and the brand colors of the
    /// Lume theme kept as they are in Lume Marcas (the others are derived tones, see its file).
    #[test]
    fn lume_marcas_is_lume_with_brand_symbols_on_the_general_tiles() {
        let t = image_themes();
        let lume = t.load("lume").unwrap();
        let marcas = t.load("lume-marcas").unwrap();
        assert!(marcas.notes.is_empty(), "{:?}", marcas.notes);
        // Lume stays the default; every general token, shape and size is Lume's
        assert_eq!(t.default, "lume");
        assert_eq!(marcas.colors, lume.colors);
        assert_eq!(marcas.nums, lume.nums);
        // every system of the Lume table is overridden in full: no colored tile of Lume leaks
        assert_eq!(marcas.systems.keys().collect::<Vec<_>>(), lume.systems.keys().collect::<Vec<_>>());
        for (sys, keys) in &marcas.systems {
            assert_eq!(keys.len(), SYSTEM_TOKENS.len(), "{sys}: {keys:?}");
            assert_eq!(marcas.system_color(sys, "icon_bg"), lume.color("icon_bg"), "{sys}");
            assert_eq!(marcas.system_color(sys, "icon_sel_bg"), lume.color("icon_sel_bg"), "{sys}");
        }
        assert_eq!(lume.color("icon_bg"), Color::rgb(0x1A, 0x25, 0x2F));
        assert_eq!(lume.color("icon_sel_bg"), Color::rgb(0x4D, 0xB3, 0xFF));
        // the symbol in the brand color: Lume's tile color of the system becomes the letters
        for sys in ["nes", "megadrive", "gbc", "pcengine", "atari2600", "neogeo", "psx", "love"] {
            assert_eq!(marcas.system_color(sys, "icon_fg"), lume.system_color(sys, "icon_bg"), "{sys}");
        }
        for sys in ["snes", "gba", "cps1"] {
            assert_eq!(marcas.system_color(sys, "icon_sel_fg"), lume.system_color(sys, "icon_bg"), "{sys}");
        }
        // a brand too dark for the tile gets a lighter tone (gba indigo #13007c)
        assert_eq!(marcas.system_color("gba", "icon_fg"), Color::rgb(0x69, 0x4e, 0xff));
    }

    #[test]
    fn lume_marcas_logos_come_from_its_card_folder_only() {
        // a card folder themes/lume-marcas/icons/ with no theme.toml: the image's theme stays
        let card = std::env::temp_dir().join(format!("lume-marcas-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&card);
        let icons = card.join("lume-marcas/icons");
        std::fs::create_dir_all(&icons).unwrap();
        std::fs::write(icons.join("snes.color.png"), b"png").unwrap();
        let mut t = image_themes();
        t.dirs.insert(0, card.clone());
        assert_eq!(t.list(), ["lume", "lume-marcas", "material-dark", "material-light"]);
        assert_eq!(t.load("lume-marcas").unwrap().id, "lume-marcas", "an icons-only folder does not hide the theme");
        assert_eq!(t.icon_dirs("lume-marcas")[..2], [icons.clone(), share().join("themes/lume-marcas/icons")]);
        assert_eq!(t.icon_file("lume-marcas", "snes"), Some(IconFile::Color(icons.join("snes.color.png"))));
        // a system with no logo: none (the Dock shows the acronym); the image brings none
        assert_eq!(t.icon_file("lume-marcas", "nes"), None);
        assert_eq!(image_themes().icon_file("lume-marcas", "snes"), None);
        // Lume's own logos do not show the Lume Marcas ones
        assert_eq!(t.icon_file("lume", "snes"), None);
    }

    #[test]
    fn a_new_theme_is_only_a_folder() {
        let dir = std::env::temp_dir().join(format!("lume-themes-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ocean")).unwrap();
        std::fs::write(dir.join("ocean/theme.toml"), "[theme]\nid = \"ocean\"\nname = { en = \"Ocean\" }\nextends = \"lume\"\n[tokens]\naccent = \"#00ffaa\"\n").unwrap();
        let mut t = image_themes();
        t.dirs.insert(0, dir);
        assert!(t.list().contains(&"ocean".to_string()));
        assert_eq!(t.name("ocean", "pt"), "Ocean"); // English when the language is missing
        let o = t.load("ocean").unwrap();
        assert_eq!(o.color("accent"), Color::rgb(0, 0xff, 0xaa));
        assert_eq!(o.color("bg"), Color::rgb(0x0F, 0x17, 0x1E));
    }

    #[test]
    fn icons_of_a_theme_and_its_parents_card_first() {
        let card = std::env::temp_dir().join(format!("lume-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&card);
        // icons only, no theme.toml: they belong to the image's lume theme
        std::fs::create_dir_all(card.join("lume/icons")).unwrap();
        let mut t = image_themes();
        t.dirs.insert(0, card.clone());
        let image = share().join("themes");
        assert_eq!(t.load("lume").unwrap().id, "lume", "an icons-only folder does not hide the theme");
        assert_eq!(
            t.icon_dirs(""),
            [card.join("lume/icons"), image.join("lume/icons"), card.join("material-dark/icons"), image.join("material-dark/icons")]
        );
        assert!(t.icon_dirs("../x").is_empty());
        // a theme made from the model (extends nothing): its own icons first, then the
        // default theme's, so copying the model keeps the logos until it brings its own
        std::fs::create_dir_all(card.join("meu-tema")).unwrap();
        std::fs::write(card.join("meu-tema/theme.toml"), "[theme]\nid = \"meu-tema\"\n").unwrap();
        assert_eq!(t.icon_dirs("meu-tema"), [card.join("meu-tema/icons"), image.join("meu-tema/icons"), card.join("lume/icons"), image.join("lume/icons")]);
        // a theme that already goes through the default one does not repeat it
        let dark = t.icon_dirs("material-dark");
        assert_eq!(dark.iter().filter(|p| p.ends_with("lume/icons")).count(), 2, "{dark:?}");
    }

    #[test]
    fn the_cards_model_is_ignored_and_is_the_original_theme() {
        let template = share().join("theme-template/_lume-original/theme.toml");
        let text = std::fs::read_to_string(&template).unwrap();
        let card = std::env::temp_dir().join(format!("lume-template-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&card);
        // as lume-index copies it: the folder starting with "_" is not a theme
        std::fs::create_dir_all(card.join("_lume-original")).unwrap();
        std::fs::write(card.join("_lume-original/theme.toml"), &text).unwrap();
        // and as the user copies it: another folder, the id changed
        std::fs::create_dir_all(card.join("meu-tema")).unwrap();
        std::fs::write(card.join("meu-tema/theme.toml"), text.replace("id = \"_lume-original\"", "id = \"meu-tema\"")).unwrap();
        let mut t = image_themes();
        t.dirs.insert(0, card);
        assert!(!t.list().iter().any(|id| id.starts_with('_')), "{:?}", t.list());
        assert!(t.load("_lume-original").is_err());
        // the copy is exactly the image's lume theme, in every token
        let copy = t.load("meu-tema").unwrap();
        let lume = t.load("lume").unwrap();
        assert_eq!(copy.colors, lume.colors);
        assert_eq!(copy.nums, lume.nums);
        // and it sets every token, so it shows the whole list
        let set: toml::Table = toml::from_str::<toml::Table>(&text).unwrap()["tokens"].as_table().unwrap().clone();
        let missing: Vec<_> = t.base.keys().filter(|k| !set.contains_key(*k)).collect();
        assert!(missing.is_empty(), "the model lacks {missing:?}");
    }

    #[test]
    fn invalid_theme_falls_back_to_the_default() {
        let dir = std::env::temp_dir().join(format!("lume-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (id, body) in [
            ("bad-color", "[theme]\nid = \"bad-color\"\nextends = \"material-dark\"\n[tokens]\nbg = \"red\"\n"),
            ("unknown", "[theme]\nid = \"unknown\"\n[tokens]\nsparkles = 3\n"),
            ("loop", "[theme]\nid = \"loop\"\nextends = \"loop\"\n"),
            ("cols", "[theme]\nid = \"cols\"\n[tokens]\ncols = 40\n"),
        ] {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("theme.toml"), body).unwrap();
        }
        let mut t = image_themes();
        t.dirs.insert(0, dir);
        for id in ["bad-color", "unknown", "loop", "cols", "missing", "../x"] {
            assert!(t.load(id).is_err(), "{id}");
            assert_eq!(t.load_or_default(id).id, t.default, "{id}");
        }
    }

    /// Image themes with a card folder holding `themes` (id, theme.toml body) in front.
    fn card_themes(tag: &str, themes: &[(&str, &str)]) -> (Themes, PathBuf) {
        let dir = std::env::temp_dir().join(format!("lume-themes-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (id, body) in themes {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("theme.toml"), body).unwrap();
        }
        let mut t = image_themes();
        t.dirs.insert(0, dir.clone());
        (t, dir)
    }

    // extends material-dark, which has no [systems]: only the tables of these tests count
    const PARENT: &str = "[theme]\nid = \"parent\"\nextends = \"material-dark\"\n[systems.snes]\nicon_bg = \"#4f43ae\"\nicon_fg = \"#ffffff\"\nicon_sel_bg = \"#ffffff\"\nicon_sel_fg = \"#4f43ae\"\n";

    #[test]
    fn system_colors_inherit_one_key_at_a_time() {
        let (t, _) = card_themes(
            "sys-inherit",
            &[
                ("parent", PARENT),
                ("child", "[theme]\nid = \"child\"\nextends = \"parent\"\n[systems.snes]\nicon_bg = \"#102030\"\n"),
                // a general token of a child does not beat a system key of its parent
                ("grandchild", "[theme]\nid = \"grandchild\"\nextends = \"child\"\n[tokens]\nicon_fg = \"#00ff00\"\n"),
            ],
        );
        let c = t.load("child").unwrap();
        assert!(c.notes.is_empty(), "{:?}", c.notes);
        assert_eq!(c.system_color("snes", "icon_bg"), Color::rgb(0x10, 0x20, 0x30));
        assert_eq!(c.system_color("snes", "icon_fg"), Color::rgb(0xff, 0xff, 0xff));
        assert_eq!(c.system_color("snes", "icon_sel_bg"), Color::rgb(0xff, 0xff, 0xff));
        assert_eq!(c.system_color("snes", "icon_sel_fg"), Color::rgb(0x4f, 0x43, 0xae));
        let g = t.load("grandchild").unwrap();
        assert_eq!(g.system_color("snes", "icon_fg"), Color::rgb(0xff, 0xff, 0xff));
        assert_eq!(g.system_color("snes", "icon_bg"), Color::rgb(0x10, 0x20, 0x30));
        assert_eq!(g.system_color("nes", "icon_fg"), Color::rgb(0, 0xff, 0));
    }

    #[test]
    fn a_system_without_a_table_uses_the_general_tokens() {
        let (t, _) = card_themes("sys-general", &[("parent", PARENT)]);
        let p = t.load("parent").unwrap();
        for k in SYSTEM_TOKENS {
            assert_eq!(p.system_color("nes", k), p.color(k), "{k}");
        }
        // the Material themes bring no [systems]: every system has the general colors
        let dark = t.load("material-dark").unwrap();
        assert!(dark.systems.is_empty());
        for k in SYSTEM_TOKENS {
            assert_eq!(dark.system_color("snes", k), dark.color(k), "{k}");
        }
    }

    #[test]
    fn a_bad_system_entry_is_logged_and_does_not_refuse_the_theme() {
        let (t, _) = card_themes(
            "sys-bad",
            &[
                ("parent", PARENT),
                (
                    "child",
                    "[theme]\nid = \"child\"\nextends = \"parent\"\n[systems.snes]\nicon_fg = \"blue\"\nicon_sel_bg = 3\nglow = \"#ffffff\"\n[systems.nes]\nicon_bg = \"#zzzzzz\"\n[systems.vectrex2000]\nicon_bg = \"#123456\"\n",
                ),
            ],
        );
        let t = t.with_catalog(["snes", "nes"].map(String::from));
        let c = t.load("child").unwrap();
        // invalid color: the inherited value (the parent's system key, else the general token)
        assert_eq!(c.system_color("snes", "icon_fg"), Color::rgb(0xff, 0xff, 0xff));
        assert_eq!(c.system_color("snes", "icon_sel_bg"), Color::rgb(0xff, 0xff, 0xff));
        assert_eq!(c.system_color("nes", "icon_bg"), c.color("icon_bg"));
        let errors: Vec<_> = c.notes.iter().filter(|n| n.severity == Severity::Error).map(|n| n.text.as_str()).collect();
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("systems.snes.icon_fg") && e.contains("inherited")), "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("systems.nes.icon_bg")), "{errors:?}");
        // unknown key and system outside the catalog: warnings; the system's colors still apply
        let warnings: Vec<_> = c.notes.iter().filter(|n| n.severity == Severity::Warning).map(|n| n.text.as_str()).collect();
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("systems.snes.glow")), "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("vectrex2000") && w.contains("catalog")), "{warnings:?}");
        assert_eq!(c.system_color("vectrex2000", "icon_bg"), Color::rgb(0x12, 0x34, 0x56));
        assert!(!c.systems["snes"].contains_key("glow"));
        // and it is the chosen theme, not the default one
        assert_eq!(t.load_or_default("child").id, "child");
    }

    #[test]
    fn every_catalog_system_of_the_image_themes_is_known() {
        let catalog = lume_core::catalog::Catalog::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-games/files/usr/share/lume/systems.json")).unwrap();
        let t = image_themes().with_catalog(catalog.systems.iter().map(|s| s.id.clone()));
        for id in t.list() {
            let th = t.load(&id).unwrap();
            assert!(th.notes.is_empty(), "{id}: {:?}", th.notes);
        }
    }

    #[test]
    fn a_colored_logo_wins_over_the_mask_of_the_same_theme() {
        let (t, card) = card_themes("icon-color", &[("parent", PARENT), ("child", "[theme]\nid = \"child\"\nextends = \"parent\"\n")]);
        let icons = card.join("child/icons");
        std::fs::create_dir_all(&icons).unwrap();
        for f in ["snes.png", "snes.color.png", "nes.png"] {
            std::fs::write(icons.join(f), b"png").unwrap();
        }
        assert_eq!(t.icon_file("child", "snes"), Some(IconFile::Color(icons.join("snes.color.png"))));
        assert_eq!(t.icon_file("child", "nes"), Some(IconFile::Mask(icons.join("nes.png"))));
        assert_eq!(t.icon_file("child", "gb"), None);
        assert_eq!(t.icon_file("child", "../snes"), None);
        assert_eq!(t.icon_file("child", "snes").unwrap().path(), icons.join("snes.color.png"));
    }

    #[test]
    fn logo_lookup_walks_the_extends_chain() {
        let (t, card) = card_themes("icon-chain", &[("parent", PARENT), ("child", "[theme]\nid = \"child\"\nextends = \"parent\"\n")]);
        let child = card.join("child/icons");
        let parent = card.join("parent/icons");
        let default = card.join("lume/icons");
        for d in [&child, &parent, &default] {
            std::fs::create_dir_all(d).unwrap();
        }
        // the child's mask comes before the parent's colored logo (theme order first)
        std::fs::write(child.join("snes.png"), b"png").unwrap();
        std::fs::write(parent.join("snes.color.png"), b"png").unwrap();
        // only in the parent, only in the default theme
        std::fs::write(parent.join("nes.color.png"), b"png").unwrap();
        std::fs::write(default.join("gb.png"), b"png").unwrap();
        assert_eq!(t.icon_file("child", "snes"), Some(IconFile::Mask(child.join("snes.png"))));
        assert_eq!(t.icon_file("child", "nes"), Some(IconFile::Color(parent.join("nes.color.png"))));
        assert_eq!(t.icon_file("child", "gb"), Some(IconFile::Mask(default.join("gb.png"))));
        // the parent alone sees its own colored logo
        assert_eq!(t.icon_file("parent", "snes"), Some(IconFile::Color(parent.join("snes.color.png"))));
    }

    #[test]
    fn missing_base_does_not_stop_the_launcher() {
        let t = Themes::from_dirs(vec![share().join("themes")], Path::new("/nonexistent/base.toml"));
        assert!(t.default.is_empty());
        // every token is unknown without the base: the theme is refused, nothing panics
        let th = t.load_or_default("material-dark");
        assert_eq!(th.color("bg"), Color::rgb(255, 0, 255));
    }

    #[test]
    fn there_is_no_lite_mode_any_more() {
        // the old [features] lite flag is an unknown section now: such a theme is refused
        let dir = std::env::temp_dir().join(format!("lume-themes-lite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("old")).unwrap();
        std::fs::write(dir.join("old/theme.toml"), "[theme]\nid = \"old\"\n[features]\nlite = true\n").unwrap();
        let mut t = image_themes();
        t.dirs.insert(0, dir);
        assert!(t.load("old").is_err());
        // animation is a token like any other: a theme turns it off with anim_ms = 0
        assert!(t.load("lume").unwrap().num("anim_ms") > 0.0);
    }
}
