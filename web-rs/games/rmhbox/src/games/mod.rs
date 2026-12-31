//! The minigames' screens.

use kit::json::Raw;
use maud::{Html, html};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen};

pub mod category_crash;
pub mod emoji_cinema;
pub mod fact_or_friction;
pub mod human_keyboard;
pub mod identity_crisis;
pub mod minimalist_masterpiece;
pub mod ranking_file;
#[cfg(test)]
mod replayed;
pub mod rhyme_time;
pub mod sequence_sam;
pub mod undercover_agent;
pub mod undercover_editor;
pub mod wiki_race;
pub mod wit_war;

macro_rules! games {
    ($($module:ident $name:ident $id:literal,)*) => {
        #[derive(Clone, Serialize, Deserialize)]
        pub enum GameMsg {
            $($name($module::Msg),)*
        }

        $(impl From<$module::Msg> for GameMsg {
            fn from(msg: $module::Msg) -> Self {
                GameMsg::$name(msg)
            }
        })*

        /// The screen of the game that is being played.
        pub enum Active {
            $($name(Box<$module::State>),)*
        }

        impl Active {
            pub fn new(id: &str) -> Option<Self> {
                match id {
                    $($id => Some(Active::$name(Box::default())),)*
                    _ => None,
                }
            }
            pub fn id(&self) -> &'static str {
                match self {
                    $(Active::$name(_) => $id,)*
                }
            }
            pub fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
                match self {
                    $(Active::$name(state) => state.hear(heard, seen, out),)*
                }
            }
            pub fn update(&mut self, msg: GameMsg, seen: &Seen, out: &mut Out) {
                match (self, msg) {
                    $((Active::$name(state), GameMsg::$name(msg)) => state.update(msg, seen, out),)*
                    // A message of a game that is over.
                    #[allow(unreachable_patterns)]
                    _ => {}
                }
            }
            pub fn view(&self, seen: &Seen) -> Html {
                match self {
                    $(Active::$name(state) => state.view(seen),)*
                }
            }
            pub fn key(&self, key: &kit::Key) -> Option<GameMsg> {
                match self {
                    $(Active::$name(state) => state.key(key).map(Into::into),)*
                }
            }
            pub fn moving(&self) -> bool {
                match self {
                    $(Active::$name(state) => state.moving(),)*
                }
            }
            pub fn frame(&mut self, out: &mut Out) {
                match self {
                    $(Active::$name(state) => state.frame(out),)*
                }
            }
            #[cfg(target_arch = "wasm32")]
            pub fn draw(&mut self, on: &kit::browser::Canvas) {
                match self {
                    $(Active::$name(state) => state.draw(on),)*
                }
            }
        }

        /// A past round of the game `id`.
        pub fn history(id: &str, data: &Raw, seen: &Seen) -> Html {
            match id {
                $($id => $module::State::history(data, seen),)*
                _ => html! {},
            }
        }
    };
}

games! {
    rhyme_time RhymeTime "rhyme-time",
    undercover_agent UndercoverAgent "undercover-agent",
    category_crash CategoryCrash "category-crash",
    wiki_race WikiRace "wiki-race",
    minimalist_masterpiece MinimalistMasterpiece "minimalist-masterpiece",
    emoji_cinema EmojiCinema "emoji-cinema",
    wit_war WitWar "wit-war",
    fact_or_friction FactOrFriction "fact-or-friction",
    undercover_editor UndercoverEditor "undercover-editor",
    ranking_file RankingFile "ranking-file",
    sequence_sam SequenceSam "sequence-sam",
    identity_crisis IdentityCrisis "identity-crisis",
    human_keyboard HumanKeyboard "human-keyboard",
}
