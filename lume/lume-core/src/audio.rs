//! Reader of the sound output in use, the state of the audio service,
//! `/run/lume/audio/state` (docs/SERVICOS.md, sections 4 and 19; lume-integration 3.4):
//!
//! ```text
//! version 1
//! bluetooth AA:BB:CC:DD:EE:FF /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink
//! output bluetooth
//! wired headphones
//! ```
//!
//! `output` is the active output: `speaker` or `headphones` (written by `jack`, R36S) or
//! `bluetooth` (written by `btaudio` while a headset is the output, with `bluetooth <address>
//! <PCM>` next to it); `wired` is the wired output `jack` found, which `btaudio` puts back as
//! `output` when the headset goes. The two services write their own keys of one state (the shell
//! side is `state.sh`, which publishes the whole state from the parts). There is no `pid`: no
//! single process owns the state.
//!
//! The state is absent on the GA36 without a Bluetooth headset (its jack switch is mechanical,
//! so `jack` has nothing to say) and before `jack` starts: **absent means the speaker**, and so
//! does a state this build cannot read (another version, cut, out of the format), a missing key
//! or any other word. `lume-input` (C) reads the same file for the volume keys, with the same
//! rule.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::contract::{State, STATE};

/// The state versions this build reads; the writers write the last one.
pub const VERSIONS: &[u32] = &[1];
/// The keys of the state.
pub const KEY_OUTPUT: &str = "output";
pub const KEY_WIRED: &str = "wired";
pub const KEY_BLUETOOTH: &str = "bluetooth";

/// The output the sound goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Speaker,
    Headphones,
    Bluetooth,
}

impl Output {
    /// The word of the state.
    pub fn name(self) -> &'static str {
        match self {
            Output::Speaker => "speaker",
            Output::Headphones => "headphones",
            Output::Bluetooth => "bluetooth",
        }
    }

    /// The value of a key: `headphones` and `bluetooth` (spaces and the end of line around
    /// them ignored); anything else, the empty text of a missing key included, is the speaker.
    pub fn parse(text: &str) -> Output {
        match text.trim() {
            "headphones" => Output::Headphones,
            "bluetooth" => Output::Bluetooth,
            _ => Output::Speaker,
        }
    }
}

/// What the state says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audio {
    /// the active output
    pub output: Output,
    /// the wired output `jack` found (never bluetooth)
    pub wired: Output,
    /// `<address> <PCM path>` of the headset that is the output
    pub headset: Option<String>,
}

/// `$LUME_RUN/audio` (default `/run/lume/audio`): the folder of the service.
pub fn dir() -> PathBuf {
    crate::paths::AUDIO.path()
}

/// `$LUME_RUN/audio/state` (default `/run/lume/audio/state`).
pub fn state_path() -> PathBuf {
    dir().join(STATE)
}

/// Said once per process: a state of another version reads as the speaker, and the volume keys
/// ask every time.
static VERSION_LOGGED: AtomicBool = AtomicBool::new(false);

/// The state in `text`; None when this build cannot read it (not the format, another version).
pub fn parse_state(text: &str) -> Option<Audio> {
    let state = State::parse(text).ok()?;
    if !VERSIONS.contains(&state.version) {
        if !VERSION_LOGGED.swap(true, Ordering::Relaxed) {
            crate::log::line("lume", &format!("audio state version {} unknown (this side knows 1): the speaker is assumed", state.version));
        }
        return None;
    }
    let output = state.get(KEY_OUTPUT).map_or(Output::Speaker, Output::parse);
    let wired = match state.get(KEY_WIRED).map_or(Output::Speaker, Output::parse) {
        Output::Headphones => Output::Headphones,
        _ => Output::Speaker,
    };
    Some(Audio { output, wired, headset: state.get(KEY_BLUETOOTH).filter(|v| !v.is_empty()).map(str::to_string) })
}

/// The state in the file at `path` (see [`parse_state`]; no file: None).
pub fn read_state(path: &Path) -> Option<Audio> {
    parse_state(&std::fs::read_to_string(path).ok()?)
}

/// The output named by the state file at `path`: the speaker when there is none, or it cannot be
/// read, or it names none.
pub fn read_output(path: &Path) -> Output {
    read_state(path).map_or(Output::Speaker, |a| a.output)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `jack` and `btaudio` write (tests/audio/test_jack.sh and test_btaudio.sh check the
    /// shell's text against these same samples; the C reader of lume-input has them in
    /// tests/unit/test_lume_input.py): the headphones plugged, the speaker, and a headset.
    const HEADPHONES: &str = "version 1\noutput headphones\nwired headphones\n";
    const SPEAKER: &str = "version 1\noutput speaker\nwired speaker\n";
    const HEADSET: &str = "version 1\nbluetooth AA:BB:CC:DD:EE:FF /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink\noutput bluetooth\nwired headphones\n";

    #[test]
    fn the_words_of_the_state() {
        for (out, word) in [(Output::Speaker, "speaker"), (Output::Headphones, "headphones"), (Output::Bluetooth, "bluetooth")] {
            assert_eq!(Output::parse(word), out);
            assert_eq!(Output::parse(&format!("{word}\n")), out);
            assert_eq!(out.name(), word);
        }
        assert_eq!(Output::parse(""), Output::Speaker);
        assert_eq!(Output::parse("hdmi\n"), Output::Speaker);
    }

    #[test]
    fn the_state_the_shell_writes_is_read() {
        let a = parse_state(HEADPHONES).unwrap();
        assert_eq!((a.output, a.wired, a.headset), (Output::Headphones, Output::Headphones, None));
        let a = parse_state(SPEAKER).unwrap();
        assert_eq!((a.output, a.wired), (Output::Speaker, Output::Speaker));
        let a = parse_state(HEADSET).unwrap();
        assert_eq!((a.output, a.wired), (Output::Bluetooth, Output::Headphones));
        assert_eq!(a.headset.as_deref(), Some("AA:BB:CC:DD:EE:FF /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink"));
        // a key that is not there is the speaker; the wired output is never bluetooth
        assert_eq!(parse_state("version 1\n").unwrap().output, Output::Speaker);
        assert_eq!(parse_state("version 1\noutput headphones\n").unwrap().wired, Output::Speaker);
        assert_eq!(parse_state("version 1\nwired bluetooth\n").unwrap().wired, Output::Speaker);
        // keys a later writer adds are skipped
        assert_eq!(parse_state("version 1\noutput headphones\nvolume 40\n").unwrap().output, Output::Headphones);
    }

    #[test]
    fn what_cannot_be_read_is_the_speaker() {
        let d = crate::testdir::TestDir::create("lume-audio");
        // absent (the GA36 without a headset, or before jack started)
        assert_eq!(read_output(&d.join("state")), Output::Speaker);
        assert_eq!(read_state(&d.join("state")), None);
        std::fs::write(d.join("state"), HEADPHONES).unwrap();
        assert_eq!(read_output(&d.join("state")), Output::Headphones);
        std::fs::write(d.join("state"), HEADSET).unwrap();
        assert_eq!(read_output(&d.join("state")), Output::Bluetooth);
        // another version, cut in the middle, out of the format, the old one-word file
        for text in ["version 2\noutput headphones\n", "version 1\noutput headphones", "output headphones\n", "headphones\n", "{\"v\":1}\n", ""] {
            std::fs::write(d.join("state"), text).unwrap();
            assert_eq!(read_output(&d.join("state")), Output::Speaker, "{text:?}");
        }
        assert!(state_path().ends_with("audio/state"));
    }
}
