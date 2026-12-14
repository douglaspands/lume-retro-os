//! The time each step of a loading screen usually takes, learned on the console
//! (launcher-adjustments 16.7; docs/LAUNCHER.md, "Protocolo do progresso").
//!
//! The bar of a screen by steps moves smoothly through the share of the current step at the
//! pace that step usually takes ([`crate::progress::Progress::fill_at`]). That pace is the
//! `expect=` of the progress file, which the publisher takes from here: the learned time of
//! the step, or a factory default ([`default_cs`]) the first time.
//!
//! # `ROMS/system/lume/step-times`
//!
//! ```text
//! # comment lines and blank lines are skipped
//! load retroarch/snes9x 1 231      <task> <variant> <step> <centiseconds>
//! load ppsspp/- 3 410
//! exit retroarch/snes9x 2 35
//! power reboot 2 140
//! boot - 3 1180
//! ```
//!
//! - task: a progress task name (`load`, `exit`, `power`, `boot`...).
//! - variant: what makes the same task take another time. For `load` and `exit` the runner and
//!   the core ids, `<runner>/<core>` (`-` without a core: [`variant`]); for `power` the action
//!   (`poweroff` or `reboot`); `-` for everything else. Ids only, **never a game name or a
//!   path** (the project's privacy rule): [`is_variant`] refuses anything else.
//! - step: 1-based.
//! - centiseconds: an EWMA of the measured times ([`ewma`]: the first measure sets it, then
//!   new = 0.7 old + 0.3 measured), clamped to [`MIN_CS`]..[`MAX_CS`].
//!
//! A missing or broken file means the factory defaults; a bad line is skipped (and dropped at
//! the next save). The file is written whole and atomically ([`crate::atomic`]), and only once
//! per task end, for a task that ended `done` (a card write is expensive): the publisher keeps
//! the measures in memory (and in `.<task>.learn` on the tmpfs when another process ends the
//! task) and saves them at its `end(Done)`. Deleting the file goes back to the factory times.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// The file's name in the launcher's card folder.
pub const FILE: &str = "step-times";
/// The shortest and the longest time kept, in centiseconds (50 ms to 10 min).
pub const MIN_CS: u64 = 5;
pub const MAX_CS: u64 = 60_000;
/// The expected time of a step with neither a learned value nor a default.
pub const FALLBACK_CS: u64 = 200;
/// At most this many lines are kept (a file that grows past it takes no new keys).
pub const MAX_ENTRIES: usize = 512;
/// Steps above this are not learned (a counted task with many units shares the last default).
pub const MAX_STEP: u32 = 64;

/// The factory times, in centiseconds, of each step of the tasks published today (step 1
/// first). A task whose steps are counted units (`fsck`, `index`, `migrate`) has one value for
/// every unit; a step past the end of a list takes the list's last value.
///
/// Where the numbers come from:
/// - `boot`: the GA36 boot of 2026-12-12 measured for task 16.5 (tasks.md): the splash starts
///   at ~1.5 s (kernel to `/init`, P-58), `root:` at 4.0 s, `ROMS mounted at` at 8.2 s,
///   `frontend started:` at 20.9 s and the launcher's first frame about 4 s later.
/// - `load`: a RetroArch game opened on the GA36 on 2026-12-14 (frontend log):
///   `loading: step 2 after 2307 ms`, `step 3 after 2357 ms`, `first frame after 5583 ms`.
/// - `exit`: the same log, the exit screen `ended after 2407 ms`; the split between saving,
///   writing to the card and the launcher's start is an estimate (no per-step log yet).
/// - `power`: no measure yet; an estimate (closing the frontend, `persist flush` with its
///   `sync`, the remount of ROMS read-only). The console corrects it from the first power off.
/// - `fsck` (a partition), `index` (a console folder), `migrate` (a step): estimates.
pub const DEFAULTS: &[(&str, &[u64])] = &[
    ("boot", &[250, 420, 1270, 400]),
    ("load", &[230, 5, 320]),
    ("exit", &[120, 30, 90]),
    ("power", &[50, 150, 100]),
    ("fsck", &[300]),
    ("index", &[50]),
    ("migrate", &[100]),
    ("push", &[1000, 300, 500]),
];

/// The factory time of step `step` (1-based) of `task`, in centiseconds.
pub fn default_cs(task: &str, step: u32) -> u64 {
    match DEFAULTS.iter().find(|(t, _)| *t == task) {
        Some((_, list)) if !list.is_empty() => list[(step.max(1) as usize - 1).min(list.len() - 1)],
        _ => FALLBACK_CS,
    }
}

/// `ROMS/system/lume/step-times`.
pub fn path() -> PathBuf {
    crate::paths::card().join(FILE)
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && !s.starts_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'+'))
}

/// A variant: one id, or two ids joined by `/` (`retroarch/snes9x`, `ppsspp/-`, `reboot`,
/// `-`). An id is `[A-Za-z0-9_.+-]`, up to 40 characters, not starting with a dot: no space,
/// so no game name, and no path.
pub fn is_variant(s: &str) -> bool {
    match s.split_once('/') {
        Some((a, b)) => is_id(a) && is_id(b),
        None => is_id(s),
    }
}

/// The variant of a game's `load` and `exit`: `<runner>/<core>`, `-` for a missing or invalid
/// part (`ppsspp/-`).
pub fn variant(runner: &str, core: &str) -> String {
    let part = |s: &str| if is_id(s) { s.to_string() } else { "-".to_string() };
    format!("{}/{}", part(runner), part(core))
}

/// One measure into the average: the first measure sets it, then 0.7 old + 0.3 measured
/// (rounded), both clamped to MIN_CS..MAX_CS.
pub fn ewma(old: Option<u64>, measured: u64) -> u64 {
    let m = measured.clamp(MIN_CS, MAX_CS);
    match old {
        None => m,
        Some(o) => ((7 * o.clamp(MIN_CS, MAX_CS) + 3 * m + 5) / 10).clamp(MIN_CS, MAX_CS),
    }
}

/// The learned times, keyed by (task, variant, step).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepTimes {
    times: BTreeMap<(String, String, u32), u64>,
}

impl StepTimes {
    /// Parses the file's text; bad lines are skipped.
    pub fn parse(text: &str) -> StepTimes {
        let mut s = StepTimes::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split_whitespace().collect();
            let [task, var, step, cs] = f[..] else { continue };
            let (Ok(step), Ok(cs)) = (step.parse::<u32>(), cs.parse::<u64>()) else { continue };
            if !crate::progress::is_task(task) || !is_variant(var) || step == 0 || step > MAX_STEP || s.times.len() >= MAX_ENTRIES {
                continue;
            }
            s.times.insert((task.into(), var.into(), step), cs.clamp(MIN_CS, MAX_CS));
        }
        s
    }

    /// The file's text: a header and one line per time, sorted.
    pub fn format(&self) -> String {
        let mut out = String::from(
            "# Lume: learned times of the loading screens' steps (launcher-adjustments 16.7).\n\
             # <task> <variant> <step> <centiseconds>; delete this file to go back to the factory times.\n",
        );
        for ((task, var, step), cs) in &self.times {
            out.push_str(&format!("{task} {var} {step} {cs}\n"));
        }
        out
    }

    /// The file at `path`; empty when it is missing or unreadable.
    pub fn load(path: &Path) -> StepTimes {
        std::fs::read(path).map(|b| StepTimes::parse(&String::from_utf8_lossy(&b))).unwrap_or_default()
    }

    /// Writes the file atomically. Its folder must exist (no card, nothing written).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        match path.parent() {
            Some(d) if d.is_dir() => crate::atomic::write(path, self.format().as_bytes()),
            _ => Err(io::Error::new(io::ErrorKind::NotFound, "the card folder of the step times does not exist")),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }

    /// The learned time of a step, if any.
    pub fn get(&self, task: &str, variant: &str, step: u32) -> Option<u64> {
        self.times.get(&(task.to_string(), variant.to_string(), step)).copied()
    }

    /// The time to expect for a step: the learned one, else the factory default.
    pub fn expected(&self, task: &str, variant: &str, step: u32) -> u64 {
        self.get(task, variant, step).unwrap_or_else(|| default_cs(task, step))
    }

    /// One measure of a step into its average. Invalid keys are ignored; so is a new key when
    /// the store is full.
    pub fn record(&mut self, task: &str, variant: &str, step: u32, measured_cs: u64) {
        if !crate::progress::is_task(task) || !is_variant(variant) || step == 0 || step > MAX_STEP {
            return;
        }
        let key = (task.to_string(), variant.to_string(), step);
        let old = self.times.get(&key).copied();
        if old.is_none() && self.times.len() >= MAX_ENTRIES {
            return;
        }
        self.times.insert(key, ewma(old, measured_cs));
    }

    // ---- the boot (its screen is the splash, which has no publisher: task 16.7 part 3) ----

    /// The time to expect for boot step `step` (1 to 4).
    pub fn boot_expected(&self, step: u32) -> u64 {
        self.expected("boot", "-", step)
    }
}

/// Records the boot's steps in the file at `path` in one write: `durations_cs[i]` is the time
/// of step i+1 (the caller measures them, e.g. from the kernel log's timestamps of the
/// marks). Only for a boot that reached the launcher.
pub fn record_boot(path: &Path, durations_cs: &[u64]) -> io::Result<()> {
    let mut s = StepTimes::load(path);
    for (i, cs) in durations_cs.iter().enumerate() {
        s.record("boot", "-", i as u32 + 1, *cs);
    }
    s.save(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lume-steptimes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn ewma_starts_with_the_first_measure_then_averages() {
        assert_eq!(ewma(None, 300), 300);
        assert_eq!(ewma(Some(300), 400), 330);
        assert_eq!(ewma(Some(100), 0), 72, "a zero measure counts as MIN_CS");
        assert_eq!(ewma(Some(1000), 1001), 1000);
    }

    #[test]
    fn ewma_is_clamped() {
        assert_eq!(ewma(None, 0), MIN_CS);
        assert_eq!(ewma(None, 1_000_000), MAX_CS);
        assert_eq!(ewma(Some(MAX_CS), 1_000_000), MAX_CS);
        assert_eq!(ewma(Some(1), 1), MIN_CS);
    }

    #[test]
    fn defaults_per_task_and_step() {
        assert_eq!(default_cs("load", 1), 230);
        assert_eq!(default_cs("load", 3), 320);
        assert_eq!(default_cs("boot", 4), 400);
        assert_eq!(default_cs("index", 17), 50, "a counted unit shares the value");
        assert_eq!(default_cs("load", 9), 320, "past the list: the last value");
        assert_eq!(default_cs("nothing", 1), FALLBACK_CS);
        assert_eq!(default_cs("load", 0), 230);
        for (task, list) in DEFAULTS {
            assert!(crate::progress::is_task(task) && !list.is_empty());
            assert!(list.iter().all(|cs| (MIN_CS..=MAX_CS).contains(cs)), "{task}");
        }
    }

    #[test]
    fn variants_are_ids_never_names_or_paths() {
        for ok in ["-", "reboot", "poweroff", "retroarch/snes9x", "ppsspp/-", "retroarch/mupen64plus_next", "retroarch/km_doom-lume"] {
            assert!(is_variant(ok), "{ok}");
        }
        for bad in ["", "Secret Name", "/storage/roms/x", "a/b/c", "../x", ".hidden", "retroarch/", &"a".repeat(41)] {
            assert!(!is_variant(bad), "{bad}");
        }
        assert_eq!(variant("retroarch", "snes9x"), "retroarch/snes9x");
        assert_eq!(variant("ppsspp", ""), "ppsspp/-");
        assert_eq!(variant("sh", "Some Game.zip"), "sh/-", "never a name");
    }

    #[test]
    fn record_learns_per_task_variant_and_step() {
        let mut s = StepTimes::default();
        assert_eq!(s.expected("load", "retroarch/snes9x", 1), 230, "the default first");
        s.record("load", "retroarch/snes9x", 1, 400);
        assert_eq!(s.expected("load", "retroarch/snes9x", 1), 400);
        s.record("load", "retroarch/snes9x", 1, 300);
        assert_eq!(s.get("load", "retroarch/snes9x", 1), Some(370));
        assert_eq!(s.expected("load", "ppsspp/-", 1), 230, "another variant keeps the default");
        s.record("load", "Secret Name", 1, 100);
        s.record("load", "-", 0, 100);
        s.record("Load", "-", 1, 100);
        assert_eq!(s.times.len(), 1, "invalid keys are not learned");
        assert_eq!(s.boot_expected(3), 1270);
    }

    #[test]
    fn file_round_trip_skips_comments_and_garbage() {
        let text = "# header\n\nload retroarch/snes9x 1 231\n  exit ppsspp/- 2 35  \ngarbage line\nload x 1\nload a/b 0 10\nload a/b 1 abc\nload Secret Name 1 10\npower reboot 2 9999999\n";
        let s = StepTimes::parse(text);
        assert_eq!(s.get("load", "retroarch/snes9x", 1), Some(231));
        assert_eq!(s.get("exit", "ppsspp/-", 2), Some(35));
        assert_eq!(s.get("power", "reboot", 2), Some(MAX_CS), "clamped when read");
        assert_eq!(s.times.len(), 3);
        assert_eq!(StepTimes::parse(&s.format()), s);
        assert!(s.format().starts_with("# "));
        let d = tmpdir("file");
        let p = d.join(FILE);
        assert!(StepTimes::load(&p).is_empty(), "missing file: the defaults");
        s.save(&p).unwrap();
        assert_eq!(StepTimes::load(&p), s);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "no temporary left");
        fs::write(&p, [0xff, 0xfe, b'\n', b'x']).unwrap();
        assert!(StepTimes::load(&p).is_empty(), "a broken file: the defaults");
        assert!(StepTimes::default().save(&d.join("missing/step-times")).is_err(), "no card folder, no write");
        assert!(!d.join("missing").exists());
    }

    #[test]
    fn boot_steps_are_recorded_in_one_write() {
        let d = tmpdir("boot");
        let p = d.join(FILE);
        record_boot(&p, &[240, 400, 1300, 380]).unwrap();
        let s = StepTimes::load(&p);
        assert_eq!((s.boot_expected(1), s.boot_expected(3), s.boot_expected(4)), (240, 1300, 380));
        record_boot(&p, &[340]).unwrap();
        assert_eq!(StepTimes::load(&p).boot_expected(1), 270);
    }
}
