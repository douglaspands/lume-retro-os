//! The key of each button of the gamepad on the MSX, the MSX2 and the ColecoVision, per game
//! (msx-core D11, 5.3). The bluemsx core reads the same files (its patch 0011, `lume_keys.c`);
//! the rules here mirror it, so the Controls screen shows the key that the core presses.
//!
//! For each button, the strongest first: the player's file (`<card>/keys/<code>.keys`), the table
//! on the card (`keys/table.txt`), the table of the image (`bluemsx-keys.txt`), the default map.
//! `<code>` is the game's `<crc32>-<size>` ([`crate::linkfit::content_id`]); a table can also name
//! a game by its SHA-1. Only the player's file is written, and only with what the player changed.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The keys a system has (the catalog's `key_map`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyMap {
    Msx,
    ColecoVision,
}

/// What the gamepad drives on an MSX: the core option `bluemsx_lume_pad`, or a table's `profile`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
    #[default]
    Both,
    Joystick,
    Keyboard,
}

impl Profile {
    pub fn parse(s: &str) -> Option<Profile> {
        match s {
            "both" => Some(Profile::Both),
            "joystick" => Some(Profile::Joystick),
            "keyboard" => Some(Profile::Keyboard),
            _ => None,
        }
    }

    /// The option of the player for this content, in the text of a core options file.
    pub fn of_options(text: &str) -> Profile {
        text.lines()
            .filter_map(|l| l.split_once('='))
            .find(|(k, _)| k.trim() == "bluemsx_lume_pad")
            .and_then(|(_, v)| Profile::parse(v.trim().trim_matches('"')))
            .unwrap_or_default()
    }
}

/// A caption of the grid, not a key.
pub const NUM_CAPTION: &str = "=num";

/// A row of the grid: the keys with their widths; every row of a system has the same total.
pub type Row = &'static [(&'static str, u8)];

/// The 88 keys of the MSX matrix as the core's own on-screen keyboard has them (one Shift: both are
/// the same key), and on top the choices that are not keys.
const MSX_ROWS: [Row; 8] = [
    &[("joy1+space", 20), ("joy1", 12), ("joy2", 12), ("none", 12)],
    &[("esc", 6), ("f1", 4), ("f2", 4), ("f3", 4), ("f4", 4), ("f5", 4), ("stop", 6), ("select", 8), ("home", 7), ("ins", 4), ("del", 5)],
    &[
        ("1", 4), ("2", 4), ("3", 4), ("4", 4), ("5", 4), ("6", 4), ("7", 4), ("8", 4), ("9", 4), ("0", 4),
        ("minus", 4), ("equals", 4), ("backslash", 4), ("bs", 4),
    ],
    &[
        ("tab", 8), ("q", 4), ("w", 4), ("e", 4), ("r", 4), ("t", 4), ("y", 4), ("u", 4), ("i", 4), ("o", 4), ("p", 4),
        ("lbracket", 4), ("rbracket", 4),
    ],
    &[
        ("ctrl", 8), ("a", 4), ("s", 4), ("d", 4), ("f", 4), ("g", 4), ("h", 4), ("j", 4), ("k", 4), ("l", 4),
        ("semicolon", 4), ("quote", 4), ("backquote", 4),
    ],
    &[
        ("shift", 8), ("z", 4), ("x", 4), ("c", 4), ("v", 4), ("b", 4), ("n", 4), ("m", 4), ("comma", 4), ("period", 4),
        ("slash", 4), ("up", 4), ("accent", 4),
    ],
    &[("caps", 6), ("graph", 8), ("code", 6), ("space", 14), ("enter", 10), ("left", 4), ("down", 4), ("right", 4)],
    &[
        (NUM_CAPTION, 8), ("num0", 3), ("num1", 3), ("num2", 3), ("num3", 3), ("num4", 3), ("num5", 3), ("num6", 3),
        ("num7", 3), ("num8", 3), ("num9", 3), ("numadd", 3), ("numsub", 3), ("nummul", 3), ("numdiv", 3), ("numcomma", 3),
        ("numperiod", 3),
    ],
];

const COLECO_ROWS: [Row; 5] = [
    &[("1", 8), ("2", 8), ("3", 8), ("fire1", 16)],
    &[("4", 8), ("5", 8), ("6", 8), ("fire2", 16)],
    &[("7", 8), ("8", 8), ("9", 8), ("fire3", 16)],
    &[("star", 8), ("0", 8), ("hash", 8), ("fire4", 16)],
    &[("none", 40)],
];

/// Keys of the Japanese keyboards: a file may name them, the grid has no place for them.
const MSX_EXTRA: [&str; 2] = ["torikeshi", "jikkou"];

/// The buttons in the order of the screen, with the default key (D3, D10).
const MSX_BUTTONS: [(&str, &str); 11] = [
    ("a", "joy1+space"), ("b", "joy2"), ("x", "m"), ("y", "n"), ("start", "f1"), ("l1", "f2"), ("r1", "f3"), ("l2", "f4"),
    ("r2", "f5"), ("l3", "1"), ("r3", "enter"),
];
const COLECO_BUTTONS: [(&str, &str); 16] = [
    ("a", "fire1"), ("b", "fire2"), ("x", "2"), ("y", "3"), ("start", "1"), ("select", "star"), ("l1", "4"), ("r1", "hash"),
    ("l2", "5"), ("r2", "6"), ("l3", "fire3"), ("r3", "fire4"), ("rs_up", "7"), ("rs_down", "8"), ("rs_left", "9"), ("rs_right", "0"),
];

impl KeyMap {
    pub fn rows(self) -> &'static [Row] {
        match self {
            KeyMap::Msx => &MSX_ROWS,
            KeyMap::ColecoVision => &COLECO_ROWS,
        }
    }

    pub fn buttons(self) -> &'static [(&'static str, &'static str)] {
        match self {
            KeyMap::Msx => &MSX_BUTTONS,
            KeyMap::ColecoVision => &COLECO_BUTTONS,
        }
    }

    /// The key called `name` in the files; None when the system has no such key.
    fn key(self, name: &str) -> Option<&'static str> {
        let extra: &[&'static str] = if self == KeyMap::Msx { &MSX_EXTRA } else { &[] };
        let grid = self.rows().iter().flat_map(|r| r.iter().map(|k| k.0)).filter(|k| *k != NUM_CAPTION);
        grid.chain(extra.iter().copied()).find(|k| *k == name)
    }

    /// The default key of each button.
    fn defaults(self, profile: Profile) -> Vec<&'static str> {
        self.buttons()
            .iter()
            .map(|(b, key)| match (self, profile, *b) {
                (KeyMap::Msx, Profile::Joystick, "a") => "joy1",
                (KeyMap::Msx, Profile::Keyboard, "a") => "space",
                (KeyMap::Msx, Profile::Keyboard, "b") => "graph",
                _ => key,
            })
            .collect()
    }
}

/// The key that a file gives to each button, in the order of [`KeyMap::buttons`].
pub type Layer = Vec<Option<&'static str>>;

/// A larger player's file is not one of ours (`KEYS_USER_MAX` of the core).
const USER_MAX: u64 = 65536;
/// A longer line is no line of keys (the core's buffer, with its final zero).
const LINE_MAX: usize = 511;

fn trim(s: &str) -> &str {
    s.trim_matches([' ', '\t', '\r', '\n', '\x0b', '\x0c'])
}

/// What a file says of a game.
struct Said {
    layer: Layer,
    profile: Option<Profile>,
    /// lines that are neither a key nor a profile: ignored
    refused: usize,
}

impl Said {
    /// `button = key`, or a table's `profile = name`. False for anything else.
    fn set(&mut self, kind: KeyMap, line: &str, table: bool) -> bool {
        let Some((name, value)) = line.split_once('=') else { return false };
        let (name, value) = (trim(name), trim(value));
        if table && name == "profile" {
            let p = Profile::parse(value);
            self.profile = p.or(self.profile);
            return p.is_some();
        }
        let (Some(b), Some(key)) = (kind.buttons().iter().position(|b| b.0 == name), kind.key(value)) else { return false };
        self.layer[b] = Some(key);
        true
    }
}

/// The keys in `text`: all of a player's file (`game` None), or what a table has for `game`. A row
/// of section lines shares what follows it; a comment between them does not end the row, a blank
/// line does.
fn read(kind: KeyMap, text: &[u8], game: Option<&Game>) -> Said {
    let mut said = Said { layer: vec![None; kind.buttons().len()], profile: None, refused: 0 };
    let (mut ours, mut in_row) = (game.is_none(), false);
    for line in text.split(|b| *b == b'\n') {
        if line.len() > LINE_MAX || line.contains(&0) {
            continue;
        }
        let line = String::from_utf8_lossy(line);
        let (code, comment) = line.split_once('#').map_or((&*line, false), |(c, _)| (c, true));
        let code = trim(code);
        if code.is_empty() {
            in_row &= comment;
        } else if let (Some(game), Some(section)) = (game, code.strip_prefix('[')) {
            ours &= in_row;
            in_row = true;
            ours |= section.strip_suffix(']').is_some_and(|s| game.is(s));
        } else {
            in_row = false;
            if ours {
                said.refused += usize::from(!said.set(kind, code, game.is_some()));
            }
        }
    }
    said
}

/// What the bluemsx core opens (`valid_extensions` of the pinned libretro.c): RetroArch picks the
/// file of a `.zip` by this list, not by the system's in the catalog.
const CORE_EXTENSIONS: [&str; 11] = ["rom", "ri", "mx1", "mx2", "dsk", "col", "sg", "sc", "sf", "cas", "m3u"];

/// A game as the files name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub code: String,
    /// None for a list of several disks, and when the bytes could not be read
    pub sha1: Option<String>,
}

impl Game {
    /// The game in `rom`, by the bytes that the core gets (for a `.zip`, the file inside it that
    /// RetroArch opens). Reads the whole game: not for the input path. None for a file that cannot
    /// be read, for a `.7z`, whose inside is not known here, and for a `.zip` that opens by a list
    /// of disks, which the core cannot follow.
    pub fn of(rom: &Path) -> Option<Game> {
        let extensions = CORE_EXTENSIONS.map(String::from);
        if !readable(rom) || crate::linkfit::list_in_zip(rom, &extensions) {
            return None;
        }
        let code = crate::linkfit::content_id(rom, &extensions)?;
        Some(Game { code, sha1: crate::linkfit::content_bytes(rom, &extensions).map(|b| sha1(&b)) })
    }

    fn is(&self, section: &str) -> bool {
        match section.strip_prefix("sha1:") {
            Some(hex) => self.sha1.as_deref() == Some(hex),
            None => section == self.code,
        }
    }
}

/// Whether the choices for this content can be saved: a `.7z` would need its unpacked bytes.
pub fn readable(rom: &Path) -> bool {
    !rom.extension().is_some_and(|e| e.eq_ignore_ascii_case("7z"))
}

/// Where the files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    /// the player's files and the card's table
    pub dir: PathBuf,
    /// the table of the image
    pub table: PathBuf,
}

impl Files {
    /// For a game of the card of `root`. The core is told the same folder ([`core_env`]).
    pub fn of(root: &crate::paths::Root) -> Files {
        Files { dir: root.keys(), table: crate::paths::share().join("bluemsx-keys.txt") }
    }
}

/// The player's files and the table of a card, inside [`crate::paths::Root::keys`].
const CARD_TABLE: &str = "table.txt";

/// What tells the core that the files are not in its own folder, card 1's: for a game of card 2
/// (openspec second-card D19). Nothing for card 1.
pub fn core_env(root: &crate::paths::Root) -> Vec<(String, String)> {
    if root.card == crate::gameid::Card::One {
        return Vec::new();
    }
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    vec![("LUME_KEYS_DIR".into(), text(root.keys())), ("LUME_KEYS_CARD_TABLE".into(), text(root.keys().join(CARD_TABLE)))]
}

/// The map of an open game: the key of each button without the player, and the player's changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub kind: KeyMap,
    pub base: Vec<&'static str>,
    pub changes: Layer,
    file: PathBuf,
}

impl Map {
    /// Reads the files (each one absent or unreadable counts as empty). `player` is the core option
    /// of the player, which wins over the profile of a table.
    pub fn load(kind: KeyMap, game: &Game, player: Profile, files: &Files) -> Map {
        let table = |p: &Path| read(kind, &std::fs::read(p).unwrap_or_default(), Some(game));
        let (card, image) = (table(&files.dir.join(CARD_TABLE)), table(&files.table));
        let profile = match player {
            Profile::Both => card.profile.or(image.profile).unwrap_or_default(),
            p => p,
        };
        let base = kind.defaults(profile).into_iter().enumerate().map(|(b, key)| card.layer[b].or(image.layer[b]).unwrap_or(key)).collect();
        let file = files.dir.join(format!("{}.keys", game.code));
        let ours = file.metadata().is_ok_and(|m| m.is_file() && m.len() <= USER_MAX);
        let text = ours.then(|| std::fs::read(&file).ok()).flatten().unwrap_or_default();
        Map { kind, base, changes: read(kind, &text, None).layer, file }
    }

    /// The key of a button now.
    pub fn key(&self, button: usize) -> &'static str {
        self.changes[button].unwrap_or(self.base[button])
    }

    pub fn changed(&self) -> bool {
        self.changes.iter().any(Option::is_some)
    }

    /// The changes with `key` on `button` (None: without a change there); the key that the button
    /// has without the player is no change.
    pub fn with(&self, button: usize, key: Option<&'static str>) -> Layer {
        let mut c = self.changes.clone();
        c[button] = key.filter(|k| *k != self.base[button]);
        c
    }

    /// The player's changes on the card, then here: the file whole or as it was (atomic.rs), gone
    /// when nothing is changed. After an error the map keeps the old changes.
    pub fn save(&mut self, changes: Layer) -> io::Result<()> {
        let lines: String =
            self.kind.buttons().iter().zip(&changes).filter_map(|(b, k)| k.map(|k| format!("{} = {k}\n", b.0))).collect();
        if lines.is_empty() {
            crate::atomic::remove(&self.file)?;
        } else {
            crate::atomic::write(&self.file, lines.as_bytes())?;
        }
        self.changes = changes;
        Ok(())
    }
}

/// The SHA-1 of `data` in lower-case hex: the name of a dump in the databases, not a safeguard.
pub fn sha1(data: &[u8]) -> String {
    let mut h: [u32; 5] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    let whole = data.chunks_exact(64);
    let mut tail = whole.remainder().to_vec();
    tail.push(0x80);
    while tail.len() % 64 != 56 {
        tail.push(0);
    }
    tail.extend((data.len() as u64 * 8).to_be_bytes());
    for block in whole.chain(tail.chunks_exact(64)) {
        let mut w = [0u32; 80];
        for (w, b) in w.iter_mut().zip(block.chunks_exact(4)) {
            *w = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b & c) | (!b & d), 0x5a82_7999),
                1 => (b ^ c ^ d, 0x6ed9_eba1),
                2 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *h = h.wrapping_add(v);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;

    const SHA: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

    fn game() -> Game {
        Game { code: "352441c2-3".into(), sha1: Some(SHA.into()) }
    }

    fn at(kind: KeyMap, button: &str) -> usize {
        kind.buttons().iter().position(|b| b.0 == button).unwrap()
    }

    struct Card {
        _d: TestDir,
        files: Files,
    }

    impl Card {
        fn new(name: &str) -> Card {
            let d = TestDir::create(&format!("lume-keymap-{name}"));
            let files = Files { dir: d.join("card/keys"), table: d.join("image.txt") };
            Card { _d: d, files }
        }
        fn user(&self) -> PathBuf {
            self.files.dir.join("352441c2-3.keys")
        }
        fn put(&self, path: &Path, text: &str) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        fn load(&self, kind: KeyMap) -> Map {
            Map::load(kind, &game(), Profile::Both, &self.files)
        }
    }

    #[test]
    fn sha1_of_the_known_texts() {
        assert_eq!(sha1(b"abc"), SHA);
        assert_eq!(sha1(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "84983e441c3bd26ebaae4aa1f95129e5e54670f1");
        assert_eq!(sha1(&vec![b'a'; 1_000_000]), "34aa973cd4c4daa4f61eeb2bdbad27316534016f");
    }

    #[test]
    fn the_layouts_are_sound() {
        for (kind, width, keys) in [(KeyMap::Msx, 56, 92), (KeyMap::ColecoVision, 40, 17)] {
            let mut all: Vec<&str> = kind.rows().iter().flat_map(|r| r.iter().map(|k| k.0)).filter(|k| *k != NUM_CAPTION).collect();
            assert!(kind.rows().iter().all(|r| r.iter().map(|k| u32::from(k.1)).sum::<u32>() == width));
            assert_eq!(all.len(), keys);
            all.sort();
            all.dedup();
            assert_eq!(all.len(), keys, "a key twice");
            for p in [Profile::Both, Profile::Joystick, Profile::Keyboard] {
                assert!(kind.defaults(p).iter().all(|k| all.contains(k)), "a default out of the grid");
            }
        }
        assert_eq!((KeyMap::Msx.key("star"), KeyMap::ColecoVision.key("esc"), KeyMap::Msx.key(NUM_CAPTION)), (None, None, None));
    }

    #[test]
    fn each_button_takes_the_strongest_layer() {
        let c = Card::new("layers");
        let m = c.load(KeyMap::Msx);
        assert_eq!(m.base, MSX_BUTTONS.map(|b| b.1));
        assert!(!m.changed());
        c.put(&c.files.table, &format!("[sha1:{SHA}]\nx = z\ny = z\nstart = z\n"));
        c.put(&c.files.dir.join("table.txt"), "[352441c2-3]\ny = c\nstart = c\n");
        c.put(&c.user(), "start = v\n");
        let m = c.load(KeyMap::Msx);
        let key = |b: &str| m.key(at(KeyMap::Msx, b));
        assert_eq!((key("a"), key("x"), key("y"), key("start")), ("joy1+space", "z", "c", "v"));
        assert_eq!(m.changes.iter().flatten().count(), 1, "only the player's line is a change");
        // another game: none of it
        let other = Game { code: "00000000-3".into(), sha1: None };
        assert_eq!(Map::load(KeyMap::Msx, &other, Profile::Both, &c.files).base, MSX_BUTTONS.map(|b| b.1));
    }

    #[test]
    fn the_sections_of_a_table_as_the_core_reads_them() {
        let first = |text: &str| {
            let s = read(KeyMap::Msx, text.as_bytes(), Some(&game()));
            (s.layer[at(KeyMap::Msx, "x")], s.profile)
        };
        let s = format!("[sha1:{SHA}]");
        // a row of sections shares its lines, over a comment; a blank line ends the row
        assert_eq!(first(&format!("{s}\n# other dump\n[00000000-1]\nx = z\n")).0, Some("z"));
        assert_eq!(first(&format!("{s}\n\n[00000000-1]\nx = z\n")).0, None);
        assert_eq!(first(&format!("{s}\n\nx = z\n[00000000-1]\nx = c\n")).0, Some("z"));
        // an empty section is the default map; two of the game add up, the last line wins
        assert_eq!(first(&format!("{s}\n# default map\n\n[00000000-1]\nx = z\n")).0, None);
        assert_eq!(first(&format!("{s}\nx = z\n[352441c2-3]\nx = c\n")).0, Some("c"));
        // no other spelling of a section
        for bad in [format!("[sha1:{}]", SHA.to_uppercase()), "[ 352441c2-3 ]".into(), "[352441c2-3".into()] {
            assert_eq!(first(&format!("{bad}\nx = z\n")).0, None, "{bad}");
        }
        assert_eq!(first(&format!("{s}\nprofile = joystick\nprofile = other\n")).1, Some(Profile::Joystick));
        assert_eq!(first("x = z\n").0, None, "before any section");
    }

    #[test]
    fn a_bad_line_is_ignored_and_the_others_count() {
        let long = format!("y = {}n\n", " ".repeat(600));
        let text = format!("x=z # comment\n  start =\tc\r\nl1 = nokey\nselect = a\nrs_up = a\nnoequals\nprofile = joystick\nl3 = 2\0\n{long}r3 = jikkou");
        let s = read(KeyMap::Msx, text.as_bytes(), None);
        let set: Vec<_> = s.layer.iter().enumerate().filter_map(|(b, k)| k.map(|k| (MSX_BUTTONS[b].0, k))).collect();
        assert_eq!(set, [("x", "z"), ("start", "c"), ("r3", "jikkou")]);
        assert_eq!((s.profile, s.refused), (None, 5), "a profile only counts in a table");
        let s = read(KeyMap::ColecoVision, b"select = hash\nrs_up = none\nx = z\n", None);
        assert_eq!((s.layer.iter().flatten().count(), s.refused), (2, 1));
    }

    #[test]
    fn the_profile_changes_the_default_of_a_and_b() {
        let c = Card::new("profile");
        c.put(&c.files.table, "[352441c2-3]\nprofile = keyboard\n");
        let ab = |player: Profile, kind: KeyMap| {
            let m = Map::load(kind, &game(), player, &c.files);
            (m.key(0), m.key(1))
        };
        assert_eq!(ab(Profile::Both, KeyMap::Msx), ("space", "graph"), "the table's");
        assert_eq!(ab(Profile::Joystick, KeyMap::Msx), ("joy1", "joy2"), "the player's option wins");
        c.put(&c.files.dir.join("table.txt"), "[352441c2-3]\nprofile = both\n");
        assert_eq!(ab(Profile::Both, KeyMap::Msx), ("joy1+space", "joy2"), "the card's table over the image's");
        assert_eq!(ab(Profile::Keyboard, KeyMap::ColecoVision), ("fire1", "fire2"));
        assert_eq!(Profile::of_options("a = \"b\"\nbluemsx_lume_pad = \"keyboard\"\n"), Profile::Keyboard);
        assert_eq!(Profile::of_options(""), Profile::Both);
    }

    #[test]
    fn a_choice_is_saved_and_the_key_of_the_game_is_no_change() {
        let c = Card::new("save");
        let mut m = c.load(KeyMap::Msx);
        let (x, y) = (at(KeyMap::Msx, "x"), at(KeyMap::Msx, "y"));
        m.save(m.with(y, Some("graph"))).unwrap();
        m.save(m.with(x, Some("none"))).unwrap();
        assert_eq!(std::fs::read_to_string(c.user()).unwrap(), "x = none\ny = graph\n");
        assert_eq!(c.load(KeyMap::Msx), m, "read back the same");
        // the key that the button has anyway: the line goes instead of being written
        m.save(m.with(x, Some("m"))).unwrap();
        assert_eq!(std::fs::read_to_string(c.user()).unwrap(), "y = graph\n");
        m.save(m.with(y, None)).unwrap();
        assert!(!c.user().exists(), "nothing changed: no file");
        m.save(m.with(y, None)).unwrap();
    }

    #[test]
    fn an_unreadable_file_counts_as_absent() {
        let c = Card::new("unreadable");
        std::fs::create_dir_all(c.user()).unwrap();
        std::fs::create_dir_all(c.files.dir.join("table.txt")).unwrap();
        assert!(!c.load(KeyMap::Msx).changed());
        std::fs::remove_dir(c.user()).unwrap();
        c.put(&c.user(), &format!("x = z\n{}", "#\n".repeat(40_000)));
        assert!(!c.load(KeyMap::Msx).changed(), "too large to be ours");
        std::fs::write(c.user(), b"\xff\xfe\x00x = z\n\xff = q\nx = z\n").unwrap();
        assert_eq!(c.load(KeyMap::Msx).changes.iter().flatten().count(), 1);
    }

    #[test]
    fn a_failed_write_keeps_the_old_map() {
        let c = Card::new("fail");
        let mut m = c.load(KeyMap::Msx);
        // the folder cannot be made: a file has its name
        c.put(&c.files.dir, "in the way");
        assert!(m.save(m.with(2, Some("z"))).is_err());
        assert!(!m.changed());
        std::fs::remove_file(&c.files.dir).unwrap();
        m.save(m.with(2, Some("z"))).unwrap();
        // the file cannot be replaced nor removed
        std::fs::remove_file(c.user()).unwrap();
        std::fs::create_dir_all(c.user().join("full")).unwrap();
        for next in [m.with(3, Some("z")), m.with(2, None)] {
            assert!(m.save(next).is_err());
            assert_eq!((m.key(2), m.key(3)), ("z", "n"));
        }
        assert_eq!(std::fs::read_dir(&c.files.dir).unwrap().count(), 1, "no temporary left");
    }

    #[test]
    fn a_cut_during_the_write_leaves_the_old_map() {
        let c = Card::new("cut");
        let mut m = c.load(KeyMap::Msx);
        m.save(m.with(2, Some("z"))).unwrap();
        // the power went with the temporary half written, before the rename
        c.put(&c.files.dir.join(".352441c2-3.keys.tmp1"), "x = z\ny = gr");
        let mut again = c.load(KeyMap::Msx);
        assert_eq!(again, m);
        again.save(again.with(3, Some("graph"))).unwrap();
        assert_eq!(std::fs::read_to_string(c.user()).unwrap(), "x = z\ny = graph\n");
    }

    #[test]
    fn a_game_is_known_by_its_bytes_whatever_its_name_and_package() {
        let d = TestDir::create("lume-keymap-game");
        let put = |n: &str, b: &[u8]| {
            std::fs::write(d.join(n), b).unwrap();
            Game::of(&d.join(n))
        };
        assert_eq!(put("a.rom", b"abc"), Some(game()));
        assert_eq!(put("New Name.ROM", b"abc"), Some(game()));
        for packed in [false, true] {
            assert_eq!(put("a.zip", &crate::zipnames::one("In Side/Any.rom", b"abc", packed)), Some(game()), "{packed}");
        }
        assert_eq!(put("one.m3u", b"a.rom\n"), Some(game()));
        let two = put("two.m3u", b"a.rom\nNew Name.ROM\n").unwrap();
        assert!(two.sha1.is_none() && two.code.len() == 16);
        assert_eq!(put("a.7z", b"abc"), None, "its inside is not known");
        assert_eq!(Game::of(&d.join("missing.rom")), None);
        // the first name that the core opens, even with a type that the catalog does not list
        assert_eq!(put("sg.zip", &crate::zipnames::one("game.SG", b"abc", true)), Some(game()));
        assert_eq!(put("txt.zip", &crate::zipnames::one("game.txt", b"abc", true)), None);
        assert_eq!(put("list.zip", &crate::zipnames::one("game.m3u", b"abc", true)), None);
    }

    #[test]
    fn the_table_of_the_image_is_read() {
        let table = crate::testdir::repo().join("aports/lume-games/files/usr/share/lume/bluemsx-keys.txt");
        let text = std::fs::read_to_string(table).unwrap();
        let (mut kind, mut sections, mut maps) = (KeyMap::Msx, 0, 0);
        for line in text.lines() {
            if line.starts_with("# ") && line.ends_with(')') {
                // the title of an entry says its system
                kind = if line.ends_with("(colecovision)") { KeyMap::ColecoVision } else { KeyMap::Msx };
            }
            let Some(sha) = line.strip_prefix("[sha1:").and_then(|l| l.strip_suffix(']')) else { continue };
            let g = Game { code: "00000000-0".into(), sha1: Some(sha.into()) };
            let s = read(kind, text.as_bytes(), Some(&g));
            assert_eq!(s.refused, 0, "{line}");
            sections += 1;
            maps += usize::from(s.layer.iter().any(Option::is_some));
        }
        assert!(maps > 0 && maps < sections, "{maps} of {sections}");
    }

    /// The names in a table of the core's patch: `{ "name"` or `K("name"`.
    fn names(patch: &str, table: &str) -> Vec<String> {
        let at = patch.find(table).unwrap_or_else(|| panic!("no {table} in the patch"));
        let body = &patch[at..at + patch[at..].find("\n+};").unwrap()];
        let mut found: Vec<(usize, String)> = ["{ \"", "K(\""]
            .iter()
            .flat_map(|mark| body.match_indices(mark).map(|(i, m)| (i, body[i + m.len()..].split('"').next().unwrap().to_string())))
            .collect();
        found.sort();
        found.into_iter().map(|f| f.1).collect()
    }

    #[test]
    fn the_names_are_the_ones_of_the_core() {
        let patch = std::fs::read_to_string(crate::testdir::repo().join("aports/libretro-bluemsx/0011-lume-key-map.patch")).unwrap();
        let buttons = names(&patch, "} buttons[] = {");
        for (kind, table) in [(KeyMap::Msx, "msx_keys[] = {"), (KeyMap::ColecoVision, "coleco_keys[] = {")] {
            let mut core = names(&patch, table);
            let mut ours: Vec<String> = kind.rows().iter().flat_map(|r| r.iter().map(|k| k.0)).filter(|k| *k != NUM_CAPTION).map(String::from).collect();
            if kind == KeyMap::Msx {
                ours.extend(MSX_EXTRA.map(String::from));
            }
            core.sort();
            ours.sort();
            assert_eq!(ours, core, "{kind:?}");
            // the first 11 buttons of the core are the MSX's
            let mut core = if kind == KeyMap::Msx { buttons[..11].to_vec() } else { buttons.clone() };
            let mut ours: Vec<String> = kind.buttons().iter().map(|b| b.0.into()).collect();
            core.sort();
            ours.sort();
            assert_eq!(ours, core, "{kind:?}");
        }
    }
}
