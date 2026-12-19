//! Titles of the arcade games (launcher-adjustments 15.9): an arcade file is named after its
//! romset ("1941.zip"), so without a name of the user's the grid shows the title of the table
//! made from the cores' own lists (`/usr/share/lume/arcade-titles.tsv`, lume_tool.arcade_titles).
//!
//! The title is shown without its notes between parentheses (region, version), unless two games
//! of the folder would look the same.

use std::collections::{HashMap, HashSet};
use std::path::Path;

pub const FILE: &str = "arcade-titles.tsv";

/// The titles of `names` (short names) in the table, as it has them; empty without the table.
pub fn lookup(table: &Path, names: &HashSet<String>) -> HashMap<String, String> {
    let Ok(text) = std::fs::read_to_string(table) else { return HashMap::new() };
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .filter(|(k, v)| names.contains(*k) && !v.trim().is_empty())
        .map(|(k, v)| (k.to_string(), v.trim().to_string()))
        .collect()
}

/// The title without the notes at its end: "1941 - Counter Attack (Japan)" -> "1941 - Counter
/// Attack". A title that is only a note stays whole; an unclosed note (cut in the list) goes too.
pub fn short(title: &str) -> &str {
    let mut t = title.trim_end();
    loop {
        let (open, close) = match t.chars().last() {
            Some(')') => ('(', ')'),
            Some(']') => ('[', ']'),
            _ => break,
        };
        let mut depth = 0;
        let start = t.char_indices().rev().find_map(|(i, c)| {
            if c == close {
                depth += 1;
            } else if c == open {
                depth -= 1;
            }
            (depth == 0).then_some(i)
        });
        match start.map(|i| t[..i].trim_end()) {
            Some(rest) if !rest.is_empty() => t = rest,
            _ => return t,
        }
    }
    match t.rfind('(') {
        Some(i) if !t[i..].contains(')') && !t[..i].trim_end().is_empty() => t[..i].trim_end(),
        _ => t,
    }
}

/// What the grid shows per short name: the short title, or the whole one when another game of
/// `titles` has the same short title.
pub fn shown(titles: &HashMap<String, String>) -> HashMap<String, String> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for t in titles.values() {
        *count.entry(short(t)).or_default() += 1;
    }
    titles.iter().map(|(k, t)| (k.clone(), if count[short(t)] > 1 { t.clone() } else { short(t).to_string() })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_at_the_end_go() {
        for (t, want) in [
            ("1941 - Counter Attack (Japan)", "1941 - Counter Attack"),
            ("Metal Slug X - Super Vehicle-001 (NGM-2500)(NGH-2500)", "Metal Slug X - Super Vehicle-001"),
            ("Game (set 1 (old)) [bootleg]", "Game"),
            ("Street Fighter II' - Champion Edition (street fighter", "Street Fighter II' - Champion Edition"),
            ("The (Best) Game", "The (Best) Game"),
            ("(only a note)", "(only a note)"),
            ("Plain", "Plain"),
            ("broken)", "broken)"),
            ("", ""),
        ] {
            assert_eq!(short(t), want, "{t}");
        }
    }

    #[test]
    fn same_short_title_keeps_the_notes() {
        let t: HashMap<String, String> =
            [("a", "Game (World)"), ("b", "Game (Japan)"), ("c", "Other (US)")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        let s = shown(&t);
        assert_eq!((s["a"].as_str(), s["b"].as_str(), s["c"].as_str()), ("Game (World)", "Game (Japan)", "Other"));
    }

    #[test]
    fn the_table_of_the_image() {
        let table = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../aports/lume-games/files/usr/share/lume").join(FILE);
        let names: HashSet<String> = ["1941", "sf2ce", "nosuchgame"].map(String::from).into();
        let t = lookup(&table, &names);
        assert_eq!(t.len(), 2);
        assert_eq!(short(&t["1941"]), "1941 - Counter Attack");
        assert!(lookup(Path::new("/nonexistent"), &names).is_empty());
    }
}
