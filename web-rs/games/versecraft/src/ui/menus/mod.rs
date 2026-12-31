//! The screens around the story: title, settings, a new story, saves, journal, progress, cast, the end.

use kit::{Cx, Html, T, html};
use serde::{Deserialize, Serialize};

use crate::engine::store::{Act, Store};

/// What these screens remember that no save does.
#[derive(Default)]
pub struct Local {}

#[derive(Serialize, Deserialize)]
pub enum Msg {}

/// What a message of these screens does to the store, in order. `wrap` makes a message of theirs into the game's,
/// for an answer or a wait.
pub fn update<M: 'static>(_local: &mut Local, msg: Msg, _store: &Store, _cx: &mut Cx<M>, _wrap: fn(Msg) -> M) -> Vec<Act> {
    match msg {}
}

/// The screen `store.state.screen` names, of those that are theirs.
pub fn view(_store: &Store, _local: &Local, _t: &T) -> Html {
    html! {}
}
