//! What the game published for its menu: an index, then the texts and the words it names, English under the page's
//! language.

use std::collections::HashMap;

use kit::Cx;
use serde::Deserialize;
use tf2_client::Game;
pub use tf2_client::menus::source::Channel;
use tf2_client::menus::source::{Index, style};
use tf2_hud::language::{ENGLISH, for_site};

use super::Msg;

#[derive(Deserialize)]
pub struct Words {
    #[serde(default)]
    tokens: HashMap<String, String>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tongue {
    English,
    Own,
}

/// Where a game's files are.
pub fn api(game: Game) -> &'static str {
    if game == Game::Portal { "/api/portal-game/assets/" } else { "/api/hl2-game/assets/" }
}
/// The address of one of the menu's.
pub fn address(game: Game, file: &str) -> String {
    [api(game), "menu/", file].concat()
}

pub fn ask(game: Game, cx: &mut Cx<Msg>) {
    cx.get(&address(game, "index.json"), |answer| {
        let index = answer.found::<Index>();
        Msg::Channel(index.map(|index| Box::new(Channel { index, ..Channel::default() })))
    });
}

/// The menu's files as they come. The menu is there when all have.
#[derive(Default)]
pub struct Loading {
    channel: Option<Box<Channel>>,
    own: HashMap<String, String>,
    left: u32,
    told: bool,
}

impl Loading {
    pub fn found(&mut self, channel: Option<Box<Channel>>, game: Game, cx: &mut Cx<Msg>) {
        let Some(channel) = channel else { return };
        let index = &channel.index;
        if let Some(file) = &index.files {
            self.left += 1;
            cx.get(&address(game, file), |answer| Msg::Texts(answer.found()));
        }
        let own = for_site(kit::words::language(), |_| true);
        for (tongue, language) in [(Tongue::English, ENGLISH), (Tongue::Own, own)] {
            if tongue == Tongue::Own && language == ENGLISH {
                continue;
            }
            if let Some(file) = index.lang.get(language) {
                self.left += 1;
                cx.get(&address(game, file), move |answer| Msg::Words(tongue, answer.found()));
            }
        }
        self.channel = Some(channel);
    }

    pub fn texts(&mut self, texts: Option<HashMap<String, String>>) {
        self.left = self.left.saturating_sub(1);
        if let Some(channel) = &mut self.channel {
            channel.files = texts.unwrap_or_default();
        }
    }

    pub fn words(&mut self, tongue: Tongue, words: Option<Words>) {
        self.left = self.left.saturating_sub(1);
        let tokens = words.map(|words| words.tokens).unwrap_or_default();
        let Some(channel) = &mut self.channel else { return };
        if tongue == Tongue::Own {
            self.own = tokens;
        } else {
            channel.tokens.extend(tokens);
        }
        // Whichever came first, the page's language is on top.
        channel.tokens.extend(self.own.clone());
    }

    pub fn get(&self) -> Option<&Channel> {
        self.channel.as_deref().filter(|_| self.left == 0)
    }
    /// Once, when all of it is there.
    pub fn ready(&mut self) -> bool {
        let now = !self.told && self.get().is_some();
        self.told |= now;
        now
    }
}

/// The classes and properties of the dialogs over the game (`menus/use-game-skin.ts`). None is Source's own look.
pub fn skin(channel: Option<&Channel>) -> (String, String) {
    let none = Channel::default();
    ("gui-skin gui-skin-dialog".to_owned(), vars(channel.unwrap_or(&none)))
}

/// The game's colours as properties of CSS.
pub fn vars(channel: &Channel) -> String {
    style(channel).vars.iter().flat_map(|(name, value)| [name, ":", value, ";"]).collect()
}
