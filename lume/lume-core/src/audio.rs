//! Reader of the sound output in use, `/run/lume/audio/output` (docs/SERVICOS.md, section 4):
//! one word written whole (a rename) by `jack` (R36S: `speaker` or `headphones`) and by
//! `btaudio` (`bluetooth` while a headset is the output). The file is absent on the GA36 without
//! a Bluetooth headset (its jack switch is mechanical) and before `jack` starts: absent, or any
//! other word, is the speaker. `lume-input` (C) reads the same file for the volume keys.

use std::path::{Path, PathBuf};

/// The output the sound goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Speaker,
    Headphones,
    Bluetooth,
}

impl Output {
    /// The word of the file.
    pub fn name(self) -> &'static str {
        match self {
            Output::Speaker => "speaker",
            Output::Headphones => "headphones",
            Output::Bluetooth => "bluetooth",
        }
    }

    /// The file's text: `headphones` and `bluetooth` (spaces and the end of line around them
    /// ignored); anything else, the empty text of an absent file included, is the speaker.
    pub fn parse(text: &str) -> Output {
        match text.trim() {
            "headphones" => Output::Headphones,
            "bluetooth" => Output::Bluetooth,
            _ => Output::Speaker,
        }
    }
}

/// `$LUME_RUN/audio/output` (default `/run/lume/audio/output`).
pub fn output_path() -> PathBuf {
    crate::paths::AUDIO_OUTPUT.path()
}

/// The output named by the file at `path` (see [`Output::parse`]; no file: the speaker).
pub fn read_output(path: &Path) -> Output {
    Output::parse(&std::fs::read_to_string(path).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_file() {
        // the lines jack and btaudio write (docs/SERVICOS.md, section 4)
        for (text, out) in [("speaker\n", Output::Speaker), ("headphones\n", Output::Headphones), ("bluetooth\n", Output::Bluetooth)] {
            assert_eq!(Output::parse(text), out);
            assert_eq!(format!("{}\n", out.name()), text);
        }
        // absent (the GA36 without a headset) or unknown: the speaker
        assert_eq!(Output::parse(""), Output::Speaker);
        assert_eq!(Output::parse("hdmi\n"), Output::Speaker);
        let d = crate::testdir::TestDir::create("lume-audio");
        assert_eq!(read_output(&d.join("output")), Output::Speaker);
        std::fs::write(d.join("output"), "headphones\n").unwrap();
        assert_eq!(read_output(&d.join("output")), Output::Headphones);
        assert!(output_path().ends_with("audio/output"));
    }
}
