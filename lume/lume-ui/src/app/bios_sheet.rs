//! The sheet shown in place of a game that lacks its BIOS (openspec msx-core 2.4, D6, D10), as
//! approved on the prototype of 2.3 (`docs/lume-launcher/prototipo/src/bios.js`,
//! `?tela=msx-bios`): the files that are missing, the folder they go in and one OK. A or B close
//! it, back on the same game of the list. The files are looked for once, when the game is asked
//! to open ([`lume_core::catalog::System::missing_for`]), never while drawing.

use lume_core::catalog::MissingBios;

use super::link_panel::{Middle, Seg};
use super::App;
use crate::canvas::Canvas;
use crate::library::GameRef;
use crate::system::SystemAdapter;

/// What the sheet says: the system and what its game lacks.
#[derive(Debug, Clone)]
pub(super) struct BiosSheet {
    /// the system's id and name in the catalog
    id: String,
    system: String,
    missing: MissingBios,
}

impl<S: SystemAdapter> App<S> {
    /// The sheet of the game `g` when its BIOS is on neither card; None: it can open.
    pub(super) fn missing_bios(&self, g: GameRef) -> Option<BiosSheet> {
        let s = self.system_of(g.sys);
        let missing = self.dirs.bios().missing(s, &self.rom_of(g))?;
        lume_core::log::line("lume-ui", &format!("game not opened: system {}, BIOS missing: {}", s.id, missing.files.join(" ")));
        Some(BiosSheet { id: s.id.clone(), system: s.name.clone(), missing })
    }

    pub(super) fn draw_bios(&mut self, c: &mut dyn Canvas, s: &BiosSheet, w: i32, h: i32) {
        let one = s.missing.files.len() == 1;
        let title = match (one, s.id.as_str()) {
            (false, _) => self.tr("bios_t"),
            // English: "An MSX file", "A ColecoVision file"
            (true, "msx" | "msx2") => self.tr("bios_t1_msx"),
            (true, _) => self.tr("bios_t1"),
        };
        let why = match s.missing.ext.as_str() {
            "dsk" | "m3u" => self.tr("bios_disk"),
            "cas" => self.tr("bios_tape"),
            _ => self.tr("bios_all"),
        };
        let copy = self.tr(match (s.missing.apart, one) {
            (false, true) => "bios_copy1",
            (false, false) => "bios_copy",
            // some are on the other card: a core takes the files of one card (second-card D17)
            (true, true) => "bios_join1",
            (true, false) => "bios_join",
        });
        let text = format!("{why} {copy}").replace("{s}", &s.system);
        let (before, after) = text.split_once("{d}").unwrap_or((&text, ""));
        let seg = |text: &str, bold: bool| Seg { text: text.to_string(), bold, nowrap: bold };
        let text = [seg(before, false), seg("bios/", true), seg(after, false)];
        let ok = [self.tr("bios_ok")];
        self.draw_link_body(c, w, h, &title.replace("{s}", &s.system), &text, true, Middle::Files(&s.missing.files), &ok, &[], 0);
    }
}
