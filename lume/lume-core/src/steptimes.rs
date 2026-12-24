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
/// first). A task whose steps are counted units (`index`) has one value for every unit; a step
/// past the end of a list takes the list's last value.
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
/// - `index` (a console folder, drawn by the launcher itself): an estimate. The tasks `fsck`,
///   `migrate` and `push` that were here were dropped with their screens (nothing wrote them).
pub const DEFAULTS: &[(&str, &[u64])] = &[
    ("boot", &[250, 420, 1270, 400]),
    ("load", &[230, 5, 320]),
    ("exit", &[120, 30, 90]),
    ("power", &[50, 150, 100]),
    ("index", &[50]),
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
            "# Lume: learned times of the loading screen steps (launcher-adjustments 16.7).\n\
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

// ---- learning the boot (task 16.7 part 3): its screen is lume-splash ----
//
// The boot has no publisher: the splash reads the step marks of the kernel log
// (progress::BOOT_MARKS) and the launcher's first frame ends it. The launcher learns it after
// that first frame, once per boot, off the boot path ([`learn_boot`]): step k lasted from its
// mark to the next one (step 4 to the first frame), all on the kernel log clock (microseconds
// since boot, CLOCK_MONOTONIC). Only a boot the splash showed through to the launcher counts:
// no `ERROR:` line, no emergency shell, no frontend given up or started again, no device tree
// list or question waiting for the user, and the splash never gave the screen to the console
// (R2 or a failure: tty1 back in text mode).

/// The latest the launcher's first frame may come after `frontend started:` and still be the
/// end of the boot's step 4 (a later one is a launcher started again, not the boot's).
pub const BOOT_STEP4_MAX_US: u64 = 120_000_000;

/// The marker of this boot's learning in the launcher's runtime folder (tmpfs): one try a boot.
pub const BOOT_MARKER: &str = crate::paths::BOOT_STEPS_LEARNED.name;

/// `(usec, message)` of a `/dev/kmsg` record `prio,seq,usec,flags;message`.
fn kmsg_record(line: &str) -> Option<(u64, &str)> {
    let (head, msg) = line.split_once(';')?;
    let usec = head.split(',').nth(2)?.parse().ok()?;
    Some((usec, msg.trim_end()))
}

/// The four boot step times, centiseconds, from the boot's `/dev/kmsg` records and the
/// launcher's first frame (same clock). None when this boot must not be learned (see above).
pub fn boot_durations(records: &str, first_frame_us: u64) -> Option<[u64; 4]> {
    use crate::progress::{boot_mark, BootMark};
    let mut at: [Option<u64>; 4] = [None; 4];
    for line in records.lines() {
        let Some((usec, msg)) = kmsg_record(line) else { continue };
        if msg.starts_with("lume-bootsel: list shown") || msg.starts_with("lume-bootsel: question shown") {
            return None;
        }
        match boot_mark(msg) {
            Some(BootMark::Step(n)) => {
                let slot = &mut at[n as usize - 1];
                if slot.is_some() {
                    return None;
                }
                *slot = Some(usec);
            }
            Some(_) => return None,
            None => {}
        }
    }
    let t = [at[0]?, at[1]?, at[2]?, at[3]?, first_frame_us];
    if t.windows(2).any(|w| w[1] < w[0]) || first_frame_us - t[3] > BOOT_STEP4_MAX_US {
        return None;
    }
    let mut out = [0u64; 4];
    for (i, d) in out.iter_mut().enumerate() {
        *d = (t[i + 1] - t[i] + 5_000) / 10_000;
    }
    Some(out)
}

/// The kernel log so far: every record of `path` (`/dev/kmsg`, read without waiting; a
/// regular file in the tests).
fn read_kmsg(path: &Path) -> io::Result<String> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path)?;
    let mut out = Vec::new();
    let mut buf = vec![0u8; 8192];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            // records overwritten before they were read, or a signal: go on
            Err(e) if e.raw_os_error() == Some(libc::EPIPE) || e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// The splash kept the screen until the launcher: tty1 is still in graphics mode (KDGETMODE);
/// the splash puts it back in text mode when it shows the console (R2, an error, the device
/// tree list, no framebuffer), and a boot without the splash (the vm) is text too.
pub fn splash_kept_screen(tty: &Path) -> bool {
    use std::os::fd::AsRawFd;
    const KDGETMODE: u32 = 0x4B3B;
    const KD_GRAPHICS: libc::c_int = 1;
    let Ok(f) = std::fs::File::open(tty) else { return false };
    let mut mode: libc::c_int = 0;
    // SAFETY: KDGETMODE writes one int to the pointer given
    let r = unsafe { libc::ioctl(f.as_raw_fd(), KDGETMODE as _, &mut mode) };
    r == 0 && mode == KD_GRAPHICS
}

/// CLOCK_MONOTONIC in microseconds: the clock of the kernel log timestamps.
pub fn monotonic_us() -> u64 {
    // SAFETY: an all-zero timespec is valid (some targets have private padding fields), and
    // clock_gettime fills the one given
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000 + ts.tv_nsec as u64 / 1_000
}

/// Records in `file` (RAM) when the launcher's first frame of this boot was on the screen
/// (`us`, [`monotonic_us`]), for the end of boot event and the boot log (fast-boot D1;
/// aports/lume-core `bootlog`): one line, seconds as the kernel log prints them, `16.874312`.
/// The launcher's user cannot write the kernel log itself. Only the first call of a boot
/// writes: the launcher back from a game, or started again, finds the file and changes
/// nothing. True when this call wrote it.
pub fn mark_first_frame_at(file: &Path, us: u64) -> bool {
    use std::io::Write;
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    // one write: the reader takes the line only with its end
    let line = format!("{}.{:06}\n", us / 1_000_000, us % 1_000_000);
    match std::fs::OpenOptions::new().write(true).create_new(true).open(file) {
        Ok(mut f) => f.write_all(line.as_bytes()).is_ok(),
        Err(_) => false,
    }
}

/// [`mark_first_frame_at`] with the console's path, in the launcher's runtime folder.
pub fn mark_first_frame(us: u64) -> bool {
    mark_first_frame_at(&crate::paths::BOOT_FIRST_FRAME.path(), us)
}

/// Learns this boot's step times, once a boot (`marker`), into `file`: the launcher calls it
/// after its first frame (`first_frame_us`, [`monotonic_us`]). `splash_kept` is
/// [`splash_kept_screen`]. Returns the line to log, None when this boot was already tried.
pub fn learn_boot_at(kmsg: &Path, splash_kept: impl FnOnce() -> bool, marker: &Path, file: &Path, first_frame_us: u64) -> Option<String> {
    if let Some(d) = marker.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    // the marker first: one try a boot, whatever happens next
    if std::fs::OpenOptions::new().write(true).create_new(true).open(marker).is_err() {
        return None;
    }
    if !splash_kept() {
        return Some("boot steps not learned: the splash did not keep the screen (console, R2 or no splash)".into());
    }
    let records = match read_kmsg(kmsg) {
        Ok(r) => r,
        Err(e) => return Some(format!("boot steps not learned: kernel log not read: {e}")),
    };
    let Some(d) = boot_durations(&records, first_frame_us) else {
        return Some("boot steps not learned: not a clean boot to the launcher".into());
    };
    match record_boot(file, &d) {
        Ok(()) => Some(format!("boot steps learned: {} {} {} {} cs", d[0], d[1], d[2], d[3])),
        Err(e) => Some(format!("boot steps not learned: {e}")),
    }
}

/// [`learn_boot_at`] with the console's paths: `/dev/kmsg`, `/dev/tty1`, the marker in the
/// launcher's runtime folder and the card's step-times file.
pub fn learn_boot(first_frame_us: u64) -> Option<String> {
    let kept = || splash_kept_screen(Path::new("/dev/tty1"));
    learn_boot_at(Path::new("/dev/kmsg"), kept, &crate::paths::BOOT_STEPS_LEARNED.path(), &path(), first_frame_us)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmpdir(name: &str) -> crate::testdir::TestDir {
        crate::testdir::TestDir::create(&format!("lume-steptimes-{name}"))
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

    /// A clean boot's kernel log as /dev/kmsg gives it (GA36 2026-12-12 times, task 16.5).
    const BOOT_LOG: &str = "5,0,0,-;Linux version 6.12\n\
        6,410,1500000,-;lume: console: GA36\n\
        6,411,1520000,-;lume: searching for boot disk (PARTUUID=4c554d32-01)...\n\
        6,412,2100000,-;lume: boot disk at /dev/mmcblk0\n\
        6,413,2900000,-;lume-bootsel: soc a33\n \
        SUBSYSTEM=platform\n\
        6,414,4000000,-;lume: root: ga36/SLOTS (lume, runtime, base; read-only)\n\
        6,415,8200000,-;lume: ROMS mounted at /storage\n\
        6,500,20900000,-;lume: frontend started: lume\n";

    #[test]
    fn boot_durations_from_the_marks_and_the_first_frame() {
        assert_eq!(boot_durations(BOOT_LOG, 24_900_000), Some([250, 420, 1270, 400]));
        // rounded to the nearest centisecond
        assert_eq!(boot_durations(BOOT_LOG, 20_904_999), Some([250, 420, 1270, 0]));
        assert_eq!(boot_durations(BOOT_LOG, 20_905_000), Some([250, 420, 1270, 1]));
    }

    #[test]
    fn a_boot_that_failed_or_waited_is_not_learned() {
        let with = |extra: &str| format!("{BOOT_LOG}{extra}");
        assert_eq!(boot_durations(BOOT_LOG, 20_000_000), None, "the first frame before the frontend");
        assert_eq!(boot_durations(BOOT_LOG, 20_900_000 + BOOT_STEP4_MAX_US + 1), None, "a launcher started much later");
        assert_eq!(boot_durations(&with("3,501,21000000,-;lume: ERROR: lume-savesync failed to start\n"), 24_900_000), None);
        assert_eq!(boot_durations(&with("5,502,30000000,-;lume: frontend started: lume\n"), 34_900_000), None, "started again");
        assert_eq!(boot_durations(&with("5,503,22000000,-;lume: frontend stopped after 3 failures in 60s (x)\n"), 24_900_000), None);
        let list = BOOT_LOG.replace("lume-bootsel: soc a33", "lume-bootsel: list shown (3 candidate(s))");
        assert_eq!(boot_durations(&list, 24_900_000), None, "the user chose a device tree");
        let no_roms = BOOT_LOG.replace("6,415,8200000,-;lume: ROMS mounted at /storage\n", "");
        assert_eq!(boot_durations(&no_roms, 24_900_000), None, "no card partition");
    }

    #[test]
    fn the_boot_is_learned_once_and_only_when_the_splash_kept_the_screen() {
        let d = tmpdir("learn");
        let (kmsg, file, marker) = (d.join("kmsg"), d.join(FILE), d.join("run/lume").join(BOOT_MARKER));
        fs::write(&kmsg, BOOT_LOG).unwrap();
        let r = learn_boot_at(&kmsg, || true, &marker, &file, 24_900_000).unwrap();
        assert_eq!(r, "boot steps learned: 250 420 1270 400 cs");
        assert_eq!(StepTimes::load(&file).boot_expected(3), 1270);
        assert!(marker.exists());
        // the launcher again after a game: nothing more this boot
        assert_eq!(learn_boot_at(&kmsg, || panic!("not asked"), &marker, &file, 99_000_000), None);
        // another boot, with the console shown (R2): the marker, no write
        fs::remove_file(&marker).unwrap();
        fs::remove_file(&file).unwrap();
        assert!(learn_boot_at(&kmsg, || false, &marker, &file, 24_900_000).unwrap().contains("did not keep the screen"));
        assert!(!file.exists());
        fs::remove_file(&marker).unwrap();
        assert!(learn_boot_at(&d.join("missing"), || true, &marker, &file, 24_900_000).unwrap().contains("kernel log not read"));
        fs::remove_file(&marker).unwrap();
        // without a card folder: nothing written
        let r = learn_boot_at(&kmsg, || true, &marker, &d.join("nocard/step-times"), 24_900_000).unwrap();
        assert!(r.starts_with("boot steps not learned: "), "{r}");
    }

    #[test]
    fn the_first_frame_is_marked_once_a_boot() {
        let d = tmpdir("first-frame");
        let file = d.join("run/lume/boot-first-frame");
        assert!(mark_first_frame_at(&file, 16_874_312));
        assert_eq!(fs::read_to_string(&file).unwrap(), "16.874312\n");
        // the launcher back from a game
        assert!(!mark_first_frame_at(&file, 99_000_000));
        assert_eq!(fs::read_to_string(&file).unwrap(), "16.874312\n");
        let other = d.join("run/lume/other");
        assert!(mark_first_frame_at(&other, 7_000_042));
        assert_eq!(fs::read_to_string(&other).unwrap(), "7.000042\n", "six digits, as dmesg");
        fs::write(d.join("file"), "").unwrap();
        assert!(!mark_first_frame_at(&d.join("file/boot-first-frame"), 1), "no folder: nothing, no panic");
    }

    #[test]
    fn a_regular_file_is_not_a_console_in_graphics_mode() {
        let d = tmpdir("tty");
        fs::write(d.join("tty1"), "").unwrap();
        assert!(!splash_kept_screen(&d.join("tty1")));
        assert!(!splash_kept_screen(&d.join("missing")));
        assert!(monotonic_us() > 0);
    }
}
