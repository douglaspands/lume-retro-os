//! The kind of screen of a handheld (game-integrity-effects D22): how long its slow screen keeps
//! the frames before. The core does it; the choice is the value of one of its options, sent when
//! the game opens (`lume_core_options`, as the pads do) and never written to the card.
//!
//! The values and their names are at the top of the catalog, `screen_types`, the factory one first;
//! a system that has the choice says in `screen_type` what each value is in its cores.
//! `screen_types.shown = false` takes the choice away everywhere ([`System::screen_types_in`] is
//! empty): no row, and what was chosen before does not count. docs/CATALOG.md, "Tipo de tela".

use serde::Deserialize;

use crate::catalog::{Emulator, System};
use crate::pads::{key_of, Name};

/// `screen_types` of the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ScreenTypes {
    pub shown: bool,
    /// never empty; the first is what the core does when nobody chose
    pub values: Vec<ScreenType>,
}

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
                let options: Vec<&str> = s.screen_types_in(&e).iter().map(|t| s.screen_option(&e, &t.id).unwrap()).collect();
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
        assert_eq!(ngp.screen_types.iter().map(|t| t.name.get("pt")).collect::<Vec<_>>(), ["Menos rastro", "Mais rastro", "Transparência firme"]);
    }

    #[test]
    fn one_flag_hides_it_everywhere() {
        let hidden = text().replace("\"screen_types\": {\"shown\": true", "\"screen_types\": {\"shown\": false");
        assert_ne!(hidden, text());
        let cat = Catalog::parse(&hidden).unwrap();
        assert!(cat.systems.iter().all(|s| s.screen_types.is_empty() && s.emulators("armv7").iter().all(|e| s.screen_types_in(e).is_empty())));
    }
}
