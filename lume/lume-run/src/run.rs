//! The methods of [`crate::Run`] by subject, as `impl Run` blocks: main.rs keeps the start, the
//! interface, the game loop, the input messages and the menu's effects.
//!
//! - `link`: a game opened as a match and the automatic link of the direct cable (lume-link)
//! - `call`: calling another console from the Lume menu, and the search on the cable
//! - `overlay`: what the system draws over the game (bar, level line, menu, hint, notices,
//!   Fn+Y) and the renewal of every second
//! - `keys`: the Controls screen, the key of each button per game (msx-core 5.3)
//! - `pads`: the button profile of the open game (controller-profiles 3.2)
//! - `slots`: the save state slots of the running game
//! - `card2`: card 2 taken before one of its games and let go after it (second-card)

mod call;
pub(crate) mod card2;
pub(crate) mod invited;
pub(crate) mod keys;
mod link;
mod overlay;
pub(crate) mod pads;
mod slots;
