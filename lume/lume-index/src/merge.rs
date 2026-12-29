//! One list of a system out of the indexes of the two cards (second-card 2.3).
//!
//! Each card keeps its own index; nothing here is written. The order is the index's (name without
//! case and accents, then path), with card 1 before card 2 on a tie. A game repeated on both cards
//! has its card 2 copy right after its card 1 copy, whatever the two are named.
//!
//! Repeated: the same system and the same file name, case ignored (the cards are exFAT or FAT32).
//! In the same folder that is enough. In different folders the name on the list has to be the
//! same too: games kept in a folder each often share a file name (`disc.cue`), and those are
//! different games; the same file moved into another folder still is the same game.
//!
//! The work is linear: two hash tables of the rows of card 1 and one pass over both lists. With one
//! card the rows are the index's own.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use lume_core::gameid::{Card, GameId};

use crate::index::{sort_key, Index};

/// A row of the merged list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub card: Card,
    /// the row in the index of that card
    pub at: u32,
    /// the game is on both cards
    pub repeated: bool,
    /// on a repeated row of card 2: where its card 1 copy is in the merged list
    pub pair: Option<u32>,
}

impl Row {
    /// Which game this is; None for a path no game id can hold.
    pub fn id(&self, system: &str, one: Option<&Index>, two: Option<&Index>) -> Option<GameId> {
        let index = match self.card {
            Card::One => one,
            Card::Two => two,
        }?;
        GameId::new(self.card, system, index.path(self.at as usize)).ok()
    }
}

fn lower(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().flat_map(char::to_lowercase)
}

fn same(a: &str, b: &str) -> bool {
    lower(a).eq(lower(b))
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The hash of a file name or path without case, with the folded name of the game when given.
fn key(file: &str, name: &str) -> u64 {
    let mut h = DefaultHasher::new();
    lower(file).for_each(|c| c.hash(&mut h));
    name.hash(&mut h);
    h.finish()
}

/// The games of card 1 with one file name and one shown name.
struct Class {
    last: u32,
    repeated: bool,
}

/// The rows of one system over its index on each card (None: the card, or the system on it, is not
/// there).
pub fn merge(one: Option<&Index>, two: Option<&Index>) -> Vec<Row> {
    let only = |card: Card, n: usize| (0..n as u32).map(|at| Row { card, at, repeated: false, pair: None }).collect();
    let (one, two) = match (one.filter(|i| !i.is_empty()), two.filter(|i| !i.is_empty())) {
        (Some(a), Some(b)) => (a, b),
        (Some(a), None) => return only(Card::One, a.len()),
        (None, Some(b)) => return only(Card::Two, b.len()),
        (None, None) => return Vec::new(),
    };
    let names = |i: &Index| -> Vec<String> { (0..i.len()).map(|n| sort_key(i.name(n))).collect() };
    let (names1, names2) = (names(one), names(two));

    let mut paths: HashMap<u64, u32> = HashMap::with_capacity(one.len());
    let mut classes: HashMap<u64, Class> = HashMap::with_capacity(one.len());
    for i in 0..one.len() {
        paths.insert(key(one.path(i), ""), i as u32);
        classes.entry(key(base(one.path(i)), &names1[i])).and_modify(|c| c.last = i as u32).or_insert(Class { last: i as u32, repeated: false });
    }
    // the card 1 row of each repeated game of card 2: (card 1, card 2)
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    let mut alone: Vec<u32> = Vec::new();
    let mut repeated = vec![false; one.len()];
    for j in 0..two.len() {
        let (path, name) = (two.path(j), &names2[j]);
        let twin = paths.get(&key(path, "")).copied().filter(|i| same(one.path(*i as usize), path));
        let class = classes
            .get_mut(&key(base(path), name))
            .filter(|c| names1[c.last as usize] == *name && same(base(one.path(c.last as usize)), base(path)));
        let last = class.map(|c| {
            c.repeated = true;
            c.last
        });
        match twin.or(last) {
            Some(i) => {
                repeated[i as usize] = true;
                pairs.push((i, j as u32));
            }
            None => alone.push(j as u32),
        }
    }
    pairs.sort_unstable();

    let mut out: Vec<Row> = Vec::with_capacity(one.len() + two.len());
    let (mut pairs, mut alone) = (pairs.into_iter().peekable(), alone.into_iter().peekable());
    let card2 = |at: u32| Row { card: Card::Two, at, repeated: false, pair: None };
    for i in 0..one.len() {
        let here = (names1[i].as_str(), one.path(i));
        while let Some(j) = alone.next_if(|j| (names2[*j as usize].as_str(), two.path(*j as usize)) < here) {
            out.push(card2(j));
        }
        let at = out.len() as u32;
        let repeated = repeated[i] || classes.get(&key(base(one.path(i)), &names1[i])).is_some_and(|c| c.repeated);
        out.push(Row { card: Card::One, at: i as u32, repeated, pair: None });
        while let Some((_, j)) = pairs.next_if(|(p, _)| *p == i as u32) {
            out.push(Row { card: Card::Two, at: j, repeated: true, pair: Some(at) });
        }
    }
    out.extend(alone.map(card2));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::{encode, Game, NO_THUMB};

    fn index(games: &[(&str, &str)]) -> Index {
        let games: Vec<Game> = games.iter().map(|(name, path)| Game { name: name.to_string(), path: path.to_string(), thumb: NO_THUMB, ..Default::default() }).collect();
        Index::from_vec(encode(&games, 1, 0)).unwrap()
    }

    /// `1:path` or `2:path`, with `*` on a repeated one.
    fn list(one: Option<&Index>, two: Option<&Index>) -> Vec<String> {
        let rows = merge(one, two);
        rows.iter()
            .map(|r| {
                let i = if r.card == Card::One { one } else { two }.unwrap();
                if let Some(p) = r.pair {
                    assert_eq!((rows[p as usize].card, rows[p as usize].repeated, r.card), (Card::One, true, Card::Two));
                }
                assert_eq!(r.repeated && r.card == Card::Two, r.pair.is_some());
                format!("{}:{}{}", r.card.name(), i.path(r.at as usize), if r.repeated { "*" } else { "" })
            })
            .collect()
    }

    #[test]
    fn one_card_is_its_own_index() {
        let i = index(&[("Game B", "b.sfc"), ("game a", "a.sfc"), ("Ábc", "z.sfc")]);
        let empty = index(&[]);
        for two in [None, Some(&empty)] {
            let rows = merge(Some(&i), two);
            assert_eq!(rows, (0..3).map(|at| Row { card: Card::One, at, repeated: false, pair: None }).collect::<Vec<_>>());
        }
        assert_eq!(list(None, Some(&i)), ["2:z.sfc", "2:a.sfc", "2:b.sfc"]);
        assert!(merge(None, None).is_empty());
        let id = merge(None, Some(&i))[0].id("snes", None, Some(&i)).unwrap();
        assert_eq!(id.to_string(), "2:snes/z.sfc");
    }

    #[test]
    fn two_cards_in_one_order_with_the_copies_together() {
        let one = index(&[("Game A", "a.sfc"), ("Game C", "c.sfc"), ("Game E", "e.sfc")]);
        let two = index(&[("Game B", "b.sfc"), ("Game C", "C.SFC"), ("Game D", "d.sfc"), ("Game F", "f.sfc")]);
        assert_eq!(list(Some(&one), Some(&two)), ["1:a.sfc", "2:b.sfc", "1:c.sfc*", "2:C.SFC*", "2:d.sfc", "1:e.sfc", "2:f.sfc"]);
        // the copy of card 2 has another name on its list: still right after its card 1 copy
        let two = index(&[("Another", "c.sfc"), ("Game B", "b.sfc")]);
        assert_eq!(list(Some(&one), Some(&two)), ["1:a.sfc", "2:b.sfc", "1:c.sfc*", "2:c.sfc*", "1:e.sfc"]);
        // the same name and another file: two games, card 1 first when all is equal but the path
        let two = index(&[("Game A", "a (Rev 1).sfc")]);
        assert_eq!(list(Some(&one), Some(&two))[..2], ["2:a (Rev 1).sfc", "1:a.sfc"]);
    }

    #[test]
    fn case_and_accents() {
        let one = index(&[("Ação", "AÇÃO.sfc"), ("Ñandu", "ñandu.sfc")]);
        let two = index(&[("Ação", "ação.SFC"), ("Nandu", "nandu.sfc")]);
        // an accent makes another file name, not another place in the order
        assert_eq!(list(Some(&one), Some(&two)), ["1:AÇÃO.sfc*", "2:ação.SFC*", "2:nandu.sfc", "1:ñandu.sfc"]);
    }

    #[test]
    fn folders() {
        // moved into a folder: the same game
        let one = index(&[("Game A", "a.sfc"), ("Game B", "x/disc.cue"), ("Game C", "y/disc.cue")]);
        let two = index(&[("Game A", "sub/a.sfc"), ("Game D", "z/disc.cue"), ("Game C", "w/disc.cue")]);
        assert_eq!(list(Some(&one), Some(&two)), ["1:a.sfc*", "2:sub/a.sfc*", "1:x/disc.cue", "1:y/disc.cue*", "2:w/disc.cue*", "2:z/disc.cue"]);
        // several copies on one card: every one is repeated
        let one = index(&[("Game A", "a.sfc"), ("Game A", "b/a.sfc")]);
        let two = index(&[("Game A", "c/a.sfc"), ("Game A", "a.sfc")]);
        assert_eq!(list(Some(&one), Some(&two)), ["1:a.sfc*", "2:a.sfc*", "1:b/a.sfc*", "2:c/a.sfc*"]);
    }

    #[test]
    fn a_big_list_is_merged_once_each_and_in_order() {
        let n = 30_000;
        let make = |from: usize| -> Index {
            let games: Vec<Game> = (from..from + n)
                .map(|i| Game { name: format!("Game {:05} Ação", i * 7919 % 100_003), path: format!("folder {i}/disc.cue"), thumb: NO_THUMB, ..Default::default() })
                .collect();
            Index::from_vec(encode(&games, 1, 0)).unwrap()
        };
        // half of each card is on the other; every file name is the same, the worst case
        let (one, two) = (make(0), make(n / 2));
        let t = std::time::Instant::now();
        let rows = merge(Some(&one), Some(&two));
        eprintln!("merge of {n} + {n} games: {:?}", t.elapsed());
        assert_eq!(rows.len(), 2 * n);
        assert_eq!(rows.iter().filter(|r| r.repeated).count(), n);
        let name = |r: &Row| sort_key(if r.card == Card::One { one.name(r.at as usize) } else { two.name(r.at as usize) });
        assert!(rows.windows(2).all(|w| name(&w[0]) <= name(&w[1])));
    }
}
