//! Card maintenance request interface (openspec device-fixes D4/D5, lume-integration 3.4;
//! docs/LAUNCHER.md, docs/SERVICOS.md section 9).
//!
//! The launcher asks the `lume-card` service for work with one line on its request FIFO,
//! `/run/lume/card/cmd` (the contract of docs/SERVICOS.md section 19, `contract::Service::send`:
//! it never waits and never makes the FIFO), and the service answers in the keys of
//! `/run/lume/card/state` (`version 1`, then):
//!
//! ```text
//! version 1
//! card2 ok 63887458304
//! plan part 3758096384
//! trim ok 1288490188
//! pid 812
//! ```
//!
//! `trim` and `card2` hold a [`Status`] (`running`, `ok <bytes>`, `fail <reason>`), `plan` a
//! [`Growth`]. The keys that were never set are not there. The last runs are kept on the card, by
//! boot number (no clock): `ROMS/system/card/last-trim`, `last-check` and the request
//! `check-next-boot`.
//!
//! This module is the frozen contract: the service (writer of the state and of the markers), the
//! initramfs (reader of `check-next-boot`) and the launcher panel (reader) agree on it. The
//! shell writer's sample is in `tests/card/test_card.sh`.
//!
//! "Optimize now" (launcher-adjustments 15.4): the launcher writes `check-next-boot` itself on
//! the card (no race with the service before the reboot it starts right after; the service has
//! no request for it), and the initramfs of the next boot checks ROMS, TRIMs it, then writes
//! `last-check`, `last-trim` and `last-trim-result` (a status line: `ok <bytes>`, bare `ok` or
//! `fail <reason>`). The same request also checks the BOOT partition (FAT) before it is mounted
//! (15.12): `last-boot-check` says `ok <bytes of lost clusters recovered>` (`ok 0`: nothing to
//! fix) or `fail <reason>`. That marker is on the card, not in `/run`: it stays as it is.
//!
//! "Expand to the end of the card" (launcher-adjustments 15.11): the same way, with the request
//! `expand-next-boot` and the answers `last-expand` and `last-expand-result` of the initramfs. How
//! much the games partition can grow is asked of the service (`plan-expand`, only root reads the
//! raw partition), which answers in the key `plan` of its state. The plan only depends on the
//! partition table, which does not change while the console runs: the answer of an earlier
//! request is as good as a new one, so the launcher does not wait for a fresh one.
//!
//! Card 2 in use for games (openspec second-card, D2, D11, D16), served by `slot2` of lume-card.
//! [`read_card2`] is None until its first look at the slot.
//!
//! ```text
//! eject-card2 fail game
//! slot2 ready
//! slot2-fs exfat
//! slot2-id 3f9c0a17be52d846 42
//! slot2-size 63864569856
//! ```
//!
//! `slot2` is what the card is now ([`Slot2`]); the others describe it ([`Card2`]). A request on
//! card 2 has its result in a key of its own ([`Verb::key`]), a [`Status`] whose failure is a
//! [`Reason`]: a refused eject leaves `slot2 ready`. `safe` is written only after an unmount that
//! worked.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::cardmark::Mark;
use crate::contract::{SendError, Service, State};
use crate::{atomic, paths};

/// The state versions this build reads; the service writes the last one.
pub const VERSIONS: &[u32] = &[1];

/// A request the launcher (or `lume-ctl`) can make: the first word of a line of the FIFO. Any
/// other verb is refused by the service, with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// `fstrim -v /storage`; the key `trim` of the state.
    Trim,
    /// How much the games partition can grow; the key `plan`.
    PlanExpand,
    /// Formats the card of slot 2 and builds Lume on it; the key `card2`.
    BuildCard2,
    /// Writes what is pending on card 2 and unmounts it.
    EjectCard2,
    /// Uses the card in slot 2 again without taking it out: after an eject, a refusal or a failure.
    MountCard2,
    /// Formats the card of slot 2 for games only (one exFAT partition) and mounts it.
    FormatCard2,
    /// Whether the card in use still takes data and gives them back; one that does not leaves `ready`.
    /// Nothing answers for a good card: the key is there only while a check failed once.
    CheckCard2,
}

impl Verb {
    pub const ALL: [Verb; 7] = [Verb::Trim, Verb::PlanExpand, Verb::BuildCard2, Verb::EjectCard2, Verb::MountCard2, Verb::FormatCard2, Verb::CheckCard2];

    /// The word of the request.
    pub fn name(self) -> &'static str {
        match self {
            Verb::Trim => "trim",
            Verb::PlanExpand => "plan-expand",
            Verb::BuildCard2 => "build-card2",
            Verb::EjectCard2 => "eject-card2",
            Verb::MountCard2 => "mount-card2",
            Verb::FormatCard2 => "format-card2",
            Verb::CheckCard2 => "check-card2",
        }
    }

    /// The key of the state with its result: the verb's own name but for the two older ones.
    pub fn key(self) -> &'static str {
        match self {
            Verb::PlanExpand => KEY_PLAN,
            Verb::BuildCard2 => KEY_CARD2,
            v => v.name(),
        }
    }

    pub fn parse(name: &str) -> Option<Verb> {
        Verb::ALL.into_iter().find(|v| v.name() == name)
    }
}

/// A result of the state: the key `trim` (`running`, `ok <bytes>`, `fail <reason>`), the key
/// `card2` (`running`, `ok <bytes of the new ROMS>`, `fail <code>`), and the result lines of the
/// initramfs on the card.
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

    /// Why a request on card 2 failed.
    pub fn reason(&self) -> Option<Reason> {
        match self {
            Status::Fail(code) => Some(Reason::parse(code)),
            _ => None,
        }
    }
}

/// Why card 2 is not used, or a request on it failed: one word, the same in `slot2 refused`,
/// `slot2 failed` and `fail` of `card2`, `eject-card2`, `mount-card2` and `format-card2`. Which
/// ones each may give is in docs/SERVICOS.md, section 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// neither exFAT nor FAT32, or no partition
    BadFs,
    /// its file system or its partition is larger than the card
    Size,
    /// the check could not repair it
    Damaged,
    /// the card only reads (its lock, or a worn card)
    ReadOnly,
    /// read errors, or what is read changes
    Read,
    /// it is the system card
    System,
    /// another card with the factory identifier (CID) of the system card: they cannot be told apart
    SameCid,
    /// not an SD card
    NotSd,
    /// no card in slot 2
    NoCard,
    /// a game of card 2 is running
    Game,
    /// files are being copied, moved or removed on it
    Copy,
    /// the PC has it open over the cable (MTP)
    Pc,
    /// the unmount said in use, or another request on card 2 is running
    Busy,
    /// a partition of it is mounted elsewhere
    Mounted,
    /// too small for the system
    Small,
    /// the running system cannot be the source of an install
    Source,
    /// a write failed
    Write,
    /// what was written did not read back
    Verify,
    /// the card left in the middle
    Gone,
    /// anything else, and a word of a newer service
    Other,
}

impl Reason {
    pub const ALL: [Reason; 20] = [
        Reason::BadFs,
        Reason::Size,
        Reason::Damaged,
        Reason::ReadOnly,
        Reason::Read,
        Reason::System,
        Reason::SameCid,
        Reason::NotSd,
        Reason::NoCard,
        Reason::Game,
        Reason::Copy,
        Reason::Pc,
        Reason::Busy,
        Reason::Mounted,
        Reason::Small,
        Reason::Source,
        Reason::Write,
        Reason::Verify,
        Reason::Gone,
        Reason::Other,
    ];

    /// The word in the state.
    pub fn name(self) -> &'static str {
        match self {
            Reason::BadFs => "badfs",
            Reason::Size => "size",
            Reason::Damaged => "damaged",
            Reason::ReadOnly => "readonly",
            Reason::Read => "read",
            Reason::System => "system",
            Reason::SameCid => "samecid",
            Reason::NotSd => "notsd",
            Reason::NoCard => "nocard",
            Reason::Game => "game",
            Reason::Copy => "copy",
            Reason::Pc => "pc",
            Reason::Busy => "busy",
            Reason::Mounted => "mounted",
            Reason::Small => "small",
            Reason::Source => "source",
            Reason::Write => "write",
            Reason::Verify => "verify",
            Reason::Gone => "gone",
            Reason::Other => "other",
        }
    }

    /// A word this build does not know is [`Reason::Other`]: still a refusal.
    pub fn parse(word: &str) -> Reason {
        Reason::ALL.into_iter().find(|r| r.name() == word).unwrap_or(Reason::Other)
    }
}

/// What the card in slot 2 is now, the key `slot2`. Only [`Slot2::Ready`] has it mounted for use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot2 {
    /// `absent`: no card (one taken out after `safe` too)
    Absent,
    /// `mounting`
    Mounting,
    /// `checking`: a dirty exFAT being repaired, before the mount
    Checking,
    /// `ready`: mounted in `/storage2`, in use
    Ready,
    /// `refused <reason>`: a card that cannot be used as it is; nothing was written to it
    Refused(Reason),
    /// `ejecting`: being released, not to be taken out yet
    Ejecting,
    /// `safe`: unmounted, may be taken out. Stays until the card leaves or a request uses it
    Safe,
    /// `gone`: it left while in use. Stays until another card comes in
    Gone,
    /// `formatting <step> <total>`
    Formatting(u32, u32),
    /// `installing`: `build-card2` is running (its steps are in the task `card2`)
    Installing,
    /// `failed <reason>`: a format or an install stopped in the middle, the card holds nothing
    Failed(Reason),
}

impl Slot2 {
    /// Reads the value of the key; None for a word this build does not know, or out of the format.
    pub fn parse(value: &str) -> Option<Slot2> {
        let mut f = value.split(' ');
        let word = f.next()?;
        let (a, b) = (f.next(), f.next());
        if f.next().is_some() {
            return None;
        }
        Some(match (word, a, b) {
            ("absent", None, None) => Slot2::Absent,
            ("mounting", None, None) => Slot2::Mounting,
            ("checking", None, None) => Slot2::Checking,
            ("ready", None, None) => Slot2::Ready,
            ("refused", Some(r), None) => Slot2::Refused(Reason::parse(r)),
            ("ejecting", None, None) => Slot2::Ejecting,
            ("safe", None, None) => Slot2::Safe,
            ("gone", None, None) => Slot2::Gone,
            ("formatting", Some(n), Some(of)) => {
                let (n, of) = (n.parse().ok()?, of.parse().ok()?);
                if n == 0 || n > of {
                    return None;
                }
                Slot2::Formatting(n, of)
            }
            ("installing", None, None) => Slot2::Installing,
            ("failed", Some(r), None) => Slot2::Failed(Reason::parse(r)),
            _ => return None,
        })
    }

    /// The value of the key.
    pub fn render(self) -> String {
        match self {
            Slot2::Absent => "absent".into(),
            Slot2::Mounting => "mounting".into(),
            Slot2::Checking => "checking".into(),
            Slot2::Ready => "ready".into(),
            Slot2::Refused(r) => format!("refused {}", r.name()),
            Slot2::Ejecting => "ejecting".into(),
            Slot2::Safe => "safe".into(),
            Slot2::Gone => "gone".into(),
            Slot2::Formatting(n, of) => format!("formatting {n} {of}"),
            Slot2::Installing => "installing".into(),
            Slot2::Failed(r) => format!("failed {}", r.name()),
        }
    }
}

/// The file system of card 2, the key `slot2-fs`: the kernel's name of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fs {
    Exfat,
    /// FAT32: no file of 4 GB or more
    Vfat,
}

impl Fs {
    pub fn parse(value: &str) -> Option<Fs> {
        match value {
            "exfat" => Some(Fs::Exfat),
            "vfat" => Some(Fs::Vfat),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Fs::Exfat => "exfat",
            Fs::Vfat => "vfat",
        }
    }
}

/// Card 2 in one read of the state. The free space is not here (it changes at every write): who
/// shows it asks the file system of [`paths::storage2`] while the card is ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card2 {
    pub slot: Slot2,
    /// `slot2-fs`, when known
    pub fs: Option<Fs>,
    /// `slot2-size`: the bytes of the whole card, while there is one
    pub size: Option<u64>,
    /// `slot2-id <id> <count>`: which card and which mount, only when ready
    pub mark: Option<Mark>,
    /// `slot2-unsaved`: the last save or state that did not reach the card, only when ready
    pub unsaved: Option<Unsaved>,
}

/// A save or a state of a game that did not reach card 2, though the card answers: the key
/// `slot2-unsaved <uptime> io|full`. The player is told to save again, once for each value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsaved {
    /// the card had no room; else it failed for a moment
    pub full: bool,
    value: String,
}

impl Unsaved {
    pub fn parse(value: &str) -> Option<Unsaved> {
        let (at, why) = value.split_once(' ')?;
        at.parse::<u64>().ok()?;
        let full = match why {
            "io" => false,
            "full" => true,
            _ => return None,
        };
        Some(Unsaved { full, value: value.into() })
    }

    /// True once for each failure, for whoever shows it first: the game that is open or the launcher.
    pub fn take(&self, runtime: &Path) -> bool {
        let told = crate::paths::CARD2_TOLD.under(runtime);
        if fs::read_to_string(&told).is_ok_and(|t| t.trim_end() == self.value) {
            return false;
        }
        if let Err(e) = crate::atomic::replace(&told, format!("{}\n", self.value).as_bytes()) {
            crate::log::line("lume", &format!("slot2-unsaved told and not kept: {e}"));
        }
        true
    }
}

impl Card2 {
    /// From a state read by the contract's reader; None without the key `slot2` (the slot was not
    /// looked at yet, or a service from before the second card) or with one out of the format.
    pub fn of(state: &State) -> Option<Card2> {
        let slot = Slot2::parse(state.get(KEY_SLOT2)?)?;
        Some(Card2 {
            slot,
            fs: state.get(KEY_SLOT2_FS).and_then(Fs::parse),
            size: state.get(KEY_SLOT2_SIZE).and_then(|b| b.parse().ok()).filter(|b| *b > 0),
            mark: state.get(KEY_SLOT2_ID).filter(|_| slot == Slot2::Ready).and_then(Mark::parse_pair),
            unsaved: state.get(KEY_SLOT2_UNSAVED).filter(|_| slot == Slot2::Ready).and_then(Unsaved::parse),
        })
    }
}

/// What a repair of card 2 did to its saves and states, the key `slot2-repair`:
/// `<gone> <changed> [<folder>]` or `unknown [<folder>]`. The folder, under `recovery/` of card 1,
/// has the copy made before the repair; without it there is no copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repair {
    /// files gone and changed; None: they could not be compared
    pub counts: Option<(u64, u64)>,
    pub folder: Option<String>,
}

impl Repair {
    pub fn parse(value: &str) -> Option<Repair> {
        let mut f = value.split(' ').filter(|w| !w.is_empty());
        let counts = match f.next()? {
            "unknown" => None,
            gone => Some((gone.parse().ok()?, f.next()?.parse().ok()?)),
        };
        let folder = f.next().map(str::to_string);
        f.next().is_none().then_some(Repair { counts, folder })
    }

    /// The value of the key.
    pub fn render(&self) -> String {
        let counts = self.counts.map_or_else(|| "unknown".into(), |(g, o)| format!("{g} {o}"));
        match &self.folder {
            Some(d) => format!("{counts} {d}"),
            None => counts,
        }
    }
}

/// All that the launcher shows of card 2, from one read of the state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card2Seen {
    pub card: Card2,
    pub repair: Option<Repair>,
    /// the results of the last `eject-card2` and `mount-card2`
    pub eject: Option<Status>,
    pub mount: Option<Status>,
    /// the last `format-card2`; `ok` with the bytes of the card
    pub format: Option<Status>,
    /// `fail`: the card in use did not answer a check, and is being tried once more
    pub check: Option<Status>,
    /// which writing of the state it was (inode, time): an answer equal to the one before it
    /// is told apart from the old one
    pub stamp: (u64, i64, i64),
}

impl Card2Seen {
    /// The card is in use and nothing says that it stopped answering: its free space may be shown
    /// (the kernel gives it from memory, also for a card that is dead).
    pub fn answers(&self) -> bool {
        self.card.slot == Slot2::Ready && !matches!(self.check, Some(Status::Fail(_)))
    }
}

/// [`Card2Seen`] of the service in `dir`; None as [`read_card2`].
pub fn read_card2_seen(dir: &Path) -> Option<Card2Seen> {
    use std::os::unix::fs::MetadataExt;
    // the stamp first: a state written in between then reads as newer than it, never as older
    let m = fs::metadata(dir.join("state")).ok()?;
    let state = service_in(dir).reader("lume").read().ok()?;
    let status = |v: Verb| state.get(v.key()).and_then(Status::parse);
    Some(Card2Seen {
        card: Card2::of(&state)?,
        repair: state.get(KEY_SLOT2_REPAIR).and_then(Repair::parse),
        eject: status(Verb::EjectCard2),
        mount: status(Verb::MountCard2),
        format: status(Verb::FormatCard2),
        check: status(Verb::CheckCard2),
        stamp: (m.ino(), m.mtime(), m.mtime_nsec()),
    })
}

/// The service folder: `$LUME_RUN/card` (default `/run/lume/card`), with `state` and `cmd`.
pub fn request_dir() -> PathBuf {
    crate::paths::CARD.path()
}

/// The service in the folder `dir` (the launcher's, movable in tests).
pub fn service_in(dir: &Path) -> Service {
    Service::at("card", dir.to_path_buf(), VERSIONS)
}

/// The service in [`request_dir`].
pub fn service() -> Service {
    service_in(&request_dir())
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

/// The request of the check at the next boot, in the marker folder: it is the initramfs that
/// reads it (the launcher writes it, no service takes part), so it stays a file on the card.
pub const CHECK_REQUEST: &str = "check-next-boot";

pub fn check_request_path() -> PathBuf {
    marker_dir().join(CHECK_REQUEST)
}

/// Name of the result of the last boot-time TRIM, in the marker folder.
pub const LAST_TRIM_RESULT: &str = "last-trim-result";

/// Name of the result of the BOOT check of the same request, in the marker folder.
pub const LAST_BOOT_CHECK: &str = "last-boot-check";

/// The request of the expansion and what the initramfs leaves after it, in the marker folder.
pub const EXPAND_REQUEST: &str = "expand-next-boot";
pub const LAST_EXPAND: &str = "last-expand";
pub const LAST_EXPAND_RESULT: &str = "last-expand-result";

/// The keys of the state: a trim's status, the plan of the expansion, the status of card 2
/// ("Install on card 2", launcher-adjustments 20.2: the service's worker `card2` formats the card
/// of slot 2 and builds Lume on it).
pub const KEY_TRIM: &str = "trim";
pub const KEY_PLAN: &str = "plan";
pub const KEY_CARD2: &str = "card2";
/// The keys of the card in slot 2 ([`Card2`]). The service sets the other three before `slot2
/// ready`, and leaves `ready` before it takes them away: another writer may publish in between.
pub const KEY_SLOT2: &str = "slot2";
pub const KEY_SLOT2_FS: &str = "slot2-fs";
pub const KEY_SLOT2_ID: &str = "slot2-id";
pub const KEY_SLOT2_SIZE: &str = "slot2-size";
pub const KEY_SLOT2_REPAIR: &str = "slot2-repair";
pub const KEY_SLOT2_UNSAVED: &str = "slot2-unsaved";

/// Sends `verb` to the service in the folder `dir`, without waiting. Errors, as the contract
/// says them: no service is `NotFound`, a full FIFO `WouldBlock`.
pub fn request_in(dir: &Path, verb: Verb) -> io::Result<()> {
    service_in(dir).send(verb.name()).map_err(|e| match e {
        SendError::NotRunning => io::Error::new(io::ErrorKind::NotFound, e),
        SendError::Busy => io::Error::new(io::ErrorKind::WouldBlock, e),
        SendError::Invalid(_) => io::Error::new(io::ErrorKind::InvalidInput, e),
        SendError::Io(k) => io::Error::new(k, e),
    })
}

/// Launcher side: asks the service for `verb`.
pub fn request(verb: Verb) -> io::Result<()> {
    request_in(&request_dir(), verb)
}

/// The value of `key` in the state of the service in `dir`; None for a service that does not run
/// (no state, a `pid` that is gone), a version this build does not know (logged once per read), a
/// state out of the format, or a key not set yet.
fn read_key(dir: &Path, key: &str) -> Option<String> {
    service_in(dir).reader("lume").read().ok()?.get(key).map(str::to_string)
}

/// Asks the service in `dir` how much the games partition can grow. A state from an earlier
/// question stays (it is the same answer, see the module docs): [`read_plan`] reads it.
pub fn ask_plan(dir: &Path) -> io::Result<()> {
    request_in(dir, Verb::PlanExpand)
}

/// The plan in the state of the service in `dir`; None while there is none.
pub fn read_plan(dir: &Path) -> Option<Growth> {
    read_key(dir, KEY_PLAN).map(|t| Growth::parse(&t))
}

/// Asks the service in `dir` to build Lume on the card of slot 2. The service answers `card2
/// running` at once, then `ok <bytes>` or `fail <code>`; the result of an earlier run stays in
/// the state until it does.
pub fn ask_card2(dir: &Path) -> io::Result<()> {
    request_in(dir, Verb::BuildCard2)
}

/// The status of this boot's run on card 2 in the state of the service in `dir` (`running`,
/// `ok <bytes>`, `fail <code>`); None without one or with a broken one.
pub fn read_card2_status(dir: &Path) -> Option<Status> {
    Status::parse(&read_key(dir, KEY_CARD2)?)
}

/// The card in slot 2 in the state of the service in `dir`; None when it does not say
/// ([`Card2::of`]) or does not run: card 2 is not to be used then.
pub fn read_card2(dir: &Path) -> Option<Card2> {
    Card2::of(&service_in(dir).reader("lume").read().ok()?)
}

/// The result of the last request `verb` (not `plan-expand`, see [`read_plan`]) in the state of
/// the service in `dir`.
pub fn read_status(dir: &Path, verb: Verb) -> Option<Status> {
    Status::parse(&read_key(dir, verb.key())?)
}

/// The status of this boot's last trim in the state of the service in `dir`.
pub fn read_trim_status(dir: &Path) -> Option<Status> {
    Status::parse(&read_key(dir, KEY_TRIM)?)
}

/// The disk of slot 2 on both consoles (the `mmc1` of their device trees, P-119).
pub const SLOT2_DISK: &str = "mmcblk1";

/// The card in slot 2 the panel offers to build, in bytes: the disk exists with a size, is an
/// SD card (or says nothing of its type) and none of its partitions is mounted but at `/storage2`
/// (a card the system runs from is never offered; one in use for games is released by the service
/// before it is formatted, second-card D14). `sys_block` is `/sys/class/block`,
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
    let mounted = mounts.lines().filter_map(|l| l.split_once(' ')).filter(|(_, rest)| !rest.starts_with("/storage2 ")).any(|(dev, _)| {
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

/// Boot number written in the marker `check-next-boot`; `None` = no request pending.
/// A file that exists with invalid content still is a pending request for the initramfs
/// (it tests existence); this reader only reports the number.
pub fn check_requested() -> Option<u64> {
    read_boot(check_request_path())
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
        assert_eq!(Verb::parse("plan-expand"), Some(Verb::PlanExpand));
        assert_eq!(Verb::parse("build-card2"), Some(Verb::BuildCard2));
        assert_eq!(Verb::ALL.map(Verb::name), ["trim", "plan-expand", "build-card2", "eject-card2", "mount-card2", "format-card2", "check-card2"]);
        assert_eq!(Verb::ALL.map(Verb::key), ["trim", "plan", "card2", "eject-card2", "mount-card2", "format-card2", "check-card2"]);
        // the check at the next boot is a marker on the card, no request of the service
        assert_eq!(Verb::parse("check-next-boot"), None);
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
        // in use as card 2: offered, the service releases it first
        assert_eq!(slot2_card(&d, &format!("{sys}/dev/mmcblk1p2 /storage2 exfat rw 0 0\n")), Some(62333952 * 512));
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

    fn mkfifo(p: &Path) {
        let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o620) }, 0);
    }

    /// What `card-event` writes for a trim, a plan and a card 2 (tests/card/test_card.sh and
    /// test_card2.sh check the shell's text against this same sample): the writer's side of the
    /// contract is the shell, the reader's side is read here.
    const SAMPLE: &str = "version 1\ncard2 ok 63887458304\nplan part 3758096384\ntrim ok 1288490188\npid 1\n";

    #[test]
    fn the_state_the_shell_writes_is_read() {
        let d = crate::testdir::TestDir::create("lume-cardreq-state");
        assert_eq!((read_plan(&d), read_card2_status(&d), read_trim_status(&d)), (None, None, None), "no service");
        fs::write(d.join("state"), SAMPLE).unwrap();
        assert_eq!(read_plan(&d), Some(Growth::Part(3758096384)));
        assert_eq!(read_card2_status(&d), Some(Status::Ok(Some(63887458304))));
        assert_eq!(read_trim_status(&d), Some(Status::Ok(Some(1288490188))));
        // the service just started: no key set, nothing is none
        fs::write(d.join("state"), "version 1\npid 1\n").unwrap();
        assert_eq!((read_plan(&d), read_card2_status(&d), read_trim_status(&d)), (None, None, None));
        // each result the service has
        for (text, s) in [("running", Status::Running), ("ok 63887458304", Status::Ok(Some(63887458304))), ("fail 7", Status::Fail("7".into()))] {
            fs::write(d.join("state"), format!("version 1\ncard2 {text}\npid 1\n")).unwrap();
            assert_eq!(read_card2_status(&d), Some(s));
        }
        // a plan the service could not make is no growth, and is an answer all the same
        fs::write(d.join("state"), "version 1\nplan fail refused: not exFAT\npid 1\n").unwrap();
        assert_eq!(read_plan(&d), Some(Growth::None));
        // a version this build does not know, a cut state, a service that died: unavailable
        for text in ["version 2\nplan all 5\npid 1\n", "version 1\nplan all 5", "version 1\nplan all 5\npid 4194304\n"] {
            fs::write(d.join("state"), text).unwrap();
            assert_eq!(read_plan(&d), None, "{text:?}");
        }
    }

    /// Card 2 as the service writes it (second-card 2.2), the older keys beside it.
    const SAMPLE_CARD2: &str = "version 1\ncard2 ok 63887458304\neject-card2 fail game\nplan part 3758096384\nslot2 ready\nslot2-fs exfat\nslot2-id 3f9c0a17be52d846 42\nslot2-size 63864569856\ntrim ok 1288490188\npid 1\n";

    #[test]
    fn card_2_in_the_state() {
        let d = crate::testdir::TestDir::create("lume-cardreq-slot2");
        assert_eq!(read_card2(&d), None, "no service");
        // the shell's own writer (state.sh) makes the sample from the parts
        let script = r#". "$1"
while read -r k v; do state_part "$2/parts" "$k" "$v"; done
state_publish "$2/state" 1 "$2/parts" 1"#;
        let parts: String = SAMPLE_CARD2.lines().filter(|l| !l.starts_with("version") && !l.starts_with("pid")).rev().map(|l| format!("{l}\n")).collect();
        fs::write(d.join("in"), parts).unwrap();
        let lib = crate::testdir::repo().join("aports/lume-core/files/usr/libexec/lume/state.sh");
        let ok = std::process::Command::new("sh").args(["-c", script, "sh"]).arg(lib).arg(d.path()).env("LC_ALL", "C").stdin(fs::File::open(d.join("in")).unwrap()).status().unwrap();
        assert!(ok.success());
        assert_eq!(fs::read_to_string(d.join("state")).unwrap(), SAMPLE_CARD2);

        let c = read_card2(&d).unwrap();
        assert_eq!(c, Card2 { slot: Slot2::Ready, fs: Some(Fs::Exfat), size: Some(63864569856), mark: Mark::new("3f9c0a17be52d846", 42), unsaved: None });
        assert_eq!(read_status(&d, Verb::EjectCard2).unwrap().reason(), Some(Reason::Game));
        assert_eq!((read_status(&d, Verb::FormatCard2), read_status(&d, Verb::MountCard2)), (None, None));
        // the readers of today see what they saw
        assert_eq!(read_plan(&d), Some(Growth::Part(3758096384)));
        assert_eq!(read_card2_status(&d), Some(Status::Ok(Some(63887458304))));
        assert_eq!(read_trim_status(&d), Some(Status::Ok(Some(1288490188))));
        assert_eq!(read_status(&d, Verb::BuildCard2), read_card2_status(&d));

        // a service from before the second card says nothing of the slot
        fs::write(d.join("state"), SAMPLE).unwrap();
        assert_eq!(read_card2(&d), None);
        // the id counts only while the card is ready; a bad detail does not hide the state
        fs::write(d.join("state"), "version 1\nslot2 safe\nslot2-fs ntfs\nslot2-id 3f9c0a17be52d846 42\nslot2-size x\npid 1\n").unwrap();
        assert_eq!(read_card2(&d), Some(Card2 { slot: Slot2::Safe, fs: None, size: None, mark: None, unsaved: None }));
        // a save that did not reach the card: only of a card in use, told once for each failure
        let unsaved = |slot: &str, value: &str| {
            fs::write(d.join("state"), format!("version 1\nslot2 {slot}\nslot2-unsaved {value}\npid {}\n", std::process::id())).unwrap();
            read_card2(&d).unwrap().unsaved
        };
        for bad in ["io", "x io", "100 other", "100"] {
            assert_eq!(unsaved("ready", bad), None, "{bad}");
        }
        assert_eq!(unsaved("ejecting", "100 io"), None);
        let (a, b) = (unsaved("ready", "100 io").unwrap(), unsaved("ready", "250 full").unwrap());
        assert_eq!((a.full, b.full), (false, true));
        assert_eq!([a.take(&d), a.take(&d), b.take(&d), b.take(&d)], [true, false, true, false]);
        // a service that died with the card in use: not to be used
        fs::write(d.join("state"), "version 1\nslot2 ready\npid 4194304\n").unwrap();
        assert_eq!(read_card2(&d), None);
    }

    #[test]
    fn what_a_repair_did_is_read() {
        let r = |counts, folder: Option<&str>| Some(Repair { counts, folder: folder.map(str::to_string) });
        for (text, want) in [
            ("2 1 card2-ab-1", r(Some((2, 1)), Some("card2-ab-1"))),
            ("0 3", r(Some((0, 3)), None)),
            ("unknown", r(None, None)),
            ("unknown card2-ab-1", r(None, Some("card2-ab-1"))),
        ] {
            assert_eq!(Repair::parse(text), want, "{text}");
            assert_eq!(want.unwrap().render(), text);
        }
        for bad in ["", "2", "x 1", "1 2 a b", "unknown a b"] {
            assert_eq!(Repair::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_words_of_slot_2_round_trip() {
        let mut all = vec![
            (Slot2::Absent, "absent".to_string()),
            (Slot2::Mounting, "mounting".into()),
            (Slot2::Checking, "checking".into()),
            (Slot2::Ready, "ready".into()),
            (Slot2::Ejecting, "ejecting".into()),
            (Slot2::Safe, "safe".into()),
            (Slot2::Gone, "gone".into()),
            (Slot2::Formatting(2, 3), "formatting 2 3".into()),
            (Slot2::Installing, "installing".into()),
        ];
        for r in Reason::ALL {
            assert_eq!(Reason::parse(r.name()), r);
            assert_eq!(Status::Fail(r.name().into()).reason(), Some(r));
            all.push((Slot2::Refused(r), format!("refused {}", r.name())));
            all.push((Slot2::Failed(r), format!("failed {}", r.name())));
        }
        for (s, text) in all {
            assert_eq!(s.render(), text);
            assert_eq!(Slot2::parse(&text), Some(s));
            assert!(crate::contract::is_value(&text));
        }
        for fs in [Fs::Exfat, Fs::Vfat] {
            assert_eq!(Fs::parse(fs.name()), Some(fs));
        }
        // the codes `card2` gives today keep their names
        for code in ["nocard", "notsd", "system", "mounted", "small", "source", "write", "verify", "other"] {
            assert_eq!(Reason::parse(code).name(), code);
        }
        // a reason of a newer service is still a refusal; the same factory id is its own reason
        assert_eq!(Slot2::parse("refused later"), Some(Slot2::Refused(Reason::Other)));
        assert_eq!(Slot2::parse("refused samecid"), Some(Slot2::Refused(Reason::SameCid)));
        assert_eq!((Status::Running.reason(), Status::Ok(None).reason()), (None, None));
        for bad in ["", "Ready", "ready now", "refused", "failed", "safe 1", "formatting", "formatting 1", "formatting 0 3", "formatting 4 3", "formatting a b", "formatting 1 3 5", "later"] {
            assert_eq!(Slot2::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn requests_are_lines_of_the_fifo() {
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        let d = crate::testdir::TestDir::create("lume-cardreq-dir");
        // no service: nothing is made and the answer is at once
        for r in [ask_plan(&d), ask_card2(&d), request_in(&d, Verb::Trim)] {
            assert_eq!(r.unwrap_err().kind(), io::ErrorKind::NotFound);
        }
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0, "the FIFO is never made by who asks");
        mkfifo(&d.join("cmd"));
        let mut rd = fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(d.join("cmd")).unwrap();
        ask_plan(&d).unwrap();
        ask_card2(&d).unwrap();
        request_in(&d, Verb::Trim).unwrap();
        let mut got = String::new();
        rd.read_to_string(&mut got).ok();
        assert_eq!(got, "plan-expand\nbuild-card2\ntrim\n");
        // the service side takes the same words back
        for line in got.lines() {
            assert!(Verb::parse(crate::contract::parse_request(line).unwrap().0).is_some());
        }
        // the earlier result stays in the state until the service answers the new request
        fs::write(d.join("state"), "version 1\ncard2 fail 3\npid 1\n").unwrap();
        ask_card2(&d).unwrap();
        assert_eq!(read_card2_status(&d), Some(Status::Fail("3".into())));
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

        // each card's root follows its own variable; the helpers without a card are card 1's
        use crate::gameid::Card;
        let (one, two) = (paths::Root::of(Card::One), paths::Root::of(Card::Two));
        assert_eq!((one.dir.clone(), one.roms(), one.lume()), (d.join("storage"), paths::roms(), paths::card()));
        assert_eq!(two.dir, Path::new("/storage2"), "LUME_STORAGE does not move card 2");
        std::env::set_var("LUME_STORAGE2", d.join("card2"));
        assert_eq!(paths::Root::of(Card::Two).saves(), d.join("card2/saves"));

        // nothing exists: never, no status, no request
        assert_eq!(last_trim(), None);
        assert_eq!(last_check(), None);
        assert_eq!(check_requested(), None);

        write_last_trim(150).unwrap();
        write_last_check(151).unwrap();
        write_check_request(152).unwrap();
        assert_eq!(last_trim(), Some(150));
        assert_eq!(last_check(), Some(151));
        assert_eq!(check_requested(), Some(152));
        assert!(d.join("storage/system/card/last-trim").is_file());
        // the marker the initramfs reads keeps its name and place (launcher-adjustments 15.12)
        assert_eq!(check_request_path(), d.join("storage/system/card/check-next-boot"));
        assert_eq!(fs::read_to_string(check_request_path()).unwrap(), "152\n");

        // invalid content reads as never
        fs::write(last_trim_path(), "garbage").unwrap();
        assert_eq!(last_trim(), None);

        // the service folder follows LUME_RUN
        assert_eq!(request_dir(), d.join("run/card"));
        assert_eq!(request(Verb::Trim).unwrap_err().kind(), io::ErrorKind::NotFound);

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
