//! The screens, and what happens between them (`HearthworksGame.tsx`, `Hud.tsx`). The town is `play::store`'s; this
//! moves it each frame, says what happened and keeps it on the device. The 3D scene, playing together and members'
//! saves in their account are React's.

mod armory;
mod art;
mod city;
mod hud;
mod input;
mod menu;
mod save;
mod wardrobe;
mod words;

use kit::{Cx, Game, Html, Key, Pointer, PointerKind, Start, html};
use serde::{Deserialize, Serialize};

use crate::engine::ids::*;
use crate::engine::types::{Command, Event, Player, Tile};
use crate::play::combat_input::{Trigger, equipped, reload};
use crate::play::rig::{Keys, Rig};
use crate::play::store::{PLAYER, Store, Tool, ViewKind, me};
use crate::play::tools::{interact_at, tile_in_front};
use crate::scene::Town3d;
use words::{event_text, milestone_text, reason, t};

pub use save::{DB, KEY, META_KEY, UNREAD_KEY};

const AUTOSAVE_MS: f64 = 20_000.0;
/// How long a line of news stays.
const TOAST_MS: f64 = 4_000.0;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    Pantry,
    Wardrobe,
    Customers,
    Armory,
    City,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dock {
    Farm,
    City,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hot {
    Start,
    Quit,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Play,
    Quit,
    MainMenu,
    Hot(Option<Hot>),
    Panel(Panel),
    Dock(Dock),
    Tool(Tool),
    ToggleView,
    Use,
    Fire,
    Reload,
    Sell(ItemId),
    Cook(String),
    Serve(i64),
    Hustle(ItemId),
    BuyWeapon(WeaponId),
    Equip(Option<WeaponId>),
    Pick(SkinId),
    BuySkin(SkinId),
    SetSkin(SkinId),
    Claim(String),
    TaxDraft(String),
    TaxSet(String),
    #[serde(skip)]
    Loaded(Option<kit::cx::Found>),
    #[serde(skip)]
    Autosave,
    /// The reader looks away, or leaves.
    #[serde(skip)]
    Away,
    /// The last save before the page is left is done, or could not be.
    #[serde(skip)]
    Kept,
    #[serde(skip)]
    ToastGone(u32),
    /// Something done on the town itself.
    #[serde(skip)]
    Pointer(Pointer),
    /// Escape: the road or zone being dragged is let go of.
    Drop,
}

struct Toast {
    id: String,
    n: u32,
    text: String,
}

pub struct Town {
    store: Store,
    rig: Rig,
    trigger: Trigger,
    /// The member who is signed in: whose the save is.
    member: Option<String>,
    menu: bool,
    has_save: bool,
    /// The device's save has been read. Until then nothing is saved and Start waits.
    loaded: bool,
    /// A save that could not be read, to be put aside before anything is written over it.
    unread: Option<Vec<u8>>,
    panel: Option<Panel>,
    dock: Dock,
    hot: Option<Hot>,
    picked: Option<SkinId>,
    tax_draft: Option<i64>,
    toasts: Vec<Toast>,
    toast_count: u32,
    /// The time of the last frame played.
    last: Option<f64>,
    scene: Town3d,
    hands_on: input::HandsOn,
    #[cfg(target_arch = "wasm32")]
    renderer: Option<gl::Renderer>,
    /// The browser has no WebGL 2: the town cannot be shown, and that is said.
    no_picture: bool,
}

impl Town {
    /// Where the top of a tile is on a canvas this large: for a test that presses it.
    pub fn on_screen(&self, tile: Tile, width: f64, height: f64) -> Option<(f64, f64)> {
        self.scene.on_screen(&self.store, tile, width, height)
    }

    /// Solids of trees and of the town, and figures, that stand in the scene.
    pub fn standing(&self) -> (usize, usize, usize) {
        self.scene.counts()
    }

    fn player(&self) -> Option<&Player> {
        self.store.world.players.get(PLAYER)
    }

    fn toast(&mut self, id: impl Into<String>, text: impl Into<String>, cx: &mut Cx<Msg>) {
        let id = id.into();
        self.toast_count += 1;
        let n = self.toast_count;
        // The same news again takes the old one's place.
        self.toasts.retain(|toast| toast.id != id);
        self.toasts.push(Toast { id, n, text: text.into() });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        cx.later(TOAST_MS, Msg::ToastGone(n));
    }

    /// Says what happened where the player is looking.
    fn told(&mut self, events: &[Event], cx: &mut Cx<Msg>) {
        let t = t();
        for event in events {
            match event {
                Event::SkinBought { .. } => self.toast("hw-skin", t.s("skin-bought", "New look unlocked!"), cx),
                Event::MilestoneReached { id } => {
                    let text = t.with(
                        "toast-milestone",
                        "Milestone reached: {{name}}. Claim the reward in Town.",
                        &[("name", &milestone_text(id.0).0)],
                    );
                    self.toast(["hw-ms-", id.0].concat(), text, cx);
                }
                Event::MilestoneClaimed { player_id, id, reward, .. } if player_id == PLAYER => {
                    let text = t.with(
                        "toast-claimed",
                        "{{name}} reward: +{{reward}}",
                        &[("name", &milestone_text(id.0).0), ("reward", reward)],
                    );
                    self.toast(["hw-claim-", id.0].concat(), text, cx);
                }
                Event::CityEventStarted { id, .. } => {
                    let (name, effect) = event_text(*id);
                    let text =
                        t.with("toast-event-start", "{{name}}: {{effect}}", &[("name", &name), ("effect", &effect)]);
                    self.toast(["hw-event-", id.word()].concat(), text, cx);
                }
                Event::CityEventEnded { id, .. } => {
                    let text = t.with("toast-event-end", "{{name}} is over.", &[("name", &event_text(*id).0)]);
                    self.toast(["hw-event-end-", id.word()].concat(), text, cx);
                }
                Event::OfficerSpawned { .. } => {
                    self.toast("hw-police", t.s("police-coming", "Police are on the island."), cx);
                }
                Event::Arrested { fine, .. } => {
                    let text = t.with(
                        "arrested",
                        "Arrested. Fined {{fine}} and your contraband was taken.",
                        &[("fine", fine)],
                    );
                    self.toast("hw-arrest", text, cx);
                }
                Event::Respawned { player_id, x, z, fine, .. } => {
                    let text = t.with("respawned", "You came to at the meadow. Fined {{fine}}.", &[("fine", fine)]);
                    self.toast("hw-respawn", text, cx);
                    // Carried back to the meadow: the avatar goes with them.
                    if player_id == PLAYER {
                        let rt = &mut self.rig.runtime;
                        let (x, z) = (*x as f64, *z as f64);
                        (rt.avatar.x, rt.avatar.z, rt.avatar.speed) = (x, z, 0.0);
                        rt.iso_center = (x, z);
                    }
                }
                Event::OfficerDown { drop, .. } => {
                    let text = t.with("officer-down", "Officer down. Heat is way up. +{{drop}}", &[("drop", drop)]);
                    self.toast("hw-kill", text, cx);
                }
                Event::Rejected { reason: why, .. } => self.toast(["hw-", why.0].concat(), reason(why.0), cx),
                _ => {}
            }
        }
    }

    fn use_here(&mut self) {
        let avatar = self.rig.runtime.avatar;
        let (x, z) = tile_in_front(avatar.x, avatar.z, avatar.yaw);
        interact_at(&mut self.store, x, z);
    }

    fn set_tool(&mut self, tool: Tool) {
        self.store.tool = tool;
        // Picking a town tool anywhere brings the town's tools up.
        if matches!(tool, Tool::Road | Tool::Zone { .. } | Tool::Utility { .. }) {
            self.dock = Dock::City;
        }
    }
}

impl Game for Town {
    const ID: &'static str = "hearthworks";
    const NAME: &'static str = "Hearthworks";
    // The walking keys are read as held, which the kit does for a game with a canvas.
    const CANVAS: bool = true;
    type Msg = Msg;

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let store = Store::default();
        let rig = Rig::new(&store);
        cx.db_read(DB, &[KEY, META_KEY], Msg::Loaded);
        cx.later(AUTOSAVE_MS, Msg::Autosave);
        Self {
            store,
            rig,
            trigger: Trigger::default(),
            member: start.user.as_ref().map(|user| user.id.clone()),
            menu: true,
            has_save: false,
            loaded: false,
            unread: None,
            panel: None,
            dock: Dock::Farm,
            hot: None,
            picked: None,
            tax_draft: None,
            toasts: Vec::new(),
            toast_count: 0,
            last: None,
            scene: Town3d::new(),
            hands_on: input::HandsOn::default(),
            #[cfg(target_arch = "wasm32")]
            renderer: None,
            no_picture: false,
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Play => {
                if self.loaded {
                    (self.menu, self.has_save, self.hot, self.last) = (false, true, None, None);
                }
            }
            Msg::Quit => self.save_and_go(cx),
            Msg::MainMenu => {
                self.menu = true;
                cx.focus(".hwm-item--primary");
            }
            Msg::Hot(hot) => self.hot = hot,
            Msg::Panel(panel) => {
                self.panel = (self.panel != Some(panel)).then_some(panel);
                self.picked = None;
                self.tax_draft = None;
            }
            Msg::Dock(dock) => self.dock = dock,
            Msg::Tool(tool) => self.set_tool(tool),
            Msg::ToggleView => self.store.toggle_view(),
            Msg::Use => self.use_here(),
            Msg::Fire => {
                self.trigger.fire(&mut self.store, &self.rig.runtime, cx.now);
            }
            Msg::Reload => {
                reload(&mut self.store);
            }
            Msg::Sell(item) => {
                let qty = self.player().and_then(|p| p.inventory.get(&item)).copied().unwrap_or(0);
                let item = item.word().to_owned();
                self.store.dispatch(Command::Sell { player_id: me(), item, qty: qty as f64 });
            }
            Msg::Cook(recipe) => self.store.dispatch(Command::Cook { player_id: me(), recipe }),
            Msg::Serve(npc_id) => self.store.dispatch(Command::Serve { player_id: me(), npc_id }),
            Msg::Hustle(item) => {
                let qty = self.player().and_then(|p| p.inventory.get(&item)).copied().unwrap_or(0);
                let item = item.word().to_owned();
                self.store.dispatch(Command::Hustle { player_id: me(), item, qty: qty as f64 });
            }
            Msg::BuyWeapon(weapon) => {
                self.store.dispatch(Command::BuyWeapon { player_id: me(), weapon: weapon.word().to_owned() });
            }
            Msg::Equip(weapon) => {
                let weapon = weapon.map(|weapon| weapon.word().to_owned());
                self.store.dispatch(Command::Equip { player_id: me(), weapon });
            }
            Msg::Pick(skin) => self.picked = Some(skin),
            Msg::BuySkin(skin) => {
                self.store.dispatch(Command::BuySkin { player_id: me(), skin: skin.word().to_owned() });
            }
            Msg::SetSkin(skin) => {
                self.store.dispatch(Command::SetSkin { player_id: me(), skin: skin.word().to_owned() });
            }
            Msg::Claim(id) => self.store.dispatch(Command::ClaimMilestone { player_id: me(), id }),
            Msg::TaxDraft(rate) => self.tax_draft = rate.parse().ok(),
            Msg::TaxSet(rate) => {
                self.tax_draft = None;
                if let Ok(rate) = rate.parse::<i64>()
                    && rate != self.store.world.city.tax_rate
                {
                    self.store.dispatch(Command::SetTaxRate { player_id: me(), rate: rate as f64 });
                }
            }
            Msg::Loaded(found) => self.load(found, cx),
            Msg::Autosave => {
                self.save(cx);
                cx.later(AUTOSAVE_MS, Msg::Autosave);
            }
            Msg::Away => self.save(cx),
            Msg::Kept => cx.go("/games"),
            Msg::ToastGone(n) => self.toasts.retain(|toast| toast.n != n),
            Msg::Pointer(pointer) => self.on_town(pointer),
            Msg::Drop => self.hands_on.stroke = None,
        }
    }

    fn view(&self) -> Html {
        html! {
            div.hw data-jelly-zone="playfield" {
                // Behind the menu the town takes no focus, and stands still.
                div.hw-world inert[self.menu] {
                    canvas.hw-scene data-canvas aria-hidden="true" {}
                    @if self.no_picture {
                        p.hw-toast.hw-no-picture role="alert" {
                            (t().s("no-webgl", "This browser cannot draw the town: it has no WebGL 2."))
                        }
                    }
                    (hud::view(self))
                }
                @if self.menu { (menu::view(self)) }
                ol.hw-toasts role="status" aria-live="polite" {
                    @for toast in &self.toasts {
                        li.hw-toast data-key=(toast.n) { (toast.text) }
                    }
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if self.menu {
            return match key.key.as_str() {
                "Escape" if self.has_save => Some(Msg::Play),
                "Enter" => Some(Msg::Play),
                _ => None,
            };
        }
        if key.repeat {
            return None;
        }
        let walking = self.store.view == ViewKind::Third;
        if key.key == "Escape" {
            return self.hands_on.stroke.is_some().then_some(Msg::Drop);
        }
        match key.key.to_lowercase().as_str() {
            // Tab is left to move the focus, though the React page turns the view with it too.
            "v" => Some(Msg::ToggleView),
            "f" if walking && equipped(&self.store).is_some() => Some(Msg::Fire),
            " " | "f" if walking => Some(Msg::Use),
            "r" if walking => Some(Msg::Reload),
            _ => None,
        }
    }

    /// The town stands still behind the menu.
    fn moving(&self) -> bool {
        !self.menu
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        let dt = self.last.map_or(0.0, |last| cx.now - last);
        self.last = Some(cx.now);
        let keys = Keys::held(|code| cx.hands.holds(code));
        self.rig.frame(&mut self.store, keys, dt);
        // Held, the trigger fires as fast as the gun does.
        if self.store.view == ViewKind::Third && cx.hands.holds("KeyF") {
            self.trigger.fire(&mut self.store, &self.rig.runtime, cx.now);
        }
        let events = self.store.advance(dt);
        self.told(&events, cx);
        self.scene.frame(&self.store, &self.rig, &events, dt.min(100.0), cx.now);
        self.scene.show_aim(&self.store, self.hands_on.hover, self.hands_on.stroke);
    }

    fn pointer(&self, pointer: &Pointer) -> Option<Msg> {
        // A move over the town is told too, for the tile under it.
        (!self.menu && (pointer.kind != PointerKind::Move || pointer.on || self.hands_on.busy()))
            .then_some(Msg::Pointer(*pointer))
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        // Behind the menu the town is not drawn anew.
        if self.menu || self.no_picture {
            return;
        }
        let renderer = self.renderer.get_or_insert_with(|| gl::Renderer::new(gl::Governor::for_device().quality()));
        let picture = self.scene.picture();
        renderer.draw(on, &mut self.scene.scene, &picture);
        self.no_picture = renderer.missing();
    }

    fn away(&self) -> Option<Msg> {
        Some(Msg::Away)
    }

    fn playing(&self) -> bool {
        !self.menu
    }
}
