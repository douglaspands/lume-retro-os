//! Shared code of the lume-launcher (openspec change lume-launcher, D2).
//!
//! Nothing here knows SDL, the theme or the screen: it is the data side (catalog, runners,
//! per-game options, settings, paths) that the interface, the indexer and the supervisor
//! share.

pub mod about;
pub mod atomic;
pub mod audio;
pub mod bluetooth;
pub mod cardjob;
pub mod cardmark;
pub mod cardreq;
pub mod cartchip;
pub mod catalog;
pub mod clock;
pub mod colors;
pub mod contract;
pub mod events;
pub mod fifo;
pub mod gamefiles;
pub mod gameid;
pub mod gamelock;
pub mod gametext;
pub mod input;
pub mod keymap;
pub mod keyscreen;
pub mod link;
pub mod linkfit;
pub mod linkmatch;
pub mod loading;
pub mod log;
pub mod options;
pub mod pads;
pub mod paths;
pub mod power;
pub mod powerconf;
pub mod powerstate;
pub mod progress;
pub mod reqstate;
pub mod romsets;
pub mod rundir;
pub mod runner;
pub mod screentype;
pub mod savecopy;
pub mod settings;
pub mod shots;
pub mod signals;
pub mod sleep;
pub mod states;
pub mod steptimes;
pub mod testdir;
pub mod text;
pub mod time;
pub mod ui;
pub mod usb;
pub mod wifi;
pub mod zipnames;
