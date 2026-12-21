//! Card maintenance request interface (openspec device-fixes D4/D5, docs/LAUNCHER.md).
//!
//! The launcher asks the `lume-card` service for work by creating a file named after the verb
//! in `/run/lume/card/` (folder of the group `game`); the service answers in
//! `/run/lume/card/status`. The last runs are kept on the card, by boot number (no clock):
//! `ROMS/system/card/last-trim`, `last-check` and the request `check-next-boot`.
//!
//! This module is the frozen contract: the service (writer of status and markers), the
//! initramfs (reader of `check-next-boot`) and the launcher panel (reader) agree on it.
//!
//! "Optimize now" (launcher-adjustments 15.4): the launcher writes `check-next-boot` itself
//! (no race with the service before the reboot it starts right after), and the initramfs
//! of the next boot checks ROMS, TRIMs it, then writes `last-check`, `last-trim` and
//! `last-trim-result` (a status line: `ok <bytes>`, bare `ok` or `fail <reason>`). The same
//! request also checks the BOOT partition (FAT) before it is mounted (15.12): `last-boot-check`
//! says `ok <bytes of lost clusters recovered>` (`ok 0`: nothing to fix) or `fail <reason>`.
//!
//! "Expand to the end of the card" (launcher-adjustments 15.11): the same way, with the request
//! `expand-next-boot` and the answers `last-expand` and `last-expand-result` of the initramfs. How
//! much the games partition can grow is asked of the service (`plan-expand`, only root reads the
//! raw partition), which answers in `/run/lume/card/expand-plan`.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::{atomic, paths};

/// A request the launcher can make. Any other file name in the request folder is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// `fstrim -v /storage`.
    Trim,
    /// Creates `ROMS/system/card/check-next-boot`.
    CheckNextBoot,
}

impl Verb {
    pub const ALL: [Verb; 2] = [Verb::Trim, Verb::CheckNextBoot];

    /// The file name of the request.
    pub fn name(self) -> &'static str {
        match self {
            Verb::Trim => "trim",
            Verb::CheckNextBoot => "check-next-boot",
        }
    }

    pub fn parse(name: &str) -> Option<Verb> {
        Verb::ALL.into_iter().find(|v| v.name() == name)
    }
}

/// Content of `/run/lume/card/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// `running`: a trim is in progress.
    Running,
    /// `ok <bytes>` after a trim (bytes trimmed), or a bare `ok` (no size: check request).
    Ok(Option<u64>),
    /// `fail <reason>`.
    Fail(String),
}

impl Status {
    /// Parses the file content; anything that is not one of the four formats is `None`.
    pub fn parse(text: &str) -> Option<Status> {
        let line = text.lines().next()?.trim();
        if line == "running" {
            return Some(Status::Running);
        }
        if line == "ok" {
            return Some(Status::Ok(None));
        }
        if let Some(rest) = line.strip_prefix("ok ") {
            return rest.trim().parse::<u64>().ok().map(|b| Status::Ok(Some(b)));
        }
        if let Some(rest) = line.strip_prefix("fail ") {
            let reason = rest.trim();
            return (!reason.is_empty()).then(|| Status::Fail(reason.to_string()));
        }
        None
    }

    /// The file content, with the final newline.
    pub fn render(&self) -> String {
        match self {
            Status::Running => "running\n".into(),
            Status::Ok(None) => "ok\n".into(),
            Status::Ok(Some(b)) => format!("ok {b}\n"),
            // the reason is one line
            Status::Fail(r) => format!("fail {}\n", r.replace(['\n', '\r'], " ").trim()),
        }
    }
}

/// Request folder: `$LUME_RUN/card` (default `/run/lume/card`).
pub fn request_dir() -> PathBuf {
    crate::paths::CARD.path()
}

pub fn status_path() -> PathBuf {
    request_dir().join("status")
}

/// Marker folder on the card: `ROMS/system/card`.
pub fn marker_dir() -> PathBuf {
    paths::storage().join("system/card")
}

pub fn last_trim_path() -> PathBuf {
    marker_dir().join("last-trim")
}

pub fn last_check_path() -> PathBuf {
    marker_dir().join("last-check")
}

pub fn check_request_path() -> PathBuf {
    marker_dir().join("check-next-boot")
}

/// Name of the result of the last boot-time TRIM, in the marker folder.
pub const LAST_TRIM_RESULT: &str = "last-trim-result";

/// Name of the result of the BOOT check of the same request, in the marker folder.
pub const LAST_BOOT_CHECK: &str = "last-boot-check";

/// The request of the expansion and what the initramfs leaves after it, in the marker folder.
pub const EXPAND_REQUEST: &str = "expand-next-boot";
pub const LAST_EXPAND: &str = "last-expand";
pub const LAST_EXPAND_RESULT: &str = "last-expand-result";

/// The question to the service and its answer, in the request folder.
pub const PLAN_REQUEST: &str = "plan-expand";
pub const PLAN_ANSWER: &str = "expand-plan";

/// "Install on card 2" (launcher-adjustments 20.2): the request that formats the card of slot 2
/// and builds Lume on it (the service's worker `card2`), and its status in the request folder:
/// `running`, `ok <bytes of the new ROMS>` or `fail <code>` ([`Status`]).
pub const CARD2_REQUEST: &str = "build-card2";
pub const CARD2_STATUS: &str = "card2-status";

/// Asks the service in the request folder `dir` how much the games partition can grow: the
/// answer of an earlier question goes first, so [`read_plan`] only sees this one.
pub fn ask_plan(dir: &std::path::Path) -> io::Result<()> {
    let _ = fs::remove_file(dir.join(PLAN_ANSWER));
    fs::write(dir.join(PLAN_REQUEST), b"")
}

/// The service's answer to [`ask_plan`] in `dir`; None while there is none.
pub fn read_plan(dir: &std::path::Path) -> Option<Growth> {
    fs::read_to_string(dir.join(PLAN_ANSWER)).ok().map(|t| Growth::parse(&t))
}

/// Asks the service in `dir` to build Lume on the card of slot 2: the status of an earlier run
/// goes first, then the request (the folder made if needed).
pub fn ask_card2(dir: &std::path::Path) -> io::Result<()> {
    let _ = fs::remove_file(dir.join(CARD2_STATUS));
    fs::create_dir_all(dir)?;
    fs::write(dir.join(CARD2_REQUEST), b"")
}

/// The status of this boot's run on card 2 in `dir` (`running`, `ok <bytes>`, `fail <code>`);
/// None without one or with a broken one.
pub fn read_card2_status(dir: &std::path::Path) -> Option<Status> {
    Status::parse(&fs::read_to_string(dir.join(CARD2_STATUS)).ok()?)
}
/// The disk of slot 2 on both consoles (the `mmc1` of their device trees, P-119).
pub const SLOT2_DISK: &str = "mmcblk1";

/// The card in slot 2 the panel offers to build, in bytes: the disk exists with a size, is an
/// SD card (or says nothing of its type) and none of its partitions is mounted (a card the
/// system runs from, or one in use, is never offered). `sys_block` is `/sys/class/block`,
/// `mounts` the text of `/proc/mounts`.
pub fn slot2_card(sys_block: &std::path::Path, mounts: &str) -> Option<u64> {
    let dir = sys_block.join(SLOT2_DISK);
    let sectors: u64 = fs::read_to_string(dir.join("size")).ok()?.trim().parse().ok()?;
    if sectors == 0 {
        return None;
    }
    if let Ok(t) = fs::read_to_string(dir.join("device/type")) {
        if t.trim() != "SD" {
            return None;
        }
    }
    let node = format!("/dev/{SLOT2_DISK}");
    let mounted = mounts.lines().filter_map(|l| l.split_whitespace().next()).any(|dev| {
        dev.strip_prefix(&node).is_some_and(|rest| rest.is_empty() || rest.strip_prefix('p').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())))
    });
    (!mounted).then_some(sectors * 512)
}

/// How much the games partition can grow without moving data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    /// to the end of the card
    All(u64),
    /// only this much: the tables of the volume end there
    Part(u64),
    /// nothing, or it cannot be known
    None,
}

impl Growth {
    /// `all <bytes>`, `part <bytes>`; `none ...`, `fail ...` and anything else is no growth.
    pub fn parse(text: &str) -> Growth {
        let mut f = text.lines().next().unwrap_or("").split_whitespace();
        match (f.next(), f.next().and_then(|b| b.parse::<u64>().ok()), f.next()) {
            (Some("all"), Some(b), None) if b > 0 => Growth::All(b),
            (Some("part"), Some(b), None) if b > 0 => Growth::Part(b),
            _ => Growth::None,
        }
    }

    pub fn bytes(self) -> u64 {
        match self {
            Growth::All(b) | Growth::Part(b) => b,
            Growth::None => 0,
        }
    }
}

/// The result of the last boot-time TRIM in `dir` (the marker folder); `None` when missing
/// or invalid. `running` is no result.
pub fn read_trim_result(dir: &std::path::Path) -> Option<Status> {
    read_result(dir, LAST_TRIM_RESULT)
}

/// The same for the BOOT check of the last optimization: the bytes of lost clusters it recovered.
pub fn read_boot_check_result(dir: &std::path::Path) -> Option<Status> {
    read_result(dir, LAST_BOOT_CHECK)
}

/// The same for the last expansion.
pub fn read_expand_result(dir: &std::path::Path) -> Option<Status> {
    read_result(dir, LAST_EXPAND_RESULT)
}

fn read_result(dir: &std::path::Path, name: &str) -> Option<Status> {
    Status::parse(&fs::read_to_string(dir.join(name)).ok()?).filter(|s| *s != Status::Running)
}

/// Boot number in a marker file: decimal text; anything else (empty, text, negative) is
/// ignored and reads as "never".
fn parse_boot(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

fn read_boot(path: PathBuf) -> Option<u64> {
    parse_boot(&fs::read_to_string(path).ok()?)
}

/// Boot of the last trim; `None` = never (missing or invalid file).
pub fn last_trim() -> Option<u64> {
    read_boot(last_trim_path())
}

/// Boot of the last check; `None` = never.
pub fn last_check() -> Option<u64> {
    read_boot(last_check_path())
}

/// Boot number written by the request `check-next-boot`; `None` = no request pending.
/// A file that exists with invalid content still is a pending request for the initramfs
/// (it tests existence); this reader only reports the number.
pub fn check_requested() -> Option<u64> {
    read_boot(check_request_path())
}

/// Current status; `None` when the file is missing or invalid.
pub fn read_status() -> Option<Status> {
    Status::parse(&fs::read_to_string(status_path()).ok()?)
}

/// Launcher side: asks the service for `verb` (creates the empty request file).
pub fn request(verb: Verb) -> io::Result<()> {
    let dir = request_dir();
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(verb.name()), b"")
}

/// Service side: publishes the status.
pub fn write_status(status: &Status) -> io::Result<()> {
    atomic::write(&status_path(), status.render().as_bytes())
}

/// Service side: records the boot of the last trim.
pub fn write_last_trim(boot: u64) -> io::Result<()> {
    atomic::write(&last_trim_path(), format!("{boot}\n").as_bytes())
}

/// Boot that consumed the check request records its number.
pub fn write_last_check(boot: u64) -> io::Result<()> {
    atomic::write(&last_check_path(), format!("{boot}\n").as_bytes())
}

/// Service side: leaves the request for the next boot, with the boot that made it.
pub fn write_check_request(boot: u64) -> io::Result<()> {
    atomic::write(&check_request_path(), format!("{boot}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbs_round_trip_and_unknown_is_refused() {
        for v in Verb::ALL {
            assert_eq!(Verb::parse(v.name()), Some(v));
        }
        assert_eq!(Verb::parse("trim"), Some(Verb::Trim));
        assert_eq!(Verb::parse("check-next-boot"), Some(Verb::CheckNextBoot));
        assert_eq!(Verb::parse("status"), None);
        assert_eq!(Verb::parse("rm"), None);
        assert_eq!(Verb::parse(""), None);
    }

    #[test]
    fn growth_of_the_service_answer() {
        assert_eq!(Growth::parse("all 49283072\n"), Growth::All(49283072));
        assert_eq!(Growth::parse("part 3758096384\n"), Growth::Part(3758096384));
        for no in ["none 0\n", "fail refused: not exFAT\n", "", "all", "all x", "all 0", "part -1", "all 1 2", "ok 5"] {
            assert_eq!(Growth::parse(no), Growth::None, "{no:?}");
        }
        assert_eq!((Growth::All(5).bytes(), Growth::Part(6).bytes(), Growth::None.bytes()), (5, 6, 0));
    }

    #[test]
    fn slot2_card_only_a_free_sd_card() {
        let d = crate::testdir::TestDir::new("lume-slot2");
        let disk = d.join(SLOT2_DISK);
        // no card: no disk in sysfs
        assert_eq!(slot2_card(&d, ""), None);
        fs::create_dir_all(disk.join("device")).unwrap();
        fs::write(disk.join("size"), "62333952\n").unwrap();
        assert_eq!(slot2_card(&d, ""), Some(62333952 * 512), "no type file: offered");
        fs::write(disk.join("device/type"), "SD\n").unwrap();
        let sys = "/dev/mmcblk0p1 /boot vfat ro 0 0\n/dev/mmcblk0p2 /storage exfat rw 0 0\n";
        assert_eq!(slot2_card(&d, sys), Some(62333952 * 512));
        // a mounted partition of it, or the whole disk: never offered (the system may run from it)
        assert_eq!(slot2_card(&d, &format!("{sys}/dev/mmcblk1p2 /media exfat rw 0 0\n")), None);
        assert_eq!(slot2_card(&d, "/dev/mmcblk1p1 /boot vfat ro 0 0\n"), None);
        assert_eq!(slot2_card(&d, "/dev/mmcblk1 /mnt vfat ro 0 0\n"), None);
        // another disk with the same start of the name is not it
        assert_eq!(slot2_card(&d, "/dev/mmcblk10p1 /mnt vfat ro 0 0\n"), Some(62333952 * 512));
        fs::write(disk.join("device/type"), "MMC\n").unwrap();
        assert_eq!(slot2_card(&d, sys), None, "an eMMC is no card");
        fs::write(disk.join("device/type"), "SD\n").unwrap();
        fs::write(disk.join("size"), "0\n").unwrap();
        assert_eq!(slot2_card(&d, sys), None, "an empty slot reads size 0");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn plan_and_card2_requests_in_the_folder() {
        let d = crate::testdir::TestDir::create("lume-cardreq-dir");
        // the plan: an old answer goes with the question
        fs::write(d.join("expand-plan"), "all 5\n").unwrap();
        ask_plan(&d).unwrap();
        assert!(d.join("plan-expand").is_file());
        assert_eq!(read_plan(&d), None);
        fs::write(d.join("expand-plan"), "part 3758096384\n").unwrap();
        assert_eq!(read_plan(&d), Some(Growth::Part(3758096384)));
        fs::write(d.join("expand-plan"), "fail refused\n").unwrap();
        assert_eq!(read_plan(&d), Some(Growth::None));
        // card 2: the status of an earlier run goes with the request; the folder is made
        let sub = d.join("card");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("card2-status"), "fail 3\n").unwrap();
        ask_card2(&sub).unwrap();
        assert!(sub.join("build-card2").is_file());
        assert_eq!(read_card2_status(&sub), None);
        ask_card2(&d.join("new")).unwrap();
        assert!(d.join("new/build-card2").is_file());
        for (text, s) in [("running\n", Status::Running), ("ok 63887458304\n", Status::Ok(Some(63887458304))), ("fail 7\n", Status::Fail("7".into()))] {
            fs::write(sub.join("card2-status"), text).unwrap();
            assert_eq!(read_card2_status(&sub), Some(s));
        }
    }

    #[test]
    fn card2_status_of_the_service() {
        assert_eq!(Status::parse("ok 31876710400\n"), Some(Status::Ok(Some(31876710400))));
        assert_eq!(Status::parse("fail write\n"), Some(Status::Fail("write".into())));
        assert_eq!(Status::parse("running\n"), Some(Status::Running));
    }

    #[test]
    fn status_every_state() {
        assert_eq!(Status::parse("running\n"), Some(Status::Running));
        assert_eq!(Status::parse("running"), Some(Status::Running));
        assert_eq!(Status::parse("ok 1048576\n"), Some(Status::Ok(Some(1048576))));
        assert_eq!(Status::parse("ok\n"), Some(Status::Ok(None)));
        assert_eq!(Status::parse("fail not supported\n"), Some(Status::Fail("not supported".into())));
    }

    #[test]
    fn status_invalid_is_ignored() {
        for bad in ["", "\n", "done", "ok abc", "ok -5", "ok 1 2", "fail", "fail \n", "runningx", "OK"] {
            assert_eq!(Status::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn status_render_parses_back() {
        for s in [Status::Running, Status::Ok(None), Status::Ok(Some(42)), Status::Fail("a b".into())] {
            assert_eq!(Status::parse(&s.render()), Some(s));
        }
        assert_eq!(Status::Fail("two\nlines".into()).render(), "fail two lines\n");
    }

    #[test]
    fn boot_markers() {
        assert_eq!(parse_boot("150\n"), Some(150));
        assert_eq!(parse_boot(" 7 "), Some(7));
        assert_eq!(parse_boot(""), None);
        assert_eq!(parse_boot("abc"), None);
        assert_eq!(parse_boot("-3"), None);
    }

    // One test touches the environment (LUME_RUN, LUME_STORAGE), so the files are exercised
    // in a single sequence.
    #[test]
    fn files_round_trip_and_missing_is_never() {
        let d = crate::testdir::TestDir::create("lume-cardreq");
        std::env::set_var("LUME_RUN", d.join("run"));
        std::env::set_var("LUME_STORAGE", d.join("storage"));

        // nothing exists: never, no status, no request
        assert_eq!(last_trim(), None);
        assert_eq!(last_check(), None);
        assert_eq!(check_requested(), None);
        assert_eq!(read_status(), None);

        write_last_trim(150).unwrap();
        write_last_check(151).unwrap();
        write_check_request(152).unwrap();
        assert_eq!(last_trim(), Some(150));
        assert_eq!(last_check(), Some(151));
        assert_eq!(check_requested(), Some(152));
        assert!(d.join("storage/system/card/last-trim").is_file());

        write_status(&Status::Running).unwrap();
        assert_eq!(read_status(), Some(Status::Running));
        write_status(&Status::Ok(Some(4096))).unwrap();
        assert_eq!(read_status(), Some(Status::Ok(Some(4096))));

        // invalid content reads as never / no status
        fs::write(last_trim_path(), "garbage").unwrap();
        fs::write(status_path(), "???").unwrap();
        assert_eq!(last_trim(), None);
        assert_eq!(read_status(), None);

        request(Verb::Trim).unwrap();
        assert!(d.join("run/card/trim").is_file());

        // the boot-time TRIM result
        let md = marker_dir();
        assert_eq!(read_trim_result(&md), None);
        fs::write(md.join(LAST_TRIM_RESULT), "ok 1288490188\n").unwrap();
        assert_eq!(read_trim_result(&md), Some(Status::Ok(Some(1288490188))));
        fs::write(md.join(LAST_TRIM_RESULT), "fail not supported\n").unwrap();
        assert_eq!(read_trim_result(&md), Some(Status::Fail("not supported".into())));
        fs::write(md.join(LAST_TRIM_RESULT), "running\n").unwrap();
        assert_eq!(read_trim_result(&md), None);

        // the BOOT check of the same request (15.12)
        assert_eq!(read_boot_check_result(&md), None);
        fs::write(md.join(LAST_BOOT_CHECK), "ok 297795584\n").unwrap();
        assert_eq!(read_boot_check_result(&md), Some(Status::Ok(Some(297795584))));
        fs::write(md.join(LAST_BOOT_CHECK), "ok 0\n").unwrap();
        assert_eq!(read_boot_check_result(&md), Some(Status::Ok(Some(0))));
        fs::write(md.join(LAST_BOOT_CHECK), "fail errors left\n").unwrap();
        assert_eq!(read_boot_check_result(&md), Some(Status::Fail("errors left".into())));

        let _ = fs::remove_dir_all(&d);
    }
}
