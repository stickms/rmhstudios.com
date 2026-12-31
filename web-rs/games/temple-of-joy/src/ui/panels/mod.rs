//! The rooms (`components/temple-of-joy/panels/`): every tab but Settings, which the shell draws.

use kit::{Html, T, html};
use serde::{Deserialize, Serialize};

use crate::engine::{Action, State};

/// What the rooms remember that no save does.
#[derive(Default)]
pub struct Local {}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// Something done to the temple.
    Act(Action),
}

/// What a message of a room does to the temple, if anything.
pub fn update(_local: &mut Local, msg: Msg) -> Option<Action> {
    match msg {
        Msg::Act(action) => Some(action),
    }
}

/// The room `state.tab` names. `now` is `Date.now()`.
pub fn view(_state: &State, _local: &Local, _t: &T, _now: f64) -> Html {
    html! {}
}
