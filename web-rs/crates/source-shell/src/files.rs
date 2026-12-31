//! The game's own words for the options and the keys (`menus/source.ts`): its dialogs' files, its list of keys and its
//! language files, from the files of TF2's HUD.

use std::borrow::Cow;
use std::collections::HashMap;

use tf2_client::Game;
use tf2_client::menus::keys::{self, Row};
use tf2_client::menus::options::{self, InFile};
use tf2_hud::cond::PC;
use tf2_hud::language::Tokens;

#[derive(Clone, Debug, Default)]
pub struct Files {
    pub texts: HashMap<String, String>,
    /// By the token in small letters, the page's language over English.
    pub tokens: Tokens,
}

impl Files {
    /// Those to ask for besides the languages.
    pub fn wanted(game: Game) -> Vec<&'static str> {
        let mut out: Vec<_> = options::OPTIONS.files.iter().map(|file| file.0).collect();
        out.push(keys::file(game));
        out
    }

    /// The label and the tooltip that the game's dialog has for a control.
    pub fn of_control(&self, of: &InFile) -> (Option<String>, Option<String>) {
        options::file_words(&|path: &str| self.texts.get(path).map(|text| Cow::Borrowed(text.as_str())), PC, of)
    }
}

/// The list of keys, by the game's file where it is there.
pub fn key_rows(files: Option<&Files>, game: Game) -> Vec<Row> {
    let lines = files.and_then(|files| files.texts.get(keys::file(game))).map(|text| keys::read(text));
    keys::rows(game, &lines.unwrap_or_default())
}

/// What the game says for a `#Token`, or words as they are; `own` where it has none.
pub fn say(files: Option<&Files>, raw: Option<&str>, own: &str) -> String {
    let said = match raw {
        None | Some("") => None,
        Some(raw) => match raw.strip_prefix('#') {
            None => Some(raw),
            Some(token) => files.and_then(|files| files.tokens.get(&token.to_lowercase())).map(String::as_str),
        },
    };
    said.unwrap_or(own).to_owned()
}
