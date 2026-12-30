//! `components/rmhbox/minigames/minimalist-masterpiece`: not written yet.

use maud::{Html, html};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen};

#[derive(Default)]
pub struct State;

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {}

impl Screen for State {
    type Msg = Msg;
    fn hear(&mut self, _heard: Heard, _seen: &Seen, _out: &mut Out) {}
    fn update(&mut self, msg: Msg, _seen: &Seen, _out: &mut Out) {
        match msg {}
    }
    fn view(&self, _seen: &Seen) -> Html {
        html! {}
    }
}
