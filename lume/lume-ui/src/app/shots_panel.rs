//! The Photos (launcher-adjustments 21.2, the prototype of 21.1, `?tela=fotos*`): the pictures
//! Fn+Y leaves in `ROMS/screenshots/`, newest first.
//!
//! - The Dock item exists only with at least one picture; it goes away with the last one.
//! - The grid is the game grid's, 3 tiles a row (the pictures are 4:3): the focused one's game
//!   and system in the name band, its date on the left of the counter line.
//! - A opens the full view (◀▶ pass, wrapping; X deletes; A or B back to the grid on the
//!   picture seen last); X deletes from the grid too, after the standard vertical confirmation
//!   ("Delete" on top, Cancel below with the focus).
//! - A file that does not decode is listed, says so on its tile and in the full view, and can
//!   be deleted.
//!
//! Cost: the folder is read by the watcher thread (after the first frame, then on inotify), so
//! nothing runs while the launcher waits and nothing is added to the boot. A thumbnail is made
//! the first time its tile is drawn and kept on the card (`system/lume/cache/shots/`, keyed by
//! the picture's size and date and the tile size), so the next visit only reads it back. Only
//! the tiles on screen and the one full picture hold a texture; leaving the screen frees them.

use std::path::{Path, PathBuf};

use lume_core::shots::Shot;
use lume_index::thumbs::Tile;

use super::{App, Cover, DockItem, Screen, SheetRow, SheetValue, NAV_LR};
use crate::canvas::{Align, Canvas, Color, Rect, TextureId};
use crate::input::Action;
use crate::system::SystemAdapter;

/// Tiles a row (the prototype at 640x480: 3 of 195.2 x 152.4).
pub const SHOT_COLS: usize = 3;
/// Rows at least; a taller screen gets more (each tile about 4:3).
const MIN_ROWS: usize = 2;
/// The cached thumbnail: magic, tile w and h (u16), the picture's size (u64) and date (ns,
/// i64), 1 when it decoded (then the thumbnail: content w and h, u16, and the RGB565 tile), 0
/// when it did not (not tried again until the file changes).
const MAGIC: &[u8; 8] = b"LUMESHT1";
const HEAD: usize = 8 + 2 + 2 + 8 + 8 + 1;

type Pic = Option<(TextureId, Rect)>;

/// The state of the Photos.
#[derive(Default)]
pub struct ShotsUi {
    /// the pictures as last read, newest first
    pub list: Vec<Shot>,
    pub focus: usize,
    /// the first row in sight and the rows that fit
    pub top: usize,
    pub rows: usize,
    /// the full view is open (on the focused picture)
    pub view: bool,
    /// the delete confirmation: 0 "Delete" (on top), 1 Cancel (the default)
    pub ask: Option<usize>,
    /// ROMS/screenshots and the card's thumbnail cache
    pub dir: PathBuf,
    pub cache: PathBuf,
    /// the textures of the tiles on screen: the picture, its date and the thumbnail
    thumbs: Vec<(PathBuf, i64, Pic)>,
    /// the full view's texture: the picture, its date, the screen size
    big: Option<(PathBuf, i64, (i32, i32), Pic)>,
    /// pictures decoded from their file (not from the card's cache): the tests count them
    pub decoded: usize,
}

impl ShotsUi {
    pub fn new(dir: PathBuf, cache: PathBuf) -> ShotsUi {
        ShotsUi { dir, cache, ..Default::default() }
    }

    pub fn focused(&self) -> Option<&Shot> {
        self.list.get(self.focus)
    }

    /// The textures alive (thumbnails and the full picture).
    pub fn textures(&self) -> usize {
        self.thumbs.iter().filter(|t| t.2.is_some()).count() + self.big.as_ref().is_some_and(|b| b.3.is_some()) as usize
    }
}

fn cache_file(cache: &Path, s: &Shot) -> PathBuf {
    cache.join(format!("{}.thumb", s.name()))
}

/// The cached thumbnail of `s` for `tile`: Some(Some(bytes)) (the content size, then the
/// pixels), Some(None) known not to decode, None not cached (or for another file or tile).
fn read_cached(path: &Path, s: &Shot, tile: Tile) -> Option<Option<Vec<u8>>> {
    let b = std::fs::read(path).ok()?;
    if b.len() < HEAD || &b[..8] != MAGIC {
        return None;
    }
    let w = u16::from_le_bytes([b[8], b[9]]);
    let h = u16::from_le_bytes([b[10], b[11]]);
    let size = u64::from_le_bytes(b[12..20].try_into().ok()?);
    let mtime = i64::from_le_bytes(b[20..28].try_into().ok()?);
    if (w, h) != (tile.w, tile.h) || size != s.size || mtime != s.mtime_ns {
        return None;
    }
    match b[28] {
        0 if b.len() == HEAD => Some(None),
        1 if b.len() == HEAD + tile.slot_bytes() => Some(Some(b[HEAD..].to_vec())),
        _ => None,
    }
}

/// Keeps a thumbnail (or the mark of a picture that does not decode) on the card: a temporary
/// file renamed over the old one, no fsync (a cache: a cut file fails its length check and is
/// made again).
fn write_cached(path: &Path, s: &Shot, tile: Tile, px: Option<&[u8]>) {
    let mut b = Vec::with_capacity(HEAD + px.map_or(0, <[u8]>::len));
    b.extend_from_slice(MAGIC);
    b.extend_from_slice(&tile.w.to_le_bytes());
    b.extend_from_slice(&tile.h.to_le_bytes());
    b.extend_from_slice(&s.size.to_le_bytes());
    b.extend_from_slice(&s.mtime_ns.to_le_bytes());
    b.push(px.is_some() as u8);
    if let Some(px) = px {
        b.extend_from_slice(px);
    }
    let Some(dir) = path.parent() else { return };
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&tmp, &b).is_ok() && std::fs::rename(&tmp, path).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// The picture's content part of a rendered tile (its size is in the first 4 bytes).
fn content(tile: Tile, px: &[u8]) -> Rect {
    let (cw, ch) = (u16::from_le_bytes([px[0], px[1]]) as i32, u16::from_le_bytes([px[2], px[3]]) as i32);
    Rect::new((tile.w as i32 - cw) / 2, (tile.h as i32 - ch) / 2, cw.max(1), ch.max(1))
}

/// `src` fitted into `r`, centered, its shape kept.
fn fit(src: Rect, r: Rect) -> Rect {
    let k = f64::min(r.w as f64 / src.w as f64, r.h as f64 / src.h as f64);
    let (dw, dh) = ((src.w as f64 * k).round() as i32, (src.h as f64 * k).round() as i32);
    Rect::new(r.x + (r.w - dw) / 2, r.y + (r.h - dh) / 2, dw, dh)
}

impl<S: SystemAdapter> App<S> {
    /// "1 screenshot" / "N screenshots" (singular only for one, in the three languages).
    pub fn shots_count(&self, n: usize) -> String {
        format!("{n} {}", self.tr(if n == 1 { "shot_one" } else { "shot_many" }))
    }

    /// The folder as read now (the watcher's event): the Dock item comes or goes, the grid and
    /// the full view keep their picture when it is still there. True when something changed.
    pub(super) fn shots_update(&mut self, list: Vec<Shot>) -> bool {
        if list == self.shots.list {
            return false;
        }
        let keep = self.shots.focused().map(|s| s.path.clone());
        self.shots.list = list;
        let n = self.shots.list.len();
        self.shots.focus = keep.and_then(|p| self.shots.list.iter().position(|s| s.path == p)).unwrap_or(self.shots.focus).min(n.saturating_sub(1));
        self.build_dock();
        // the saved Dock focus was on the Photos: it comes back now that the item exists
        if self.pending_dock.as_deref() == Some("shots") && self.screen == Screen::Dock {
            if let Some(i) = self.dock.iter().position(|d| *d == DockItem::Shots) {
                self.dock_focus = i;
                self.pending_dock = None;
            }
        }
        if n == 0 && self.screen == Screen::Shots {
            self.leave_shots();
        }
        if n == 0 {
            self.shots.ask = None;
        }
        true
    }

    /// From the Dock: the grid on the newest picture. The cached thumbnails of pictures that
    /// are gone (deleted on a PC) leave the card now, not at every start.
    pub(super) fn open_shots(&mut self) {
        if self.shots.list.is_empty() {
            return;
        }
        let ui = &mut self.shots;
        ui.focus = 0;
        ui.top = 0;
        ui.view = false;
        ui.ask = None;
        if let Ok(rd) = std::fs::read_dir(&ui.cache) {
            let names: std::collections::BTreeSet<String> = ui.list.iter().map(|s| format!("{}.thumb", s.name())).collect();
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !names.contains(&name) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        self.screen = Screen::Shots;
    }

    fn leave_shots(&mut self) {
        self.shots.view = false;
        self.shots.ask = None;
        self.screen = Screen::Dock;
    }

    pub(super) fn shots_input(&mut self, a: Action) {
        let n = self.shots.list.len();
        if n == 0 {
            self.leave_shots();
            return;
        }
        // the confirmation: only up and down move (D8); B and Cancel go back to where it was
        if let Some(f) = self.shots.ask {
            match a {
                Action::Up => self.shots.ask = Some(0),
                Action::Down => self.shots.ask = Some(1),
                Action::B => self.shots.ask = None,
                Action::A => {
                    self.shots.ask = None;
                    if f == 0 {
                        self.delete_shot();
                    }
                }
                _ => {}
            }
            return;
        }
        let ui = &mut self.shots;
        if ui.view {
            match a {
                Action::Left => ui.focus = (ui.focus + n - 1) % n,
                Action::Right => ui.focus = (ui.focus + 1) % n,
                Action::X => ui.ask = Some(1),
                Action::A | Action::B => ui.view = false,
                _ => {}
            }
            return;
        }
        if a == Action::B {
            self.leave_shots();
            return;
        }
        let (cols, page) = (SHOT_COLS, SHOT_COLS * self.shots.rows.max(1));
        let ui = &mut self.shots;
        match a {
            Action::A => ui.view = true,
            Action::X => ui.ask = Some(1),
            Action::Left => ui.focus = ui.focus.saturating_sub(1),
            Action::Right => ui.focus = (ui.focus + 1).min(n - 1),
            Action::Up => ui.focus = ui.focus.saturating_sub(cols),
            // down: the tile below, or the last one when the next row is shorter
            Action::Down if ui.focus / cols < (n - 1) / cols => ui.focus = (ui.focus + cols).min(n - 1),
            Action::L1 => ui.focus = ui.focus.saturating_sub(page),
            Action::R1 => ui.focus = (ui.focus + page).min(n - 1),
            _ => {}
        }
    }

    /// The confirmed delete: the picture and its cached thumbnail leave the card; the focus
    /// stays on the place (the next picture moves into it); the last one goes back to the Dock,
    /// without the item.
    fn delete_shot(&mut self) {
        let Some(s) = self.shots.focused().cloned() else { return };
        if let Err(e) = lume_core::atomic::remove(&s.path) {
            lume_core::log::line("lume-ui", &format!("screenshot not deleted: {e}"));
            self.toast_key("shot_delete_fail");
            return;
        }
        let _ = std::fs::remove_file(cache_file(&self.shots.cache, &s));
        lume_core::log::line("lume-ui", "screenshot deleted");
        let mut list = self.shots.list.clone();
        list.retain(|x| x.path != s.path);
        let at = self.shots.focus;
        self.shots_update(list);
        self.shots.focus = at.min(self.shots.list.len().saturating_sub(1));
        self.toast_key("shot_deleted");
    }

    /// The game and the system of a picture ("Game · Super Nintendo"), as much as its name
    /// says; empty for a name that says neither.
    pub fn shot_caption(&self, s: &Shot) -> String {
        let sys = s.system.as_ref().map(|id| self.catalog.systems.iter().find(|x| x.id == *id).map_or_else(|| id.clone(), |x| x.name.clone()));
        [s.game.clone(), sys].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    /// The thumbnail of picture `i` for `tile`: from the textures on screen, else from the
    /// card's cache, else decoded (and cached).
    fn shot_thumb(&mut self, c: &mut dyn Canvas, i: usize, tile: Tile) -> Pic {
        let s = self.shots.list[i].clone();
        if let Some(t) = self.shots.thumbs.iter().find(|t| t.0 == s.path && t.1 == s.mtime_ns) {
            return t.2;
        }
        let file = cache_file(&self.shots.cache, &s);
        let px = match read_cached(&file, &s, tile) {
            Some(px) => px,
            None => {
                self.shots.decoded += 1;
                let px = lume_index::thumbs::render(&s.path, tile);
                write_cached(&file, &s, tile, px.as_deref());
                px
            }
        };
        let pic = px.and_then(|px| Some((c.texture_rgb565(tile.w as u32, tile.h as u32, &px[4..])?, content(tile, &px))));
        self.shots.thumbs.push((s.path, s.mtime_ns, pic));
        pic
    }

    /// Frees the thumbnails not in `keep` (the tiles that left the screen).
    fn shots_keep(&mut self, c: &mut dyn Canvas, keep: &[PathBuf]) {
        self.shots.thumbs.retain(|(p, _, pic)| {
            let stay = keep.contains(p);
            if let (false, Some((t, _))) = (stay, pic) {
                c.free_texture(*t);
            }
            stay
        });
    }

    /// Frees every texture of the Photos (off their screen, or the full view closed).
    pub(super) fn shots_free(&mut self, c: &mut dyn Canvas) {
        self.shots_keep(c, &[]);
        self.shots_free_big(c);
    }

    fn shots_free_big(&mut self, c: &mut dyn Canvas) {
        if let Some((_, _, _, Some((t, _)))) = self.shots.big.take() {
            c.free_texture(t);
        }
    }

    pub(super) fn draw_shots(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        if self.shots.list.is_empty() {
            return;
        }
        if self.shots.view {
            self.draw_shot_view(c, w, h);
        } else {
            self.shots_free_big(c);
            self.draw_shot_grid(c, w, h);
        }
        if let (Some(choice), Some(s)) = (self.shots.ask, self.shots.focused().cloned()) {
            let what = [self.shot_caption(&s), s.when.full()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            let sub = format!("{what} · {}", self.tr("shot_delete_note"));
            let plain = |label: String| SheetRow { label, value: SheetValue::None, enabled: true, cycle: false };
            let rows = [plain(self.tr("ss_delete")), plain(self.tr("cancel"))];
            let title = self.tr("shot_delete_ask");
            self.draw_sheet(c, w, h, Cover::Ask, &title, &sub, &rows, choice);
        }
    }

    /// The grid, as the game grid at 640x480 (1 em = 16 px): the header band 3.325 em (the
    /// title, the centered clock, the battery); the tiles from (1 em, 3.525 em), 0.7 em apart,
    /// down to 0.4 em above the name band, the picture 0.4 em inside its tile; the focused tile
    /// 3% larger with the 0.2 em accent outline 0.05 em away; the caption in the 2.106 em name
    /// band; the date (left, 1 em) and "n / N" (right, 1.2 em) in the 1.4375 em line above the
    /// hints band (2.394 em).
    fn draw_shot_grid(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let status_px = th.num("status_px") as f32 * em;
        let name_px = th.num("list_name_px") as f32 * em;
        let hints_top = h - e(2.394);
        let counter_h = 1.4375 * em;
        let counter_top = hints_top as f32 - counter_h;
        let name_top = counter_top.round() as i32 - e(2.106);
        let top = e(3.525);
        let bottom = name_top - e(0.4);
        let cols = SHOT_COLS as i32;
        let gap = 0.7 * em;
        let tile_w = (w as f32 - 2.0 * em - (cols - 1) as f32 * gap) / cols as f32;
        let avail = (bottom - top) as f32;
        let rows = (MIN_ROWS as i32).max((avail / (tile_w * 0.75 + gap)) as i32);
        let tile_h = (avail - (rows - 1) as f32 * gap) / rows as f32;
        let cell = |col: i32, row: i32| {
            let (x0, y0) = (em + col as f32 * (tile_w + gap), top as f32 + row as f32 * (tile_h + gap));
            let (x, y) = (x0.round() as i32, y0.round() as i32);
            Rect::new(x, y, (x0 + tile_w).round() as i32 - x, (y0 + tile_h).round() as i32 - y)
        };
        // the thumbnail's tile: the picture's room in the focused (largest) tile
        let pad = 0.4 * em;
        let thumb = Tile { w: ((tile_w - 2.0 * pad) * 1.03).ceil().clamp(8.0, 1024.0) as u16, h: ((tile_h - 2.0 * pad) * 1.03).ceil().clamp(8.0, 1024.0) as u16 };
        // the focused row in sight
        let ui = &mut self.shots;
        ui.rows = rows as usize;
        let row = ui.focus / SHOT_COLS;
        if row < ui.top {
            ui.top = row;
        } else if row >= ui.top + ui.rows {
            ui.top = row + 1 - ui.rows;
        }
        let (focus, first, n) = (ui.focus, ui.top * SHOT_COLS, ui.list.len());
        // header: the title on the left, the clock centered, the battery on the right
        self.draw_status_battery(c, w);
        let end = self.draw_clock(c, w).unwrap_or(w / 2 - e(1.0));
        c.text_medium(&self.tr("shots"), e(1.0), e(1.0), status_px, th.color("fg"), Align::Left, end - e(1.0));
        let radius = th.em("radius_tile", w);
        let shown: Vec<usize> = (first..n).take((cols * rows) as usize).collect();
        for &k in &shown {
            let pos = (k - first) as i32;
            let mut tile = cell(pos % cols, pos / cols);
            let mut pad_px = pad;
            if k == focus {
                let (cx, cy) = (tile.x as f32 + tile.w as f32 / 2.0, tile.y as f32 + tile.h as f32 / 2.0);
                let (sw, sh) = (tile_w * 1.03, tile_h * 1.03);
                tile = Rect::new((cx - sw / 2.0).round() as i32, (cy - sh / 2.0).round() as i32, sw.round() as i32, sh.round() as i32);
                pad_px *= 1.03;
                let (off, ring) = (e(0.05).max(1), e(0.2).max(2));
                c.fill(tile.inset(-(off + ring)), radius + off + ring, th.color("accent"));
                c.fill(tile.inset(-off), radius + off, th.color("bg"));
                c.fill(tile, radius, th.color("tile_bg_sel"));
            } else {
                c.fill(tile, radius, th.color("tile_bg"));
            }
            let art = tile.inset(pad_px.round() as i32);
            match self.shot_thumb(c, k, thumb) {
                Some((t, src)) => c.draw_texture(t, src, fit(src, art)),
                None => {
                    // a file that does not decode: it says so, in the generated box's colors
                    c.fill(art, radius / 2, th.color("icon_bg"));
                    let px = status_px * 0.85;
                    c.text(&self.tr("shot_bad"), art.x + art.w / 2, art.y + (art.h - (px * 1.172) as i32) / 2, px, th.color("icon_fg"), Align::Center, art.w - e(0.6));
                }
            }
        }
        let keep: Vec<PathBuf> = shown.iter().map(|&k| self.shots.list[k].path.clone()).collect();
        self.shots_keep(c, &keep);
        // the focused picture: its game and system in the name band (only the date when the
        // name says neither), the date on the left of the counter line
        let s = self.shots.list[focus].clone();
        let cap = self.shot_caption(&s);
        let date = s.when.full();
        let band = if cap.is_empty() { date.clone() } else { cap.clone() };
        c.text_medium(&band, w / 2, name_top + (name_px * 0.15).round() as i32, name_px, th.color("fg"), Align::Center, w - 2 * e(1.0));
        let ty = (counter_top + (counter_h - status_px * 1.172) / 2.0).round() as i32;
        let count = format!("{} / {}", focus + 1, n);
        let cw = c.text_width_medium(&count, status_px);
        c.text_medium(&count, w - e(1.2), ty, status_px, th.color("muted"), Align::Right, cw + 1);
        if !cap.is_empty() {
            c.text_medium(&date, e(1.0), ty, status_px, th.color("muted"), Align::Left, w - e(1.2) - cw - e(2.0));
        }
        self.draw_hints(c, w, h, &[("A", self.tr("hint_view")), ("X", self.tr("ss_delete")), ("B", self.tr("hint_back"))]);
    }

    /// The full view: the picture over the whole screen on black, its shape kept; at the foot,
    /// over a dark band, the caption (left) and "date · i / N" (right) in white, and the hints
    /// ◀▶ Browse, X Delete, B Back in the hints band (2.394 em). A file that does not decode:
    /// the message in the middle.
    fn draw_shot_view(&mut self, c: &mut dyn Canvas, w: i32, h: i32) {
        self.shots_keep(c, &[]);
        let th = self.theme.clone();
        let em = w as f32 / 40.0;
        let e = |v: f32| (v * em).round() as i32;
        let px = th.num("status_px") as f32 * em;
        let s = self.shots.list[self.shots.focus].clone();
        let fresh = !matches!(&self.shots.big, Some((p, m, size, _)) if *p == s.path && *m == s.mtime_ns && *size == (w, h));
        if fresh {
            self.shots_free_big(c);
            let tile = Tile { w: w.clamp(8, 1024) as u16, h: h.clamp(8, 1024) as u16 };
            self.shots.decoded += 1;
            let pic = lume_index::thumbs::render(&s.path, tile).and_then(|b| Some((c.texture_rgb565(tile.w as u32, tile.h as u32, &b[4..])?, content(tile, &b))));
            self.shots.big = Some((s.path.clone(), s.mtime_ns, (w, h), pic));
        }
        let black = Color { r: 0, g: 0, b: 0, a: 255 };
        let white = Color { r: 255, g: 255, b: 255, a: 255 };
        c.fill(Rect::new(0, 0, w, h), 0, black);
        match self.shots.big.as_ref().and_then(|b| b.3) {
            Some((t, src)) => c.draw_texture(t, src, fit(src, Rect::new(0, 0, w, h))),
            None => {
                c.text(&self.tr("shot_bad_view"), w / 2, h / 2 - (px * 1.172 / 2.0) as i32, px, white, Align::Center, w - 2 * e(1.0));
            }
        }
        // the foot: the caption line (0.6 em over it, 0.2 em under, in the text's em) and the
        // hints band, both dark
        let hints_top = h - e(2.394);
        let line = px * 1.172;
        let cap_top = hints_top - (line + px * 0.8).round() as i32;
        c.fill(Rect::new(0, cap_top, w, hints_top - cap_top), 0, Color { a: 0x99, ..black });
        c.fill(Rect::new(0, hints_top, w, h - hints_top), 0, Color { a: 0xbb, ..black });
        let ty = hints_top - (px * 0.2 + line).round() as i32;
        let cap = self.shot_caption(&s);
        let pos = format!("{} / {}", self.shots.focus + 1, self.shots.list.len());
        let (left, right) = if cap.is_empty() { (s.when.full(), pos) } else { (cap, format!("{} · {pos}", s.when.full())) };
        let rw = c.text_width(&right, px);
        c.text(&right, w - e(1.0), ty, px, white, Align::Right, rw + 1);
        c.text(&left, e(1.0), ty, px, white, Align::Left, w - 2 * e(1.0) - rw - e(1.0));
        let light = Color { r: 0xdd, g: 0xdd, b: 0xdd, a: 255 };
        self.draw_hints_colored(c, w, h, &[(NAV_LR, self.tr("hint_browse")), ("X", self.tr("ss_delete")), ("B", self.tr("hint_back"))], 0, light);
    }
}
