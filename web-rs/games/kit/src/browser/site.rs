//! What the site keeps of a visit to a game: the recents on this device (`hooks/useRecents.ts`) and, for a member, the
//! time played (`lib/playtime/`), whose answer may be a trading card.

use std::cell::Cell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_futures::spawn_local;

use super::dom::{after, document, keep, kept, now, on, visible, window};
use super::net::ask;
use crate::{html, use_t};

const RECENTS: &str = "rmh-recents";
const RECENTS_MOST: usize = 8;
const BEAT_MS: i32 = 30_000;
/// A player who has touched nothing for so long is not playing.
const IDLE_MS: f64 = 300_000.0;

/// The title a page is (`CatalogRoute` in `lib/games/route-match.ts`), as the recents keep it.
#[derive(Deserialize, Serialize)]
pub struct Title {
    /// The catalog's, which several pages of one app share. The recents do not have it.
    #[serde(default, skip_serializing)]
    id: Option<String>,
    href: String,
    title: String,
    gradient: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<String>,
    kind: String,
    #[serde(default)]
    at: f64,
}

pub fn attach(title: Option<Title>, id: &str, signed_in: bool) {
    let Some(mut title) = title else { return };
    let id = title.id.take().unwrap_or_else(|| id.to_owned());
    recent(title);
    if signed_in {
        beat(id);
    }
}

fn recent(title: Title) {
    let had: Vec<Title> = kept(RECENTS).and_then(|text| crate::json::read(&text)).unwrap_or_default();
    let mut all = vec![Title { at: js_sys::Date::now(), ..title }];
    let others: Vec<_> = had.into_iter().filter(|other| other.href != all[0].href).collect();
    all.extend(others);
    all.truncate(RECENTS_MOST);
    if let Some(text) = crate::json::write(&all) {
        keep(RECENTS, Some(&text));
    }
}

#[derive(Deserialize)]
struct Drop {
    name: String,
    #[serde(default)]
    foil: bool,
}

#[derive(Deserialize)]
struct Beat {
    #[serde(default)]
    drops: Vec<Drop>,
}

fn beat(id: String) {
    let touched = Rc::new(Cell::new(now()));
    for kind in ["pointerdown", "pointermove", "keydown", "wheel"] {
        let touched = touched.clone();
        on(&window(), kind, move |_| touched.set(now()));
    }
    let beat = Closure::<dyn FnMut()>::new(move || {
        if !visible() || now() - touched.get() > IDLE_MS {
            return;
        }
        let title = ["{\"gameId\":\"", &id, "\"}"].concat();
        spawn_local(async move {
            let answer = ask("POST", "/api/games/playtime", Some(title)).await;
            for card in answer.found::<Beat>().into_iter().flat_map(|beat| beat.drops) {
                tell(&card);
            }
        });
    });
    let _ =
        window().set_interval_with_callback_and_timeout_and_arguments_0(beat.into_js_value().unchecked_ref(), BEAT_MS);
}

/// A trading card dropped: says so for a while, with the way to see it.
fn tell(card: &Drop) {
    let t = use_t("games-hub");
    let words = if card.foil {
        t.with("steam-card-drop-foil", "Foil card drop: {{name}}", &[("name", &card.name)])
    } else {
        t.with("steam-card-drop", "Card drop: {{name}}", &[("name", &card.name)])
    };
    let Ok(toast) = document().create_element("div") else { return };
    toast.set_class_name("play-toast");
    let _ = toast.set_attribute("role", "status");
    toast.set_inner_html(
        &html! { span { (words) } a href="/games/inventory" { (t.s("steam-card-drop-view", "View")) } }.into_string(),
    );
    if let Some(body) = document().body() {
        let _ = body.append_child(&toast);
        after(8_000.0, move || toast.remove());
    }
}
