//! Mesa's shader cache kept on the card without holding the card open (lume-gpu 4.20).
//!
//! Mesa keeps its cache files open for writing for the whole life of every GL process, in every
//! cache mode (the database and its index, and the mapped `index` size counter), so a cache on
//! the card (lume-gpu 4.12) kept `/storage` from going read-only at suspend (`sleep FAIL card:
//! ... (Resource busy)`). The live caches are in RAM instead:
//! - the interface and lume-run's helpers: `<runtime>/mesa-ui`, never stored (as before 4.12;
//!   the interface compiles few shaders);
//! - the games: `<runtime>/mesa`, copied from the card folder (the `MESA_SHADER_CACHE_DIR` that
//!   lume-session gives) before the first game, and written back after each game, when the
//!   game's cgroup is empty and nothing holds the files. Only the files that changed are
//!   written, each through a temporary file, fsync and rename.
//!
//! Mesa's `index` file (the size counter of the one-file-per-shader mode, 2 MB, not used for
//! the size limit in database mode) is never copied: Mesa makes it again in RAM.
//!
//! The card wins: a card file changed by someone else since the last copy (the precompile tool,
//! a folder emptied by hand or by a cold-start measurement) makes the next game copy from the
//! card again, and the changes made in RAM since then are dropped (it is only a cache).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Size and modification time of every cache file, by its path under the cache folder.
type Stamps = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

/// Files never copied: Mesa's size counter, and our own temporary files.
fn skipped(name: &str) -> bool {
    name == "index" || name.ends_with(".lume-tmp")
}

/// The cache files under `root` (three folder levels at most: Mesa uses
/// `mesa_shader_cache_db/part0/<file>`). A missing folder has none.
fn stamps(root: &Path) -> Stamps {
    fn walk(root: &Path, dir: &Path, depth: u32, out: &mut Stamps) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            let path = e.path();
            if md.is_dir() {
                if depth < 3 {
                    walk(root, &path, depth + 1, out);
                }
            } else if md.is_file() && !skipped(&e.file_name().to_string_lossy()) {
                if let Ok(rel) = path.strip_prefix(root) {
                    out.insert(rel.to_path_buf(), (md.len(), md.modified().ok()));
                }
            }
        }
    }
    let mut out = Stamps::new();
    walk(root, root, 0, &mut out);
    out
}

/// Copies one file through `<dst>.lume-tmp` and a rename; `durable` adds the fsync (the card).
fn copy(src: &Path, dst: &Path, durable: bool) -> std::io::Result<u64> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp = dst.as_os_str().to_owned();
    tmp.push(".lume-tmp");
    let tmp = PathBuf::from(tmp);
    let n = std::fs::copy(src, &tmp).and_then(|n| {
        if durable {
            std::fs::File::open(&tmp)?.sync_all()?;
        }
        Ok(n)
    });
    match n {
        Ok(n) => std::fs::rename(&tmp, dst).map(|_| n).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e
        }),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// The card folder and the RAM copy of the games' cache, with what each held after the last
/// copy between them (None: not copied yet in this run of lume-run).
pub struct ShaderCache {
    card: PathBuf,
    ram: PathBuf,
    synced: Option<(Stamps, Stamps)>,
}

impl ShaderCache {
    pub fn new(card: PathBuf, ram: PathBuf) -> ShaderCache {
        ShaderCache { card, ram, synced: None }
    }

    /// The folder the games get as `MESA_SHADER_CACHE_DIR`.
    pub fn ram(&self) -> &Path {
        &self.ram
    }

    /// Before a game: the RAM copy made from the card when there is none yet or the card
    /// changed since the last copy. Returns a line for the log when it copied, or the error.
    pub fn prepare(&mut self) -> Result<Option<String>, String> {
        let card_now = stamps(&self.card);
        if let Some((card, _)) = &self.synced {
            if *card == card_now && self.ram.is_dir() {
                return Ok(None);
            }
        }
        let why = if self.synced.is_some() { "card changed" } else { "no RAM copy yet" };
        self.synced = None;
        let _ = std::fs::remove_dir_all(&self.ram);
        std::fs::create_dir_all(&self.ram).map_err(|e| format!("{}: {e}", self.ram.display()))?;
        // the card folder made here, at the first game and not at boot (4.12)
        let _ = std::fs::create_dir_all(&self.card);
        let mut bytes = 0;
        for rel in card_now.keys() {
            bytes += copy(&self.card.join(rel), &self.ram.join(rel), false).map_err(|e| format!("{}: {e}", rel.display()))?;
        }
        self.synced = Some((stamps(&self.card), stamps(&self.ram)));
        Ok(Some(format!("shader cache copied to RAM ({why}): {} files, {bytes} bytes", card_now.len())))
    }

    /// After a game (nothing holds the RAM copy): the files that changed in RAM written to the
    /// card, the ones Mesa removed removed. Returns a line for the log when it wrote, or the
    /// error (the next game then copies from the card again).
    pub fn store(&mut self) -> Result<Option<String>, String> {
        let Some((card, ram)) = self.synced.take() else { return Ok(None) };
        if stamps(&self.card) != card {
            return Ok(Some("shader cache: the card folder changed during the game, RAM changes dropped".to_string()));
        }
        let ram_now = stamps(&self.ram);
        let (mut files, mut bytes) = (0, 0);
        for (rel, st) in &ram_now {
            if ram.get(rel) != Some(st) || !card.contains_key(rel) {
                bytes += copy(&self.ram.join(rel), &self.card.join(rel), true).map_err(|e| format!("{}: {e}", rel.display()))?;
                files += 1;
            }
        }
        for rel in ram.keys().filter(|r| !ram_now.contains_key(*r)) {
            let _ = std::fs::remove_file(self.card.join(rel));
            files += 1;
        }
        self.synced = Some((stamps(&self.card), ram_now));
        Ok((files > 0).then(|| format!("shader cache stored on the card: {files} files, {bytes} bytes")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("lume-run-sc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        (base.join("card/.cache/mesa"), base.join("run/mesa"), base)
    }

    fn put(dir: &Path, rel: &str, data: &[u8]) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, data).unwrap();
    }

    fn read(dir: &Path, rel: &str) -> Option<Vec<u8>> {
        std::fs::read(dir.join(rel)).ok()
    }

    const DB: &str = "mesa_shader_cache_db/part0/mesa_cache.db";
    const IDX: &str = "mesa_shader_cache_db/part0/mesa_cache.idx";
    const SIZE: &str = "mesa_shader_cache_db/index";

    #[test]
    fn first_game_makes_both_folders_and_an_empty_cache() {
        let (card, ram, base) = dirs("empty");
        let mut sc = ShaderCache::new(card.clone(), ram.clone());
        assert!(sc.prepare().unwrap().is_some());
        assert!(card.is_dir() && ram.is_dir());
        assert_eq!(sc.prepare().unwrap(), None, "the second game copies nothing");
        assert_eq!(sc.store().unwrap(), None, "nothing changed, nothing written");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_card_cache_goes_to_ram_and_back_without_the_size_index() {
        let (card, ram, base) = dirs("roundtrip");
        put(&card, DB, b"db1");
        put(&card, IDX, b"idx1");
        put(&card, SIZE, &[0u8; 64]);
        let mut sc = ShaderCache::new(card.clone(), ram.clone());
        sc.prepare().unwrap();
        assert_eq!(read(&ram, DB).as_deref(), Some(&b"db1"[..]));
        assert_eq!(read(&ram, IDX).as_deref(), Some(&b"idx1"[..]));
        assert_eq!(read(&ram, SIZE), None, "Mesa's size index is never copied");
        // the game: Mesa adds shaders and makes its size index in RAM
        put(&ram, DB, b"db1+new");
        put(&ram, IDX, b"idx2");
        put(&ram, SIZE, &[1u8; 64]);
        let line = sc.store().unwrap().unwrap();
        assert!(line.contains("2 files"), "{line}");
        assert_eq!(read(&card, DB).as_deref(), Some(&b"db1+new"[..]));
        assert_eq!(read(&card, IDX).as_deref(), Some(&b"idx2"[..]));
        assert_eq!(read(&card, SIZE).as_deref(), Some(&[0u8; 64][..]), "the card's size index untouched");
        assert!(!card.join("mesa_shader_cache_db/part0/mesa_cache.db.lume-tmp").exists());
        // next game: the RAM copy is current, nothing copied; a game that only reads
        assert_eq!(sc.prepare().unwrap(), None);
        assert_eq!(sc.store().unwrap(), None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn only_the_changed_file_is_written() {
        let (card, ram, base) = dirs("changed");
        put(&card, DB, b"db1");
        put(&card, IDX, b"idx1");
        let mut sc = ShaderCache::new(card.clone(), ram.clone());
        sc.prepare().unwrap();
        // a hit updates only the index (last access times)
        std::thread::sleep(std::time::Duration::from_millis(20));
        put(&ram, IDX, b"idx-new");
        let line = sc.store().unwrap().unwrap();
        assert!(line.contains("1 files") && line.contains("7 bytes"), "{line}");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn the_card_wins_when_it_changed_meanwhile() {
        let (card, ram, base) = dirs("cardwins");
        put(&card, DB, b"db1");
        let mut sc = ShaderCache::new(card.clone(), ram.clone());
        sc.prepare().unwrap();
        // during the game someone writes the card folder (the precompile tool)
        std::thread::sleep(std::time::Duration::from_millis(20));
        put(&card, DB, b"precompiled");
        put(&ram, DB, b"db1+game");
        let line = sc.store().unwrap().unwrap();
        assert!(line.contains("RAM changes dropped"), "{line}");
        assert_eq!(read(&card, DB).as_deref(), Some(&b"precompiled"[..]));
        // the next game copies from the card again
        assert!(sc.prepare().unwrap().unwrap().contains("no RAM copy yet"));
        assert_eq!(read(&ram, DB).as_deref(), Some(&b"precompiled"[..]));
        // a folder emptied between games (cold start): the RAM copy is emptied too
        std::fs::remove_dir_all(&card).unwrap();
        assert!(sc.prepare().unwrap().unwrap().contains("card changed"));
        assert_eq!(read(&ram, DB), None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_file_mesa_removed_goes_from_the_card_too() {
        let (card, ram, base) = dirs("removed");
        put(&card, DB, b"db1");
        put(&card, "mesa_shader_cache_db/part1/mesa_cache.db", b"old");
        let mut sc = ShaderCache::new(card.clone(), ram.clone());
        sc.prepare().unwrap();
        std::fs::remove_file(ram.join("mesa_shader_cache_db/part1/mesa_cache.db")).unwrap();
        sc.store().unwrap().unwrap();
        assert_eq!(read(&card, "mesa_shader_cache_db/part1/mesa_cache.db"), None);
        assert_eq!(read(&card, DB).as_deref(), Some(&b"db1"[..]));
        let _ = std::fs::remove_dir_all(base);
    }
}
