//! The index of the card in slot 2 (second-card 2.3): the same files as card 1's, on card 2 itself.
//!
//! The card is used only while lume-card says `slot2 ready`, and it can leave at any moment. So,
//! besides what card 1 does:
//! - before every write the card is checked: still ready, the same card in the same mount, and the
//!   folder still on that file system;
//! - its files are read, never mapped (a mapped file of a card taken out kills the process);
//! - a read error is an error of that system, whose index stays as it was; the scan ends as soon
//!   as the card is not there any more;
//! - no `roms/<system>/` folder is made.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use lume_core::cardmark::Mark;
use lume_core::cardreq::{self, Slot2};

use crate::{turn::Turn, Ctx, SystemResult};

/// Card 2 in use: from [`Card2::open`] until it leaves.
pub struct Card2 {
    ctx: Ctx,
    /// the folder of the lume-card service
    service: PathBuf,
    mark: Option<Mark>,
    dev: u64,
}

fn ready(service: &Path) -> Result<Option<Mark>, String> {
    match cardreq::read_card2(service) {
        Some(c) if c.slot == Slot2::Ready => Ok(c.mark),
        Some(c) => Err(format!("card 2 is not ready: {}", c.slot.render())),
        None => Err("card 2 is not ready: lume-card does not say".into()),
    }
}

impl Card2 {
    /// `ctx.storage` is where card 2 is mounted. An error when the card is not ready; nothing is
    /// written.
    pub fn open(service: &Path, ctx: Ctx) -> Result<Card2, String> {
        let mark = ready(service)?;
        let dev = std::fs::metadata(&ctx.storage).map_err(|e| format!("card 2: {}: {e}", ctx.storage.display()))?.dev();
        Ok(Card2 { ctx, service: service.to_path_buf(), mark, dev })
    }

    pub fn ctx(&self) -> &Ctx {
        &self.ctx
    }

    /// The card of [`Card2::open`] is still there.
    pub fn check(&self) -> Result<(), String> {
        if ready(&self.service)? != self.mark {
            return Err("card 2 was changed".into());
        }
        match std::fs::metadata(&self.ctx.storage) {
            Ok(m) if m.dev() == self.dev => Ok(()),
            Ok(_) => Err("card 2 is not mounted any more".into()),
            Err(e) => Err(format!("card 2: {e}")),
        }
    }

    /// Scans `ids` (every system when empty), as [`crate::update_all`]. An error when the card left
    /// in the middle: what was finished stays good, the rest was not touched.
    #[allow(clippy::type_complexity)]
    pub fn update(&self, ids: &[String], force: bool, progress: impl FnMut(usize, usize, &str)) -> Result<Vec<(String, Result<SystemResult, String>)>, String> {
        self.update_in_turn(ids, force, &Turn::now(), progress)
    }

    /// [`Card2::update`] behind the games, as [`crate::update_all_in_turn`].
    #[allow(clippy::type_complexity)]
    pub fn update_in_turn(&self, ids: &[String], force: bool, turn: &Turn, progress: impl FnMut(usize, usize, &str)) -> Result<Vec<(String, Result<SystemResult, String>)>, String> {
        crate::update_all_on(&self.ctx, ids, force, Medium::Card2(self), turn, progress)
    }

    pub fn touch(&self, id: &str, path: &str, now: u64) -> Result<(), String> {
        crate::touch_on(&self.ctx, id, path, now, Medium::Card2(self))
    }

    pub fn set_favorite(&self, id: &str, path: &str, on: bool) -> Result<(), String> {
        crate::set_favorite_on(&self.ctx, id, path, on, Medium::Card2(self))
    }
}

/// The card a scan works on: card 1 is always there, card 2 may leave.
#[derive(Clone, Copy)]
pub(crate) enum Medium<'a> {
    Card1,
    Card2(&'a Card2),
}

impl Medium<'_> {
    pub fn is_card2(self) -> bool {
        matches!(self, Medium::Card2(_))
    }

    pub fn check(self) -> Result<(), String> {
        match self {
            Medium::Card1 => Ok(()),
            Medium::Card2(c) => c.check(),
        }
    }

    pub fn write(self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.check().map_err(io::Error::other)?;
        lume_core::atomic::write(path, data)
    }

    /// A folder entry or a file that did not read. Card 1 goes on without it, as always; on card 2
    /// only what is not there any more is skipped.
    pub fn unread(self, path: &Path, e: io::Error) -> Result<(), String> {
        if self.is_card2() && e.kind() != io::ErrorKind::NotFound {
            return Err(format!("{}: {e}", path.display()));
        }
        Ok(())
    }

    /// Whether `path`, a cover that gave no picture, failed because of the card: it is then tried
    /// again by the next scan instead of being kept as a bad image.
    pub fn read_failed(self, path: &Path) -> bool {
        // a folder is a bad image, any other error is the card's
        self.is_card2() && std::fs::read(path).is_err_and(|e| !matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::IsADirectory))
    }
}
