//! `/half-life-2`: the demo of Half-Life 2, Point Insertion, as far as its licence has maps (the React version is
//! `components/sp-game/Hl2PlayPage.tsx`).

use source_play::{Client, Settings};
use source_shell::sp::{Page, Sp};
use source_shell::t;
use source_sp::constants::SpGame;
use source_sp::save::SpSave;

pub struct HalfLife2;

impl Sp for HalfLife2 {
    const ID: &'static str = "half-life-2";
    const NAME: &'static str = "Half-Life 2";
    const GAME: SpGame = SpGame::Hl2;

    fn title() -> &'static str {
        t().s("play_hl2_title", "Half-Life 2")
    }
    fn subtitle() -> &'static str {
        t().s("play_hl2_point_insertion", "Point Insertion. Walk off the train into City 17.")
    }
    fn chapter(at: usize) -> Option<&'static str> {
        let t = t();
        match at {
            0 => Some(t.s("play_hl2_ch1", "Point Insertion: Arrival")),
            1 => Some(t.s("play_hl2_ch2", "Point Insertion: City 17 Plaza")),
            _ => None,
        }
    }
    fn client(map: &str, save: Option<SpSave>, settings: &Settings) -> Box<dyn Client> {
        source_shell::sp::client(Self::GAME, map, save, settings)
    }
}

pub type Game = Page<HalfLife2>;

kit::page!(Game);
