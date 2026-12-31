//! What the browser keeps of a visitor's loadouts, in `localStorage`, so that each class is as it was left with no
//! account. The TypeScript reads and writes the same texts (`local-drafts.ts`). A text that is not what it should be
//! reads as nothing, one slot of it that is not as that slot empty, and what is there of the other classes is written
//! back as it was.

use kit::json::{self, Raw};

use crate::catalog::TfClass;
use crate::loadout::LoadoutSlots;
use crate::named::Named;

/// The class last looked at: its name, as it is.
pub const LAST_CLASS_KEY: &str = "rmh-tf2-loadout-class";
/// [`Drafts`] as JSON.
pub const DRAFTS_KEY: &str = "rmh-tf2-loadout-drafts";
/// [`Presets`] as JSON.
pub const PRESETS_KEY: &str = "rmh-tf2-loadout-presets";
/// Presets A to D.
pub const PRESETS: usize = 4;

fn slots(raw: &Raw) -> LoadoutSlots {
    let all: Named<Raw> = json::read(&raw.0).unwrap_or_default();
    all.0.into_iter().filter_map(|(key, entry)| Some((key, json::read(&entry.0)?))).collect()
}

/// JSON of an object whose values are JSON already.
fn object<'a>(entries: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let mut out = String::from("{");
    for (name, value) in entries {
        let comma = if out.len() > 1 { "," } else { "" };
        out.extend([comma, &json::write(name).unwrap_or_default(), ":", value]);
    }
    out.push('}');
    out
}

fn text(all: &Named<Raw>) -> String {
    object(all.iter().map(|(name, raw)| (name.as_str(), raw.0.as_str())))
}

fn written(slots: &LoadoutSlots) -> Raw {
    Raw(json::write(slots).unwrap_or_else(|| "{}".to_owned()))
}

/// Each class's loadout as it was left.
#[derive(Clone, Debug, Default)]
pub struct Drafts(Named<Raw>);

impl Drafts {
    pub fn read(kept: Option<&str>) -> Self {
        Self(kept.and_then(json::read).unwrap_or_default())
    }

    /// None for a class that was never changed here, which starts from its stock weapons. One the player emptied is
    /// empty, and stays it.
    pub fn get(&self, class: TfClass) -> Option<LoadoutSlots> {
        self.0.get(class.word()).map(slots)
    }

    pub fn set(&mut self, class: TfClass, slots: &LoadoutSlots) {
        self.0.set(class.word(), written(slots));
    }

    pub fn text(&self) -> String {
        text(&self.0)
    }
}

#[derive(Default, serde::Deserialize)]
struct Kept {
    on: usize,
    kept: Named<Raw>,
}

/// The game's loadout presets. The one in use is the class's draft, and the others are here.
#[derive(Clone, Debug, Default)]
pub struct Presets(Named<Raw>);

impl Presets {
    pub fn read(kept: Option<&str>) -> Self {
        Self(kept.and_then(json::read).unwrap_or_default())
    }

    fn of(&self, class: TfClass) -> Kept {
        self.0.get(class.word()).and_then(|raw| json::read(&raw.0)).unwrap_or_default()
    }

    /// The one in use, from 0.
    pub fn on(&self, class: TfClass) -> usize {
        self.of(class).on
    }

    /// Puts the class on preset `to` and keeps `now` as the one it leaves. Gives what `to` holds: None when it was
    /// never used, and `now` when it is the one in use, with nothing to write.
    pub fn switch(&mut self, class: TfClass, to: usize, now: &LoadoutSlots) -> Option<LoadoutSlots> {
        let Kept { on, mut kept } = self.of(class);
        if to == on {
            return Some(now.clone());
        }
        let next = kept.get(to.to_string().as_str()).map(slots);
        kept.set(on.to_string(), written(now));
        let (on, kept) = (to.to_string(), text(&kept));
        self.0.set(class.word(), Raw(object([("on", on.as_str()), ("kept", kept.as_str())].into_iter())));
        next
    }

    pub fn text(&self) -> String {
        text(&self.0)
    }
}
