//! Which HUD the game draws. A choice names one and never carries it: `default`, `draft:<id>` for one on this device,
//! `cloud:<id>` for one of an account, `share:<token>` for one by its link. The same words are in the page's address
//! (`?hud=`), which is how the editor hands one over, and in what the browser keeps.

use tf2_hud::js::trim;

/// Under which the browser keeps it. The usual HUD is kept as nothing.
pub const KEY: &str = "rmh-tf2-game-hud";
/// In the address of the game.
pub const PARAM: &str = "hud";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    Default,
    Draft(String),
    Cloud(String),
    Share(String),
}

fn is_id(text: &str) -> bool {
    matches!(text.len(), 1..=128) && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// What a link has in a folder of the editor, up to the next part.
fn after<'a>(link: &'a str, folder: &str) -> Option<&'a str> {
    link.match_indices(folder).find_map(|(at, _)| {
        let rest = &link[at + folder.len()..];
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        Some(&rest[..end]).filter(|id| is_id(id))
    })
}

/// `%41` as `A`. None for what is not a text.
fn decoded(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let mut digit = || char::from(bytes.next()?).to_digit(16);
        out.push((digit()? * 16 + digit()?) as u8);
    }
    String::from_utf8(out).ok()
}

impl Selection {
    /// None for anything that is not one. It is never guessed at.
    pub fn read(raw: &str) -> Option<Self> {
        let value = trim(raw);
        if value == "default" {
            return Some(Self::Default);
        }
        let (kind, id) = value.split_once(':').filter(|(_, id)| is_id(id))?;
        Some(match kind {
            "draft" => Self::Draft(id.to_owned()),
            "cloud" => Self::Cloud(id.to_owned()),
            "share" => Self::Share(id.to_owned()),
            _ => return None,
        })
    }

    /// From what a player pastes: a link of one that was shared, a page of the workshop, the address of a game, or a
    /// token alone.
    pub fn of_link(raw: &str) -> Option<Self> {
        let value = trim(raw);
        if let Some(own) = Self::read(value) {
            return Some(own);
        }
        if let Some(token) = after(value, "/tf2/hud-editor/s/") {
            return Some(Self::Share(token.to_owned()));
        }
        if let Some(id) = after(value, "/tf2/hud-editor/h/") {
            return Some(Self::Cloud(id.to_owned()));
        }
        let param = value.match_indices("hud=").find_map(|(at, _)| {
            let is_param = matches!(value[..at].bytes().next_back(), Some(b'?' | b'&'));
            let rest = &value[at + 4..];
            let end = rest.find(['&', '#']).unwrap_or(rest.len());
            (is_param && end > 0).then_some(&rest[..end])
        });
        match param {
            Some(param) => Self::read(&decoded(param)?),
            None => (is_id(value) && value.len() >= 16).then(|| Self::Share(value.to_owned())),
        }
    }

    pub fn write(&self) -> String {
        match self {
            Self::Default => "default".to_owned(),
            Self::Draft(id) => ["draft:", id].concat(),
            Self::Cloud(id) => ["cloud:", id].concat(),
            Self::Share(token) => ["share:", token].concat(),
        }
    }
    /// To be kept, None is to keep nothing.
    pub fn kept(&self) -> Option<String> {
        (*self != Self::Default).then(|| self.write())
    }
    /// Where the editor's "Test in game" goes.
    pub fn address(&self) -> String {
        ["/tf2/play?", PARAM, "=", &self.write().replace(':', "%3A")].concat()
    }
}
