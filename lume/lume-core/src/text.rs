//! Text folding for sorting and searching (spec game-launcher, "Busca por nome"): case and
//! the accents of the Latin letters used by en, pt and es (and the other Western European
//! languages) are ignored. No Unicode tables: a small fixed map is enough for game names.

fn base(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'č' => "c",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => "e",
        'ì' | 'í' | 'î' | 'ï' | 'ī' => "i",
        'ñ' | 'ń' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
        'œ' => "oe",
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
        'ý' | 'ÿ' => "y",
        'ß' => "ss",
        'ł' => "l",
        'š' | 'ś' => "s",
        'ž' | 'ź' | 'ż' => "z",
        'ř' => "r",
        'ð' => "d",
        'þ' => "th",
        _ => return None,
    })
}

/// Lowercase without accents.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match base(c) {
            Some(b) => out.push_str(b),
            None => out.push(c),
        }
    }
    out
}

/// Whether `name` contains every word of `query` (folded); an empty query matches all.
pub fn matches(name: &str, query: &str) -> bool {
    let name = fold(name);
    fold(query).split_whitespace().all(|w| name.contains(w))
}

/// The words of a game's name that tell it from another: folded, without what is between
/// brackets (region, revision), the punctuation, and "the" and "and" ("Legend, The" and "The
/// Legend", "&" and "and"). A `+` stays, it names another game.
fn title_words(name: &str) -> Vec<String> {
    let folded = fold(name);
    let mut depth = 0usize;
    let bare: String = folded
        .chars()
        .map(|c| match c {
            '(' | '[' => {
                depth += 1;
                ' '
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                ' '
            }
            // an apostrophe does not split a word
            '\'' | '’' => '\'',
            _ if depth > 0 => ' ',
            c if c.is_alphanumeric() || c == '+' => c,
            _ => ' ',
        })
        .filter(|c| *c != '\'')
        .collect();
    bare.split_whitespace().filter(|w| !matches!(*w, "the" | "and")).map(str::to_string).collect()
}

/// Two names of the same game: a file name ("Game, The - Part 2 (USA)") and the name of a list
/// ("The Game: Part 2"). False when nothing is left to compare.
pub fn same_game(a: &str, b: &str) -> bool {
    let (a, b) = (title_words(a).concat(), title_words(b).concat());
    !a.is_empty() && a == b
}

/// How many words of `title` (two letters or more) `name` has: the closest names of a list.
pub fn shared_words(name: &str, title: &str) -> usize {
    let name = title_words(name);
    let mut words = title_words(title);
    words.sort();
    words.dedup();
    words.iter().filter(|w| w.chars().count() > 1 && name.contains(w)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_and_match() {
        assert_eq!(fold("Ação ÉPICA Ñ"), "acao epica n");
        assert!(matches("Super Mario Bros. 3", "super bros"));
        assert!(matches("Pokémon Edição", "POKEMON edicao"));
        assert!(!matches("Super Metroid", "super bros"));
        assert!(matches("anything", "  "));
    }

    #[test]
    fn a_file_name_and_a_list_name_are_the_same_game() {
        assert!(same_game("Example Quest, The - Part 2 (USA) [!]", "The Example Quest: Part 2"));
        assert!(same_game("Pokémon FireRed Version", "Pokemon - Fire Red Version (Europe) (Rev 1)"));
        assert!(same_game("Bob's Cup & Ball", "Bobs Cup and Ball"));
        assert!(!same_game("Example 2", "Example 3"));
        assert!(!same_game("Example", "Example 2"));
        assert!(!same_game("Example +", "Example"));
        assert!(!same_game("(USA)", "[!]"), "nothing to compare");
    }

    #[test]
    fn shared_words_count_once_and_skip_single_letters() {
        assert_eq!(shared_words("Example Quest 3 (USA)", "The Example Quest: Quest 2"), 2);
        assert_eq!(shared_words("Other", "Example Quest"), 0);
    }
}
