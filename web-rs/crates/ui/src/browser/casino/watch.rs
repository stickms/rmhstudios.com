//! A visitor's lobby (`SignedOutLobby.tsx`): the open tables, read again every five seconds.

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;

use crate::browser::{api, document, visible};
use crate::calc::casino::open_tables;

pub fn attach() {
    let Some(list) = document().query_selector("[data-casino=watch]").ok().flatten() else { return };
    let game = list.get_attribute("data-game").unwrap_or_default();
    let read = move || {
        if !visible() || !list.is_connected() {
            return;
        }
        let (list, game) = (list.clone(), game.clone());
        spawn_local(async move {
            // A refusal leaves the last list; a dropped connection empties it.
            let rooms = match api::get::<Value>("/api/casino/rooms").await {
                Ok(answer) => answer[&game].as_array().cloned().unwrap_or_default(),
                Err(error) if error.status == 0 => Vec::new(),
                Err(_) => return,
            };
            super::morph(&list, &open_tables(&rooms));
        });
    };
    read();
    let _ = set_interval_with_handle(read, Duration::from_secs(5));
}
