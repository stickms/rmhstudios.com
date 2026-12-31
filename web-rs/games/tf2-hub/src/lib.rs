//! The menu of the TF2 pages (`/tf2`), the workshop, the editor's first page, and the lists of a reader's own HUDs and
//! loadouts. The React versions are `components/tf2-hud/Tf2HubLanding.tsx`, `Tf2Workshop.tsx`, `Tf2HudLanding.tsx`,
//! `Tf2HudMine.tsx` and `loadout/Tf2LoadoutMine.tsx`; they have the same words and answer when Rust is turned off.

mod cards;
mod device;
pub mod feed;
mod landing;
mod lists;

use kit::{Cx, Game, Html, Live, Start, html};
use serde::{Deserialize, Serialize};
use tf2_loadout::catalog::{Catalog, Index};
use tf2_ui::page::said;
use tf2_ui::{Toasts, Tone, t};

use feed::{Feed, Hud, Loadout, Page};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Menu,
    Workshop,
    Editor,
    MyHuds,
    MyLoadouts,
}

impl Place {
    fn of(path: &str) -> Self {
        match path.trim_end_matches('/') {
            "/tf2/workshop" => Self::Workshop,
            "/tf2/hud-editor" => Self::Editor,
            "/tf2/hud-editor/mine" => Self::MyHuds,
            "/tf2/loadout/mine" => Self::MyLoadouts,
            _ => Self::Menu,
        }
    }
}

/// A draft in this browser.
#[derive(Clone, Serialize, Deserialize)]
pub struct Draft {
    pub id: String,
    pub name: String,
    pub updated: f64,
    pub files: u32,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A menu, by its id, opens or closes.
    Menu(String),
    Close,
    /// The workshop's other half.
    Loadouts(bool),
    Sort(String),
    Class(String),
    Typed(String),
    Again,
    More,
    /// Asks before it deletes.
    Remove(String),
    Keep,
    Removes,
    Forget(String),
    Import,
    Unsigned,
    ToastGone(u32),
    #[serde(skip)]
    Settled(u32),
    #[serde(skip)]
    Huds(u32, Option<Page<Hud>>),
    #[serde(skip)]
    Loaded(u32, Option<Page<Loadout>>),
    #[serde(skip)]
    Catalog(Option<Box<Catalog>>),
    #[serde(skip)]
    Removed(String, bool),
    #[serde(skip)]
    Heard(Live),
}

pub struct Hub {
    place: Place,
    member: bool,
    /// The workshop shows loadouts.
    loadouts: bool,
    huds: Feed<Hud>,
    sets: Feed<Loadout>,
    catalog: Option<Index>,
    /// None until the browser has said.
    drafts: Option<Vec<Draft>>,
    menu: Option<String>,
    /// What a dialog asks about.
    removing: Option<String>,
    /// A zip is being read.
    busy: bool,
    /// The visitor has put away the note that this needs an account.
    unsigned: bool,
    toasts: Toasts,
}

kit::page!(Hub);

impl Hub {
    fn shows_huds(&self) -> bool {
        self.place == Place::MyHuds || self.place == Place::Workshop && !self.loadouts
    }

    fn shows_loadouts(&self) -> bool {
        self.place == Place::MyLoadouts || self.place == Place::Workshop && self.loadouts
    }

    fn mine(&self) -> bool {
        matches!(self.place, Place::MyHuds | Place::MyLoadouts)
    }

    /// Asks for the first page of what is shown, or for the next.
    fn ask(&mut self, cx: &mut Cx<Msg>, next: bool) {
        // A visitor has none of their own.
        if self.mine() && !self.member {
            return;
        }
        if self.shows_huds() {
            let (turn, path) = self.huds.ask("/api/tf2-hud/huds", self.mine(), next);
            cx.get(&path, move |answer| Msg::Huds(turn, answer.found()));
        } else if self.shows_loadouts() {
            let (turn, path) = self.sets.ask("/api/tf2-loadout/loadouts", self.mine(), next);
            cx.get(&path, move |answer| Msg::Loaded(turn, answer.found()));
            if self.catalog.is_none() {
                cx.get("/api/tf2-loadout/catalog", |answer| Msg::Catalog(answer.found().map(Box::new)));
            }
        }
    }

    /// A note at the top of the page.
    fn say(&mut self, cx: &mut Cx<Msg>, tone: Tone, text: impl Into<String>) {
        self.toasts.say(cx, tone, text, Msg::ToastGone);
    }

    fn heard(&mut self, what: &Live, cx: &mut Cx<Msg>) {
        if let Some(msg) = said::<Msg>(what) {
            return self.update(msg, cx);
        }
        let Live::Event(name, data) = what else { return };
        match name.as_str() {
            "drafts" => self.drafts = kit::json::read(data),
            // The draft it has become.
            "imported" => {
                if let Some(id) = kit::json::read::<String>(data) {
                    cx.go(&["/tf2/hud-editor/editor?draft=", &tf2_ui::encode(&id)].concat());
                }
            }
            "warned" => {
                for text in kit::json::read::<Vec<String>>(data).unwrap_or_default() {
                    self.say(cx, Tone::Warning, text);
                }
            }
            "refused" => {
                self.busy = false;
                let text = kit::json::read::<Option<String>>(data).flatten();
                let text = text.unwrap_or_else(|| t().s("import-failed", "Could not read that zip.").into());
                self.say(cx, Tone::Error, text);
            }
            _ => {}
        }
    }

    fn removing_title(&self) -> &str {
        let id = self.removing.as_deref().unwrap_or_default();
        if self.place == Place::MyHuds {
            self.huds.items.iter().find(|hud| hud.id == id).map_or("", |hud| &hud.title)
        } else {
            self.sets.items.iter().find(|set| set.id == id).map_or("", |set| &set.title)
        }
    }
}

impl Game for Hub {
    const ID: &'static str = "tf2-hub";
    const NAME: &'static str = "Team Fortress 2";
    type Msg = Msg;

    fn cover() -> Html {
        tf2_ui::shell(html! { div class="app-page min-h-dvh bg-app-bg text-app-text" {} })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let place = Place::of(start.path());
        let mine = matches!(place, Place::MyHuds | Place::MyLoadouts);
        let sort = if mine { "new" } else { "top" };
        let mut hub = Self {
            place,
            member: start.user.is_some(),
            loadouts: start.query("type") == Some("loadouts"),
            huds: Feed::new(sort),
            sets: Feed::new(sort),
            catalog: None,
            drafts: None,
            menu: None,
            removing: None,
            busy: false,
            unsigned: false,
            toasts: Toasts::default(),
        };
        cx.attach(device::open, Msg::Heard);
        if matches!(place, Place::Editor | Place::MyHuds) {
            cx.command("drafts", &());
        }
        hub.ask(cx, false);
        hub
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Menu(id) => self.menu = if self.menu.as_ref() == Some(&id) { None } else { Some(id) },
            Msg::Close => self.menu = None,
            Msg::Loadouts(on) => {
                self.menu = None;
                if self.loadouts != on {
                    self.loadouts = on;
                    cx.command("address", &if on { "/tf2/workshop?type=loadouts" } else { "/tf2/workshop?type=huds" });
                    // Each half begins anew, as a page of its own would.
                    (self.huds, self.sets) = (Feed::new("top"), Feed::new("top"));
                    self.ask(cx, false);
                }
            }
            Msg::Sort(sort) => {
                self.menu = None;
                let changed = if self.shows_huds() { self.huds.sorted(&sort) } else { self.sets.sorted(&sort) };
                if changed {
                    self.ask(cx, false);
                }
            }
            Msg::Class(class) => {
                self.menu = None;
                if self.sets.of_class(&class) {
                    self.ask(cx, false);
                }
            }
            Msg::Typed(text) => {
                let turn = if self.shows_huds() { self.huds.typed(text) } else { self.sets.typed(text) };
                cx.later(300.0, Msg::Settled(turn));
            }
            Msg::Settled(turn) => {
                if if self.shows_huds() { self.huds.settled(turn) } else { self.sets.settled(turn) } {
                    self.ask(cx, false);
                }
            }
            Msg::Again => self.ask(cx, false),
            Msg::More => {
                let more = if self.shows_huds() { self.huds.has_more() } else { self.sets.has_more() };
                if more {
                    self.ask(cx, true);
                }
            }
            Msg::Huds(turn, page) => {
                // One's own HUDs say nothing of an error: there are none to show.
                let page = if self.mine() { Some(page.unwrap_or_default()) } else { page };
                self.huds.came(turn, page);
            }
            Msg::Loaded(turn, page) => self.sets.came(turn, page),
            Msg::Catalog(catalog) => self.catalog = catalog.map(|catalog| Index::new(*catalog)),
            Msg::Remove(id) => self.removing = Some(id),
            Msg::Keep => self.removing = None,
            Msg::Removes => {
                let Some(id) = self.removing.take() else { return };
                let of = if self.place == Place::MyHuds { "/api/tf2-hud/huds/" } else { "/api/tf2-loadout/loadouts/" };
                let path = [of, &tf2_ui::encode(&id)].concat();
                cx.send("DELETE", &path, None::<&()>, move |answer| Msg::Removed(id, answer.ok()));
            }
            Msg::Removed(id, done) => {
                let huds = self.place == Place::MyHuds;
                if done {
                    self.huds.items.retain(|hud| hud.id != id);
                    self.sets.items.retain(|set| set.id != id);
                }
                let t = t();
                match (huds, done) {
                    (true, true) => {}
                    (true, false) => self.say(cx, Tone::Error, t.s("delete-failed", "Could not delete that HUD.")),
                    (false, true) => self.say(cx, Tone::Success, t.s("loadout-deleted", "Loadout deleted.")),
                    (false, false) => {
                        self.say(cx, Tone::Error, t.s("loadout-delete-failed", "Could not delete that loadout."));
                    }
                }
            }
            Msg::Forget(id) => {
                if let Some(drafts) = &mut self.drafts {
                    drafts.retain(|draft| draft.id != id);
                }
                cx.command("forget", &id);
            }
            Msg::Import => {
                self.busy = true;
                cx.command("import", &());
            }
            Msg::Unsigned => self.unsigned = true,
            Msg::ToastGone(id) => self.toasts.end(id),
            Msg::Heard(what) => self.heard(&what, cx),
        }
    }

    fn view(&self) -> Html {
        tf2_ui::shell(html! {
            (self.toasts.view(Msg::ToastGone))
            div class="app-page min-h-dvh bg-app-bg text-app-text" {
                @match self.place {
                    Place::Menu => { (landing::menu()) }
                    Place::Workshop => { (self.workshop()) }
                    Place::Editor => { (self.editor()) }
                    Place::MyHuds => { (self.my_huds()) }
                    Place::MyLoadouts => { (self.my_loadouts()) }
                }
            }
        })
    }
}
