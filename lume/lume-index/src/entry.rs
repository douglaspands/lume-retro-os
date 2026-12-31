//! The entry of a game in the list of its card, for a copy, a move or a removal (openspec second-card,
//! D7 and D8). The files are `lume_core::gamefiles`' work; here is what `gamelist.xml` says of them.
//!
//! The entry of a copy is written before its files have their names, so a list may have, after a cut,
//! an entry without a game: it is not shown, like any other game that is missing. A game that is
//! moved or deleted keeps its entry for the same reason, and has it back when it returns.

use std::path::Path;

use lume_core::cardjob::{self, Disk, JobError, Progress};
use lume_core::gamefiles::{self, Place, Plan, What};

use crate::card2::{Card2, Medium};
use crate::gamelist::{self, Entry, Gamelist};
use crate::{keep, Ctx};

/// The fields with a file of the game in the folder of its system.
const MEDIA: &[&str] = &["image", "thumbnail", "marquee", "video", "manual", "fanart", "titleshot", "cartridge", "boxback", "map"];
/// How often and when it was played, and the star: of the game, not of a second copy of it.
const PLAYED: &[&str] = &["playcount", "lastplayed", "gametime", "favorite"];
/// Says that the number in the name is of a copy and not of a sequel.
const COPY: &str = "lumecopy";

/// The lists of a card.
#[derive(Clone, Copy)]
pub enum Lists<'a> {
    One(&'a Ctx),
    Two(&'a Card2),
}

/// What the list says of a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub name: String,
    /// the field and the path in the folder of the system
    pub media: Vec<(String, String)>,
    pub copied: bool,
}

impl<'a> Lists<'a> {
    pub fn ctx(self) -> &'a Ctx {
        match self {
            Lists::One(c) => c,
            Lists::Two(c) => c.ctx(),
        }
    }

    fn medium(self) -> Medium<'a> {
        match self {
            Lists::One(_) => Medium::Card1,
            Lists::Two(c) => Medium::Card2(c),
        }
    }

    fn load(self, id: &str) -> Result<Option<Gamelist>, String> {
        let dir = self.ctx().roms().join(id);
        self.medium().check()?;
        keep::load(&dir.join("gamelist.xml"), &dir, id, self.medium())
    }

    /// The game `path` of the system `id`; with its file name when the list does not have it.
    pub fn said(self, id: &str, path: &str) -> Result<Said, String> {
        let list = self.load(id)?;
        let dir = self.ctx().roms().join(id);
        let entry = list.as_ref().and_then(|l| l.find(path));
        Ok(Said {
            name: entry.and_then(|e| e.field("name")).map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| crate::default_name(path), str::to_string),
            media: entry.map(|e| media(e, &dir)).unwrap_or_default(),
            copied: entry.is_some_and(|e| e.field(COPY) == Some("true")),
        })
    }

    /// Every game the list has: its path and its name. One whose file is gone keeps its entry, and may
    /// have a save.
    pub fn games(self, id: &str) -> Result<Vec<(String, String)>, String> {
        let Some(list) = self.load(id)? else { return Ok(Vec::new()) };
        let name = |e: &Entry| e.field("name").map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| crate::default_name(&e.key), str::to_string);
        Ok(list.entries.iter().map(|e| (e.key.clone(), name(e))).collect())
    }

    /// The pictures of a game that no other game of the list uses.
    pub fn media_alone(self, id: &str, path: &str) -> Result<Vec<String>, String> {
        let Some(list) = self.load(id)? else { return Ok(Vec::new()) };
        let dir = self.ctx().roms().join(id);
        let Some(mine) = list.find(path) else { return Ok(Vec::new()) };
        // the entry of a game that is not there keeps no picture for it
        let others: Vec<(String, String)> = list.entries.iter().filter(|e| e.key != path && dir.join(&e.key).is_file()).flat_map(|e| media(e, &dir)).collect();
        let mut v: Vec<String> = media(mine, &dir).into_iter().map(|(_, p)| p).filter(|p| !others.iter().any(|(_, o)| o.to_lowercase() == p.to_lowercase())).collect();
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// The entry of the copy `plan`, made from the one of `from`.
    pub fn add_copy(self, from: Lists, id: &str, from_path: &str, plan: &Plan) -> Result<(), String> {
        let source = from.load(id)?;
        let mut fields: Vec<(&str, String)> = Vec::new();
        if let Some(e) = source.as_ref().and_then(|l| l.find(from_path)) {
            for c in &e.children {
                let known = matches!(c.name.as_str(), "path" | "name" | COPY) || MEDIA.contains(&c.name.as_str());
                let played = plan.numbered && PLAYED.contains(&c.name.as_str());
                // a field with elements inside has more than its text
                let plain = !source.as_ref().is_some_and(|l| l.text[c.inner.clone()].contains('<'));
                if !known && !played && plain && !c.text.is_empty() && !fields.iter().any(|(n, _)| *n == c.name) {
                    fields.push((&c.name, c.text.clone()));
                }
            }
            if plan.numbered || e.field(COPY) == Some("true") {
                fields.push((COPY, "true".into()));
            }
        } else if plan.numbered {
            fields.push((COPY, "true".into()));
        }
        fields.push(("name", plan.name.clone()));
        fields.extend(plan.media.iter().map(|(f, p)| (f.as_str(), format!("./{p}"))));

        let ctx = self.ctx();
        self.medium().check()?;
        let dir = ctx.roms().join(id);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let _lock = ctx.lock().map_err(|e| e.to_string())?;
        let old = self.load(id)?;
        let mut list = old.clone().unwrap_or_else(Gamelist::empty);
        if list.find(&plan.path).is_none() {
            list = Gamelist::parse(list.with_new_games(&[(plan.path.clone(), plan.name.clone())]), &dir)?;
        }
        let text = list.with_fields(&plan.path, &fields).ok_or("the entry of the copy is not there")?;
        keep::replace(&dir.join("gamelist.xml"), old.as_ref(), &text, self.medium()).map_err(|e| e.to_string())
    }
}

/// A card in a copy: its files and its lists.
#[derive(Clone, Copy)]
pub struct Side<'a> {
    pub place: &'a Place,
    pub lists: Lists<'a>,
}

/// Does `plan`: the files, the choices of the game and its entry. The lists are read again by the
/// caller, who also tells lume-power when card 1 got the choices. `tell` false cancels.
pub fn copy(plan: &Plan, id: &str, from_path: &str, from: Side, to: Side, disk: &dyn Disk, tell: &mut dyn FnMut(Progress) -> bool) -> Result<(), JobError> {
    let stamp = lume_core::savecopy::stamp_now();
    cardjob::run(&plan.job, disk, tell, &mut || {
        gamefiles::before_names(plan, from.place, to.place, &stamp)?;
        match plan.what {
            What::Game => to.lists.add_copy(from.lists, id, from_path, plan).map_err(std::io::Error::other),
            What::Save | What::State => Ok(()),
        }
    })?;
    if !plan.job.remove.is_empty() {
        if let Err(e) = gamefiles::after_move(plan) {
            // the states are gone: a line of a core for a slot that is not there is not used
            lume_core::log::line(crate::PROG, &format!("cores of the moved states not forgotten: {e}"));
        }
    }
    Ok(())
}

fn media(e: &Entry, dir: &Path) -> Vec<(String, String)> {
    MEDIA
        .iter()
        .filter_map(|f| {
            let p = gamelist::normalize(e.field(f)?, dir);
            // one outside the folder, or an address
            (!p.is_empty() && !p.starts_with('/') && !p.contains("://")).then(|| (f.to_string(), p))
        })
        .collect()
}
