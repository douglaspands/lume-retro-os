//! The Controls screens of the Lume menu (msx-core D11, 5.3; the approved prototype is
//! `docs/lume-launcher/prototipo/src/keys.js`): the list of the buttons, the choice of the key on
//! a grid and the confirmation of "Back to default". Pure state: a write comes back as the changes
//! to save, and the screen moves on when it is told how the write ended.
//!
//! What lume-menu draws is one line, without its command:
//!
//! ```text
//! list TITLE\tSCOPE|HINTS|BUTTON\tKEY\tFLAG|...|FOCUS     FLAG: c changed, r reset, o reset with
//!                                                         nothing to undo, or empty
//! board TITLE\tKEY|HINTS|CELL\tCELL...|...                the keyboard of the MSX, by rows
//! pad TITLE\tKEY|HINTS|CELL\tCELL...|...                  the keypad of the ColecoVision
//!      CELL   WIDTH KIND CAPTION, together ("4.Q")        KIND: . key, c in use now, s focused,
//!                                                         b both, = a caption
//!      HINTS  BUTTON\tWORD\tBUTTON\tWORD...
//! ```

use crate::gametext::{text, Text};
use crate::input::Nav;
use crate::keymap::{KeyMap, Layer, Map, Row, NUM_CAPTION};

/// The rows of the list on the screen at once.
pub const LIST_ROWS: usize = 7;

/// The screen that shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    List,
    Pick,
    /// "Back to default?"; `yes` is the focus
    Ask { yes: bool },
    /// the card did not take the change; `full`: it has no room
    Failed { full: bool },
}

/// What a press asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Stay(View),
    /// back to the Lume menu
    Leave,
    /// save these changes, then [`Screen::saved`]
    Save(Layer),
}

/// The focus on the grid; `x` is the column where the vertical move began, in half units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pos {
    r: usize,
    i: usize,
    x: i32,
}

fn is_key(k: &(&str, u8)) -> bool {
    k.0 != NUM_CAPTION
}

/// The middle of a key, in half units.
fn centre(row: Row, i: usize) -> i32 {
    row[..i].iter().map(|k| i32::from(k.1) * 2).sum::<i32>() + i32::from(row[i].1)
}

/// Where `key` is; a key that is not on the grid opens it on the first one.
fn find(rows: &[Row], key: &str) -> Pos {
    let at = rows.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(|k| k.0 == key)?)));
    let (r, i) = at.unwrap_or((0, 0));
    Pos { r, i, x: centre(rows[r], i) }
}

/// Left and Right go round the row; Up and Down go round the rows, to the key nearest to the
/// column where the vertical move began.
fn step(rows: &[Row], p: Pos, n: Nav) -> Pos {
    match n {
        Nav::Left | Nav::Right => {
            let row = rows[p.r];
            let mut i = p.i;
            loop {
                i = (i + if n == Nav::Right { 1 } else { row.len() - 1 }) % row.len();
                if is_key(&row[i]) {
                    return Pos { r: p.r, i, x: centre(row, i) };
                }
            }
        }
        Nav::Up | Nav::Down => {
            let r = (p.r + if n == Nav::Down { 1 } else { rows.len() - 1 }) % rows.len();
            let row = rows[r];
            // the first of the nearest ones
            let i = (0..row.len()).filter(|i| is_key(&row[*i])).min_by_key(|i| (centre(row, *i) - p.x).abs()).unwrap_or(0);
            Pos { r, i, x: p.x }
        }
        _ => p,
    }
}

/// The text on a key of the grid.
fn cap(lang: &str, key: &str) -> String {
    let t = |x| text(lang, x, "");
    match key {
        "joy1+space" => t(Text::KeysBoth),
        "none" => t(Text::KeysNone),
        "space" => t(Text::KeysSpace),
        "bs" => "BS".into(),
        "accent" => "Acc".into(),
        "numadd" => "+".into(),
        "minus" | "numsub" => "-".into(),
        "star" | "nummul" => "*".into(),
        "slash" | "numdiv" => "/".into(),
        "comma" | "numcomma" => ",".into(),
        "period" | "numperiod" => ".".into(),
        "equals" => "=".into(),
        "backslash" => "\\".into(),
        "lbracket" => "[".into(),
        "rbracket" => "]".into(),
        "semicolon" => ";".into(),
        "quote" => "'".into(),
        "backquote" => "`".into(),
        "hash" => "#".into(),
        "up" => "▲".into(),
        "down" => "▼".into(),
        "left" => "◀".into(),
        "right" => "▶".into(),
        _ => {
            if let Some(n) = key.strip_prefix("joy").or_else(|| key.strip_prefix("fire")) {
                return text(lang, Text::KeysButton, n);
            }
            if let Some(n) = key.strip_prefix("num") {
                return n.into();
            }
            capital(key)
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The full name of a key: a digit of the number pad is not the digit of the top row.
fn name(lang: &str, key: &str) -> String {
    match key {
        "up" | "down" | "left" | "right" => text(lang, Text::KeysArrow, &cap(lang, key)),
        _ if key.starts_with("num") => format!("Num {}", cap(lang, key)),
        _ => cap(lang, key),
    }
}

fn button(lang: &str, b: &str) -> String {
    match b.strip_prefix("rs_") {
        Some(way) => text(lang, Text::KeysStick, &cap(lang, way)),
        None => capital(b),
    }
}

/// The screens of the open game.
#[derive(Debug, Clone)]
pub struct Screen {
    map: Map,
    /// the focused row of the list; the last one is "Back to default"
    i: usize,
    pos: Pos,
}

impl Screen {
    pub fn new(map: Map) -> Screen {
        Screen { map, i: 0, pos: Pos { r: 0, i: 0, x: 0 } }
    }

    fn rows(&self) -> &'static [Row] {
        self.map.kind.rows()
    }

    /// The button under the focus of the list (None: "Back to default").
    fn focused(&self) -> Option<usize> {
        (self.i < self.map.base.len()).then_some(self.i)
    }

    /// The changes to save, or nothing to do when they are the ones there.
    fn save(&self, changes: Layer) -> Step {
        if changes == self.map.changes { Step::Stay(View::List) } else { Step::Save(changes) }
    }

    pub fn nav(&mut self, view: View, n: Nav) -> Step {
        let count = self.map.base.len() + 1;
        match (view, n) {
            (View::List, Nav::Up) => self.i = (self.i + count - 1) % count,
            (View::List, Nav::Down) => self.i = (self.i + 1) % count,
            (View::List, Nav::B) => return Step::Leave,
            (View::List, Nav::X) => return self.focused().map_or(Step::Stay(view), |b| self.save(self.map.with(b, None))),
            (View::List, Nav::A) => match self.focused() {
                Some(b) => {
                    self.pos = find(self.rows(), self.map.key(b));
                    return Step::Stay(View::Pick);
                }
                None if self.map.changed() => return Step::Stay(View::Ask { yes: false }),
                None => {}
            },
            (View::List, _) => {}
            (View::Pick, Nav::B) => return Step::Stay(View::List),
            (View::Pick, Nav::A) => {
                let key = self.rows()[self.pos.r][self.pos.i].0;
                return self.save(self.map.with(self.i, Some(key)));
            }
            (View::Pick, _) => self.pos = step(self.rows(), self.pos, n),
            // Yes on top, No below with the focus: the rule of every confirmation
            (View::Ask { .. }, Nav::Up) => return Step::Stay(View::Ask { yes: true }),
            (View::Ask { .. }, Nav::Down) => return Step::Stay(View::Ask { yes: false }),
            (View::Ask { yes: true }, Nav::A) => return Step::Save(vec![None; self.map.base.len()]),
            (View::Ask { .. } | View::Failed { .. }, Nav::A | Nav::B) => return Step::Stay(View::List),
            (View::Ask { .. } | View::Failed { .. }, _) => {}
        }
        Step::Stay(view)
    }

    /// Saves the changes that [`Screen::nav`] gave; the list follows, or why it could not.
    pub fn save_now(&mut self, changes: Layer) -> (View, std::io::Result<()>) {
        let r = self.map.save(changes);
        let view = match &r {
            Ok(()) => {
                if self.focused().is_none() {
                    // everything undone: the list from its top
                    self.i = 0;
                }
                View::List
            }
            Err(e) => View::Failed { full: e.raw_os_error() == Some(libc::ENOSPC) || e.kind() == std::io::ErrorKind::StorageFull },
        };
        (view, r)
    }

    /// What lume-menu draws: its command and the line.
    pub fn command(&self, view: View, lang: &str) -> String {
        let t = |x| text(lang, x, "");
        let (back, choose) = (format!("B\t{}", t(Text::HintBack)), format!("A\t{}", t(Text::HintSelect)));
        match view {
            View::List => {
                let changed = self.map.changed();
                let row = |(b, id): (usize, &(&str, &str))| {
                    let flag = if self.map.changes[b].is_some() { "c" } else { "" };
                    format!("{}\t{}\t{flag}", button(lang, id.0), name(lang, self.map.key(b)))
                };
                let mut hints = Vec::new();
                if self.focused().is_some_and(|b| self.map.changes[b].is_some()) {
                    hints.push(format!("X\t{}", t(Text::KeysDefault)));
                }
                hints.push(back);
                match self.focused() {
                    Some(_) => hints.push(format!("A\t{}", t(Text::KeysChange))),
                    None if changed => hints.push(choose),
                    None => {}
                }
                let mut parts = vec![format!("{}\t{}", t(Text::KeysTitle), t(Text::KeysScope)), hints.join("\t")];
                parts.extend(self.map.kind.buttons().iter().enumerate().map(row));
                parts.push(format!("{}\t\t{}", t(Text::KeysReset), if changed { "r" } else { "o" }));
                parts.push(self.i.to_string());
                format!("keys list {}", parts.join("|"))
            }
            View::Pick => {
                let rows = self.rows();
                let now = self.map.key(self.i);
                let at = rows[self.pos.r][self.pos.i].0;
                let cell = |k: &(&str, u8)| {
                    let kind = match (is_key(k), k.0 == at, k.0 == now) {
                        (false, ..) => return format!("{}=Num", k.1),
                        (_, true, true) => 'b',
                        (_, true, false) => 's',
                        (_, false, true) => 'c',
                        _ => '.',
                    };
                    format!("{}{kind}{}", k.1, cap(lang, k.0))
                };
                let title = text(lang, Text::KeysFor, &button(lang, self.map.kind.buttons()[self.i].0));
                let mut parts = vec![format!("{title}\t{}", name(lang, at)), format!("◀▶▲▼\t{}\t{back}\t{choose}", t(Text::KeysMove))];
                parts.extend(rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join("\t")));
                format!("keys {} {}", if self.map.kind == KeyMap::Msx { "board" } else { "pad" }, parts.join("|"))
            }
            // the sheets of the menu: `title\t\tline|item|...|focus`
            View::Ask { yes } => {
                format!("menu {}\t\t{}|{}|{}|{}", t(Text::KeysAskT), t(Text::KeysAskX), t(Text::Yes), t(Text::No), u8::from(!yes))
            }
            View::Failed { full } => {
                let (title, line) = if full { (Text::CardFullT, Text::KeysFullX) } else { (Text::CouldNotSave, Text::KeysFailX) };
                format!("menu {}\t\t{}|{}|0", t(title), t(line), t(Text::Ok))
            }
        }
    }
}

/// A game open in the screens, over the files of `dir` (the player's and the card's table) and no
/// table of the image: for the tests of every crate.
pub fn sample(kind: KeyMap, dir: &std::path::Path) -> Screen {
    let game = crate::keymap::Game { code: "00000000-1".into(), sha1: None };
    let files = crate::keymap::Files { dir: dir.into(), table: dir.join("none") };
    Screen::new(Map::load(kind, &game, Default::default(), &files))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;
    use Nav::*;

    /// Presses on a screen as lume-run does, each write saved at once.
    struct Hand {
        s: Screen,
        view: View,
        left: bool,
    }

    impl Hand {
        fn new(kind: KeyMap, d: &TestDir) -> Hand {
            Hand { s: sample(kind, d), view: View::List, left: false }
        }
        fn press(&mut self, keys: &[Nav]) -> &mut Hand {
            for n in keys {
                match self.s.nav(self.view, *n) {
                    Step::Stay(v) => self.view = v,
                    Step::Leave => self.left = true,
                    Step::Save(c) => self.view = self.s.save_now(c).0,
                }
            }
            self
        }
        fn line(&self, lang: &str) -> String {
            self.s.command(self.view, lang)
        }
    }

    fn user(d: &TestDir) -> String {
        std::fs::read_to_string(d.join("00000000-1.keys")).unwrap_or_default()
    }

    #[test]
    fn every_key_is_reached_from_every_key() {
        for kind in [KeyMap::Msx, KeyMap::ColecoVision] {
            let rows = kind.rows();
            let keys: Vec<(usize, usize)> = rows.iter().enumerate().flat_map(|(r, row)| (0..row.len()).filter(|i| is_key(&row[*i])).map(move |i| (r, i))).collect();
            for start in &keys {
                let mut seen = vec![*start];
                let mut next = 0;
                while next < seen.len() {
                    let (r, i) = seen[next];
                    next += 1;
                    for n in [Up, Down, Left, Right] {
                        let p = step(rows, Pos { r, i, x: centre(rows[r], i) }, n);
                        assert!(is_key(&rows[p.r][p.i]), "the caption took the focus");
                        if !seen.contains(&(p.r, p.i)) {
                            seen.push((p.r, p.i));
                        }
                    }
                }
                assert_eq!(seen.len(), keys.len(), "{kind:?} from {start:?}");
            }
        }
    }

    #[test]
    fn a_vertical_move_keeps_its_column() {
        let rows = KeyMap::Msx.rows();
        let at = |p: Pos| rows[p.r][p.i].0;
        // down through the wide space and back: the same key
        let mut p = find(rows, "x");
        for want in ["code", "num1", "joy1+space"] {
            p = step(rows, p, Down);
            assert_eq!(at(p), want);
        }
        for _ in 0..3 {
            p = step(rows, p, Up);
        }
        assert_eq!(at(p), "x");
        // a move to the side starts a new column, and goes round over the caption
        assert_eq!(at(step(rows, find(rows, "num0"), Left)), "numperiod");
        assert_eq!(at(step(rows, find(rows, "numperiod"), Right)), "num0");
        assert_eq!(at(find(rows, "jikkou")), "joy1+space", "a key out of the grid");
    }

    #[test]
    fn the_list_of_the_msx_in_three_languages() {
        let d = TestDir::create("lume-keyscreen-list");
        for (lang, line) in [
            ("pt", "keys list Controles\tSó neste jogo|B\tVoltar\tA\tAlterar|A\tBotão 1 + espaço\t|B\tBotão 2\t|X\tM\t|Y\tN\t|Start\tF1\t|L1\tF2\t|R1\tF3\t|L2\tF4\t|R2\tF5\t|L3\t1\t|R3\tEnter\t|Voltar ao padrão\t\to|0"),
            ("en", "keys list Controls\tThis game only|B\tBack\tA\tChange|A\tButton 1 + space\t|B\tButton 2\t|X\tM\t|Y\tN\t|Start\tF1\t|L1\tF2\t|R1\tF3\t|L2\tF4\t|R2\tF5\t|L3\t1\t|R3\tEnter\t|Back to default\t\to|0"),
            ("es", "keys list Controles\tSolo en este juego|B\tVolver\tA\tCambiar|A\tBotón 1 + espacio\t|B\tBotón 2\t|X\tM\t|Y\tN\t|Start\tF1\t|L1\tF2\t|R1\tF3\t|L2\tF4\t|R2\tF5\t|L3\t1\t|R3\tEnter\t|Restablecer controles\t\to|0"),
        ] {
            assert_eq!(Hand::new(KeyMap::Msx, &d).line(lang), line);
        }
        let l = Hand::new(KeyMap::ColecoVision, &d).line("pt");
        assert!(l.contains("|A\tBotão 1\t|") && l.contains("|Select\t*\t|") && l.contains("|R1\t#\t|") && l.contains("|R3\tBotão 4\t|Analógico direito ▲\t7\t|"), "{l}");
    }

    #[test]
    fn a_key_is_chosen_undone_with_x_and_the_same_key_is_no_change() {
        let d = TestDir::create("lume-keyscreen-pick");
        let mut h = Hand::new(KeyMap::Msx, &d);
        h.press(&[Down, Down, A]);
        assert_eq!(h.view, View::Pick, "on the key in use");
        assert!(h.line("en").starts_with("keys board Key for X\tM|◀▶▲▼\tMove\tB\tBack\tA\tSelect|20.Button 1 + space\t12.Button 1\t"));
        assert!(h.line("en").contains("\t4bM\t"));
        h.press(&[X]);
        assert!(h.line("en").contains("\t4bM\t"), "X does nothing on the grid");
        h.press(&[Right]);
        assert!(h.line("en").contains("\t4cM\t4s,\t"));
        // B leaves the key as it was
        h.press(&[B]);
        assert_eq!((h.view, user(&d)), (View::List, String::new()));
        h.press(&[A, Right, A]);
        assert_eq!((h.view, user(&d).as_str()), (View::List, "x = comma\n"));
        assert!(h.line("pt").contains("|X\tPadrão\tB\tVoltar\tA\tAlterar|") && h.line("pt").contains("|X\t,\tc|"));
        // the default key chosen: no line; then X on a changed button; X on another does nothing
        h.press(&[A, Left, A]);
        assert_eq!(user(&d), "");
        h.press(&[A, Down, A]);
        assert_ne!(user(&d), "");
        h.press(&[Down, X]);
        assert_ne!(user(&d), "");
        h.press(&[Up, X]);
        assert_eq!(user(&d), "");
        h.press(&[B]);
        assert!(h.left);
    }

    #[test]
    fn back_to_default_asks_with_the_focus_on_no() {
        let d = TestDir::create("lume-keyscreen-reset");
        let mut h = Hand::new(KeyMap::ColecoVision, &d);
        // the list goes round; with nothing to undo the row does nothing and has no A
        h.press(&[Up, A]);
        assert_eq!(h.view, View::List);
        assert!(h.line("en").starts_with("keys list Controls\tThis game only|B\tBack|") && h.line("en").ends_with("|Back to default\t\to|16"));
        h.press(&[X, Down, A, Up, A, Up]);
        assert_eq!(user(&d).lines().count(), 1);
        assert!(h.line("en").ends_with("|Back to default\t\tr|16") && h.line("en").contains("|B\tBack\tA\tSelect|"));
        h.press(&[A]);
        assert_eq!(h.line("pt"), "menu Voltar ao padrão?\t\tAs trocas feitas neste jogo serão desfeitas.|Sim|Não|1");
        h.press(&[A]);
        assert_eq!((h.view, user(&d).lines().count()), (View::List, 1), "No");
        h.press(&[A, Up, B]);
        assert_eq!((h.view, user(&d).lines().count()), (View::List, 1), "B is No");
        h.press(&[A, Up, Down, Up, A]);
        assert_eq!((h.view, h.s.i, user(&d)), (View::List, 0, String::new()));
    }

    #[test]
    fn a_failed_write_is_told_and_changes_nothing() {
        let d = TestDir::create("lume-keyscreen-fail");
        let mut h = Hand::new(KeyMap::Msx, &d);
        std::fs::create_dir_all(d.join("00000000-1.keys/x")).unwrap();
        let before = h.line("en");
        h.press(&[A, Down, A]);
        assert_eq!(h.view, View::Failed { full: false });
        assert_eq!(h.line("en"), "menu Could not save\t\tThe card did not take the change. The key stays as it was.|OK|0");
        h.press(&[Up, A]);
        assert_eq!(h.line("en"), before);
        for lang in ["pt", "en", "es"] {
            assert!(h.s.command(View::Failed { full: true }, lang).starts_with("menu "));
        }
    }

    #[test]
    fn the_names_of_the_keys() {
        assert_eq!(["num7", "numdiv", "numperiod"].map(|k| name("pt", k)), ["Num 7", "Num /", "Num ."]);
        assert_eq!(["up", "accent", "bs", "backslash", "torikeshi", "q"].map(|k| name("pt", k)), ["Seta ▲", "Acc", "BS", "\\", "Torikeshi", "Q"]);
        for kind in [KeyMap::Msx, KeyMap::ColecoVision] {
            for (k, _) in kind.rows().iter().flat_map(|r| r.iter()) {
                assert!(!cap("es", k).is_empty() && !cap("es", k).contains(['|', '\t']), "{k}");
            }
        }
    }
}
