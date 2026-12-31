//! `lib/neon-driftway/cloud.ts` over `lib/game-saves/cloud-save.ts`: which tracks are open, here and on the account.
//!
//! The save is a sorted list, and its one counter is its length: of two saves one is always at least as far as the
//! other, so there is never a conflict to ask about. The longer wins; of two as long, the later written.

use serde::Serialize;

pub const KEY: &str = "neon-driftway.unlocks";
pub const META_KEY: &str = "neon-driftway.unlocks::meta";
pub const PATH: &str = "/api/game-saves/neon-driftway";

/// The open tracks, sorted. The first is always open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Unlocks(pub Vec<u8>);

impl Default for Unlocks {
    fn default() -> Self {
        Self(vec![1])
    }
}

impl Unlocks {
    /// `normalise`: of any JSON at all, the tracks it names.
    pub fn parse(text: &str) -> Self {
        let mut all = Self::default();
        let Some(list) = kit::json::read::<Vec<kit::json::Loose>>(text) else { return all };
        for level in [2, 3] {
            if list.iter().any(|value| value.number == Some(f64::from(level))) {
                all.0.push(level);
            }
        }
        all
    }

    pub fn has(&self, level: u8) -> bool {
        self.0.contains(&level)
    }

    /// Opens a track. False when it was open.
    pub fn open(&mut self, level: u8) -> bool {
        if self.has(level) || !(1..=3).contains(&level) {
            return false;
        }
        self.0.push(level);
        self.0.sort_unstable();
        true
    }
}

/// What is written beside the save: whose it is, and when.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Meta {
    pub owner: Option<String>,
    pub at: f64,
}

#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct StoredMeta {
    owner: Option<kit::json::Raw>,
    at: Option<kit::json::Raw>,
}

impl Meta {
    pub fn read(text: Option<&str>) -> Option<Self> {
        let stored: StoredMeta = kit::json::read(text?)?;
        Some(Self {
            owner: stored.owner.and_then(|raw| kit::json::read(&raw.0)),
            at: stored.at.and_then(|raw| kit::json::read::<kit::json::Loose>(&raw.0)?.number).unwrap_or(0.0),
        })
    }
}

/// `readLocal`: the device's copy, if it is ours. A copy somebody else wrote while signed in is not.
pub fn local(save: Option<&str>, meta: Option<&Meta>, identity: Option<&str>) -> Option<Unlocks> {
    if let (Some(owner), Some(identity)) = (meta.and_then(|m| m.owner.as_deref()), identity)
        && !owner.is_empty()
        && owner != identity
    {
        return None;
    }
    let text = save?;
    // Text that is no JSON at all reads as no save.
    kit::json::read::<kit::json::Raw>(text)?;
    Some(Unlocks::parse(text))
}

/// `chooseSave`: what to play, and whether the account is behind it.
pub fn choose(local: Option<Unlocks>, cloud: Option<Unlocks>) -> (Option<Unlocks>, bool) {
    match (local, cloud) {
        (None, cloud) => (cloud, false),
        (Some(local), None) => (Some(local), true),
        (Some(local), Some(cloud)) => {
            if local.0.len() > cloud.0.len() {
                (Some(local), true)
            } else if cloud.0.len() > local.0.len() {
                (Some(cloud), false)
            } else {
                // As long: the device's (its time is its own, the account's is that same stamp).
                (Some(local), true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_is_read_as_the_typescript_reads_it() {
        assert_eq!(Unlocks::parse("[3,\"2\",7,null]").0, [1, 3]);
        assert_eq!(Unlocks::parse("{\"a\":1}").0, [1]);
        let meta = Meta::read(Some(r#"{"owner":"a","at":5}"#));
        assert!(local(Some("[2]"), meta.as_ref(), Some("b")).is_none());
        assert_eq!(local(Some("[2]"), meta.as_ref(), None).map(|u| u.0), Some(vec![1, 2]));
        assert!(local(Some("nonsense"), None, None).is_none());
    }
}
