//! One level on a canvas, `?game=<hl2|portal>&map=<name>`, and what a script asks of it: `run`, `state`, `entities`,
//! `ticks`, by names on the module. Never on the site.

use std::cell::RefCell;

use kit::cx::{Cx, Start};
use kit::{Game, Html, html};
use serde::{Deserialize, Serialize};
use source_play::{Client, HudCommand, Settings};
use source_sim::net::lobby::Arg;
use sp_client::{Options, SpClient, SpGame};

#[derive(Serialize, Deserialize)]
pub enum Msg {}

thread_local! {
    static CLIENT: RefCell<Option<SpClient>> = const { RefCell::new(None) };
}

fn with<R: Default>(then: impl FnOnce(&mut SpClient) -> R) -> R {
    CLIENT.with_borrow_mut(|client| client.as_mut().map(then).unwrap_or_default())
}

/// A line of the console.
pub fn run(line: &str) {
    let mut words = line.split_whitespace();
    let Some(command) = words.next() else { return };
    let args = words.map(|word| word.parse().map_or_else(|_| Arg::Str(word.to_owned()), Arg::Num)).collect();
    with(|client| client.command(HudCommand::Extra { command: command.to_owned(), args }));
}

pub fn pause(paused: bool) {
    with(|client| client.command(HudCommand::Pause(paused)));
}

/// Where everything is, as JSON.
pub fn state() -> String {
    with(|client| {
        let at = |v: source_play::Vec3| [v.x, v.y, v.z];
        let place = client.position().map(|(origin, angles, _)| (at(origin), at(angles)));
        let stats = client.stats();
        serde_json::json!({
            "phase": client.phase().word(),
            "map": client.map(),
            "error": client.error().map(|error| &error.detail),
            "loaded": client.progress().fraction(),
            "origin": place.map(|place| place.0),
            "angles": place.map(|place| place.1),
            "tick": client.tick(),
            "draws": stats.draws,
            "triangles": stats.triangles,
            "entities": stats.entities,
            "phases": stats.phases.iter().copied().collect::<std::collections::BTreeMap<_, _>>(),
            "hud": client.hud(),
            "said": client.events().iter().map(|event| format!("{event:?}")).collect::<Vec<_>>(),
        })
        .to_string()
    })
}

/// Class, name, model and place of all there is.
pub fn entities() -> String {
    with(|client| {
        let all = client.entities();
        serde_json::json!(all.iter().map(|e| (&e.0, &e.1, &e.2, [e.3.x, e.3.y, e.3.z])).collect::<Vec<_>>()).to_string()
    })
}

/// Runs so many ticks with nothing drawn.
pub fn ticks(n: u32) {
    with(|client| client.run_ticks(n));
}

#[cfg(target_arch = "wasm32")]
mod names {
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    pub fn run(line: &str) {
        super::run(line);
    }
    #[wasm_bindgen]
    pub fn pause(paused: bool) {
        super::pause(paused);
    }
    #[wasm_bindgen]
    pub fn state() -> String {
        super::state()
    }
    #[wasm_bindgen]
    pub fn entities() -> String {
        super::entities()
    }
    #[wasm_bindgen]
    pub fn ticks(n: u32) {
        super::ticks(n);
    }
}

pub struct Proof;

impl Game for Proof {
    const ID: &'static str = "sp-client-proof";
    const NAME: &'static str = "A level";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn new(start: &Start, _: &mut Cx<Msg>) -> Self {
        let game = SpGame::from_id(start.query("game").unwrap_or("portal")).unwrap_or(SpGame::Portal);
        let settings = Settings::read(None, sp_client::game_of(game));
        let mut client = SpClient::new(Options::new(game, start.query("map").unwrap_or_default(), settings));
        client.start();
        CLIENT.set(Some(client));
        Self
    }
    fn update(&mut self, msg: Msg, _: &mut Cx<Msg>) {
        match msg {}
    }
    fn view(&self) -> Html {
        html! { canvas data-canvas="" aria-label="A level" style="display:block;width:640px;height:400px" {} }
    }
    fn moving(&self) -> bool {
        true
    }
    fn frame(&mut self, cx: &mut Cx<Msg>) {
        with(|client| client.frame(cx.now));
    }
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        with(|client| client.draw(on));
    }
    fn sharpness(&self) -> f64 {
        1.0
    }
}

kit::page!(Proof);
