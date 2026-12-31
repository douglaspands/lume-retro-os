//! Copying, moving and removing files between the two cards without losing one (openspec second-card,
//! D9). What goes with a game is decided elsewhere ([`crate::gamefiles`]); here there are only files.
//!
//! ```text
//! <destination>/system/lume/work-journal   what is being done, one JSON object
//! <destination>/system/lume/work/<n>       the copies, until all of them are verified
//! <origin>/system/lume/work-origin         the number of the job that may delete files of this card
//! ```
//!
//! 1. The journal says `copy`; each file is copied to `work/<n>` and synced.
//! 2. Each copy and its original are read again, from the cards (their pages are dropped from the
//!    memory first), and compared. Until here a failure, a cancel or a cut deletes `work/` and nothing
//!    else: the origin was only read.
//! 3. The journal says `commit`: the copies get their names, in the order given (the ROM last, so a
//!    list never shows a game that is not whole). From here on a cut is finished, not undone.
//! 4. Only when moving, and only with every file of the destination in its place: the files of the
//!    origin go, in the order given (the ROM first). If one of them changed since it was copied (the PC
//!    writes too), all of them stay.
//!
//! No name that is there is taken over, but the ones the plan said, and only as they were then. A
//! removal that was cut goes on with the files of the game only, and only while nothing was put back: a
//! save or a state is deleted by the job the player said yes to, never by a later one.
//!
//! The journal is on the destination, so it goes with the card that has the leftovers. The origin of a
//! move is known by the number in `work-origin`: a card 2 that is put in another console never deletes
//! a file of the card 1 it finds there.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::Root;

/// Read, written and compared at a time. A cancel waits for one of these.
const CHUNK: usize = 1 << 20;
/// Left free on the card after a copy: a save state must still fit.
const RESERVE: u64 = 16 << 20;
/// The largest allocation unit of the cards in use (exFAT up to 128 GB), what a small file takes.
const UNIT: u64 = 128 << 10;
/// The largest file of FAT32.
pub const FAT32_MAX: u64 = u32::MAX as u64;

const VERSION: u32 = 1;

/// The room of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub free: u64,
    pub fat32: bool,
}

/// What is about to change on a card. A test stops the job at one of them, as a power cut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<'a> {
    /// a small file of the job (journal, number of the origin)
    Note(&'a Path),
    /// one more piece of a copy
    Write(&'a Path),
    /// a copy is about to be read back
    Check(&'a Path),
    /// what the caller writes between the check and the names
    Meta,
    Rename(&'a Path),
    Remove(&'a Path),
}

/// The cards, as the tests replace them.
pub trait Disk {
    fn room(&self, root: &Path) -> io::Result<Room> {
        room_of(root)
    }
    fn step(&self, _step: Step) -> io::Result<()> {
        Ok(())
    }
}

/// The real ones.
pub struct Cards;
impl Disk for Cards {}

fn room_of(root: &Path) -> io::Result<Room> {
    let f = File::open(root)?;
    unsafe {
        let (mut v, mut s): (libc::statvfs, libc::statfs) = (std::mem::zeroed(), std::mem::zeroed());
        if libc::fstatvfs(f.as_raw_fd(), &mut v) != 0 || libc::fstatfs(f.as_raw_fd(), &mut s) != 0 {
            return Err(io::Error::last_os_error());
        }
        #[allow(clippy::unnecessary_cast)] // the widths differ on armv7
        Ok(Room { free: v.f_bavail as u64 * v.f_frsize as u64, fat32: s.f_type as i64 == 0x4d44 })
    }
}

/// One file to copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// relative to the root of the origin
    pub from: String,
    /// relative to the root of the destination
    pub to: String,
    pub size: u64,
    /// what was there when the plan was made, and gives its place (the save of before, kept elsewhere).
    /// Another file of this name, or that one changed since, is never replaced
    pub over: Option<Seen>,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub from: Root,
    pub to: Root,
    /// in the order they get their names
    pub items: Vec<Item>,
    /// files of the destination that go with the replaced ones
    pub drop: Vec<String>,
    /// files of the origin deleted at the end (a move), in this order. One that is not among `items`
    /// is never deleted
    pub remove: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Copying,
    Checking,
}

/// Bytes of the phase, of the total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobError {
    /// what is missing, in bytes. Nothing was written
    NoRoom(u64),
    /// a file over 4 GB for a FAT32 card. Nothing was written
    TooBig,
    Cancelled,
    /// what was read back is not the original
    Differs,
    /// the origin did not read
    From(io::ErrorKind),
    /// the destination did not take it
    To(io::ErrorKind),
    /// a name of the destination was taken meanwhile, or the card does not take that name
    Taken,
    /// copied and in its place, but an original changed meanwhile: none of them was deleted
    Kept,
    /// verified, but not everything is in its place yet: [`recover`] goes on. Nothing was lost
    Unfinished(io::ErrorKind),
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            JobError::NoRoom(n) => write!(f, "no room on the card, {n} bytes missing"),
            JobError::TooBig => write!(f, "a file over 4 GB for a FAT32 card"),
            JobError::Cancelled => write!(f, "cancelled"),
            JobError::Differs => write!(f, "the copy read back differs from the original"),
            JobError::From(k) => write!(f, "the origin does not read: {k}"),
            JobError::To(k) => write!(f, "the destination does not take it: {k}"),
            JobError::Taken => write!(f, "a name of the destination was taken meanwhile, or is not possible"),
            JobError::Kept => write!(f, "copied, but an original changed meanwhile: they stay"),
            JobError::Unfinished(k) => write!(f, "verified, not finished: {k}"),
        }
    }
}

fn to(e: io::Error) -> JobError {
    JobError::To(e.kind())
}

fn from(e: io::Error) -> JobError {
    JobError::From(e.kind())
}

// ---- the journal ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Copy,
    Commit,
}

/// A file as it was seen: its size and its date (nanoseconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    size: u64,
    time: i64,
}

impl Seen {
    /// None: nothing of that name.
    pub fn at(path: &Path) -> io::Result<Option<Seen>> {
        match path.symlink_metadata() {
            Ok(m) => Ok(Some(Seen { size: m.len(), time: m.mtime().saturating_mul(1_000_000_000).saturating_add(m.mtime_nsec()) })),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The same file after the card was mounted again: FAT keeps the date in steps of 2 s.
    fn close(&self, o: &Seen) -> bool {
        self.size == o.size && self.time.abs_diff(o.time) <= 2_000_000_000
    }

    /// The same file: exactly, unless the card may have been mounted again (`again`).
    fn still(&self, o: &Seen, again: bool) -> bool {
        if again { self.close(o) } else { self == o }
    }
}

/// A copy and the name it gets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Placed {
    to: String,
    /// the copy itself, which has the date of its original
    copy: Seen,
    /// what is there and gives its place
    #[serde(default, skip_serializing_if = "Option::is_none")]
    old: Option<Seen>,
}

/// A file to delete; `to` is its verified copy, None when it is only deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Gone {
    path: String,
    seen: Seen,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Journal {
    v: u32,
    /// the number of the job, also in `work-origin` of the card that loses files
    job: String,
    state: State,
    /// the names of `work/0`, `work/1`...
    files: Vec<Placed>,
    #[serde(default)]
    drop: Vec<Gone>,
    #[serde(default)]
    remove: Vec<Gone>,
    /// the files of `remove` are of another card
    #[serde(default)]
    other: bool,
}

/// A path of the journal stays inside its card: anyone may have written that file.
fn inside(p: &str) -> bool {
    !p.is_empty() && Path::new(p).components().all(|c| matches!(c, Component::Normal(_)))
}

impl Journal {
    fn read(root: &Root) -> Option<Journal> {
        let j: Journal = serde_json::from_slice(&fs::read(root.journal()).ok()?).ok()?;
        let paths = j.files.iter().map(|f| &f.to).chain(j.drop.iter().chain(&j.remove).flat_map(|g| std::iter::once(&g.path).chain(&g.to)));
        (j.v == VERSION && paths.into_iter().all(|p| inside(p))).then_some(j)
    }

    fn write(&self, root: &Root, disk: &dyn Disk) -> io::Result<()> {
        let path = root.journal();
        disk.step(Step::Note(&path))?;
        crate::atomic::write(&path, &serde_json::to_vec(self).expect("journal serializes"))
    }
}

fn work(root: &Root) -> PathBuf {
    root.lume().join("work")
}

fn origin_mark(root: &Root) -> PathBuf {
    root.lume().join("work-origin")
}

fn staged(root: &Root, n: usize) -> PathBuf {
    work(root).join(n.to_string())
}

fn new_number() -> String {
    let mut b = [0u8; 8];
    let random = File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b));
    if random.is_err() {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        b = (t ^ u64::from(std::process::id()) << 48).to_le_bytes();
    }
    b.iter().map(|b| format!("{b:02x}")).collect()
}

// ---- the small steps ----

fn sync_dir(dir: &Path) -> io::Result<()> {
    match File::open(dir)?.sync_all() {
        // exFAT and vfat take it; one that does not know how still has the sync of the card
        Err(e) if matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOTSUP | libc::EROFS)) => Ok(()),
        r => r,
    }
}

/// A card held open from before the first write to it: the kernel tells the error of a lost write once
/// to each file open at that time, so another program that syncs first does not take it from here.
struct Held<'a> {
    root: &'a Root,
    dir: File,
}

impl Held<'_> {
    fn open(root: &Root) -> io::Result<Held<'_>> {
        Ok(Held { root, dir: File::open(&root.dir)? })
    }

    /// Deletes a file of this very card, also when another one is mounted at its place.
    fn unlink(&self, file: &str, disk: &dyn Disk) -> io::Result<()> {
        disk.step(Step::Remove(&self.root.dir.join(file)))?;
        let name = c_path(Path::new(file))?;
        // SAFETY: an open folder and a C string that lives through the call
        if unsafe { libc::unlinkat(self.dir.as_raw_fd(), name.as_ptr(), 0) } == 0 {
            return Ok(());
        }
        match io::Error::last_os_error() {
            e if e.kind() == io::ErrorKind::NotFound => Ok(()),
            e => Err(e),
        }
    }

    /// Everything of the card is on it, and it is still the card that is mounted there.
    fn sync(&self) -> io::Result<()> {
        if unsafe { libc::syncfs(self.dir.as_raw_fd()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let (a, b) = (self.dir.metadata()?, self.root.dir.metadata()?);
        if (a.dev(), a.ino()) != (b.dev(), b.ino()) {
            return Err(io::Error::from_raw_os_error(libc::ENODEV));
        }
        Ok(())
    }
}

fn c_path(p: &Path) -> io::Result<std::ffi::CString> {
    std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other)
}

/// A failure that trying again does not mend: the name, or what is in its place.
fn for_good(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(libc::ENAMETOOLONG | libc::EINVAL | libc::EILSEQ | libc::EISDIR | libc::ENOTDIR | libc::EEXIST | libc::ENOTEMPTY))
}

/// The cards take 255 characters (UTF-16) in a name.
fn name_fits(path: &str) -> bool {
    path.split('/').all(|n| n.encode_utf16().count() <= 255)
}

/// Gives the copy its name, never over a file that came meanwhile.
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let (a, b) = (c_path(from)?, c_path(to)?);
    // SAFETY: two C strings that live through the call
    if unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), 1 as libc::c_uint) } == 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    if !matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP)) {
        return Err(e);
    }
    if to.symlink_metadata().is_ok() {
        return Err(io::Error::from_raw_os_error(libc::EEXIST));
    }
    fs::rename(from, to)
}

/// Up to this size a file is read again, and not only looked at.
const SMALL: u64 = 4 << 20;

/// The next reads of the file come from the card.
fn forget_pages(f: &File) {
    unsafe { libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
}

fn read_full(f: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

fn remove_file(path: &Path, disk: &dyn Disk) -> io::Result<()> {
    disk.step(Step::Remove(path))?;
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Deletes the copies that have no name yet: the files `work/<n>` only.
fn clear_work(root: &Root, disk: &dyn Disk) -> io::Result<()> {
    let dir = work(root);
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for e in entries {
        let e = e?;
        if is_copy(&e) {
            remove_file(&e.path(), disk)?;
        }
    }
    // stays when something else is in it
    let _ = fs::remove_dir(&dir);
    Ok(())
}

/// `work/<n>`: a file with a number for a name.
fn is_copy(e: &fs::DirEntry) -> bool {
    e.file_name().to_str().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())) && !e.file_type().is_ok_and(|t| t.is_dir())
}

/// Copies without a name are on the card. A file somebody else put there does not count.
fn has_copies(root: &Root) -> bool {
    match fs::read_dir(work(root)) {
        Ok(mut d) => d.any(|e| e.map_or(true, |e| is_copy(&e))),
        Err(e) => e.kind() != io::ErrorKind::NotFound,
    }
}

/// Whether `card` is the one that loses files in the job `number`.
fn is_origin(card: &Root, number: &str) -> bool {
    fs::read_to_string(origin_mark(card)).is_ok_and(|n| n == number)
}

/// Leaves the destination as it was before the job, and its number off the origin.
fn undo(root: &Root, origin: Option<(&Root, &str)>, disk: &dyn Disk) -> io::Result<()> {
    if let Some((o, number)) = origin {
        if is_origin(o, number) {
            remove_file(&origin_mark(o), disk)?;
        }
    }
    clear_work(root, disk)?;
    remove_file(&root.journal(), disk)?;
    if root.lume().is_dir() { sync_dir(&root.lume()) } else { Ok(()) }
}

struct Run<'a> {
    disk: &'a dyn Disk,
    /// false cancels
    tell: &'a mut dyn FnMut(Progress) -> bool,
    done: u64,
    total: u64,
    phase: Phase,
    a: Vec<u8>,
    b: Vec<u8>,
}

impl Run<'_> {
    fn say(&mut self, more: u64) -> Result<(), JobError> {
        self.done += more;
        if (self.tell)(Progress { phase: self.phase, done: self.done.min(self.total), total: self.total }) {
            Ok(())
        } else {
            Err(JobError::Cancelled)
        }
    }

    fn copy(&mut self, src: &Path, dst: &Path) -> Result<(), JobError> {
        let mut i = File::open(src).map_err(from)?;
        let meta = i.metadata().map_err(from)?;
        self.disk.step(Step::Write(dst)).map_err(to)?;
        let mut o = OpenOptions::new().write(true).create_new(true).open(dst).map_err(to)?;
        loop {
            let n = read_full(&mut i, &mut self.a).map_err(from)?;
            if n == 0 {
                break;
            }
            self.disk.step(Step::Write(dst)).map_err(to)?;
            o.write_all(&self.a[..n]).map_err(to)?;
            self.say(n as u64)?;
        }
        // the date of a save state is on the screen
        if let Ok(t) = meta.modified() {
            let _ = o.set_modified(t);
        }
        o.sync_all().map_err(to)
    }

    /// Both files, read from the cards.
    fn same(&mut self, src: &Path, dst: &Path) -> Result<bool, JobError> {
        let (mut i, mut o) = (File::open(src).map_err(from)?, File::open(dst).map_err(to)?);
        forget_pages(&i);
        forget_pages(&o);
        loop {
            let n = read_full(&mut i, &mut self.a).map_err(from)?;
            let m = read_full(&mut o, &mut self.b).map_err(to)?;
            if self.a[..n] != self.b[..m] {
                return Ok(false);
            }
            if n == 0 {
                return Ok(true);
            }
            self.say(n as u64)?;
        }
    }

    /// A worn card may give a wrong page once: a difference is looked at again.
    fn verify(&mut self, src: &Path, dst: &Path) -> Result<(), JobError> {
        self.disk.step(Step::Check(dst)).map_err(to)?;
        let before = self.done;
        for _ in 0..2 {
            self.done = before;
            if self.same(src, dst)? {
                return Ok(());
            }
        }
        Err(JobError::Differs)
    }

    /// The original is still what was copied. The date tells of a large file; a small one, as a save is,
    /// is read again, because two writes in 2 s have one date on FAT.
    fn unchanged(&mut self, src: &Path, seen: &Seen, dst: &Path) -> Result<bool, JobError> {
        match Seen::at(src).map_err(from)? {
            None => Ok(false),
            Some(now) if now == *seen && now.size > SMALL => Ok(true),
            Some(now) if now.size != seen.size => Ok(false),
            Some(_) => match self.verify(src, dst) {
                Ok(()) => Ok(true),
                Err(JobError::Differs) => Ok(false),
                Err(e) => Err(e),
            },
        }
    }
}

/// What the files take on the card.
fn needed(items: &[Item]) -> u64 {
    items.iter().map(|i| i.size.div_ceil(UNIT) * UNIT).sum::<u64>() + RESERVE
}

/// Whether the files fit. Nothing is written.
pub fn check_room(to_root: &Root, items: &[Item], disk: &dyn Disk) -> Result<Room, JobError> {
    let room = disk.room(&to_root.dir).map_err(to)?;
    if room.fat32 && items.iter().any(|i| i.size > FAT32_MAX) {
        return Err(JobError::TooBig);
    }
    match needed(items).checked_sub(room.free) {
        Some(n) if n > 0 => Err(JobError::NoRoom(n)),
        _ => Ok(room),
    }
}

/// Copies, or moves. `meta` runs with every copy verified and before any has its name: what it writes
/// must be harmless without the files. `tell` gets the progress; false cancels, until the names.
pub fn run(job: &Job, disk: &dyn Disk, tell: &mut dyn FnMut(Progress) -> bool, meta: &mut dyn FnMut() -> io::Result<()>) -> Result<(), JobError> {
    let (a, b) = (&job.from, &job.to);
    // a job of before that is not finished yet: its files are not touched
    if pending(b) {
        recover(&[a.clone(), b.clone()], disk);
        if pending(b) {
            return Err(JobError::To(io::ErrorKind::ResourceBusy));
        }
    }
    if !job.items.iter().all(|i| name_fits(&i.to)) {
        return Err(JobError::Taken);
    }
    check_room(b, &job.items, disk)?;
    let (card_a, card_b) = (Held::open(a).map_err(from)?, Held::open(b).map_err(to)?);
    let mut files = Vec::new();
    for i in &job.items {
        let copy = Seen::at(&a.dir.join(&i.from)).map_err(from)?.ok_or(JobError::From(io::ErrorKind::NotFound))?;
        let old = Seen::at(&b.dir.join(&i.to)).map_err(to)?;
        if old.is_some() && old != i.over {
            return Err(JobError::Taken);
        }
        files.push(Placed { to: i.to.clone(), copy, old });
    }
    let mut drop = Vec::new();
    for p in &job.drop {
        if let Some(seen) = Seen::at(&b.dir.join(p)).map_err(to)? {
            drop.push(Gone { path: p.clone(), seen, to: None });
        }
    }
    let gone = |p: &String| job.items.iter().zip(&files).find(|(i, _)| i.from == *p).map(|(i, f)| Gone { path: p.clone(), seen: f.copy, to: Some(i.to.clone()) });
    let mut journal = Journal {
        v: VERSION,
        job: new_number(),
        state: State::Copy,
        drop,
        other: a.dir != b.dir,
        remove: job.remove.iter().filter_map(gone).collect(),
        files,
    };
    match staged_and_verified(job, &mut journal, &card_a, &card_b, disk, tell, meta) {
        Ok(()) => {}
        Err(e) => {
            // what cannot be deleted now (the card left) is deleted when the card is back
            let _ = undo(b, Some((a, &journal.job)), disk);
            return Err(e);
        }
    }
    match finish(&journal, &card_b, Some(&card_a), false, disk) {
        Ok(End::Done) => Ok(()),
        Ok(End::Kept) => Err(JobError::Kept),
        Ok(End::Taken) => Err(JobError::Taken),
        Err(e) => Err(JobError::Unfinished(e.kind())),
    }
}

/// Everything until the names, the journal at `commit` included.
fn staged_and_verified(job: &Job, journal: &mut Journal, origin: &Held, card: &Held, disk: &dyn Disk, tell: &mut dyn FnMut(Progress) -> bool, meta: &mut dyn FnMut() -> io::Result<()>) -> Result<(), JobError> {
    let (a, b) = (&job.from, &job.to);
    journal.write(b, disk).map_err(to)?;
    fs::create_dir_all(work(b)).map_err(to)?;
    let total = job.items.iter().map(|i| i.size).sum();
    let mut r = Run { disk, tell, done: 0, total, phase: Phase::Copying, a: vec![0; CHUNK], b: vec![0; CHUNK] };
    r.say(0)?;
    for (n, i) in job.items.iter().enumerate() {
        r.copy(&a.dir.join(&i.from), &staged(b, n))?;
    }
    sync_dir(&work(b)).map_err(to)?;
    card.sync().map_err(to)?;
    (r.phase, r.done) = (Phase::Checking, 0);
    for (n, i) in job.items.iter().enumerate() {
        r.verify(&a.dir.join(&i.from), &staged(b, n))?;
    }
    r.say(0)?;
    if !free_names(journal, b, false).map_err(to)? {
        return Err(JobError::Taken);
    }
    disk.step(Step::Meta).map_err(to)?;
    meta().map_err(to)?;
    // the save of before is in its copy, folders included, before it can be replaced
    card.sync().map_err(to)?;
    if !journal.remove.is_empty() && journal.other {
        let mark = origin_mark(a);
        disk.step(Step::Note(&mark)).map_err(from)?;
        crate::atomic::write(&mark, journal.job.as_bytes()).map_err(from)?;
        origin.sync().map_err(from)?;
    }
    // a save written while the disc was compared: the copy is of before
    for (n, (i, f)) in job.items.iter().zip(&journal.files).enumerate() {
        if !r.unchanged(&a.dir.join(&i.from), &f.copy, &staged(b, n))? {
            return Err(JobError::Differs);
        }
    }
    journal.state = State::Commit;
    if let Err(e) = journal.write(b, disk) {
        // the rename may have happened: then it is a commit, and `undo` must not see it as a copy
        return match Journal::read(b) {
            Some(j) if j.state == State::Commit => Ok(()),
            _ => Err(to(e)),
        };
    }
    Ok(())
}

/// How [`finish`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Done,
    /// the copies are in their places and the originals stay: one of them is not what was copied
    Kept,
    /// a name was taken, or a copy is not there any more: the copies without a name are deleted, and
    /// the originals stay
    Taken,
}

/// No copy that waits for its name would take the one of a file the plan did not see.
fn free_names(j: &Journal, root: &Root, again: bool) -> io::Result<bool> {
    for (n, f) in j.files.iter().enumerate() {
        if staged(root, n).symlink_metadata().is_err() {
            continue;
        }
        if let Some(now) = Seen::at(&root.dir.join(&f.to))? {
            if !f.old.is_some_and(|old| old.still(&now, again)) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// The copies get their names: the new ones, then the ones that replace a file, and the last of the job,
/// which is the game in the lists. False: one of them cannot, and the new names are taken back (not
/// after a cut: the originals may be gone by then).
fn place(j: &Journal, card: &Held, again: bool, disk: &dyn Disk) -> io::Result<bool> {
    let mut new = Vec::new();
    let all = name_all(j, card.root, again, disk, &mut new)?;
    if !all && !again {
        for f in new {
            let path = card.root.dir.join(&f.to);
            if Seen::at(&path)?.is_some_and(|now| now.close(&f.copy)) {
                card.unlink(&f.to, disk)?;
                leave_empty_folder(card.root, &path);
            }
        }
    }
    Ok(all)
}

/// A folder that is new is on the card, up to the root, before it gets a file: on FAT a cut took it away
/// with the files that had moved into it.
fn made_folder(dir: &Path, root: &Root) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    dir.ancestors().take_while(|d| d.starts_with(&root.dir)).try_for_each(sync_dir)
}

fn name_all<'a>(j: &'a Journal, root: &Root, again: bool, disk: &dyn Disk, new: &mut Vec<&'a Placed>) -> io::Result<bool> {
    if !free_names(j, root, again)? {
        return Ok(false);
    }
    let last = j.files.len().saturating_sub(1);
    let mut order: Vec<(usize, &Placed)> = j.files.iter().enumerate().collect();
    order.sort_by_key(|(n, f)| (*n == last, f.old.is_some()));
    let mut looked = false;
    for (n, f) in order {
        // once more before the first file is replaced
        if f.old.is_some() && !std::mem::replace(&mut looked, true) && !free_names(j, root, again)? {
            return Ok(false);
        }
        let (tmp, path) = (staged(root, n), root.dir.join(&f.to));
        let Some(_) = Seen::at(&tmp)? else {
            // named before a cut: then it is the copy that is there
            if Seen::at(&path)?.is_some_and(|now| now.close(&f.copy)) {
                continue;
            }
            return Ok(false);
        };
        let dir = path.parent().unwrap_or(&root.dir);
        let named = made_folder(dir, root).and_then(|()| {
            disk.step(Step::Rename(&path))?;
            match (f.old, Seen::at(&path)?) {
                (Some(old), Some(now)) if old.still(&now, again) => fs::rename(&tmp, &path),
                _ => rename_new(&tmp, &path),
            }
        });
        match named {
            Err(e) if for_good(&e) => return Ok(false),
            r => r?,
        }
        if f.old.is_none() {
            new.push(f);
        }
        crate::atomic::settle(&path)?;
        // FAT: the old name goes with its own folder, and two names of one file are a damaged card
        sync_dir(&work(root))?;
        sync_dir(dir)?;
    }
    Ok(true)
}

/// From the journal at `commit` to the end. Doing it again after a cut (`again`) goes on from where it
/// was: then each file of the origin is compared whole with its copy before it is deleted, because a
/// card may not have what it said it had.
fn finish(j: &Journal, card: &Held, origin: Option<&Held>, again: bool, disk: &dyn Disk) -> io::Result<End> {
    let root = card.root;
    let mine = |o: &&Held| is_origin(o.root, &j.job);
    let origin = if j.other { origin.filter(mine) } else { Some(card) };
    let number = origin.map(|o| (o.root, j.job.as_str()));
    if !place(j, card, again, disk)? {
        undo(root, number, disk)?;
        return Ok(End::Taken);
    }
    for g in &j.drop {
        let path = root.dir.join(&g.path);
        // kept elsewhere as it was; one that is newer is not
        if !j.files.iter().any(|f| f.to == g.path) && Seen::at(&path)?.is_some_and(|now| now.still(&g.seen, again)) {
            card.unlink(&g.path, disk)?;
        }
    }
    card.sync()?;
    let mut end = End::Done;
    if let (Some(o), false) = (origin, j.remove.is_empty()) {
        let gone: Vec<&Gone> = if j.remove.iter().all(|g| g.to.is_none()) {
            if again { left_to_remove(j, o.root)? } else { j.remove.iter().collect() }
        } else if copies_hold(j, card, o, again)? {
            j.remove.iter().collect()
        } else {
            end = End::Kept;
            Vec::new()
        };
        for g in gone {
            let path = o.root.dir.join(&g.path);
            // the disc took its time to go: a save written meanwhile stays
            if !as_copied(g, root, &path, again)? {
                end = End::Kept;
                continue;
            }
            match o.unlink(&g.path, disk) {
                Err(e) if for_good(&e) => end = End::Kept,
                r => r?,
            }
            leave_empty_folder(o.root, &path);
        }
        o.sync()?;
    }
    undo(root, number, disk)?;
    Ok(end)
}

/// What a removal that was cut still deletes: files of the game (`roms/`), as they were, and only if the
/// first ones are gone and nothing came back. The player may have put the game back from a PC.
fn left_to_remove<'a>(j: &'a Journal, root: &Root) -> io::Result<Vec<&'a Gone>> {
    let mut now = Vec::new();
    for g in &j.remove {
        now.push(Seen::at(&root.dir.join(&g.path))?);
    }
    let first = now.iter().position(Option::is_some).unwrap_or(0);
    if first == 0 || now[first..].iter().any(Option::is_none) {
        return Ok(Vec::new());
    }
    Ok(j.remove.iter().zip(now).filter(|(g, n)| g.path.starts_with("roms/") && n.is_some_and(|n| n.close(&g.seen))).map(|(g, _)| g).collect())
}

/// The file about to be deleted is the one that was copied, or, with no copy, the one that was chosen.
fn as_copied(g: &Gone, copies: &Root, path: &Path, again: bool) -> io::Result<bool> {
    let Some(now) = Seen::at(path)? else { return Ok(true) };
    match &g.to {
        Some(copy) if now.size == g.seen.size && now.size <= SMALL => {
            match reader(&mut |_| true).unchanged(path, &g.seen, &copies.dir.join(copy)) {
                Err(JobError::From(k) | JobError::To(k)) => Err(k.into()),
                r => Ok(r == Ok(true)),
            }
        }
        _ => Ok(now.still(&g.seen, again)),
    }
}

fn reader(tell: &mut dyn FnMut(Progress) -> bool) -> Run<'_> {
    Run { disk: &Cards, tell, done: 0, total: 0, phase: Phase::Checking, a: vec![0; CHUNK], b: vec![0; CHUNK] }
}

/// Every file still at the origin is equal to its copy: read whole after a cut, and otherwise looked at
/// once more ([`Run::unchanged`]).
fn copies_hold(j: &Journal, card: &Held, origin: &Held, again: bool) -> io::Result<bool> {
    let mut yes = |_| true;
    let mut r = reader(&mut yes);
    for g in &j.remove {
        let (Some(copy), path) = (&g.to, origin.root.dir.join(&g.path)) else { return Ok(false) };
        let copy = card.root.dir.join(copy);
        let holds = match Seen::at(&path)? {
            // deleted before the cut
            None if again => continue,
            None => Ok(false),
            Some(_) if again => r.verify(&path, &copy).map(|()| true),
            Some(_) => r.unchanged(&path, &g.seen, &copy),
        };
        match holds {
            Ok(true) => {}
            Ok(false) | Err(JobError::Differs) => return Ok(false),
            // a bad place of a card that is there reads no better the next time: the originals stay
            Err(JobError::From(_) | JobError::To(_)) if again && card.sync().is_ok() && origin.sync().is_ok() => return Ok(false),
            Err(JobError::From(k) | JobError::To(k)) => return Err(k.into()),
            Err(_) => return Ok(false),
        }
    }
    Ok(true)
}

/// A folder of a game that lost its last file goes; the folder of a system never.
fn leave_empty_folder(root: &Root, file: &Path) {
    let roms = root.roms();
    let mut dir = file.parent();
    while let Some(d) = dir {
        // roms/<system>/<folder>/...
        if d.strip_prefix(&roms).map_or(0, |r| r.components().count()) < 2 || fs::remove_dir(d).is_err() {
            return;
        }
        dir = d.parent();
    }
}

/// Deletes files of one card, in this order. After a cut, [`recover`] goes on with the files of the game;
/// a save or a state that was still there stays.
pub fn remove(root: &Root, files: &[String], disk: &dyn Disk) -> Result<(), JobError> {
    if pending(root) {
        // a move that still waits for its other card is not this one's to forget
        if !Journal::read(root).is_some_and(|j| j.state == State::Commit && j.other && !j.remove.is_empty()) {
            recover(std::slice::from_ref(root), disk);
        }
        if pending(root) {
            return Err(JobError::To(io::ErrorKind::ResourceBusy));
        }
    }
    let card = Held::open(root).map_err(to)?;
    let mut gone = Vec::new();
    for p in files {
        if let Some(seen) = Seen::at(&root.dir.join(p)).map_err(to)? {
            gone.push(Gone { path: p.clone(), seen, to: None });
        }
    }
    let j = Journal {
        v: VERSION,
        job: new_number(),
        state: State::Commit,
        files: Vec::new(),
        drop: Vec::new(),
        remove: gone,
        other: false,
    };
    j.write(root, disk).map_err(to)?;
    finish(&j, &card, None, false, disk).map(|_| ()).map_err(|e| JobError::Unfinished(e.kind()))
}

/// A job of before is still on the card.
pub fn pending(root: &Root) -> bool {
    root.journal().try_exists().unwrap_or(true) || has_copies(root)
}

/// What [`recover`] found on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// a copy without all its files verified, or whose name was taken: deleted, the origin is whole
    Undone,
    /// a verified copy, or a removal: finished
    Finished,
    /// not now: tried again the next time
    Later(io::ErrorKind),
}

/// After a cut, or a card that left and came back: `roots` are the cards in use. The launcher calls it
/// before it lists games and when card 2 comes in, never with a job running.
pub fn recover(roots: &[Root], disk: &dyn Disk) -> Vec<Found> {
    roots
        .iter()
        .filter(|r| pending(r))
        .map(|r| {
            let j = Journal::read(r);
            let origin = roots.iter().find(|o| o.dir != r.dir);
            let number = origin.zip(j.as_ref().map(|j| j.job.as_str()));
            let j = j.as_ref().filter(|j| j.state == State::Commit);
            let result = match j {
                Some(j) => Held::open(r).and_then(|card| {
                    let origin = origin.map(Held::open).transpose()?;
                    finish(j, &card, origin.as_ref(), true, disk)
                }),
                None => undo(r, number, disk).map(|()| End::Taken),
            };
            match result {
                Ok(End::Done | End::Kept) => Found::Finished,
                Ok(End::Taken) => Found::Undone,
                Err(e) => Found::Later(e.kind()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameid::Card;
    use crate::testdir::TestDir;
    use std::cell::{Cell, RefCell};

    const ROM: &str = "roms/psx/Game X/Game X.cue";
    const BIN: &str = "roms/psx/Game X/Game X.bin";
    const SAVE: &str = "saves/Game X/Game X.srm";
    const STATE: &str = "states/Game X/Game X.state1";
    const ALL: [&str; 4] = [SAVE, STATE, BIN, ROM];

    fn bytes(name: &str) -> Vec<u8> {
        // the disc takes more than one piece
        let n = if name == BIN { CHUNK * 2 + 77 } else { 300 };
        name.bytes().cycle().take(n).collect()
    }

    struct Two {
        d: TestDir,
        job: Job,
    }

    fn put(root: &Root, name: &str, data: &[u8]) {
        let p = root.dir.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    }

    /// Card 1 with a game and another one; card 2 with a save of before when `over`.
    fn two(name: &str, moving: bool, over: bool) -> Two {
        let d = TestDir::create(&format!("lume-cardjob-{name}"));
        let (a, b) = (Root::at(Card::One, d.join("1")), Root::at(Card::Two, d.join("2")));
        fs::create_dir_all(&b.dir).unwrap();
        for f in ALL {
            put(&a, f, &bytes(f));
        }
        put(&a, "roms/psx/Other.chd", b"another game");
        put(&b, "saves/psx/Other.srm", b"another save");
        if over {
            put(&b, SAVE, b"the save of before");
            put(&b, "saves/Game X/Game X.rtc", b"its clock");
        }
        let items = ALL.iter().map(|f| Item { from: f.to_string(), to: f.to_string(), size: bytes(f).len() as u64, over: Seen::at(&b.dir.join(f)).unwrap().filter(|_| over) }).collect();
        let remove = if moving { ALL.iter().rev().map(|f| f.to_string()).collect() } else { Vec::new() };
        let drop = if over { vec!["saves/Game X/Game X.rtc".to_string()] } else { Vec::new() };
        Two { job: Job { from: a, to: b, items, drop, remove }, d }
    }

    /// Fails from the change number `at` on: nothing else reaches the cards, as in a power cut.
    struct Cut {
        at: usize,
        n: Cell<usize>,
        last: RefCell<String>,
    }

    impl Cut {
        fn at(at: usize) -> Cut {
            Cut { at, n: Cell::new(0), last: RefCell::default() }
        }
    }

    impl Disk for Cut {
        fn room(&self, _: &Path) -> io::Result<Room> {
            Ok(Room { free: 1 << 40, fat32: false })
        }
        fn step(&self, s: Step) -> io::Result<()> {
            let n = self.n.get();
            self.n.set(n + 1);
            if n >= self.at {
                if n == self.at {
                    *self.last.borrow_mut() = format!("{s:?}");
                }
                return Err(io::Error::other("cut"));
            }
            Ok(())
        }
    }

    fn whole(root: &Root) -> bool {
        ALL.iter().all(|f| fs::read(root.dir.join(f)).is_ok_and(|b| b == bytes(f)))
    }

    fn nothing_left(t: &Two) {
        for r in [&t.job.from, &t.job.to] {
            assert!(!r.journal().exists() && !work(r).exists() && !origin_mark(r).exists(), "{}", r.dir.display());
        }
        assert_eq!(fs::read(t.d.join("1/roms/psx/Other.chd")).unwrap(), b"another game");
        assert_eq!(fs::read(t.d.join("2/saves/psx/Other.srm")).unwrap(), b"another save");
    }

    fn go(t: &Two, disk: &dyn Disk) -> Result<(), JobError> {
        run(&t.job, disk, &mut |_| true, &mut || Ok(()))
    }

    #[test]
    fn a_copy_is_whole_and_the_origin_is_the_same() {
        let t = two("copy", false, false);
        let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        File::options().write(true).open(t.job.from.dir.join(STATE)).unwrap().set_modified(when).unwrap();
        let mut seen: Vec<Progress> = Vec::new();
        run(&t.job, &Cut::at(usize::MAX), &mut |p| { seen.push(p); true }, &mut || Ok(())).unwrap();
        assert!(whole(&t.job.from) && whole(&t.job.to));
        nothing_left(&t);
        assert_eq!(t.job.to.dir.join(STATE).metadata().unwrap().modified().unwrap(), when, "the date of the state");
        // the bar goes once through each phase, never back
        let total: u64 = t.job.items.iter().map(|i| i.size).sum();
        for phase in [Phase::Copying, Phase::Checking] {
            let v: Vec<u64> = seen.iter().filter(|p| p.phase == phase).map(|p| p.done).collect();
            assert!(v.windows(2).all(|w| w[0] <= w[1]), "{v:?}");
            assert_eq!(v.last(), Some(&total));
        }
    }

    #[test]
    fn a_move_leaves_one_and_its_folder_goes() {
        let t = two("move", true, true);
        go(&t, &Cut::at(usize::MAX)).unwrap();
        assert!(whole(&t.job.to));
        assert!(ALL.iter().all(|f| !t.job.from.dir.join(f).exists()));
        assert!(!t.d.join("1/roms/psx/Game X").exists() && t.d.join("1/roms/psx").is_dir());
        assert!(!t.d.join("2/saves/Game X/Game X.rtc").exists(), "the clock of the replaced save");
        nothing_left(&t);
    }

    /// The heart of it: stopped at every change, one after the other, and put right on the next boot.
    #[test]
    fn a_cut_at_any_step_loses_nothing() {
        for (moving, over) in [(false, false), (true, false), (true, true)] {
            let mut at = 0;
            loop {
                let t = two(&format!("cut-{moving}-{over}-{at}"), moving, over);
                let cut = Cut::at(at);
                let r = go(&t, &cut);
                let what = format!("moving {moving} over {over} step {at} {}: {r:?}", cut.last.borrow());
                // the moment of the cut: one card has everything, and no list shows half a game
                let (a, b) = (&t.job.from, &t.job.to);
                assert!(whole(a) || whole(b), "{what}");
                if b.dir.join(ROM).exists() {
                    assert!(whole(b), "{what}");
                }
                // the save of before is there until the new one takes its place
                if over {
                    let s = fs::read(b.dir.join(SAVE)).unwrap();
                    assert!(s == b"the save of before" || s == bytes(SAVE), "{what}");
                }
                if r.is_ok() {
                    assert!(at > 10, "too few steps");
                    break;
                }
                // a second cut while it is put right
                recover(&[a.clone(), b.clone()], &Cut::at(1));
                assert!(whole(a) || whole(b), "{what}, second cut");
                recover(&[a.clone(), b.clone()], &Cards);
                nothing_left(&t);
                if whole(b) {
                    assert_eq!(moving, !a.dir.join(ROM).exists(), "{what}");
                    assert_eq!(moving, !a.dir.join(SAVE).exists(), "{what}");
                } else {
                    assert!(whole(a), "{what}");
                    assert!([ROM, BIN, STATE].iter().all(|f| !b.dir.join(f).exists()), "{what}");
                    if over {
                        assert_eq!(fs::read(b.dir.join(SAVE)).unwrap(), b"the save of before", "{what}");
                        assert!(b.dir.join("saves/Game X/Game X.rtc").exists(), "{what}");
                    }
                }
                assert!(recover(&[a.clone(), b.clone()], &Cards).is_empty());
                at += 1;
            }
        }
    }

    #[test]
    fn a_copy_that_reads_back_different_is_deleted_and_the_origin_stays() {
        struct Fake;
        impl Disk for Fake {
            fn step(&self, s: Step) -> io::Result<()> {
                if let Step::Check(p) = s {
                    // a card that lost one byte
                    let mut b = fs::read(p).unwrap();
                    let last = b.len() - 1;
                    b[last] ^= 1;
                    fs::write(p, b).unwrap();
                }
                Ok(())
            }
        }
        let t = two("differs", true, true);
        assert_eq!(go(&t, &Fake), Err(JobError::Differs));
        assert!(whole(&t.job.from));
        assert_eq!(fs::read(t.job.to.dir.join(SAVE)).unwrap(), b"the save of before");
        assert!(!t.job.to.dir.join(ROM).exists());
        nothing_left(&t);
        // a copy that ends too early
        struct Short;
        impl Disk for Short {
            fn step(&self, s: Step) -> io::Result<()> {
                if let Step::Check(p) = s {
                    File::options().write(true).open(p).unwrap().set_len(10).unwrap();
                }
                Ok(())
            }
        }
        assert_eq!(go(&t, &Short), Err(JobError::Differs));
        assert!(whole(&t.job.from));
    }

    #[test]
    fn a_cancel_in_each_phase_leaves_all_as_it_was() {
        for (phase, name) in [(Phase::Copying, "cancel-w"), (Phase::Checking, "cancel-c")] {
            let t = two(name, true, true);
            let r = run(&t.job, &Cards, &mut |p| !(p.phase == phase && p.done > CHUNK as u64), &mut || panic!("no meta"));
            assert_eq!(r, Err(JobError::Cancelled));
            assert!(whole(&t.job.from) && !t.job.to.dir.join(ROM).exists() && !t.job.to.dir.join(BIN).exists());
            assert_eq!(fs::read(t.job.to.dir.join(SAVE)).unwrap(), b"the save of before");
            nothing_left(&t);
        }
    }

    #[test]
    fn room_and_the_limit_of_fat32_are_looked_at_first() {
        struct Small(Room);
        impl Disk for Small {
            fn room(&self, _: &Path) -> io::Result<Room> {
                Ok(self.0)
            }
            fn step(&self, s: Step) -> io::Result<()> {
                panic!("{s:?}")
            }
        }
        let mut t = two("room", true, false);
        let need = needed(&t.job.items);
        assert_eq!(go(&t, &Small(Room { free: need - 5, fat32: false })), Err(JobError::NoRoom(5)));
        t.job.items[2].size = FAT32_MAX + 1;
        assert_eq!(go(&t, &Small(Room { free: 1 << 40, fat32: true })), Err(JobError::TooBig));
        assert_eq!(check_room(&t.job.to, &t.job.items[..2], &Small(Room { free: 1 << 40, fat32: true })).map(|r| r.fat32), Ok(true));
        t.job.items[2].size = FAT32_MAX;
        assert!(check_room(&t.job.to, &t.job.items, &Small(Room { free: 1 << 40, fat32: true })).is_ok());
        assert_eq!(fs::read_dir(&t.job.to.dir).unwrap().count(), 1, "nothing was written");
        // the real card says something
        assert!(Cards.room(&t.job.to.dir).unwrap().free > 0);
    }

    #[test]
    fn a_name_taken_meanwhile_is_never_replaced() {
        let t = two("taken", true, false);
        put(&t.job.to, ROM, b"came by the cable");
        assert_eq!(go(&t, &Cards), Err(JobError::Taken));
        assert_eq!(fs::read(t.job.to.dir.join(ROM)).unwrap(), b"came by the cable");
        assert!(whole(&t.job.from));
        nothing_left(&t);
    }

    #[test]
    fn a_card_in_another_console_deletes_nothing_there() {
        // the cut is after the names and before the removal
        let t = two("other-console", true, false);
        let mut at = 0;
        loop {
            let _ = fs::remove_dir_all(&t.job.to.dir);
            fs::create_dir_all(&t.job.to.dir).unwrap();
            let cut = Cut::at(at);
            assert!(go(&t, &cut).is_err());
            if cut.last.borrow().starts_with("Remove") && whole(&t.job.to) {
                break;
            }
            at += 1;
        }
        // the same game, the same bytes, on the card 1 of the other console, with or without a mark
        let other = Root::at(Card::One, t.d.join("3"));
        for f in ALL {
            put(&other, f, &bytes(f));
        }
        put(&other, "system/lume/work-origin", b"0000000000000000");
        assert_eq!(recover(&[other.clone(), t.job.to.clone()], &Cards), [Found::Finished]);
        assert!(whole(&other) && whole(&t.job.to) && whole(&t.job.from));
        assert!(!pending(&t.job.to));
    }

    #[test]
    fn after_a_cut_the_origin_goes_only_if_the_copy_still_holds() {
        let cut_with_the_names = |at: usize| {
            let t = two(&format!("holds-{at}"), true, false);
            let _ = go(&t, &Cut::at(at));
            t.job.to.dir.join(ROM).exists().then_some(t)
        };
        let t = (0..).find_map(cut_with_the_names).unwrap();
        let (a, b) = (&t.job.from, &t.job.to);
        assert!(whole(a) && b.journal().exists());
        fs::write(b.dir.join(BIN), b"the card lost it").unwrap();
        assert_eq!(recover(&[a.clone(), b.clone()], &Cards), [Found::Undone]);
        assert!(whole(a), "nothing of the origin was deleted");
        nothing_left(&t);
    }

    #[test]
    fn a_journal_written_by_somebody_else_leaves_the_card_alone() {
        let t = two("journal", true, false);
        let b = &t.job.to;
        for (n, text) in [
            r#"{"v":1,"job":"x","state":"commit","files":[],"remove":[{"path":"../1/roms/psx/Other.chd","seen":{"size":1,"time":0}}]}"#,
            r#"{"v":1,"job":"x","state":"commit","files":[],"drop":[{"path":"/etc/passwd","seen":{"size":1,"time":0}}]}"#,
            r#"{"v":2,"job":"x","state":"commit","files":[],"remove":[{"path":"saves/psx/Other.srm","seen":{"size":1,"time":0}}]}"#,
            "half a jour",
        ]
        .iter()
        .enumerate()
        {
            put(b, "system/lume/work-journal", text.as_bytes());
            put(b, "system/lume/work/0", b"a leftover");
            put(b, "system/lume/work/notes.txt", b"not of the job");
            assert_eq!(recover(&[t.job.from.clone(), b.clone()], &Cards), [Found::Undone], "{n}");
            assert!(!b.journal().exists() && !b.lume().join("work/0").exists());
            assert!(b.lume().join("work/notes.txt").exists());
            fs::remove_file(b.lume().join("work/notes.txt")).unwrap();
            fs::remove_dir(work(b)).unwrap();
            nothing_left(&t);
        }
    }

    #[test]
    fn a_removal_cut_in_the_middle_is_finished() {
        let files: Vec<String> = [ROM, BIN].map(String::from).into();
        let mut at = 0;
        loop {
            let t = two(&format!("remove-{at}"), false, false);
            let a = &t.job.from;
            let r = remove(a, &files, &Cut::at(at));
            assert!(a.dir.join(SAVE).exists() && a.dir.join(STATE).exists());
            if at == 0 {
                assert!(whole(a), "the journal is first");
            }
            recover(std::slice::from_ref(a), &Cards);
            // cut before the first file went: nothing goes later by itself
            assert_eq!(a.dir.join(ROM).exists(), at <= 1, "step {at}");
            assert_eq!(a.dir.join(BIN).exists(), at <= 1, "step {at}");
            assert!(a.dir.join(SAVE).exists());
            nothing_left(&t);
            if r.is_ok() {
                break;
            }
            at += 1;
        }
    }

    /// Does something at the first change that `when` picks, as another program would.
    struct Meanwhile<W: Fn(&Step) -> bool, D: Fn()> {
        when: W,
        what: D,
        done: Cell<bool>,
    }

    impl<W: Fn(&Step) -> bool, D: Fn()> Disk for Meanwhile<W, D> {
        fn step(&self, s: Step) -> io::Result<()> {
            if (self.when)(&s) && !self.done.replace(true) {
                (self.what)();
            }
            Ok(())
        }
    }

    fn meanwhile<W: Fn(&Step) -> bool, D: Fn()>(when: W, what: D) -> Meanwhile<W, D> {
        Meanwhile { when, what, done: Cell::new(false) }
    }

    #[test]
    fn a_save_written_while_the_disc_is_compared_is_not_lost() {
        let t = two("late-save", true, false);
        let save = t.job.from.dir.join(SAVE);
        // the same size, right after its own comparison
        let new = vec![b'n'; 300];
        let r = go(&t, &meanwhile(|s| matches!(s, Step::Check(p) if p.ends_with("work/2")), || fs::write(&save, &new).unwrap()));
        assert_eq!(r, Err(JobError::Differs));
        assert_eq!(fs::read(&save).unwrap(), new);
        assert!(t.job.from.dir.join(ROM).exists() && !t.job.to.dir.join(ROM).exists());
        nothing_left(&t);
    }

    #[test]
    fn an_original_that_changes_after_the_commit_stays_with_all_the_others() {
        let t = two("late-commit", true, false);
        let save = t.job.from.dir.join(SAVE);
        let new = vec![b'n'; 300];
        let r = go(&t, &meanwhile(|s| matches!(s, Step::Rename(_)), || fs::write(&save, &new).unwrap()));
        assert_eq!(r, Err(JobError::Kept));
        assert_eq!(fs::read(&save).unwrap(), new);
        assert!(ALL.iter().all(|f| t.job.from.dir.join(f).exists()));
        assert!(whole(&t.job.to));
        nothing_left(&t);
    }

    #[test]
    fn a_file_that_came_to_the_destination_is_never_taken_over() {
        for (n, over) in [false, true].into_iter().enumerate() {
            let t = two(&format!("came-{n}"), true, over);
            let there = t.job.to.dir.join(SAVE);
            let arrive = || {
                fs::create_dir_all(there.parent().unwrap()).unwrap();
                fs::write(&there, b"months of progress, from the PC").unwrap();
            };
            assert_eq!(go(&t, &meanwhile(|s| matches!(s, Step::Meta), arrive)), Err(JobError::Taken));
            assert_eq!(fs::read(&there).unwrap(), b"months of progress, from the PC");
            assert!(whole(&t.job.from));
            nothing_left(&t);
        }
        // and at the very last moment
        let t = two("came-last", true, false);
        let there = t.job.to.dir.join(SAVE);
        assert_eq!(go(&t, &meanwhile(|s| matches!(s, Step::Rename(_)), || fs::write(&there, b"new").unwrap())), Err(JobError::Taken));
        assert_eq!(fs::read(&there).unwrap(), b"new");
        assert!(whole(&t.job.from));
        nothing_left(&t);
    }

    #[test]
    fn a_verified_save_that_the_card_lost_is_not_taken_for_the_old_one() {
        let t = two("lost-stage", false, true);
        let at = (0..).find(|at| {
            let cut = Cut::at(*at);
            let _ = fs::remove_dir_all(t.job.to.lume());
            let _ = go(&t, &cut);
            let found = cut.last.borrow().starts_with("Rename");
            found
        });
        assert!(at.is_some());
        fs::remove_file(staged(&t.job.to, 0)).unwrap();
        assert_eq!(recover(&[t.job.from.clone(), t.job.to.clone()], &Cards), [Found::Undone]);
        assert_eq!(fs::read(t.job.to.dir.join(SAVE)).unwrap(), b"the save of before");
        assert!(whole(&t.job.from));
        nothing_left(&t);
    }

    #[test]
    fn a_removal_that_was_cut_touches_no_save_and_nothing_that_came_back() {
        let files: Vec<String> = [ROM, BIN, SAVE, STATE].map(String::from).into();
        // cut with the list gone and the rest there
        let t = two("cut-saves", false, false);
        let a = &t.job.from;
        assert!(matches!(remove(a, &files, &Cut::at(2)), Err(JobError::Unfinished(_))));
        assert!(!a.dir.join(ROM).exists() && a.dir.join(BIN).exists());
        assert_eq!(recover(std::slice::from_ref(a), &Cards), [Found::Finished]);
        assert!(!a.dir.join(BIN).exists() && a.dir.join(SAVE).exists() && a.dir.join(STATE).exists());
        nothing_left(&t);
        // the player put the game back
        let t = two("cut-back", false, false);
        let a = &t.job.from;
        assert!(remove(a, &files, &Cut::at(2)).is_err());
        put(a, ROM, &bytes(ROM));
        put(a, SAVE, b"months of progress");
        assert_eq!(recover(std::slice::from_ref(a), &Cards), [Found::Finished]);
        assert!(ALL.iter().all(|f| a.dir.join(f).exists()));
        nothing_left(&t);
    }

    #[test]
    fn a_name_that_no_card_takes_and_a_stray_file_block_nothing() {
        let mut t = two("names", true, false);
        put(&t.job.to, "system/lume/work/notes.txt", b"of somebody");
        assert!(!pending(&t.job.to));
        t.job.items[0].to = format!("saves/{}.srm", "\u{3042}".repeat(252));
        assert_eq!(go(&t, &Cards), Err(JobError::Taken));
        assert!(whole(&t.job.from) && !pending(&t.job.to));
        t.job.items[0].to = SAVE.into();
        assert_eq!(go(&t, &Cards), Ok(()));
        // a folder in the place of a file
        let mut t = two("folder", true, false);
        t.job.items[0].to = "roms/psx/Other.chd/x".into();
        put(&t.job.to, "roms/psx/Other.chd", b"a file");
        assert!(go(&t, &Cards).is_err());
        assert!(whole(&t.job.from) && !pending(&t.job.to));
    }

    #[test]
    fn a_save_written_while_the_disc_is_deleted_stays() {
        let t = two("late-delete", true, false);
        let save = t.job.from.dir.join(SAVE);
        let new = vec![b'n'; 300];
        let r = go(&t, &meanwhile(|s| matches!(s, Step::Remove(p) if p.ends_with(ROM)), || fs::write(&save, &new).unwrap()));
        assert_eq!(r, Err(JobError::Kept));
        assert_eq!(fs::read(&save).unwrap(), new);
        assert!(whole(&t.job.to));
        nothing_left(&t);
        // and in a removal
        let t = two("late-removal", false, false);
        let save = t.job.from.dir.join(SAVE);
        let files: Vec<String> = [ROM, BIN, SAVE].map(String::from).into();
        let r = remove(&t.job.from, &files, &meanwhile(|s| matches!(s, Step::Remove(p) if p.ends_with(ROM)), || fs::write(&save, b"new").unwrap()));
        assert_eq!((r, fs::read(&save).unwrap()), (Ok(()), b"new".to_vec()));
        assert!(!t.job.from.dir.join(BIN).exists());
        nothing_left(&t);
    }

    #[test]
    fn a_save_of_the_same_size_and_nearly_the_same_date_is_another_one() {
        let t = two("near-date", true, true);
        let there = t.job.to.dir.join(SAVE);
        let when = there.metadata().unwrap().modified().unwrap() + std::time::Duration::from_secs(1);
        let arrive = || {
            fs::write(&there, b"THE SAVE OF BEFORE").unwrap();
            File::options().write(true).open(&there).unwrap().set_modified(when).unwrap();
        };
        // FAT has no such date
        let probe = t.d.join("probe");
        File::create(&probe).unwrap().set_modified(when).unwrap();
        if probe.metadata().unwrap().modified().unwrap() != when {
            return;
        }
        assert_eq!(go(&t, &meanwhile(|s| matches!(s, Step::Meta), arrive)), Err(JobError::Taken));
        assert_eq!(fs::read(&there).unwrap(), b"THE SAVE OF BEFORE");
        nothing_left(&t);
    }

    #[test]
    fn a_name_taken_half_way_takes_the_others_back() {
        let t = two("half-way", true, true);
        let r = go(&t, &meanwhile(|s| matches!(s, Step::Rename(p) if p.ends_with(BIN)), || put(&t.job.to, ROM, b"came by the cable")));
        assert_eq!(r, Err(JobError::Taken));
        let there = |f: &str| fs::read(t.job.to.dir.join(f)).ok();
        assert_eq!((there(ROM).unwrap(), there(SAVE).unwrap()), (b"came by the cable".to_vec(), b"the save of before".to_vec()));
        assert_eq!((there(BIN), there(STATE)), (None, None));
        assert!(whole(&t.job.from));
        nothing_left(&t);
    }

    #[test]
    fn another_card_at_the_same_place_loses_nothing() {
        let t = two("swapped", false, false);
        let (a, gone, other) = (&t.job.from, t.d.join("gone"), t.d.join("other"));
        let twin = Root::at(Card::One, other.clone());
        for f in ALL {
            put(&twin, f, &bytes(f));
        }
        let files: Vec<String> = [ROM, BIN, SAVE].map(String::from).into();
        let swap = || {
            fs::rename(&a.dir, &gone).unwrap();
            fs::rename(&other, &a.dir).unwrap();
        };
        assert!(remove(a, &files, &meanwhile(|s| matches!(s, Step::Remove(p) if p.ends_with(BIN)), swap)).is_err());
        assert!(whole(a), "the card that came in is whole");
    }

    #[test]
    fn an_original_that_does_not_read_after_a_cut_stays_and_blocks_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let named = |at: usize| {
            let t = two(&format!("no-read-{at}"), true, false);
            let _ = go(&t, &Cut::at(at));
            whole(&t.job.to).then_some(t)
        };
        let t = (0..).find_map(named).unwrap();
        let bad = t.job.from.dir.join(BIN);
        fs::set_permissions(&bad, fs::Permissions::from_mode(0)).unwrap();
        // the removal of another thing does not forget the move
        assert_eq!(remove(&t.job.to, &["saves/psx/Other.srm".into()], &Cards), Err(JobError::To(io::ErrorKind::ResourceBusy)));
        // (root reads it all the same)
        if File::open(&bad).is_err() {
            assert_eq!(recover(&[t.job.from.clone(), t.job.to.clone()], &Cards), [Found::Finished]);
            fs::set_permissions(&bad, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(whole(&t.job.from) && whole(&t.job.to));
            nothing_left(&t);
        }
    }

    #[test]
    fn a_folder_with_a_number_and_a_long_name_are_no_trouble() {
        let mut t = two("number-folder", true, false);
        fs::create_dir_all(work(&t.job.to).join("3")).unwrap();
        assert!(!pending(&t.job.to));
        fs::remove_dir(work(&t.job.to).join("3")).unwrap();
        // 86 letters of three bytes: a card takes it, the folder of this test may not
        t.job.items[0].to = format!("saves/{}.srm", "\u{3042}".repeat(86));
        assert!(name_fits(&t.job.items[0].to));
        assert!(go(&t, &Cards).is_ok() || whole(&t.job.from));
        assert!(!pending(&t.job.to));
    }

    #[test]
    fn what_the_caller_writes_comes_after_the_check_and_may_stop_it() {
        let t = two("meta", true, false);
        let r = run(&t.job, &Cards, &mut |_| true, &mut || {
            assert!(!t.job.to.dir.join(ROM).exists() && staged(&t.job.to, 3).exists());
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        });
        assert_eq!(r, Err(JobError::To(io::ErrorKind::PermissionDenied)));
        assert!(whole(&t.job.from));
        nothing_left(&t);
    }
}
