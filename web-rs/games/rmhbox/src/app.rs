//! The app around the minigames (`app/routes/rmhbox*`, `components/rmhbox`).

use maud::{Html, html};
use serde::{Deserialize, Serialize};

use crate::games::GameMsg;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Game(GameMsg),
}

pub struct App;

impl kit::Game for App {
    const ID: &'static str = "rmhbox";
    const NAME: &'static str = "RMHbox";
    type Msg = Msg;

    fn new(_start: &kit::Start, _cx: &mut kit::Cx<Msg>) -> Self {
        App
    }
    fn update(&mut self, _msg: Msg, _cx: &mut kit::Cx<Msg>) {}
    fn view(&self) -> Html {
        html! {}
    }
}
