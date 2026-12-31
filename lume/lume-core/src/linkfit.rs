//! What two consoles compare before a match that runs the whole machine in step (openspec
//! neogeo-pocket-core 4.4, MSX and ColecoVision; the catalog's `game_id`, `bios_same` and
//! `options_same`): a short print of the game, of the BIOS files and of the core options that
//! change the machine. The invitation carries the prints, never a name or a byte of a file. They
//! tell the player before the games open; the core still compares everything by itself.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Where a console keeps what an offer tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    /// the .info files of the installed cores
    pub info: PathBuf,
    /// the BIOS folders of the cards; the game's is picked from them (second-card D17)
    pub bios: crate::catalog::BiosDirs,
    /// RetroArch's config folder (`$HOME/.config/retroarch`; for a game of card 2, that card's
    /// `system/retroarch`)
    pub config: PathBuf,
    /// For a game of card 2, the console's config folder: a core with no folder on the card yet
    /// starts there ([`user_options`])
    pub start: Option<PathBuf>,
}

impl Dirs {
    /// The folders of this console.
    pub fn console() -> Dirs {
        Dirs {
            info: crate::paths::info_dir(),
            bios: crate::catalog::BiosDirs::console(),
            config: crate::paths::retroarch_cfg().parent().map(Path::to_path_buf).unwrap_or_default(),
            start: None,
        }
    }

    /// The same folders for a game of the card of `root` (second-card D19): its core options are
    /// the ones of its card. The BIOS may be of either card, whatever the game's.
    pub fn of(self, root: &crate::paths::Root) -> Dirs {
        if root.card == crate::gameid::Card::One {
            return self;
        }
        Dirs { config: root.retroarch(), start: Some(self.config), ..self }
    }
}

const CRC: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

fn id(crc: u32, size: u64) -> String {
    format!("{crc:08x}-{size}")
}

fn crc_add(crc: u32, data: &[u8]) -> u32 {
    data.iter().fold(crc, |c, b| CRC[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8))
}

pub(crate) fn crc32(data: &[u8]) -> u32 {
    !crc_add(!0, data)
}

/// The CRC-32 (the one a `.zip` keeps) and the size of a file's bytes.
fn file_id(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let mut buf = vec![0u8; 64 << 10];
    let (mut crc, mut size) = (!0u32, 0u64);
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            return Some(id(!crc, size));
        }
        crc = crc_add(crc, &buf[..n]);
        size += n as u64;
    }
}

/// FNV-1a, 64 bits, of a text made here.
fn print_of(text: &str) -> String {
    format!("{:016x}", text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)))
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// The game of a `.zip` that RetroArch opens: the first by its whole name (System::missing_for).
fn game_in_zip(rom: &Path, extensions: &[String]) -> Option<crate::zipnames::Entry> {
    let game = |n: &str| extensions.iter().any(|e| *e == ext_of(Path::new(n)) && !crate::catalog::ARCHIVES.contains(&e.as_str()));
    crate::zipnames::entries(rom)?.into_iter().filter(|e| game(&e.name)).min_by_key(|e| e.name.to_ascii_lowercase())
}

/// The name of the game of a `.zip` that RetroArch opens, without the folders inside the archive.
pub(crate) fn name_in_zip(rom: &Path, extensions: &[String]) -> Option<String> {
    game_in_zip(rom, extensions).map(|e| e.name.rsplit('/').next().unwrap_or(&e.name).to_string())
}

/// Whether a `.zip` opens by a list of disks: RetroArch extracts the list alone.
pub(crate) fn list_in_zip(rom: &Path, extensions: &[String]) -> bool {
    ext_of(rom) == "zip" && game_in_zip(rom, extensions).is_some_and(|e| ext_of(Path::new(&e.name)) == "m3u")
}

/// The disks of an `.m3u`, in order.
fn disks_of(list: &Path) -> Option<Vec<PathBuf>> {
    let text = std::fs::read_to_string(list).ok()?;
    let dir = list.parent().unwrap_or(Path::new(""));
    Some(text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| dir.join(l)).collect())
}

/// The bytes that [`content_id`] names: a `.zip` unpacked, the disk of an `.m3u` of one. None for
/// a list of several disks, and when they cannot be read.
pub fn content_bytes(rom: &Path, extensions: &[String]) -> Option<Vec<u8>> {
    match ext_of(rom).as_str() {
        "zip" => crate::zipnames::read(rom, &game_in_zip(rom, extensions)?),
        "m3u" => match disks_of(rom)?.as_slice() {
            [disk] => std::fs::read(disk).ok(),
            _ => None,
        },
        _ => std::fs::read(rom).ok(),
    }
}

/// The game by its bytes: the same for a game alone and inside a `.zip` (whose directory has the
/// CRC, so nothing is unpacked), for the disks of an `.m3u` all of them in order. A `.7z` counts
/// by its own bytes. `extensions` are the system's game types. None when a file cannot be read.
pub fn content_id(rom: &Path, extensions: &[String]) -> Option<String> {
    match ext_of(rom).as_str() {
        "zip" => {
            let e = game_in_zip(rom, extensions)?;
            Some(id(e.crc, e.size))
        }
        "m3u" => {
            let mut disks: Vec<String> = disks_of(rom)?.iter().map(|d| file_id(d)).collect::<Option<_>>()?;
            match disks.len() {
                0 => None,
                1 => disks.pop(),
                _ => Some(print_of(&disks.join("\n"))),
            }
        }
        _ => file_id(rom),
    }
}

/// The BIOS `files` of this console, looked for in `dirs` in order (an empty file counts as none,
/// as in the core). A file missing on both consoles is equal too.
pub fn bios_print(files: &[String], dirs: &[PathBuf]) -> String {
    let one = |f: &String| dirs.iter().map(|d| d.join(f)).filter(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)).find_map(|p| file_id(&p)).unwrap_or_default();
    print_of(&files.iter().map(|f| format!("{f} {}\n", one(f))).collect::<String>())
}

/// The options `same` of the core for this game, as RetroArch would open it; one the user's file
/// does not have counts as its value in `same`. None when the core has no .info.
pub fn options_print(same: &BTreeMap<String, String>, dirs: &Dirs, core: &str, content: &Path) -> Option<String> {
    let user = user_options(&dirs.config, dirs.start.as_deref(), &options_folder(&dirs.info, core)?, content);
    let set: BTreeMap<&str, &str> = user.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim().trim_matches('"'))).collect();
    Some(print_of(&same.iter().map(|(k, v)| format!("{k}={}\n", set.get(k.as_str()).unwrap_or(&v.as_str()))).collect::<String>()))
}

/// The folder of a core's options: the `corename` of its .info, without the " (<label>)" of a
/// `_lume` build (the frontend script's `core_name`). None without a .info.
pub fn options_folder(info_dir: &Path, core: &str) -> Option<String> {
    let text = std::fs::read_to_string(info_dir.join(format!("{core}_libretro.info"))).ok()?;
    let line = text.lines().find(|l| {
        let l = l.trim_start();
        l.starts_with("corename") && l["corename".len()..].trim_start().starts_with('=')
    })?;
    let v = line.split_once('=')?.1.trim().trim_matches('"').to_string();
    let v = match (core.ends_with("_lume"), v.rfind(" (")) {
        (true, Some(i)) if v.ends_with(')') => v[..i].to_string(),
        _ => v,
    };
    (!v.is_empty()).then_some(v)
}

/// The user's options of the core for this content, as RetroArch would pick them: the game's
/// file, else the content folder's, else the core's; empty when there is none. With `start` (a game
/// of card 2) and no folder of the core in `config` yet, the files the frontend script is about to
/// copy from there: never the file of a game, which is of the game of the same name on card 1.
pub fn user_options(config: &Path, start: Option<&Path>, folder: &str, content: &Path) -> String {
    let own = config.join("config").join(folder);
    let (base, first) = match start {
        Some(s) if !own.is_dir() => (s.join("config").join(folder), 1),
        _ => (own, 0),
    };
    let stem = content.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = content.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    [format!("{stem}.opt"), format!("{dir}.opt"), format!("{folder}.opt")][first..]
        .iter()
        .filter(|n| n.len() > 4)
        .find_map(|n| std::fs::read_to_string(base.join(n)).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir::TestDir;

    fn exts() -> Vec<String> {
        ["rom", "dsk", "m3u", "zip", "7z"].map(String::from).into()
    }

    /// A `.zip` whose directory says the CRC and the size of its first file.
    fn zip(name: &str, crc: u32, size: u32) -> Vec<u8> {
        let mut b = crate::zipnames::fake(&[name, "readme.txt"], "");
        let at = b.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        b[at + 16..at + 20].copy_from_slice(&crc.to_le_bytes());
        b[at + 24..at + 28].copy_from_slice(&size.to_le_bytes());
        b
    }

    #[test]
    fn a_game_is_its_bytes_alone_or_in_a_zip() {
        let d = TestDir::create("lume-linkfit-game");
        let put = |n: &str, b: &[u8]| {
            std::fs::write(d.join(n), b).unwrap();
            content_id(&d.join(n), &exts())
        };
        // the check value of CRC-32
        let one = put("a.rom", b"123456789");
        assert_eq!(one.as_deref(), Some("cbf43926-9"));
        assert_eq!(put("other name.rom", b"123456789"), one);
        assert_ne!(put("b.rom", b"123456780"), one);
        assert_eq!(put("c.ZIP", &zip("Game.ROM", 0xcbf4_3926, 9)), one);
        assert_eq!(put("d.zip", &zip("only.txt", 1, 1)), None, "no game inside");
        assert_eq!(content_id(&d.join("none.rom"), &exts()), None);
        // the disks of a list: the files themselves, in order
        put("1.dsk", b"one");
        put("2.dsk", b"two");
        let list = put("a.m3u", b"#EXTM3U\r\n1.dsk\r\n\r\n2.dsk\r\n");
        // the blueMSX core names the user's key map by the same code (tests/bluemsx/keys_code_test.c)
        assert_eq!(list.as_deref(), Some("1184499f08b308a8"));
        assert_eq!(put("b.m3u", b"1.dsk\n2.dsk"), list);
        assert_ne!(put("c.m3u", b"2.dsk\n1.dsk"), list);
        assert_eq!(put("e.m3u", b"1.dsk\n"), put("1.dsk", b"one"));
        assert_eq!(put("d.m3u", b"1.dsk\nmissing.dsk"), None);
        assert_eq!(put("f.m3u", b"#only a comment\n"), None);
    }

    #[test]
    fn the_bios_is_equal_only_with_the_same_files() {
        let d = TestDir::create("lume-linkfit-bios");
        let files = ["MSX.rom", "DISK.rom"].map(String::from);
        let dirs = |c: &str| [d.join(c), d.join(c).join("sub")];
        let put = |p: &str, b: &[u8]| {
            std::fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
            std::fs::write(d.join(p), b).unwrap();
        };
        let none = bios_print(&files, &dirs("a"));
        assert_eq!(none, bios_print(&files, &dirs("b")), "missing on both");
        put("a/MSX.rom", b"bios");
        assert_ne!(bios_print(&files, &dirs("a")), none, "missing on one");
        // in the other folder, with an empty file first
        put("b/sub/MSX.rom", b"bios");
        put("b/MSX.rom", b"");
        assert_eq!(bios_print(&files, &dirs("a")), bios_print(&files, &dirs("b")));
        put("b/sub/MSX.rom", b"BIOS");
        assert_ne!(bios_print(&files, &dirs("a")), bios_print(&files, &dirs("b")), "other bytes");
        // the same bytes in another file are another machine
        put("c/DISK.rom", b"bios");
        assert_ne!(bios_print(&files, &dirs("a")), bios_print(&files, &dirs("c")));
    }

    #[test]
    fn an_option_counts_as_the_core_would_open_it() {
        let d = TestDir::create("lume-linkfit-options");
        let dirs = Dirs { info: d.join("info"), bios: d.join("bios").into(), config: d.join("ra"), start: None };
        let same: BTreeMap<String, String> = [("msxtype", "Auto"), ("ym2413", "enabled")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        let rom = Path::new("/storage/roms/msx/Game.rom");
        let print = || options_print(&same, &dirs, "c_lume", rom);
        assert_eq!(print(), None, "no .info");
        std::fs::create_dir_all(&dirs.info).unwrap();
        std::fs::write(dirs.info.join("c_lume_libretro.info"), "corename = \"Core (lume)\"\n").unwrap();
        let opts = dirs.config.join("config/Core");
        std::fs::create_dir_all(&opts).unwrap();
        let factory = print().unwrap();
        // written by RetroArch with the factory values, and an option nobody compares
        std::fs::write(opts.join("Core.opt"), "msxtype = \"Auto\"\nym2413 = \"enabled\"\nborder = \"off\"\n").unwrap();
        assert_eq!(print().unwrap(), factory);
        std::fs::write(opts.join("Core.opt"), "msxtype = \"MSX2\"\n").unwrap();
        assert_ne!(print().unwrap(), factory);
        // the file of the game wins over the core's
        std::fs::write(opts.join("Game.opt"), "ym2413 = \"enabled\"\n").unwrap();
        assert_eq!(print().unwrap(), factory);
    }

    /// second-card D19: the options of a game of card 2 are the ones of its card.
    #[test]
    fn the_options_of_a_game_follow_its_card() {
        use crate::gameid::Card;
        use crate::paths::Root;
        let d = TestDir::create("lume-linkfit-card2");
        let console = || Dirs { info: d.join("info"), bios: d.join("storage/bios").into(), config: d.join("ra"), start: None };
        assert_eq!(console().of(&Root::at(Card::One, d.join("storage"))), console());
        let two = console().of(&Root::at(Card::Two, d.join("storage2")));
        assert_eq!((&two.bios.one, &two.config), (&d.join("storage/bios"), &d.join("storage2/system/retroarch")));
        let put = |p: PathBuf, text: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let rom = d.join("storage2/roms/msx/Game X.rom");
        let read = || user_options(&two.config, two.start.as_deref(), "Core", &rom);
        assert_eq!(read(), "");
        // nothing of the core there yet: what card 1 has in force, but for the game's own file
        put(d.join("ra/config/Core/Core.opt"), "a = \"one\"\n");
        put(d.join("ra/config/Core/Game X.opt"), "a = \"game of card 1\"\n");
        assert_eq!(read(), "a = \"one\"\n");
        put(d.join("ra/config/Core/msx.opt"), "a = \"folder\"\n");
        assert_eq!(read(), "a = \"folder\"\n");
        // from its first file on, only the card
        put(two.config.join("config/Core/Core.opt"), "a = \"two\"\n");
        assert_eq!(read(), "a = \"two\"\n");
        put(two.config.join("config/Core/Game X.opt"), "a = \"game of card 2\"\n");
        assert_eq!(read(), "a = \"game of card 2\"\n");
    }
}
