//! The TF2 loadout previewer: the builder (`/tf2/loadout`) and the page of a loadout that was shared
//! (`/tf2/loadout/l/<name>`). The React version is `components/tf2-hud/loadout/`; both keep a class's draft in one place
//! in the browser, and either opens what the other wrote.
//!
//! [`bench`] is the loadout that is built and all that changes it, without a word of markup. [`Shared`] is what both
//! pages stand on: the catalog, the lists of models and clips, the menu that is open.

mod assistant;
mod bench;
mod build;
mod customize;
mod device;
mod find;
mod picker;
mod player;
mod save;
mod seen;
mod stage;

use std::rc::Rc;

use kit::{Answer, Cx, Game, Html, Live, Start, act, html};
use serde::{Deserialize, Serialize};
use tf2_loadout::api::Visibility;
use tf2_loadout::catalog::{CATALOG_URL, Catalog, Index, TfClass};
use tf2_loadout::models::{AnimIndex, MODELS_URL, ModelIds, Team, anims_url};
use tf2_ui::page::said;
use tf2_ui::{Toasts, Tone, report, t};

pub use bench::Change;
use bench::{Bench, Kept};
use find::Finder;
use seen::Seen;
use stage::Stages;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A menu, by its id, opens or closes.
    Menu(String),
    Close,
    /// Typed in the menu that is open, and the end of its list comes near.
    Find(String),
    FindMore,

    Class(TfClass),
    Slot(String),
    AddSlot,
    /// Puts the picker away.
    Shut,
    Equip(i32),
    Empty,
    Stock,
    Clear,
    Change(Change),
    New,
    Share,

    Query(String),
    Kind(String),
    More,
    /// An item to look at before it is put on.
    Look(i32),
    LookAway,
    LookEquip,
    Customize(bool),
    /// The pointer is on this item, or on none.
    Hover(String),
    /// By its place in the class's list. None is what the loadout does by itself.
    Clip(Option<usize>),
    Team(Team),
    /// The view of this place goes back to where it began.
    Turned(String),

    Save,
    SaveShut,
    Title(String),
    About(String),
    Seen(Visibility),
    Saves,

    Assistant(bool),
    Typed(String),
    Send,
    Say(String),
    /// Of a message, one suggestion, or all.
    Apply(u32, Option<usize>),
    Undo,

    Like,
    Copy,
    Reporting(bool),
    Report(report::Msg),
    Unsigned,
    Again,
    ToastGone(u32),
    #[serde(skip)]
    Catalog(Option<Box<Catalog>>),
    #[serde(skip)]
    Models(Option<ModelIds>),
    #[serde(skip)]
    Clips(Option<Box<AnimIndex>>),
    #[serde(skip)]
    Opened(Answer),
    #[serde(skip)]
    Saved(Answer),
    #[serde(skip)]
    Answered(Answer),
    #[serde(skip)]
    Liked(Answer),
    #[serde(skip)]
    Copied(Answer),
    #[serde(skip)]
    Dwelt(u32),
    #[serde(skip)]
    Heard(Live),
}

/// What an account is needed for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Need {
    Save,
    Ask,
    Like,
    Copy,
}

pub struct Shared {
    /// None until it is here.
    index: Option<Rc<Index>>,
    /// The catalog did not come.
    lost: bool,
    models: Option<ModelIds>,
    clips: AnimIndex,
    team: Team,
    menu: Option<String>,
    finder: Finder,
    /// There is room for the picker beside the slots.
    wide: bool,
    /// Whether this browser draws models. None until it has said.
    draws: Option<bool>,
    stages: Stages,
    member: bool,
    need: Option<Need>,
    toasts: Toasts,
}

impl Shared {
    fn is_open(&self, id: &str) -> bool {
        self.menu.as_deref() == Some(id)
    }

    /// A note at the top of the page.
    fn say(&mut self, cx: &mut Cx<Msg>, tone: Tone, text: impl Into<String>) {
        self.toasts.say(cx, tone, text, Msg::ToastGone);
    }
}

enum Page {
    Builder {
        /// The saved loadout the address names.
        id: Option<String>,
        /// The class the address names.
        class: Option<TfClass>,
        /// It came before the catalog.
        early: Option<Answer>,
        kept: Kept,
        bench: Option<Box<Bench>>,
    },
    Seen(Box<Seen>),
}

pub struct Previewer {
    shared: Shared,
    page: Page,
}

kit::page!(Previewer);

const LOADOUTS: &str = "/api/tf2-loadout/loadouts";

fn loadout_url(id: &str, end: &str) -> String {
    [LOADOUTS, "/", &tf2_ui::encode(id), end].concat()
}

/// What the site says went wrong, for a person to read.
fn why(answer: &Answer) -> Option<String> {
    #[derive(Deserialize)]
    struct Why {
        error: String,
    }
    kit::json::read::<Why>(&answer.text).map(|why| why.error).filter(|error| !error.is_empty())
}

/// The class's name in the page's language.
fn class_name(class: TfClass) -> &'static str {
    let t = t();
    match class {
        TfClass::Scout => t.s("class-scout", "Scout"),
        TfClass::Soldier => t.s("class-soldier", "Soldier"),
        TfClass::Pyro => t.s("class-pyro", "Pyro"),
        TfClass::Demoman => t.s("class-demoman", "Demoman"),
        TfClass::Heavy => t.s("class-heavy", "Heavy"),
        TfClass::Engineer => t.s("class-engineer", "Engineer"),
        TfClass::Medic => t.s("class-medic", "Medic"),
        TfClass::Sniper => t.s("class-sniper", "Sniper"),
        TfClass::Spy => t.s("class-spy", "Spy"),
    }
}

impl Previewer {
    fn ask_catalog(&mut self, cx: &mut Cx<Msg>) {
        self.shared.lost = false;
        cx.get(CATALOG_URL, |answer| Msg::Catalog(answer.found().map(Box::new)));
    }

    fn bench(&mut self) -> Option<(&mut Shared, &mut Bench)> {
        match &mut self.page {
            Page::Builder { bench: Some(bench), .. } => Some((&mut self.shared, bench)),
            _ => None,
        }
    }

    /// Lays the bench once the catalog is here: with the loadout the address names, or with the class's draft.
    fn begin(&mut self, cx: &mut Cx<Msg>) {
        let (Some(index), Page::Builder { id, class, early, kept, bench }) =
            (self.shared.index.clone(), &mut self.page)
        else {
            return;
        };
        let named = bench.insert(Box::new(Bench::new(index, std::mem::take(kept))));
        if id.is_none() {
            named.begin(*class, cx);
        } else if let Some(answer) = early.take() {
            self.opened(answer, cx);
        }
    }

    fn opened(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        match &mut self.page {
            Page::Seen(seen) => seen.came(answer),
            Page::Builder { bench: None, early, .. } => *early = Some(answer),
            Page::Builder { id, bench: Some(bench), .. } => {
                if bench.open(answer, cx) {
                    return;
                }
                *id = None;
                self.shared.say(cx, Tone::Error, t().s("loadout-missing", "That loadout could not be opened."));
            }
        }
    }

    fn heard(&mut self, what: &Live, cx: &mut Cx<Msg>) {
        if let Some(msg) = said::<Msg>(what) {
            return self.update(msg, cx);
        }
        let Live::Event(name, data) = what else { return };
        let yes = data == "true";
        match name.as_str() {
            "media" => self.shared.wide = yes,
            "draws" => self.shared.draws = Some(yes),
            "stage" => self.shared.stages.heard(data),
            "effect" => self.shared.stages.heard_effect(data),
            "copied" if yes => self.shared.say(cx, Tone::Success, t().s("link-copied", "Link copied.")),
            "fetched" => {
                if let Some((url, came)) = kit::json::read::<(String, bool)>(data)
                    && let Some((_, bench)) = self.bench()
                {
                    bench.fetched(&url, came, cx);
                }
            }
            _ => {}
        }
    }

    /// What is on the page now to be turned around.
    fn set_stages(&mut self, cx: &mut Cx<Msg>) {
        let shared = &self.shared;
        let wanted = match &self.page {
            // Not where this browser cannot, or has not said that it can.
            _ if shared.draws != Some(true) => Vec::new(),
            Page::Seen(seen) => seen.stages(shared),
            Page::Builder { bench, .. } => {
                bench.as_deref().map(|bench| build::stages(bench, shared)).unwrap_or_default()
            }
        };
        self.shared.stages.show(wanted, cx);
    }

    /// The stage at a place of the page, by its id.
    pub fn stage(&self, id: &str) -> Option<&tf2_stage::Stage> {
        self.shared.stages.shown(id)
    }

    /// Where a reader who signs in comes back to.
    fn address(&self) -> String {
        match &self.page {
            Page::Seen(seen) => ["/tf2/loadout/l/", &tf2_ui::encode(&seen.name)].concat(),
            Page::Builder { bench: Some(bench), .. } => bench.address(),
            Page::Builder { .. } => "/tf2/loadout".to_owned(),
        }
    }
}

impl Game for Previewer {
    const ID: &'static str = "tf2-loadouts";
    const NAME: &'static str = "TF2 Loadout Previewer";
    type Msg = Msg;

    fn cover() -> Html {
        tf2_ui::shell(html! { div class="app-page min-h-dvh bg-app-bg text-app-text" {} })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let shared = Shared {
            index: None,
            lost: false,
            models: None,
            clips: AnimIndex::default(),
            team: Team::Red,
            menu: None,
            finder: Finder::default(),
            wide: true,
            draws: None,
            stages: Stages::default(),
            member: start.user.is_some(),
            need: None,
            toasts: Toasts::default(),
        };
        let shown = start.path().trim_end_matches('/').strip_prefix("/tf2/loadout/l/").and_then(tf2_ui::decode);
        let page = match shown {
            Some(name) => Page::Seen(Box::new(Seen::new(name))),
            None => Page::Builder {
                id: start.query("id").and_then(tf2_ui::decode).filter(|id| !id.is_empty()),
                class: start.query("class").and_then(TfClass::named),
                early: None,
                kept: Kept::read(start),
                bench: None,
            },
        };
        let wanted = match &page {
            Page::Seen(seen) => Some(&seen.name),
            Page::Builder { id, .. } => id.as_ref(),
        };
        cx.attach(device::open, Msg::Heard);
        cx.command("media", &"(min-width: 1024px)");
        cx.command("draws", &());
        if let Some(wanted) = wanted {
            cx.get(&loadout_url(wanted, ""), Msg::Opened);
        }
        let mut all = Self { shared, page };
        all.ask_catalog(cx);
        cx.get(MODELS_URL, |answer| Msg::Models(answer.found()));
        cx.get(&anims_url(), |answer| Msg::Clips(answer.found().map(Box::new)));
        all
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Menu(id) => {
                self.shared.finder = Finder::default();
                self.shared.menu = if self.shared.is_open(&id) { None } else { Some(id) };
                // Its field is where the keyboard goes (`data-menu`).
                return;
            }
            Msg::Close => self.shared.menu = None,
            Msg::Find(text) => return self.shared.finder.typed(text),
            Msg::FindMore => return self.shared.finder.more(),
            Msg::Heard(what) => self.heard(&what, cx),
            Msg::Team(team) => (self.shared.team, self.shared.menu) = (team, None),
            Msg::Turned(id) => cx.command("stage-reset", &id),
            Msg::ToastGone(id) => self.shared.toasts.end(id),
            Msg::Unsigned => self.shared.need = None,
            Msg::Again => self.ask_catalog(cx),
            Msg::Catalog(catalog) => match catalog {
                Some(catalog) => {
                    self.shared.index = Some(Rc::new(Index::new(*catalog)));
                    self.begin(cx);
                }
                None => self.shared.lost = true,
            },
            Msg::Models(models) => self.shared.models = models,
            Msg::Clips(clips) => self.shared.clips = clips.map(|clips| *clips).unwrap_or_default(),
            Msg::Opened(answer) => self.opened(answer, cx),
            msg => match &mut self.page {
                Page::Seen(seen) => seen.update(msg, &mut self.shared, cx),
                Page::Builder { bench: Some(bench), .. } => bench.update(msg, &mut self.shared, cx),
                Page::Builder { .. } => {}
            },
        }
        if let Page::Seen(seen) = &mut self.page {
            seen.look(self.shared.index.as_deref());
        }
        self.set_stages(cx);
    }

    fn view(&self) -> Html {
        let shared = &self.shared;
        let t = t();
        let feature = shared.need.map(|need| match need {
            Need::Save => t.s("feature-save-loadouts", "Save loadouts to your account"),
            Need::Ask => t.s("feature-loadout-ai", "Use the loadout assistant"),
            Need::Like => t.s("feature-like-loadout", "Like loadouts"),
            Need::Copy => t.s("feature-copy-loadout", "Copy loadouts to your account"),
        });
        tf2_ui::shell(html! {
            (shared.toasts.view(Msg::ToastGone))
            @match &self.page {
                Page::Seen(seen) => { (seen.view(shared)) }
                Page::Builder { bench, .. } => { (build::page(bench.as_deref(), shared)) }
            }
            @if let Some(feature) = feature { (tf2_ui::sign_in(feature, &self.address(), &act(&Msg::Unsigned))) }
        })
    }
}
