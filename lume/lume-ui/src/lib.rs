//! lume-ui as a library, so the tests drive the whole interface with the fake backend.

pub mod app;
pub mod canvas;
pub mod covers;
pub mod font;
pub mod glyphs;
pub mod i18n;
pub mod input;
pub mod launch;
pub mod library;
pub mod live;
pub mod loading;
pub mod lru;
pub mod marked;
pub mod output;
#[cfg(feature = "sdl")]
pub mod sdl;
pub mod slots;
pub mod state;
pub mod startmarks;
pub mod storage;
pub mod system;
pub mod theme;
pub mod volume;
pub mod watch;
