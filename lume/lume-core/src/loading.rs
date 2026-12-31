//! The loading screens with a progress bar (launcher-adjustments 5.3, P-100): what every
//! drawer of them shares, with no font and no screen. Approved in the prototype on 2026-12-11
//! (`docs/lume-launcher/prototipo/carregamento.html`, ruler in design-das-telas.md, "Telas de
//! carregamento com barra de progresso").
//!
//! - [`text`]: the `ld_*` texts of the prototype (and `off1`, `reboot1`) in en, pt and es; the
//!   progress files carry only these keys (progress.rs).
//! - [`lines`]: a [`Progress`] at a given uptime as the bar's fill and the three lines under it
//!   (the step, the number, the bytes); a running bar by steps fills smoothly and is redrawn
//!   every [`SMOOTH_FRAME`] (task 16.7).
//! - [`layout`]: the rectangles of each screen at any size, from the prototype's CSS (1 em =
//!   16 px at 640x480; the block centred). The same numbers for every drawer: lume-ui's Canvas
//!   (the long tasks), lume-menu's software painter (the screens between programs) and the boot
//!   splash (11.2).
//! - [`Colors`]: the theme's colors of these screens, which lume-ui leaves on the card
//!   (`screen-colors`) for the drawers that do not read themes.
//! - [`GameInfo`]: the game being opened or closed (name, console, cover), which lume-ui leaves
//!   in the runtime folder for the screens drawn after it exits.

use std::path::{Path, PathBuf};

use crate::gameid::Card;
use crate::progress::{Bar, Label, Progress, State};

// ---- texts ----

/// The texts of the screens: (key, en, pt, es). The keys are the prototype's (`src/i18n.js`);
/// `off1` and `reboot1` are the system menu's "Shutting down…" and "Restarting…".
const TEXTS: &[(&str, &str, &str, &str)] = &[
    ("ld_b1", "Starting the system", "Iniciando o sistema", "Iniciando el sistema"),
    ("ld_b2", "Mounting the card", "Montando o cartão", "Montando la tarjeta"),
    ("ld_b3", "Starting services", "Iniciando os serviços", "Iniciando los servicios"),
    ("ld_b4", "Opening the launcher", "Abrindo o launcher", "Abriendo el launcher"),
    ("ld_l1", "Opening the emulator", "Abrindo o emulador", "Abriendo el emulador"),
    ("ld_l2", "Loading the game", "Carregando o jogo", "Cargando el juego"),
    ("ld_l3", "Starting the game", "Iniciando o jogo", "Iniciando el juego"),
    ("ld_away", "Catching up on the time away", "Passando o tempo fora", "Pasando el tiempo fuera"),
    ("ld_lread", "Reading the game", "Lendo o jogo", "Leyendo el juego"),
    ("ld_e1", "Saving the game", "Salvando o jogo", "Guardando el juego"),
    ("ld_e2", "Writing to the card", "Gravando no cartão", "Escribiendo en la tarjeta"),
    ("ld_e3", "Back to the launcher", "Voltando ao launcher", "Volviendo al launcher"),
    ("ld_p1", "Closing apps", "Fechando os apps", "Cerrando las apps"),
    // a card 2 that takes long to write what it has (second-card D21): the line under the bar too
    ("ld_p2", "Writing to card 2…", "Gravando no cartão 2…", "Escribiendo en la tarjeta 2…"),
    ("ld_nohold", "Do not hold the power button.", "Não segure o botão de energia.", "No pulses el botón de encendido."),
    ("ld_p3", "Unmounting the card", "Desmontando o cartão", "Desmontando la tarjeta"),
    ("ld_ttrim", "Optimizing the card", "Otimizando o cartão", "Optimizando la tarjeta"),
    ("ld_tindex", "Refreshing the lists", "Atualizando as listas", "Actualizando las listas"),
    // Lume built on the card of slot 2 (launcher-adjustments 20.1): the title and its 4 steps
    ("ld_tcard2", "Installing on card 2", "Instalando no cartão 2", "Instalando en la tarjeta 2"),
    ("ld_c1", "Writing the boot area", "Gravando a área de boot", "Escribiendo el área de arranque"),
    ("ld_c2", "Copying the system", "Copiando o sistema", "Copiando el sistema"),
    ("ld_c3", "Creating the games partition", "Criando a partição de jogos", "Creando la partición de juegos"),
    ("ld_c4", "Verifying card 2", "Conferindo o cartão 2", "Comprobando la tarjeta 2"),
    // card 2 formatted for games (second-card D16): the title and its 3 steps
    ("ld_tformat2", "Formatting card 2", "Formatando o cartão 2", "Formateando la tarjeta 2"),
    ("ld_f1", "Creating the partition", "Criando a partição", "Creando la partición"),
    ("ld_f2", "Verifying card 2", "Conferindo o cartão 2", "Comprobando la tarjeta 2"),
    ("ld_f3", "Creating the folders", "Criando as pastas", "Creando las carpetas"),
    ("ld_part", "Partition", "Partição", "Partición"),
    ("ld_folder", "Folder", "Pasta", "Carpeta"),
    ("ld_step", "Step", "Etapa", "Paso"),
    ("ld_of", "of", "de", "de"),
    ("ld_wait", "Please wait…", "Aguarde…", "Espera…"),
    ("ld_keepon", "Do not turn off the device.", "Não desligue o aparelho.", "No apagues el equipo."),
    ("ld_r2", "console", "console", "consola"),
    ("off1", "Shutting down…", "Desligando…", "Apagando…"),
    ("reboot1", "Restarting…", "Reiniciando…", "Reiniciando…"),
];

/// The text of `key` in `lang` (en for any other language); the key itself when unknown.
pub fn text(lang: &str, key: &str) -> String {
    match TEXTS.iter().find(|t| t.0 == key) {
        Some(&(_, en, pt, es)) => match lang {
            "pt" => pt,
            "es" => es,
            _ => en,
        }
        .to_string(),
        None => key.to_string(),
    }
}

/// Every key of the texts (the tests check the three languages and the font).
pub fn text_keys() -> impl Iterator<Item = &'static str> {
    TEXTS.iter().map(|t| t.0)
}

/// The title of a long task when its file names none.
pub fn task_title(task: &str) -> &'static str {
    match task {
        "trim" => "ld_ttrim",
        "index" => "ld_tindex",
        "card2" => "ld_tcard2",
        "format2" => "ld_tformat2",
        _ => "ld_wait",
    }
}

/// The long tasks: their screen is drawn by the launcher while it runs (screen 5), and each one
/// has a writer, all in the lume-card service: `trim`, `card2` (Lume built on the card of slot 2,
/// launcher-adjustments 20.2) and `format2` (that card formatted for games, second-card D16). The tasks `fsck`, `push` and `migrate` were
/// dropped (lume-integration 3.4, decision 5: nothing ever wrote them, and the check of the card
/// runs in the initramfs, with no `/run`). `index` is no task of a file: the launcher draws its
/// own screen while it rebuilds the game lists (`loading::lines(.., "index", ..)`); it joins this
/// list when `lume-index` publishes a progress file, which is a change of its own.
pub const LONG_TASKS: [&str; 3] = ["trim", "card2", "format2"];

// ---- the lines under the bar ----

/// What the bar and the lines under it show.
#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    /// the filled share of the bar (0 to 1); None for the indeterminate bar
    pub fill: Option<f32>,
    /// the fill moves with the clock (a running bar by steps, task 16.7): the drawer redraws
    /// the bar every [`SMOOTH_FRAME`] while it shows, even when the file did not change
    pub moving: bool,
    /// the step, at the left (muted)
    pub text: String,
    /// at the right (fg): `2/3` for a named step, `50%` by bytes, empty otherwise
    pub num: String,
    /// `270 MB of 540 MB` by bytes, what not to do while card 2 is written at the power off, empty
    /// otherwise (the line keeps its height)
    pub bytes: String,
}

/// A size in MB with the decimal mark of the language: one decimal below 10 MB.
pub fn size_text(bytes: u64, lang: &str) -> String {
    let mb = bytes as f64 / 1e6;
    let (dec, group) = if lang == "en" { ('.', ',') } else { (',', '.') };
    let s = if mb < 10.0 { format!("{mb:.1}") } else { format!("{mb:.0}") };
    let (int, frac) = s.split_once('.').map_or((s.as_str(), None), |(i, f)| (i, Some(f)));
    // thousands grouped from 10 000 MB (the prototype's Intl formats; 4 digits stay whole)
    let int = if int.len() > 4 {
        let mut out = String::new();
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                out.push(group);
            }
            out.push(c);
        }
        out
    } else {
        int.to_string()
    };
    match frac {
        Some(f) => format!("{int}{dec}{f} MB"),
        None => format!("{int} MB"),
    }
}

/// How often a drawer redraws a moving bar by steps ([`Lines::moving`], task 16.7): 10 frames a
/// second, enough for a bar that slows down as it goes, little for the CPU and the battery.
pub const SMOOTH_FRAME: std::time::Duration = std::time::Duration::from_millis(100);

// ---- the last run of the bar (task 16.9) ----

/// When a wait ends, the bar runs from where it is to full in this many milliseconds, and only
/// then does the next screen show (user's decision, 2026-12-14). Every drawer uses it: the
/// lume-menu screens, the launcher's own, and the boot splash (lume-splash.c, FINISH_MS, kept
/// equal by tests/unit/test_lume_splash.py).
pub const FINISH_MS: u64 = 250;

/// The frames of that last run: 25 a second, six frames in the 0.25 s.
pub const FINISH_FRAME: std::time::Duration = std::time::Duration::from_millis(40);

/// The longest a program waits for the screen before it to show the full bar (the launcher's
/// first frame after the splash or the end of a game): the run and a little slack. A screen
/// that is gone (no splash in the vm, the R2 console, a failure) never makes it wait longer.
pub const FINISH_WAIT: std::time::Duration = std::time::Duration::from_millis(FINISH_MS + 50);

/// The full bar stays on the screen at least this long before the next picture (a frame of the
/// panel at 60 Hz and a little more): a frame drawn into a buffer is not yet on the panel.
pub const FULL_SHOWN: std::time::Duration = std::time::Duration::from_millis(20);

/// The fill `elapsed_ms` into the last run that started at `from`: a straight run to 1 in
/// [`FINISH_MS`], then 1. Never backwards (a `from` past 1 stays 1).
pub fn finish_fill(from: f32, elapsed_ms: u64) -> f32 {
    let from = if from.is_nan() { 0.0 } else { from.clamp(0.0, 1.0) };
    if elapsed_ms >= FINISH_MS {
        return 1.0;
    }
    from + (1.0 - from) * elapsed_ms as f32 / FINISH_MS as f32
}

/// The last run of a bar: from the fill on the screen when the wait ended (`from`), started at
/// `start_ms` (any millisecond clock the drawer keeps, the same for every call).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finish {
    pub from: f32,
    pub start_ms: u64,
}

impl Finish {
    /// From the fill drawn last (None, the indeterminate bar: from empty).
    pub fn new(from: Option<f32>, start_ms: u64) -> Finish {
        Finish { from: from.unwrap_or(0.0).clamp(0.0, 1.0), start_ms }
    }

    pub fn fill(&self, now_ms: u64) -> f32 {
        finish_fill(self.from, now_ms.saturating_sub(self.start_ms))
    }

    /// The bar is full: the next screen may show.
    pub fn full(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.start_ms) >= FINISH_MS
    }

    /// How long until full.
    pub fn left(&self, now_ms: u64) -> std::time::Duration {
        std::time::Duration::from_millis((self.start_ms + FINISH_MS).saturating_sub(now_ms))
    }

    /// `l` with the run's fill at `now_ms`: moving until full (the drawer redraws every
    /// [`FINISH_FRAME`]), then still at 1.
    pub fn apply(&self, mut l: Lines, now_ms: u64) -> Lines {
        l.fill = Some(self.fill(now_ms));
        l.moving = !self.full(now_ms);
        l
    }
}

/// The bar and its lines for `p` of the task `task` in `lang` at the uptime `now_cs`
/// ([`crate::progress::uptime_cs`]; the prototype's `model()`). A running bar by steps fills
/// smoothly ([`Progress::fill_at`], task 16.7): from (k-1)/n towards k/n at the step's
/// expected pace, full only at done; the number stays `k/n`.
pub fn lines(p: &Progress, lang: &str, task: &str, now_cs: u64) -> Lines {
    let t = |k: &str| text(lang, k);
    let counted = |unit: &str| format!("{} {} {} {}", t(unit), p.step, t("ld_of"), p.total);
    let label = match &p.label {
        Label::Step(k) => t(k),
        Label::Unit(u) => counted(u),
    };
    let fill = p.fill_at(task, now_cs).map(|f| f.clamp(0.0, 1.0));
    match p.bar {
        Bar::Steps => {
            let num = match &p.label {
                Label::Step(_) => format!("{}/{}", p.step, p.total),
                Label::Unit(_) => String::new(),
            };
            let moving = p.state == State::Run && p.total > 0;
            Lines { fill, moving, text: label, num, bytes: String::new() }
        }
        Bar::Bytes => {
            let pct = (fill.unwrap_or(0.0) * 100.0).round() as u32;
            let done = if p.state == State::Done { p.bytes_total } else { p.bytes };
            Lines { fill, moving: false, text: label, num: format!("{pct}%"), bytes: format!("{} {} {}", size_text(done, lang), t("ld_of"), size_text(p.bytes_total, lang)) }
        }
        Bar::Indet => {
            let bytes = if p.label == Label::Step("ld_p2".into()) { t("ld_nohold") } else { String::new() };
            Lines { fill: if p.state == State::Done { Some(1.0) } else { None }, moving: false, text: label, num: String::new(), bytes }
        }
    }
}

/// The first step of a screen before its file exists (the drawer starts before the task),
/// started at the uptime `since_cs` (when the drawer started: the step's time runs from there).
pub fn first(task: &str, since_cs: u64) -> Progress {
    let mut p = match task {
        "load" => Progress::steps(1, 3, "ld_l1"),
        "exit" => Progress::steps(1, 3, "ld_e1"),
        "power" => Progress::steps(1, 3, "ld_p1"),
        _ => Progress::steps(1, 4, "ld_b1"),
    };
    p.t = since_cs;
    p
}

// ---- the screens and their layout ----

/// What a screen shows above its bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// 1. the system start (the splash of task 11.2): the wordmark
    Boot,
    /// 2 and 3. a game opening or closing: the cover, its name and its console
    /// (`mark`: its card, "SD1" or "SD2", when both cards have it; drawn after the name, never cut)
    Game { name: String, system: String, mark: Option<Card> },
    /// 4. power off or restart: the power symbol and "Shutting down…" or "Restarting…"
    Power { reboot: bool },
    /// 5. a long task: its title (a text key) and "Do not turn off the device."
    Task { title: String },
}

/// The four arrangements of the column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Boot,
    Game,
    Power,
    Task,
}

impl Screen {
    pub fn kind(&self) -> Kind {
        match self {
            Screen::Boot => Kind::Boot,
            Screen::Game { .. } => Kind::Game,
            Screen::Power { .. } => Kind::Power,
            Screen::Task { .. } => Kind::Task,
        }
    }

    /// The title line in `lang` (None: the screen has none).
    pub fn title(&self, lang: &str) -> Option<String> {
        match self {
            Screen::Boot => None,
            Screen::Game { name, .. } => Some(name.clone()),
            Screen::Power { reboot } => Some(text(lang, if *reboot { "reboot1" } else { "off1" })),
            Screen::Task { title } => Some(text(lang, title)),
        }
    }

    /// What follows the title in the accent color, whole even when the title is cut.
    pub fn suffix(&self) -> Option<String> {
        match self {
            Screen::Game { mark: Some(c), .. } => Some(format!("({})", c.sd())),
            _ => None,
        }
    }
}

/// The room between a game's name and its card's suffix, of the size of the text (prototype:
/// `gap: .35em`).
pub const SUFFIX_GAP: f32 = 0.35;

/// A rectangle in pixels (fractions kept: the ruler's numbers are fractional).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

/// The prototype's sizes, in em (1 em = 16 px at 640x480; the text lines' margins are em of
/// their own 19.2 px font, already converted here).
pub mod em {
    /// the bar: 24 x 0.75 em, 1.5 em under what is above it
    pub const BAR_W: f32 = 24.0;
    pub const BAR_H: f32 = 0.75;
    pub const BAR_TOP: f32 = 1.5;
    /// the lines under the bar: 19.2 px (`--fs-s`), line height 1.25; the step line 0.5 em of
    /// its font (9.6 px) under the bar, the bytes line right under it
    pub const SMALL_PX: f32 = 1.2;
    pub const LINE_H: f32 = 1.5;
    pub const INFO_TOP: f32 = 0.6;
    /// the room between the step text and the number (1 em of the 19.2 px font)
    pub const NUM_GAP: f32 = 1.2;
    /// the title: 28 px (`--fs-l`), line height 1.2, 0.55 em of its font above it
    pub const TITLE_PX: f32 = 1.75;
    pub const TITLE_H: f32 = 2.1;
    pub const TITLE_TOP: f32 = 0.9625;
    /// the side padding of the screen (the title's room is the width less 2 x 2 em)
    pub const PAD: f32 = 2.0;
    /// boot: the wordmark, 56 px weight 800, line height 1.1, letters 0.03 em apart; the
    /// accent dot 0.42 em of it, 0.3 em before the word
    pub const LOGO_PX: f32 = 3.5;
    pub const LOGO_H: f32 = 3.85;
    /// game: the cover 6.5 x 8.5 em, corners of the theme's radius_tile (0.5 em)
    pub const COVER_W: f32 = 6.5;
    pub const COVER_H: f32 = 8.5;
    pub const COVER_RADIUS: f32 = 0.5;
    /// power: the symbol, 3.5 em square
    pub const ICON: f32 = 3.5;
    /// task: "Do not turn off the device." 1.2 em of its font (23.04 px) under the bytes
    pub const NOTE_TOP: f32 = 1.44;
}

/// The rectangles of one screen. The texts' areas are their line boxes: a drawer centres the
/// text in its line height (and horizontally in the screen for the title, the subtitle and the
/// note); the step text starts at `info.x`, the number ends at `info.right()`.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// pixels of 1 em
    pub em: f32,
    pub logo: Option<Area>,
    pub cover: Option<Area>,
    pub icon: Option<Area>,
    pub title: Option<Area>,
    pub sub: Option<Area>,
    pub bar: Area,
    pub info: Area,
    pub bytes: Area,
    pub note: Option<Area>,
}

impl Layout {
    pub fn small_px(&self) -> f32 {
        em::SMALL_PX * self.em
    }
    pub fn title_px(&self) -> f32 {
        em::TITLE_PX * self.em
    }
    pub fn logo_px(&self) -> f32 {
        em::LOGO_PX * self.em
    }
    pub fn num_gap(&self) -> f32 {
        em::NUM_GAP * self.em
    }
    pub fn cover_radius(&self) -> f32 {
        em::COVER_RADIUS * self.em
    }
    pub fn bar_radius(&self) -> f32 {
        self.bar.h / 2.0
    }
}

/// The layout of a screen of `kind` on a `w x h` screen: the prototype's column, centred.
pub fn layout(kind: Kind, w: f32, h: f32) -> Layout {
    let e = (w / 640.0).min(h / 480.0) * 16.0;
    // (part, margin above, height), top to bottom
    #[derive(PartialEq, Clone, Copy)]
    enum P {
        Logo,
        Cover,
        Icon,
        Title,
        Sub,
        Bar,
        Info,
        Bytes,
        Note,
    }
    let mut parts: Vec<(P, f32, f32)> = match kind {
        Kind::Boot => vec![(P::Logo, 0.0, em::LOGO_H)],
        Kind::Game => vec![(P::Cover, 0.0, em::COVER_H), (P::Title, em::TITLE_TOP, em::TITLE_H), (P::Sub, 0.0, em::LINE_H)],
        Kind::Power => vec![(P::Icon, 0.0, em::ICON), (P::Title, em::TITLE_TOP, em::TITLE_H)],
        Kind::Task => vec![(P::Title, em::TITLE_TOP, em::TITLE_H)],
    };
    parts.extend([(P::Bar, em::BAR_TOP, em::BAR_H), (P::Info, em::INFO_TOP, em::LINE_H), (P::Bytes, 0.0, em::LINE_H)]);
    if kind == Kind::Task {
        parts.push((P::Note, em::NOTE_TOP, em::LINE_H));
    }
    let total: f32 = parts.iter().map(|(_, m, ph)| (m + ph) * e).sum();
    let mut y = (h - total) / 2.0;
    let bar_w = (em::BAR_W * e).min(w - 2.0 * em::PAD * e);
    let col = |pw: f32| ((w - pw) / 2.0, pw);
    let room = (em::PAD * e, w - 2.0 * em::PAD * e);
    let mut l = Layout { em: e, logo: None, cover: None, icon: None, title: None, sub: None, bar: Area::default(), info: Area::default(), bytes: Area::default(), note: None };
    for (p, m, ph) in parts {
        y += m * e;
        let ph = ph * e;
        let at = |(x, pw): (f32, f32)| Area { x, y, w: pw, h: ph };
        match p {
            P::Logo => l.logo = Some(at((0.0, w))),
            P::Cover => l.cover = Some(at(col(em::COVER_W * e))),
            P::Icon => l.icon = Some(at(col(em::ICON * e))),
            P::Title => l.title = Some(at(room)),
            P::Sub => l.sub = Some(at(room)),
            P::Bar => l.bar = at(col(bar_w)),
            P::Info => l.info = at(col(bar_w)),
            P::Bytes => l.bytes = at(col(bar_w)),
            P::Note => l.note = Some(at(room)),
        }
        y += ph;
    }
    l
}

/// The run of the indeterminate bar: 1.6 s from the left edge to past the right one.
pub const INDET_PERIOD: std::time::Duration = std::time::Duration::from_millis(1600);
/// How often the indeterminate bar is drawn while it shows (30 frames a second).
pub const INDET_FRAME: std::time::Duration = std::time::Duration::from_millis(33);

/// The indeterminate bar's segment at `phase` (0 to 1 of the period): 30% of the bar, from
/// -30% to 100% of it, cut to the bar (None: out of it).
pub fn indet_segment(bar: Area, phase: f32) -> Option<(f32, f32)> {
    let left = bar.x + bar.w * (-0.3 + 1.3 * phase.clamp(0.0, 1.0));
    let (x0, x1) = (left.max(bar.x), (left + 0.3 * bar.w).min(bar.right()));
    (x1 > x0).then_some((x0, x1))
}

/// The phase of the indeterminate bar `elapsed` after it appeared.
pub fn indet_phase(elapsed: std::time::Duration) -> f32 {
    (elapsed.as_millis() % INDET_PERIOD.as_millis()) as f32 / INDET_PERIOD.as_millis() as f32
}

/// The power symbol of screen 4 as an alpha mask of `size` x `size` (0 to 255, row by row):
/// the prototype's SVG in 24 units, the line from (12, 3) to (12, 11) and the ring of radius 8
/// around (12, 12.41) open at the top between (6.3, 6.8) and (17.7, 6.8), stroke 2.2 with round
/// caps; 4x4 samples a pixel.
pub fn power_mask(size: u32) -> Vec<u8> {
    let k = size as f32 / 24.0;
    let half = 1.1;
    let (cx, cy, r) = (12.0f32, 12.41f32, 8.0f32);
    let ends = [(6.3f32, 6.8f32), (17.7f32, 6.8f32)];
    let line = |x: f32, y: f32| ((x - 12.0).powi(2) + (y - y.clamp(3.0, 11.0)).powi(2)).sqrt();
    let ring = |x: f32, y: f32| {
        // the opening: above the ends, inside the angle they make with the centre
        let (dx, dy) = (x - cx, y - cy);
        let open = dy < ends[0].1 - cy && dx.abs() < (ends[1].0 - cx) * (-dy / (cy - ends[0].1));
        if open {
            ends.iter().map(|&(ex, ey)| ((x - ex).powi(2) + (y - ey).powi(2)).sqrt()).fold(f32::MAX, f32::min)
        } else {
            ((dx * dx + dy * dy).sqrt() - r).abs()
        }
    };
    let mut out = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (px as f32 + (sx as f32 + 0.5) / 4.0) / k;
                    let y = (py as f32 + (sy as f32 + 0.5) / 4.0) / k;
                    hits += (line(x, y) <= half || ring(x, y) <= half) as u32;
                }
            }
            out.push((hits * 255 / 16) as u8);
        }
    }
    out
}

// ---- the theme's colors ----

/// The colors of these screens, 0xRRGGBB: the theme's `bg`, `fg`, `muted`, `accent`,
/// `tile_bg_opaque` (behind the cover) and `icon_bg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub bg: u32,
    pub fg: u32,
    pub muted: u32,
    pub accent: u32,
    pub tile: u32,
    pub icon_bg: u32,
}

impl Default for Colors {
    /// The image's default theme (`default = "lume"` in themes/base.toml; themes/lume)
    fn default() -> Colors {
        Colors { bg: 0x0f171e, fg: 0xf2f5f7, muted: 0xaeb9c2, accent: 0x4db3ff, tile: 0x17222c, icon_bg: 0x1a252f }
    }
}

const COLOR_KEYS: [&str; 6] = ["bg", "fg", "muted", "accent", "tile", "icon_bg"];

impl Colors {
    fn slot(&mut self, k: &str) -> Option<&mut u32> {
        Some(match k {
            "bg" => &mut self.bg,
            "fg" => &mut self.fg,
            "muted" => &mut self.muted,
            "accent" => &mut self.accent,
            "tile" => &mut self.tile,
            "icon_bg" => &mut self.icon_bg,
            _ => return None,
        })
    }

    /// `key=rrggbb` lines.
    pub fn format(&self) -> String {
        let mut c = *self;
        COLOR_KEYS.iter().map(|k| format!("{k}={:06x}\n", *c.slot(k).expect("known key"))).collect()
    }

    /// The colors of the file, the defaults for whatever is missing or broken.
    pub fn parse(text: &str) -> Colors {
        let mut c = Colors::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            if v.len() == 6 && v.chars().all(|ch| ch.is_ascii_hexdigit()) {
                if let (Some(slot), Ok(n)) = (c.slot(k.trim()), u32::from_str_radix(v, 16)) {
                    *slot = n;
                }
            }
        }
        c
    }

    /// The colors lume-ui left on the card, or the defaults.
    pub fn load(path: &Path) -> Colors {
        std::fs::read_to_string(path).map(|t| Colors::parse(&t)).unwrap_or_default()
    }
}

/// Where lume-ui leaves the theme's colors of these screens (`ROMS/system/lume/screen-colors`,
/// next to `level-colors`), written only when they change.
pub fn colors_path() -> PathBuf {
    crate::paths::card().join("screen-colors")
}

/// `a` over `b` at `alpha` (0 to 1): the bar's track is the muted color at 30% over the bg.
pub fn mix(b: u32, a: u32, alpha: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((b >> s) & 0xff) as f32, ((a >> s) & 0xff) as f32);
        ((x + (y - x) * alpha).round() as u32).min(255) << s
    };
    ch(16) | ch(8) | ch(0)
}

/// The track of the bar: `muted` at 30% over `bg` (prototype: color-mix 30%).
pub fn track(c: &Colors) -> u32 {
    mix(c.bg, c.muted, 0.3)
}

// ---- the game being opened or closed ----

/// The game of the screens 2 and 3, written by lume-ui when it opens a game (runtime folder,
/// tmpfs, user only): the name, the console and the cover's slot of the thumbnails (RGB565,
/// the image of `content` size centred in `w x h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameInfo {
    pub name: String,
    pub system: String,
    pub cover: Option<Cover>,
    /// its card, when both cards have the game: a line `mark=` that is only there then
    pub mark: Option<Card>,
    /// the names of all the games that both cards have (a line `both=` each): lume-run names the card
    /// of a game another console invites to, and never reads the lists of a card for it
    pub both: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub w: u16,
    pub h: u16,
    pub content: (u16, u16),
    /// RGB565 little endian, w x h
    pub pixels: Vec<u8>,
}

const COVER_MAGIC: &[u8; 8] = b"LUMECOV1";

/// `$XDG_RUNTIME_DIR/lume/loading-game` and its cover `loading-cover`.
pub fn game_info_paths(runtime: &Path) -> (PathBuf, PathBuf) {
    (crate::paths::LOADING_GAME.under(runtime), crate::paths::LOADING_COVER.under(runtime))
}

impl GameInfo {
    /// Writes both files (the cover's removed when there is none).
    pub fn save(&self, runtime: &Path) -> std::io::Result<()> {
        let (info, cover) = game_info_paths(runtime);
        let one = |s: &str| s.replace(['\n', '\r'], " ");
        std::fs::create_dir_all(runtime)?;
        let mark = self.mark.map(|c| format!("mark={}\n", c.name())).unwrap_or_default();
        let both: String = self.both.iter().map(|n| format!("both={}\n", one(n))).collect();
        write_whole(&info, format!("name={}\nsystem={}\n{mark}{both}", one(&self.name), one(&self.system)).as_bytes())?;
        match &self.cover {
            Some(c) => {
                let mut b = Vec::with_capacity(16 + c.pixels.len());
                b.extend_from_slice(COVER_MAGIC);
                for v in [c.w, c.h, c.content.0, c.content.1] {
                    b.extend_from_slice(&v.to_le_bytes());
                }
                b.extend_from_slice(&c.pixels);
                write_whole(&cover, &b)
            }
            None => match std::fs::remove_file(&cover) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        }
    }

    /// The card of the game lume-ui left, when both cards have it; its cover is not read.
    pub fn card_of_repeated(runtime: &Path) -> Option<Card> {
        let text = std::fs::read_to_string(game_info_paths(runtime).0).ok()?;
        text.lines().find_map(|l| l.strip_prefix("mark=")).and_then(Card::parse)
    }

    /// A game of this name is on both cards, as lume-ui left it when the open game started.
    pub fn on_both(runtime: &Path, title: &str) -> bool {
        let text = std::fs::read_to_string(game_info_paths(runtime).0).unwrap_or_default();
        let title = title.trim().to_lowercase();
        text.lines().filter_map(|l| l.strip_prefix("both=")).any(|n| n.trim().to_lowercase() == title)
    }

    /// The game lume-ui left (None without the info file).
    pub fn load(runtime: &Path) -> Option<GameInfo> {
        let (info, cover) = game_info_paths(runtime);
        let text = std::fs::read_to_string(info).ok()?;
        let mut g = GameInfo::default();
        for line in text.lines() {
            match line.split_once('=') {
                Some(("name", v)) => g.name = v.to_string(),
                Some(("system", v)) => g.system = v.to_string(),
                Some(("mark", v)) => g.mark = Card::parse(v),
                Some(("both", v)) => g.both.push(v.to_string()),
                _ => {}
            }
        }
        g.cover = std::fs::read(cover).ok().and_then(|b| {
            if b.len() < 16 || &b[..8] != COVER_MAGIC {
                return None;
            }
            let u = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
            let (w, h) = (u(8), u(10));
            let px = &b[16..];
            (w > 0 && h > 0 && w <= 1024 && h <= 1024 && px.len() == w as usize * h as usize * 2)
                .then(|| Cover { w, h, content: (u(12).min(w), u(14).min(h)), pixels: px.to_vec() })
        });
        Some(g)
    }
}

/// A file of the runtime folder: temporary and rename (a reader never sees half of it).
fn write_whole(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Where the cover goes inside the cover box: the image's own part (`content` of the slot),
/// fitted whole (contain) and centred. Returns (source x, y, w, h) and the destination area.
pub fn cover_fit(c: &Cover, dst: Area) -> ((u32, u32, u32, u32), Area) {
    let (cw, ch) = (c.content.0.max(1) as f32, c.content.1.max(1) as f32);
    let (sx, sy) = ((c.w - c.content.0.min(c.w)) / 2, (c.h - c.content.1.min(c.h)) / 2);
    let k = (dst.w / cw).min(dst.h / ch);
    let (w, h) = (cw * k, ch * k);
    ((sx as u32, sy as u32, cw as u32, ch as u32), Area { x: dst.x + (dst.w - w) / 2.0, y: dst.y + (dst.h - h) / 2.0, w, h })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.15
    }

    /// Task 16.9: the last run goes straight from where the bar is to full in 0.25 s, never
    /// backwards, never past full, and says when it is over.
    #[test]
    fn the_last_run_fills_the_bar_in_a_quarter_second() {
        assert_eq!(FINISH_MS, 250);
        assert!(FINISH_WAIT > std::time::Duration::from_millis(FINISH_MS) && FINISH_WAIT <= std::time::Duration::from_millis(300), "bounded at about 0.3 s");
        assert!(FINISH_FRAME * 6 <= std::time::Duration::from_millis(FINISH_MS), "several frames in the run");
        assert!(std::time::Duration::from_millis(FINISH_MS) + FULL_SHOWN <= FINISH_WAIT, "the full bar is seen inside the bounded wait");
        assert_eq!(finish_fill(0.6, 0), 0.6);
        assert!((finish_fill(0.6, 125) - 0.8).abs() < 1e-6, "half way at half the time");
        assert_eq!(finish_fill(0.6, 250), 1.0);
        assert_eq!(finish_fill(0.6, 10_000), 1.0);
        assert_eq!(finish_fill(1.0, 0), 1.0, "already full stays full");
        assert_eq!(finish_fill(f32::NAN, 0), 0.0);
        assert_eq!(finish_fill(-1.0, 0), 0.0);
        let mut last = 0.0;
        for ms in (0..=300).step_by(10) {
            let f = finish_fill(0.3, ms);
            assert!(f >= last && f <= 1.0, "{ms} ms: {f}");
            last = f;
        }
        // the run from the fill drawn last, on any millisecond clock
        let f = Finish::new(Some(0.9), 1_000);
        assert_eq!(f.fill(900), 0.9, "a clock before the start is the start");
        assert!(!f.full(1_249) && f.full(1_250));
        assert_eq!(f.left(1_100), std::time::Duration::from_millis(150));
        assert_eq!(f.left(2_000), std::time::Duration::ZERO);
        assert_eq!(Finish::new(None, 0).from, 0.0, "the indeterminate bar runs from empty");
        // over the lines of a screen: moving (redrawn) until full, then still at full
        let mut p = Progress::steps(3, 3, "ld_l3");
        p.state = State::Done;
        let l = lines(&p, "en", "load", 0);
        let run = f.apply(l.clone(), 1_100);
        assert!(run.moving && run.fill.unwrap() > 0.9 && run.fill.unwrap() < 1.0);
        assert_eq!((run.text.as_str(), run.num.as_str()), (l.text.as_str(), "3/3"), "the texts stay");
        let end = f.apply(l, 1_250);
        assert_eq!((end.fill, end.moving), (Some(1.0), false));
    }

    /// design-das-telas.md, "Régua a 640x480" (tema lume, pt-BR, progresso=50)
    #[test]
    fn layout_matches_the_ruler_of_5_1() {
        let b = layout(Kind::Boot, 640.0, 480.0);
        let logo = b.logo.unwrap();
        assert!(close(logo.y, 162.4) && close(logo.h, 61.6), "{logo:?}");
        assert!(close(b.bar.x, 128.0) && close(b.bar.y, 248.0) && close(b.bar.w, 384.0) && close(b.bar.h, 12.0));
        assert!(close(b.info.y, 269.6), "boot text at 269.6: {}", b.info.y);

        let g = layout(Kind::Game, 640.0, 480.0);
        let cover = g.cover.unwrap();
        assert!(close(cover.x, 268.0) && close(cover.y, 88.7) && close(cover.w, 104.0) && close(cover.h, 136.0), "{cover:?}");
        assert!(close(g.title.unwrap().y, 240.1) && close(g.title.unwrap().h, 33.6));
        assert!(close(g.sub.unwrap().y, 273.7) && close(g.sub.unwrap().h, 24.0));
        assert!(close(g.bar.y, 321.7));
        assert!(close(g.info.y, 343.3) && close(g.bytes.y, 367.3));

        let p = layout(Kind::Power, 640.0, 480.0);
        let icon = p.icon.unwrap();
        assert!(close(icon.x, 292.0) && close(icon.y, 140.7) && close(icon.w, 56.0));
        assert!(close(p.title.unwrap().y, 212.1));
        assert!(close(p.bar.y, 269.7) && close(p.info.y, 291.3));

        let t = layout(Kind::Task, 640.0, 480.0);
        assert!(close(t.title.unwrap().y, 160.6) && close(t.title.unwrap().w, 576.0));
        assert!(close(t.bar.y, 218.2) && close(t.info.y, 239.8) && close(t.bytes.y, 263.8));
        assert!(close(t.note.unwrap().y, 310.8));

        for l in [&b, &g, &p, &t] {
            assert!(close(l.info.x, 128.0) && close(l.info.right(), 512.0) && close(l.info.h, 24.0));
            assert!(close(l.info.y - l.bar.y, 21.6) && close(l.bytes.y - l.bar.y, 45.6));
            assert!(close(l.small_px(), 19.2) && close(l.title_px(), 28.0));
        }
    }

    #[test]
    fn other_screens_keep_the_block_centred_and_scaled() {
        // 854x480: 1 em = 16 px, the block the same and centred
        let a = layout(Kind::Game, 640.0, 480.0);
        let b = layout(Kind::Game, 854.0, 480.0);
        assert!(close(b.bar.x, a.bar.x + 107.0) && close(b.bar.y, a.bar.y) && close(b.bar.w, 384.0));
        // 720x720: 1 em = 18 px, everything 1.125x and centred in the height
        let c = layout(Kind::Task, 720.0, 720.0);
        assert!(close(c.em, 18.0) && close(c.bar.w, 432.0) && close(c.bar.x, 144.0));
        let top = c.title.unwrap().y - em::TITLE_TOP * 18.0;
        let bottom = c.note.unwrap().bottom();
        assert!(close(top, 720.0 - bottom), "centred: {top} / {}", 720.0 - bottom);
    }

    fn near(a: Option<f32>, b: f32) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-3)
    }

    #[test]
    fn steps_fill_by_the_steps_done_and_name_the_current_one() {
        // step 2 of 3 started at 1000: the bar at 1/3, the number 2/3
        let mut p = Progress::steps(2, 3, "ld_e2").with_expect(200);
        p.t = 1000;
        let l = lines(&p, "pt", "exit", 1000);
        assert_eq!(l, Lines { fill: Some(1.0 / 3.0), moving: true, text: "Gravando no cartão".into(), num: "2/3".into(), bytes: String::new() });
        let mut done = Progress::steps(3, 3, "ld_l3");
        done.state = State::Done;
        let l = lines(&done, "en", "load", 0);
        assert_eq!((l.fill, l.moving), (Some(1.0), false), "done: full and still");
        // a counted unit: "Partition 2 of 3", no number at the right
        let mut counted = Progress::steps(2, 3, "ld_part");
        counted.label = Label::Unit("ld_part".into());
        let l = lines(&counted, "pt", "trim", 0);
        assert_eq!((l.text.as_str(), l.num.as_str()), ("Partição 2 de 3", ""));
        let mut index = Progress::steps(5, 18, "x");
        index.label = Label::Unit("ld_folder".into());
        assert_eq!(lines(&index, "es", "index", 0).text, "Carpeta 5 de 18");
    }

    /// Task 16.4 (the user read "0/3" on the GA36): the screen of a game opening, from the
    /// first picture (before lume-run writes anything) to the first frame, is never "0/3":
    /// the number is the current step k/3. Task 16.7 (smooth progress, 2026-12-14; it replaces
    /// 16.6's bar at the number): during step k the bar goes from (k-1)/3 towards k/3 at the
    /// step's expected pace and is full only at done.
    #[test]
    fn the_load_screen_counts_from_1_of_3_and_fills_smoothly() {
        let l = lines(&first("load", 500), "pt", "load", 500);
        assert_eq!((l.num.as_str(), l.fill, l.text.as_str(), l.moving), ("1/3", Some(0.0), "Abrindo o emulador", true));
        for k in 1..=3u32 {
            let key = format!("ld_l{k}");
            let mut p = Progress::steps(k, 3, &key).with_expect(300);
            p.t = 1000;
            let base = (k - 1) as f32;
            for lang in ["en", "pt", "es"] {
                let at = |now| lines(&p, lang, "load", now);
                assert_eq!(at(1000).num, format!("{k}/3"), "{lang}");
                assert!(!at(1000).num.starts_with('0'));
                assert!(near(at(1000).fill, base / 3.0), "{lang}: the start of step {k}: the steps before");
                assert!(near(at(1150).fill, (base + crate::progress::ease(0.5)) / 3.0), "{lang}: the middle");
                assert!(near(at(1300).fill, (base + 0.8214) / 3.0), "{lang}: the expected time");
                assert!(at(100_000).fill.unwrap() < (base + 1.0) / 3.0, "{lang}: past it, never the step's end");
                assert!(at(100_000).fill.unwrap() > at(1300).fill.unwrap(), "{lang}: still forward past the expected time");
                assert_eq!(at(100_000).num, format!("{k}/3"), "the number does not move");
            }
        }
        let mut done = Progress::steps(3, 3, "ld_l3");
        done.state = State::Done;
        let l = lines(&done, "en", "load", 0);
        assert_eq!((l.num.as_str(), l.fill, l.moving), ("3/3", Some(1.0), false));
        // a failed task stops moving
        let mut fail = Progress::steps(2, 3, "ld_l2");
        fail.state = State::Fail;
        assert!(!lines(&fail, "en", "load", 0).moving);
    }

    #[test]
    fn bytes_show_the_percent_and_the_sizes_in_the_language() {
        let mut p = Progress::steps(1, 3, "ld_c2");
        p.bar = Bar::Bytes;
        p.bytes = 216_000_000;
        p.bytes_total = 432_000_000;
        let l = lines(&p, "pt", "card2", 0);
        assert_eq!((l.fill, l.num.as_str(), l.bytes.as_str(), l.text.as_str(), l.moving), (Some(0.5), "50%", "216 MB de 432 MB", "Copiando o sistema", false));
        p.bytes = 4_100_000;
        assert_eq!(lines(&p, "pt", "card2", 0).bytes, "4,1 MB de 432 MB");
        assert_eq!(lines(&p, "en", "card2", 0).bytes, "4.1 MB of 432 MB");
        assert_eq!(size_text(12_345_000_000, "en"), "12,345 MB");
        assert_eq!(size_text(12_345_000_000, "es"), "12.345 MB");
        assert_eq!(size_text(1_234_000_000, "pt"), "1234 MB");
    }

    #[test]
    fn indeterminate_has_no_fill_and_the_wait_or_the_unit_as_text() {
        let mut p = Progress::steps(0, 0, "ld_wait");
        p.bar = Bar::Indet;
        p.total = 0;
        p.step = 0;
        let l = lines(&p, "pt", "trim", 0);
        assert_eq!((l.fill, l.text.as_str(), l.num.as_str(), l.moving), (None, "Aguarde…", "", false));
        p.label = Label::Unit("ld_part".into());
        p.step = 1;
        p.total = 1;
        assert_eq!(lines(&p, "en", "trim", 0).text, "Partition 1 of 1");
        // the segment runs from out of the bar on the left to out of it on the right
        let bar = Area { x: 128.0, y: 0.0, w: 384.0, h: 12.0 };
        assert_eq!(indet_segment(bar, 0.0), None);
        let (a, b) = indet_segment(bar, 0.5).unwrap();
        assert!(close(a, 128.0 + 384.0 * 0.35) && close(b - a, 384.0 * 0.3));
        let (a, b) = indet_segment(bar, 0.99).unwrap();
        assert!(close(b, 512.0) && a < b);
        assert!(close(indet_phase(std::time::Duration::from_millis(2400)), 0.5));
    }

    #[test]
    fn a_power_off_that_waits_for_card_2_says_so() {
        let mut p = Progress::steps(0, 0, "ld_p2").with_title("off1");
        p.bar = Bar::Indet;
        let l = lines(&p, "pt", "power", 9_000);
        assert_eq!((l.fill, l.text.as_str(), l.bytes.as_str()), (None, "Gravando no cartão 2…", "Não segure o botão de energia."));
        p.label = Label::Step("ld_wait".into());
        assert_eq!(lines(&p, "pt", "power", 9_000).bytes, "");
    }

    #[test]
    fn texts_in_three_languages_and_the_power_titles() {
        for k in text_keys() {
            assert_ne!(text("en", k), k);
        }
        assert_eq!(Screen::Power { reboot: false }.title("pt").unwrap(), "Desligando…");
        assert_eq!(Screen::Power { reboot: true }.title("es").unwrap(), "Reiniciando…");
        assert_eq!(Screen::Task { title: "ld_tcard2".into() }.title("es").unwrap(), "Instalando en la tarjeta 2");
        // the tasks nothing writes have no screen of their own any more (lume-integration 3.4)
        for dropped in ["fsck", "push", "migrate"] {
            assert!(!LONG_TASKS.contains(&dropped), "{dropped}");
            assert_eq!(task_title(dropped), "ld_wait", "{dropped}");
        }
        assert_eq!(LONG_TASKS, ["trim", "card2", "format2"]);
        assert_eq!(text("xx", "ld_of"), "of");
        assert_eq!(text("pt", "nope"), "nope");
        for t in LONG_TASKS {
            assert!(text_keys().any(|k| k == task_title(t)));
        }
    }

    #[test]
    fn the_power_symbol_is_a_line_and_a_ring_open_at_the_top() {
        let m = power_mask(48);
        let at = |x: u32, y: u32| m[(y * 48 + x) as usize];
        assert_eq!(m.len(), 48 * 48);
        // 2 px a unit: the line at x 24 from y 6 to 22; the ring's bottom at y (12.41 + 8) * 2
        assert_eq!(at(24, 14), 255, "the line");
        assert_eq!(at(24, 40), 255, "the bottom of the ring");
        assert_eq!(at(8, 25), 255, "the left of the ring");
        assert_eq!(at(17, 9), 0, "the opening between the line and the ring");
        assert_eq!(at(24, 30), 0, "the middle is empty");
        assert_eq!(at(0, 0), 0);
    }

    #[test]
    fn colors_round_trip_and_fall_back() {
        let c = Colors { bg: 0x101010, fg: 0xfefefe, muted: 0x808080, accent: 0xff8800, tile: 0x202020, icon_bg: 0x303030 };
        assert_eq!(Colors::parse(&c.format()), c);
        let partial = Colors::parse("accent=00ff00\nbg=zz\nnope=123456\n");
        assert_eq!(partial, Colors { accent: 0x00ff00, ..Colors::default() });
        assert_eq!(track(&Colors { bg: 0x000000, muted: 0xffffff, ..Colors::default() }), 0x4d4d4d);
    }

    #[test]
    fn game_info_round_trip_and_cover_fit() {
        let d = crate::testdir::TestDir::new("lume-loading");
        let g = GameInfo {
            name: "A Game\nwith a newline".into(),
            system: "Console".into(),
            cover: Some(Cover { w: 4, h: 2, content: (2, 2), pixels: vec![7; 16] }),
            mark: None,
            both: Vec::new(),
        };
        // a game on both cards: one line more; any other: the file of before
        let two = GameInfo { mark: Some(Card::Two), ..g.clone() };
        two.save(&d).unwrap();
        let file = || std::fs::read_to_string(game_info_paths(&d).0).unwrap();
        assert_eq!(file(), "name=A Game with a newline\nsystem=Console\nmark=2\n");
        let back = GameInfo::load(&d).unwrap();
        assert_eq!((back.mark, GameInfo::card_of_repeated(&d)), (Some(Card::Two), Some(Card::Two)));
        let shown = Screen::Game { name: back.name, system: back.system, mark: back.mark };
        assert_eq!((shown.title("pt").as_deref(), shown.suffix().as_deref()), (Some("A Game with a newline"), Some("(SD2)")));
        g.save(&d).unwrap();
        assert_eq!(file(), "name=A Game with a newline\nsystem=Console\n");
        assert_eq!((GameInfo::load(&d).unwrap().mark, GameInfo::card_of_repeated(&d)), (None, None));
        let back = GameInfo::load(&d).unwrap();
        assert_eq!(back.name, "A Game with a newline");
        assert_eq!(back.cover, g.cover);
        let many = GameInfo { both: vec!["Game X".into(), "Mark=2".into()], ..g.clone() };
        many.save(&d).unwrap();
        assert_eq!(GameInfo::load(&d).unwrap(), GameInfo { name: "A Game with a newline".into(), ..many });
        assert_eq!(["game x ", "Mark=2", "A Game with a newline", ""].map(|t| GameInfo::on_both(&d, t)), [true, true, false, false]);
        assert_eq!(GameInfo::card_of_repeated(&d), None);
        let none = GameInfo { cover: None, ..g.clone() };
        none.save(&d).unwrap();
        assert_eq!(GameInfo::load(&d).unwrap().cover, None);
        // a square image in the 104x136 box: 104 wide, centred in the height
        let c = Cover { w: 4, h: 2, content: (2, 2), pixels: vec![0; 16] };
        let (src, dst) = cover_fit(&c, Area { x: 268.0, y: 88.7, w: 104.0, h: 136.0 });
        assert_eq!(src, (1, 0, 2, 2));
        assert!(close(dst.w, 104.0) && close(dst.h, 104.0) && close(dst.y, 88.7 + 16.0));
        std::fs::remove_dir_all(&d).ok();
    }
}
