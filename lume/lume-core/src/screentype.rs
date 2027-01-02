//! The kind of screen of a handheld (game-integrity-effects D22): how long its slow screen keeps
//! the frames before. The core does it; the choice is the value of one of its options, sent when
//! the game opens (`lume_core_options`, as the pads do) and never written to the card.
//!
//! The values and their names are at the top of the catalog, `screen_types`, the factory one first;
//! a system that has the choice says in `screen_type` what each value is in its cores, and has only
//! the values it names there. docs/CATALOG.md, "Tipo de tela".

use serde::Deserialize;

use crate::catalog::{Emulator, System};
use crate::pads::{key_of, Name};

/// One of `screen_types` of the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ScreenType {
    pub id: String,
    pub name: Name,
}

impl System {
    /// The kinds of screen the player chooses from in `emulator`; empty = no choice there.
    pub fn screen_types_in(&self, emulator: &Emulator) -> &[ScreenType] {
        if self.screen_type.contains_key(key_of(emulator)) { &self.screen_types } else { &[] }
    }

    /// The core option of the kind `id` in `emulator`, as `name=value`.
    pub fn screen_option(&self, emulator: &Emulator, id: &str) -> Option<&str> {
        self.screen_type.get(key_of(emulator))?.get(id).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn text() -> String {
        std::fs::read_to_string(crate::testdir::repo_catalog()).unwrap()
    }

    #[test]
    fn the_handhelds_that_have_the_choice() {
        let cat = Catalog::parse(&text()).unwrap();
        let mut got = Vec::new();
        for s in &cat.systems {
            for e in s.emulators("armv7") {
                let mut options: Vec<&str> = s.screen_types_in(&e).iter().map(|t| s.screen_option(&e, &t.id).unwrap()).collect();
                options.sort();
                if !options.is_empty() {
                    got.push((s.id.as_str(), options));
                }
            }
        }
        // the Game Boys stay as they are
        assert_eq!(
            got,
            [
                ("gamegear", vec!["genesis_plus_gx_lcd_filter=blend", "genesis_plus_gx_lcd_filter=ghost", "genesis_plus_gx_lcd_filter=steady"]),
                ("wonderswan", vec!["wswan_lcd_ghosting=enabled", "wswan_lcd_ghosting=ghost", "wswan_lcd_ghosting=steady"]),
                ("ngp", vec!["ngp_lcd_ghosting=enabled", "ngp_lcd_ghosting=ghost", "ngp_lcd_ghosting=steady"]),
                ("ngpc", vec!["ngp_lcd_ghosting=enabled", "ngp_lcd_ghosting=ghost", "ngp_lcd_ghosting=steady"]),
            ]
        );
        let ngp = cat.system("ngp").unwrap();
        assert!(ngp.screen_types_in(&Emulator::libretro("other")).is_empty());
        assert!(ngp.screen_types.iter().all(|t| !t.name.get("pt").is_empty()));
    }

    #[test]
    fn a_kind_of_one_system_only() {
        let text = text()
            .replace("\"screen_types\": [\n", "\"screen_types\": [\n{\"id\": \"own\", \"name\": {\"en\": \"Own\", \"pt\": \"Own\", \"es\": \"Own\"}},\n")
            .replace("\"genesis_plus_gx_lcd_filter=steady\"}", "\"genesis_plus_gx_lcd_filter=steady\", \"own\": \"genesis_plus_gx_lcd_filter=own\"}");
        let cat = Catalog::parse(&text).unwrap();
        let ids = |s: &str| cat.system(s).unwrap().screen_types.iter().map(|t| t.id.as_str()).collect::<Vec<_>>();
        // in the order of the catalog
        assert_eq!((ids("gamegear").len(), ids("gamegear")[0]), (4, "own"));
        assert_eq!(ids("ngp"), ids("gamegear")[1..]);
        assert!(ids("gb").is_empty());
    }
}
