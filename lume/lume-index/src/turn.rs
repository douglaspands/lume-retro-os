//! Whose turn it is: the games come first (emulator-code-tuning 7.10). A scan of the background
//! sleeps while a game is open, by lume-run's lock ([`lume_core::gamelock`]), and goes on in the
//! launcher.
//!
//! It sleeps only between two systems, with no lock of the cache and no file half written. A game
//! that opens in the middle of a system makes the scan leave it, to do it again later; after
//! [`MAX_LEFT`] times that system is finished with the game open, at the lowest priority, so that
//! games opened and closed in a row never keep the lists old for ever.

use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

use lume_core::gamelock::GameWait;

use crate::PROG;

/// How many times one system is left in the middle.
pub const MAX_LEFT: u32 = 3;
/// After a game: `--touch` of that game and the launcher's first frame go first.
const GRACE: Duration = Duration::from_secs(1);
/// A wait this long goes to events.log too.
const LONG: Duration = Duration::from_secs(60);

pub struct Turn {
    game: Option<GameWait>,
    waited: Cell<Duration>,
}

impl Turn {
    /// No waiting: a scan somebody asked for, `--touch`, the tests.
    pub fn now() -> Turn {
        Turn { game: None, waited: Cell::default() }
    }

    /// Behind the games of the lock `file`.
    pub fn behind(file: impl Into<PathBuf>) -> Turn {
        Turn { game: Some(GameWait::new(file)), waited: Cell::default() }
    }

    pub fn game_open(&self) -> bool {
        self.game.as_ref().is_some_and(GameWait::game_open)
    }

    /// The system being done is left now, after being left `times` times.
    pub fn leaves(&self, times: u32) -> bool {
        times < MAX_LEFT && self.game_open()
    }

    /// Sleeps while a game is open; returns at once when there is none.
    pub fn wait(&self) {
        let Some(game) = &self.game else { return };
        let mut slept = Duration::ZERO;
        while game.game_open() {
            if slept.is_zero() {
                lume_core::log::line(PROG, "waiting: a game is open");
            }
            // never zero: an instant that the lock was busy is a wait too
            slept += game.wait().max(Duration::from_millis(1));
            std::thread::sleep(GRACE);
            slept += GRACE;
        }
        if slept.is_zero() {
            return;
        }
        let line = format!("waited {} s for a game to end", slept.as_secs());
        lume_core::log::line(PROG, &line);
        if slept >= LONG {
            lume_core::events::append("index", true, &line);
        }
        self.waited.set(self.waited.get() + slept);
    }

    /// The time asleep since the last call.
    pub fn take_waited(&self) -> Duration {
        self.waited.take()
    }
}
