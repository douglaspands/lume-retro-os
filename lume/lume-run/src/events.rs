//! Game lines of the events log (lume-launcher D10), in the format of `event` in logs.sh:
//! `<time> <boot> game <OK|FAIL> <detail>`, appended to `$LUME_RUN/logs/events.pending`
//! (copied in batches to `ROMS/logs/events.log`). The detail has the system, the runner, the
//! core, the exit code, how it ended and the duration; never the game name or the ROM path.
//!
//! ```text
//! 2026-11-14T18:30:05 44 game OK snes retroarch snes9x start
//! 2026-11-14T18:43:37 44 game OK snes retroarch snes9x exit=0 end=quit-combo secs=812
//! ```

use std::path::{Path, PathBuf};

use crate::launch::Launch;

pub struct Events {
    dir: PathBuf,
}

/// A word of the detail: no spaces, never empty.
fn word(s: &str) -> String {
    let w: String = s.chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
    if w.is_empty() {
        "-".into()
    } else {
        w
    }
}

pub fn detail_start(l: &Launch) -> String {
    let what = if l.menu { "menu" } else { "start" };
    format!("{} {} {} {what}", word(&l.system), word(&l.runner), word(&l.core))
}

pub fn detail_end(l: &Launch, end: &str, exit: &str, secs: u64) -> String {
    let menu = if l.menu { " menu" } else { "" };
    format!("{} {} {}{menu} exit={exit} end={end} secs={secs}", word(&l.system), word(&l.runner), word(&l.core))
}

impl Events {
    /// Events appended in the logs folder `logs` (`lume_core::events::logs_dir`, a test tree).
    pub fn new(logs: &Path) -> Events {
        Events { dir: logs.to_path_buf() }
    }

    fn write(&self, ok: bool, detail: &str) {
        lume_core::events::append_in(&self.dir, "game", ok, detail);
    }

    pub fn game_start(&self, l: &Launch) {
        self.write(true, &detail_start(l));
    }

    /// lume-card stopped with a game of card 2 open, and the card is there.
    pub fn card_silent(&self) {
        lume_core::events::append_in(&self.dir, "card", false, "service stopped with a game of card 2 open: card still there, the game goes on");
    }

    pub fn game(&self, ok: bool, l: &Launch, end: &str, exit: &str, secs: u64) {
        self.write(ok, &detail_end(l, end, exit, secs));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::parse;

    #[test]
    fn line_has_no_game_name() {
        let l = parse("system=snes\nrunner=retroarch\ncore=snes9x\npath=Secret Game (USA).sfc\nstates=/storage/states/snes/Secret Game (USA)\narg=/bin/ra\narg=/storage/roms/snes/Secret Game (USA).sfc\n").unwrap();
        let d = detail_end(&l, "quit-combo", "0", 812);
        assert_eq!(d, "snes retroarch snes9x exit=0 end=quit-combo secs=812");
        assert_eq!(detail_start(&l), "snes retroarch snes9x start");
        let native = parse("system=ports\nrunner=sh\narg=/bin/sh\n").unwrap();
        assert_eq!(detail_end(&native, "normal", "sig11", 3), "ports sh - exit=sig11 end=normal secs=3");
    }

    #[test]
    fn appends_in_logs_sh_format() {
        let run = lume_core::testdir::TestDir::new("lume-events");
        std::fs::create_dir_all(run.join("logs")).unwrap();
        std::fs::write(run.join("logs/boot-n"), "44\n").unwrap();
        let ev = Events::new(&run.join("logs"));
        let l = parse("system=nes\nrunner=retroarch\ncore=fceumm\narg=/bin/ra\n").unwrap();
        ev.game_start(&l);
        ev.game(false, &l, "normal", "1", 5);
        let text = std::fs::read_to_string(run.join("logs/events.pending")).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        let f: Vec<&str> = lines[1].splitn(5, ' ').collect();
        assert_eq!(f[0].len(), 19);
        assert_eq!(&f[1..4], ["44", "game", "FAIL"]);
        assert_eq!(f[4], "nes retroarch fceumm exit=1 end=normal secs=5");
    }
}
