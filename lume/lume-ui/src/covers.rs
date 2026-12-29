//! The covers of card 2 are read in a thread of their own (second-card D21): a card that fails may
//! take seconds to answer, and the interface never waits for it more than a moment. On a healthy card
//! the cover comes within that moment and is drawn in the same frame; one that takes longer is drawn
//! when it comes.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::library::{CoverJob, Thumb};

/// How long a frame waits for the covers it lacks, all of them together.
pub const FRAME_WAIT: Duration = Duration::from_millis(30);
/// How many are asked for and not read yet: the older ones left the screen.
const ASKED: usize = 24;
/// How many read ones wait to be drawn.
const READ: usize = 32;

#[derive(Default)]
struct State {
    asked: VecDeque<CoverJob>,
    reading: Option<CoverJob>,
    /// None: there is no such cover, and it is not asked for again
    read: VecDeque<(CoverJob, Option<Thumb<'static>>)>,
    /// a frame gave up waiting: the next one does not wait, and is asked for when a cover comes
    late: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Covers {
    shared: Arc<Shared>,
}

impl Covers {
    /// `read` runs in the thread of the covers, and so does `wake`, when a cover comes that a frame
    /// did not wait for.
    pub fn start(read: impl Fn(&CoverJob) -> Option<Thumb<'static>> + Send + 'static, wake: impl Fn() + Send + 'static) -> Covers {
        let shared = Arc::new(Shared { state: Mutex::default(), changed: Condvar::new() });
        let s = shared.clone();
        std::thread::spawn(move || loop {
            let job = {
                let mut st = s.lock();
                loop {
                    if let Some(j) = st.asked.pop_front() {
                        st.reading = Some(j.clone());
                        break j;
                    }
                    st = s.changed.wait(st).unwrap_or_else(PoisonError::into_inner);
                }
            };
            let cover = read(&job);
            let late = {
                let mut st = s.lock();
                st.reading = None;
                if st.read.len() >= READ {
                    st.read.pop_front();
                }
                st.read.push_back((job, cover));
                std::mem::take(&mut st.late)
            };
            s.changed.notify_all();
            if late {
                wake();
            }
        });
        Covers { shared }
    }

    /// The cover, waited for until `until` at most. None: there is none, or it comes later.
    pub fn get(&self, job: CoverJob, until: Instant) -> Option<Thumb<'static>> {
        let mut st = self.shared.lock();
        loop {
            if let Some(i) = st.read.iter().position(|(j, _)| *j == job) {
                return match st.read[i].1 {
                    Some(_) => st.read.remove(i)?.1,
                    None => None,
                };
            }
            if st.reading.as_ref() != Some(&job) && !st.asked.contains(&job) {
                if st.asked.len() >= ASKED {
                    st.asked.pop_front();
                }
                st.asked.push_back(job.clone());
                self.shared.changed.notify_all();
            }
            let left = until.saturating_duration_since(Instant::now());
            if st.late || left.is_zero() {
                st.late = true;
                return None;
            }
            st = self.shared.changed.wait_timeout(st, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Other lists: what was asked for the ones before is of no use.
    pub fn forget(&self) {
        let mut st = self.shared.lock();
        st.asked.clear();
        st.read.clear();
        if st.reading.is_none() {
            st.late = false;
        }
    }
}
