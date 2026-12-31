//! The loadout that is built, and all that changes it.
//!
//! What a member saved is only ever replaced by what they see: an account's loadout is on the bench after it came and is
//! theirs, it is `dirty` until the site says that what is here is what it has, and its class cannot change. What is not in
//! an account is the class's draft in this browser, written with every change.

use std::rc::Rc;

use kit::{Answer, Cx, Start};
use serde::{Deserialize, Serialize};
use tf2_loadout::api::{Loadout, LoadoutBody, Visibility};
use tf2_loadout::assistant::{self, Action};
use tf2_loadout::catalog::{CatalogItem, Held, Index, TfClass};
use tf2_loadout::drafts::{DRAFTS_KEY, Drafts, LAST_CLASS_KEY};
use tf2_loadout::loadout::{
    COSMETIC_SLOTS, LoadoutEntry, LoadoutSlots, MAX_COSMETIC_SLOTS, MAX_SEED, Placement, accepts, cosmetic_key,
    cosmetic_keys,
};
use tf2_loadout::prefetch::Prefetch;
use tf2_loadout::rules::{self, Warning};
use tf2_ui::{Tone, t, typed};

use crate::assistant::Chat;
use crate::picker::Picker;
use crate::save::Form;
use crate::{Msg, Need, Shared, build, device, loadout_url, why};

/// What the browser had of this visitor as the page began.
#[derive(Default)]
pub struct Kept {
    drafts: Option<String>,
    class: Option<String>,
}

impl Kept {
    pub fn read(start: &Start) -> Self {
        Self { drafts: start.read(DRAFTS_KEY), class: start.read(LAST_CLASS_KEY) }
    }

    fn drafts(&self) -> Drafts {
        Drafts::read(device::kept(DRAFTS_KEY).or_else(|| self.drafts.clone()).as_deref())
    }
}

/// The loadout of the account that is on the bench.
#[derive(Clone, Deserialize)]
pub struct Remote {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub visibility: Visibility,
}

/// What of an item is changed. The numbers are the catalog's; none takes it away.
#[derive(Serialize, Deserialize)]
pub enum Change {
    Paint(Option<i32>),
    Style(Option<i32>),
    Effect(Option<i32>),
    /// Which way (0 to 2, and 3 is its size), and what the slider says.
    Move(u8, String),
    Centre,
    Kit(Option<i32>),
    Wear(i32),
    Seed(String),
    Shuffle,
    Festive,
    Sheen(Option<i32>),
    Streaker(Option<i32>),
}

pub struct Bench {
    pub index: Rc<Index>,
    kept: Kept,
    pub class: TfClass,
    pub slots: LoadoutSlots,
    /// It is what was asked for: until then nothing can be changed, and nothing is kept.
    pub ready: bool,
    pub remote: Option<Remote>,
    /// Counts what the reader changed, and what it was when the site last had all of it.
    edits: u32,
    saved: u32,
    /// The count when the save that is under way was sent.
    pub saving: Option<u32>,

    pub picker: Option<Picker>,
    /// The taunt slot whose taunt is performed.
    pub taunting: Option<String>,
    /// The weapon in hand: that of the last weapon slot chosen.
    pub held: Option<Held>,
    /// The clip picked from the list. It plays until a slot is chosen again.
    pub clip: Option<String>,
    extra: usize,
    /// What the loadout was before the assistant last changed it.
    pub undo: Option<LoadoutSlots>,
    /// What the last change did, for a screen reader.
    pub said: String,
    pub form: Option<Form>,
    pub chat: Chat,

    // Made of the above, and made again when that changes.
    pub warnings: Vec<Warning>,
    pub weapons: Vec<String>,

    hover: String,
    hovers: u32,
    prefetch: Prefetch,
}

impl Bench {
    pub fn new(index: Rc<Index>, kept: Kept) -> Self {
        Self {
            index,
            kept,
            class: TfClass::Scout,
            slots: LoadoutSlots::default(),
            ready: false,
            remote: None,
            edits: 0,
            saved: 0,
            saving: None,
            picker: None,
            taunting: None,
            held: None,
            clip: None,
            extra: 0,
            undo: None,
            said: String::new(),
            form: None,
            chat: Chat::default(),
            warnings: Vec::new(),
            weapons: Vec::new(),
            hover: String::new(),
            hovers: 0,
            prefetch: Prefetch::default(),
        }
    }

    /// Begins with the draft of `class`, or of the class this visitor looked at last.
    pub fn begin(&mut self, class: Option<TfClass>, cx: &mut Cx<Msg>) {
        let last = || self.kept.class.as_deref().and_then(TfClass::named);
        let class = class.or_else(last).unwrap_or(TfClass::Scout);
        self.ready = true;
        self.go_to(class, cx);
    }

    /// The saved loadout the address names has come. False when there is none to open: the bench then has a draft.
    pub fn open(&mut self, answer: Answer, cx: &mut Cx<Msg>) -> bool {
        let Some(found) = answer.found::<Loadout>() else {
            cx.command("address", &"/tf2/loadout");
            self.begin(None, cx);
            return false;
        };
        if !found.is_owner {
            // Somebody else's is looked at and copied, not edited. The page before this one is what is behind that one.
            let page = ["/tf2/loadout/l/", &tf2_ui::encode(&found.slug)].concat();
            cx.command("address", &page);
            cx.go(&page);
            return true;
        }
        self.class = found.tf_class;
        self.slots = rules::supported(&self.index, &found.slots).unwrap_or(found.slots);
        self.remote = Some(Remote {
            id: found.id,
            slug: found.slug,
            title: found.title,
            description: found.description,
            visibility: found.visibility,
        });
        self.ready = true;
        self.look();
        true
    }

    /// The class as it was left here. One that was never changed has its stock weapons, one that was emptied nothing.
    fn go_to(&mut self, class: TfClass, cx: &mut Cx<Msg>) {
        self.class = class;
        self.slots = match self.kept.drafts().get(class) {
            Some(draft) => rules::supported(&self.index, &draft).unwrap_or(draft),
            None => rules::stock(&self.index, class),
        };
        (self.taunting, self.held, self.clip, self.picker) = (None, None, None, None);
        // Another class's items are not to be put back on this one.
        self.undo = None;
        self.extra = 0;
        self.look();
        self.keep(cx);
    }

    fn look(&mut self) {
        self.warnings = rules::warnings(&self.index, self.class, &self.slots);
        self.weapons = self.index.weapon_slots(self.class).into_iter().map(|slot| slot.word().to_owned()).collect();
    }

    /// Writes the draft of what no account has.
    fn keep(&mut self, cx: &mut Cx<Msg>) {
        if !self.ready || self.remote.is_some() {
            return;
        }
        let mut drafts = self.kept.drafts();
        drafts.set(self.class, &self.slots);
        let text = drafts.text();
        cx.store(DRAFTS_KEY, &text);
        self.kept.drafts = Some(text);
    }

    fn edit(&mut self, slots: LoadoutSlots, cx: &mut Cx<Msg>) {
        if !self.ready {
            return;
        }
        self.slots = slots;
        self.edits += 1;
        self.look();
        self.keep(cx);
    }

    /// The account does not have all that is here.
    pub fn dirty(&self) -> bool {
        self.edits != self.saved
    }

    pub fn address(&self) -> String {
        match &self.remote {
            Some(remote) => ["/tf2/loadout?id=", &tf2_ui::encode(&remote.id)].concat(),
            None => ["/tf2/loadout?class=", self.class.word()].concat(),
        }
    }

    pub fn cosmetics(&self) -> Vec<String> {
        cosmetic_keys(&self.slots, COSMETIC_SLOTS + self.extra)
    }

    /// The slot whose items are shown.
    pub fn selected(&self) -> Option<&str> {
        self.picker.as_ref().map(|picker| picker.key.as_str())
    }

    /// What is in that slot, and the item it is.
    pub fn current(&self) -> Option<(&LoadoutEntry, Option<&CatalogItem>)> {
        let entry = self.slots.get(self.selected()?)?;
        Some((entry, self.index.item(entry.item)))
    }

    /// The player does what the slot is for: holds its weapon, or performs its taunt.
    fn show(&mut self, key: &str) {
        self.clip = None;
        if key.starts_with("taunt") {
            self.taunting = Some(key.to_owned());
        } else if let Some(held) = Held::named(key) {
            (self.held, self.taunting) = (Some(held), None);
        }
    }

    fn select(&mut self, key: String, shared: &Shared, cx: &mut Cx<Msg>) {
        if self.selected() != Some(&key) {
            self.picker = Some(Picker::new(&self.index, self.class, key));
            // On a phone that would raise the keyboard over the sheet before anything is seen.
            if shared.wide {
                cx.focus("[data-picker] input[type=search]");
            }
        }
    }

    fn equip(&mut self, id: i32, cx: &mut Cx<Msg>) {
        let index = self.index.clone();
        let (Some(key), Some(item)) = (self.selected().map(str::to_owned), index.item(id)) else { return };
        if !item.slot_for(self.class).is_some_and(|slot| accepts(&key, slot)) {
            return;
        }
        self.show(&key);
        // The player may pass the game's limits: a warning says so.
        let (slots, _) = rules::equip(&index, &self.slots, &key, item, true);
        self.edit(slots, cx);
        let slot = build::slot_name(&key);
        self.said =
            t().with("announce-equipped", "{{item}} equipped in {{slot}}.", &[("item", &item.name), ("slot", &slot)]).into();
    }

    fn change(&mut self, change: Change, cx: &mut Cx<Msg>) {
        let index = self.index.clone();
        let Some((key, mut entry)) = self.selected().and_then(|key| Some((key.to_owned(), *self.slots.get(key)?))) else {
            return;
        };
        match change {
            Change::Paint(id) => entry.paint = id,
            Change::Style(key) => entry.style = key,
            Change::Effect(id) => {
                entry.effect = id;
                entry.fx = entry.fx.filter(|_| id.is_some());
            }
            Change::Move(way, text) => {
                let mut place = Placement::of(entry.fx.as_ref());
                let (part, least, most) = match way {
                    0 => (&mut place.x, -1.0, 1.0),
                    1 => (&mut place.y, -1.0, 1.0),
                    2 => (&mut place.z, -1.0, 1.0),
                    _ => (&mut place.s, 0.25, 3.0),
                };
                let Some(value) = typed(&text, least, most) else { return };
                *part = value;
                entry.fx = place.compact();
            }
            Change::Centre => entry.fx = None,
            Change::Kit(None) => (entry.kit, entry.wear, entry.seed) = (None, None, None),
            Change::Kit(id) => (entry.kit, entry.wear) = (id, entry.wear.or(Some(1))),
            Change::Wear(wear) => entry.wear = Some(wear),
            Change::Seed(text) => {
                let Some(seed) = typed(&text, 0.0, f64::from(MAX_SEED)) else { return };
                entry.seed = Some(kit::js::round(seed));
            }
            Change::Shuffle => entry.seed = Some(kit::js::floor(cx.random() * f64::from(MAX_SEED))),
            Change::Festive => entry.festive = (entry.festive != Some(true)).then_some(true),
            Change::Sheen(id) => {
                entry.sheen = id;
                entry.streaker = entry.streaker.filter(|_| id.is_some());
            }
            Change::Streaker(id) => entry.streaker = id,
        }
        // Nothing an item does not take gets into a loadout.
        let mut slots = self.slots.clone();
        slots.set(key, entry);
        let slots = rules::supported(&index, &slots).unwrap_or(slots);
        self.edit(slots, cx);
    }

    fn stock(&mut self, cx: &mut Cx<Msg>) {
        self.edit(rules::stock(&self.index, self.class), cx);
        (self.extra, self.picker) = (0, None);
        self.said = t().s("announce-stock", "Back to the stock loadout.").into();
    }

    /// Puts on what the assistant suggested for this class.
    pub fn apply(&mut self, actions: &[Action], shared: &mut Shared, cx: &mut Cx<Msg>) {
        let index = self.index.clone();
        let names: Vec<_> = actions.iter().filter_map(|action| Some(index.item(action.item)?.name.as_str())).collect();
        if names.is_empty() || !self.ready {
            return;
        }
        self.undo = Some(self.slots.clone());
        self.edit(assistant::apply(&index, &self.slots, actions), cx);
        self.extra = self.extra.max(cosmetic_keys(&self.slots, COSMETIC_SLOTS).len() - COSMETIC_SLOTS);
        let said = t().with("ai-equipped-toast", "Equipped {{names}}.", &[("names", &names.join(", "))]);
        self.said = said.clone().into();
        shared.say(cx, Tone::Success, said);
    }

    // Saving.

    fn save(&mut self, shared: &mut Shared, cx: &mut Cx<Msg>) {
        let Some(form) = self.form.as_ref().filter(|form| !form.title.trim().is_empty()) else { return };
        if self.saving.is_some() || !self.ready {
            return;
        }
        if !shared.member {
            (self.form, shared.need) = (None, Some(Need::Save));
            return;
        }
        let body = LoadoutBody {
            title: form.title.trim().to_owned(),
            description: form.about.clone(),
            tf_class: self.class,
            slots: self.slots.clone(),
            visibility: form.seen,
        };
        self.saving = Some(self.edits);
        let (method, path) = match &self.remote {
            Some(remote) => ("PUT", loadout_url(&remote.id, "")),
            None => ("POST", crate::LOADOUTS.to_owned()),
        };
        cx.send(method, &path, Some(&body), Msg::Saved);
    }

    fn has_saved(&mut self, answer: Answer, shared: &mut Shared, cx: &mut Cx<Msg>) {
        let Some(sent) = self.saving.take() else { return };
        if answer.status == 401 {
            (self.form, shared.need) = (None, Some(Need::Save));
            return;
        }
        let said = why(&answer);
        let Some(remote) = answer.found::<Remote>() else {
            let said = said.unwrap_or_else(|| t().s("loadout-save-failed", "Could not save the loadout.").into());
            return shared.say(cx, Tone::Error, said);
        };
        // What was changed since it was sent is not in it.
        self.saved = sent;
        let new = self.remote.is_none();
        self.remote = Some(remote);
        self.form = None;
        if new {
            cx.command("address", &[&self.address(), "&class=", self.class.word()].concat());
        }
        shared.say(cx, Tone::Success, t().s("loadout-saved", "Loadout saved."));
    }

    /// Lets go of the saved loadout: what is here goes on as the class's draft.
    fn begin_anew(&mut self, cx: &mut Cx<Msg>) {
        if self.saving.is_some() {
            return;
        }
        self.remote = None;
        self.keep(cx);
        self.go_to(self.class, cx);
        cx.command("address", &self.address());
    }

    // Files the player is likely to want next.

    fn hover(&mut self, id: String, shared: &Shared, cx: &mut Cx<Msg>) {
        self.hover = id;
        self.hovers += 1;
        if !self.hover.is_empty() && shared.draws == Some(true) {
            cx.later(200.0, Msg::Dwelt(self.hovers));
        }
    }

    /// The pointer has stayed on an item: its model, or the taunt's clip, is fetched before it is put on.
    fn dwelt(&mut self, turn: u32, shared: &Shared, cx: &mut Cx<Msg>) {
        let item = self.hover.parse().ok().filter(|_| turn == self.hovers).and_then(|id| self.index.item(id));
        let url = item.and_then(|item| crate::player::file_of(item, self.class, shared));
        self.prefetch.ask(url);
        self.fetch(cx);
    }

    fn fetch(&mut self, cx: &mut Cx<Msg>) {
        while let Some(url) = self.prefetch.next() {
            cx.command("fetch", &url);
        }
    }

    pub fn fetched(&mut self, url: &str, came: bool, cx: &mut Cx<Msg>) {
        self.prefetch.done(url, came);
        self.fetch(cx);
    }

    pub fn update(&mut self, msg: Msg, shared: &mut Shared, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Class(class) => {
                shared.menu = None;
                // A saved loadout is of one class, and so is one that is being saved.
                if self.ready && self.remote.is_none() && self.saving.is_none() && class != self.class {
                    cx.store(LAST_CLASS_KEY, class.word());
                    self.go_to(class, cx);
                }
            }
            Msg::Slot(key) if self.ready => {
                self.show(&key);
                self.select(key, shared, cx);
            }
            Msg::AddSlot if self.ready => {
                let have = self.cosmetics().len();
                if have < MAX_COSMETIC_SLOTS {
                    self.extra = have - COSMETIC_SLOTS + 1;
                    self.select(cosmetic_key(have + 1), shared, cx);
                }
            }
            Msg::Shut => (self.picker, shared.menu) = (None, None),
            Msg::Equip(id) => self.equip(id, cx),
            Msg::LookEquip => {
                if let Some(id) = self.picker.as_mut().and_then(|picker| picker.looking.take()) {
                    self.equip(id, cx);
                }
            }
            Msg::Empty => {
                let Some(key) = self.selected().map(str::to_owned) else { return };
                let mut slots = self.slots.clone();
                slots.remove(key.as_str());
                self.edit(slots, cx);
                self.said = t().with("announce-emptied", "{{slot}} emptied.", &[("slot", &build::slot_name(&key))]).into();
            }
            Msg::Change(change) => {
                shared.menu = None;
                self.change(change, cx);
            }
            Msg::Stock if self.ready => self.stock(cx),
            Msg::Clear => {
                self.edit(LoadoutSlots::default(), cx);
                self.picker = None;
            }
            Msg::New => self.begin_anew(cx),
            Msg::Share => {
                if let Some(remote) = self.remote.as_ref().filter(|remote| remote.visibility != Visibility::Private) {
                    cx.command("share", &["/tf2/loadout/l/", &tf2_ui::encode(&remote.slug)].concat());
                }
            }
            Msg::Clip(at) => {
                shared.menu = None;
                self.clip = at.and_then(|at| shared.clips.of(self.class).get(at).map(|clip| (*clip).to_owned()));
            }
            Msg::Hover(id) => self.hover(id, shared, cx),
            Msg::Dwelt(turn) => self.dwelt(turn, shared, cx),

            Msg::Save if !shared.member => shared.need = Some(Need::Save),
            Msg::Save => self.form = Some(Form::new(self.remote.as_ref(), self.class)),
            Msg::Saves => self.save(shared, cx),
            Msg::Saved(answer) => self.has_saved(answer, shared, cx),

            Msg::Undo => {
                if let Some(before) = self.undo.take() {
                    self.edit(before, cx);
                    self.said = t().s("ai-undone", "Undone.").into();
                }
            }
            Msg::Apply(id, one) => {
                let actions = self.chat.take(id, one, self.class);
                self.apply(&actions, shared, cx);
            }
            Msg::Assistant(_) | Msg::Typed(_) | Msg::Send | Msg::Say(_) | Msg::Answered(_) => {
                self.chat.update(msg, &self.index, self.class, &self.slots, shared, cx);
            }
            Msg::Query(_) | Msg::Kind(_) | Msg::More | Msg::Look(_) | Msg::LookAway | Msg::Customize(_) => {
                shared.menu = None;
                if let Some(picker) = &mut self.picker {
                    picker.update(msg, &self.index, self.class);
                }
            }
            Msg::Title(_) | Msg::About(_) | Msg::Seen(_) | Msg::SaveShut => {
                shared.menu = None;
                self.form = self.form.take().and_then(|form| form.with(msg));
            }
            _ => {}
        }
    }
}
