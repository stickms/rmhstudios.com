//! `/portal`: Portal's test chambers 00 to 10 (the React version is `components/sp-game/PortalPlayPage.tsx`).

use source_play::{Client, Settings};
use source_shell::sp::{Page, Sp};
use source_shell::t;
use source_sp::constants::SpGame;
use source_sp::save::SpSave;

pub struct Portal;

impl Sp for Portal {
    const ID: &'static str = "portal";
    const NAME: &'static str = "Portal";
    const GAME: SpGame = SpGame::Portal;

    fn title() -> &'static str {
        t().s("play_portal_title", "Portal")
    }
    fn subtitle() -> &'static str {
        t().s("play_portal_chambers", "Test chambers 00 to 10 of the Aperture Science Enrichment Center.")
    }
    fn chapter(at: usize) -> Option<&'static str> {
        let t = t();
        Some(match at {
            0 => t.s("play_portal_ch00", "Test Chambers 00–01"),
            1 => t.s("play_portal_ch01", "Test Chambers 02–03"),
            2 => t.s("play_portal_ch02", "Test Chambers 04–05"),
            3 => t.s("play_portal_ch03", "Test Chambers 06–07"),
            4 => t.s("play_portal_ch04", "Test Chamber 08"),
            5 => t.s("play_portal_ch05", "Test Chamber 09"),
            6 => t.s("play_portal_ch06", "Test Chamber 10"),
            _ => return None,
        })
    }
    fn client(map: &str, save: Option<SpSave>, settings: &Settings) -> Box<dyn Client> {
        source_shell::sp::client(Self::GAME, map, save, settings)
    }
}

pub type Game = Page<Portal>;

kit::page!(Game);
