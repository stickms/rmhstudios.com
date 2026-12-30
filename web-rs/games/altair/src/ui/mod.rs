//! The screens. A placeholder until they are written.

use kit::{Cx, Game, Html, Start, html};
use serde::{Deserialize, Serialize};

pub struct Altair;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Nothing,
}

impl Game for Altair {
    const ID: &'static str = "altair";
    const NAME: &'static str = "Altair";
    type Msg = Msg;

    fn new(_start: &Start, _cx: &mut Cx<Msg>) -> Self {
        Self
    }
    fn update(&mut self, _msg: Msg, _cx: &mut Cx<Msg>) {}
    fn view(&self) -> Html {
        html! {}
    }
}
