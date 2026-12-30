//! What `me/lists` and `me/prefs` answer, and the page's writes.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::query::Query;
use crate::views::tracker::net::{self, Refused};
use crate::views::tracker::widgets::{self, Changed};
use crate::web;

pub const LISTS_PATH: &str = "/api/medschools/me/lists";
pub const PREFS_PATH: &str = "/api/medschools/me/prefs";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Lists {
    pub lists: Vec<List>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct List {
    pub id: String,
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Item {
    pub id: String,
    pub school: School,
    /// `ANY`, `REG` or `PHD`.
    pub program: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct School {
    pub slug: String,
    pub name: String,
    pub short_name: String,
    pub degree: String,
    pub state: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    #[serde(default)]
    pub programs: Vec<String>,
    pub home_state: Option<String>,
    #[serde(default)]
    pub chart_categories: Vec<String>,
}

#[derive(Clone, Copy)]
pub struct Held {
    pub lists: Query<Lists>,
    pub prefs: Query<Prefs>,
    pub changed: Changed,
    /// A reorder found the lists changed elsewhere.
    pub stale: RwSignal<bool>,
}

impl Held {
    /// After a change: what the page holds is read again, and waited for.
    pub async fn refresh(self) {
        match web::get::<Lists>(LISTS_PATH).await {
            Ok(data) => {
                let _ = self.lists.error.try_set(None);
                let _ = self.lists.data.try_set(Some(Arc::new(data)));
            }
            Err(error) => {
                let _ = self.lists.error.try_set(Some(error));
            }
        }
        if let Ok(data) = web::get::<Prefs>(PREFS_PATH).await {
            let _ = self.prefs.data.try_set(Some(Arc::new(data)));
        }
        let _ = self.changed.0.try_update(|v| *v += 1);
    }

    /// One write, then the read; a refusal is a toast.
    pub async fn run(self, method: &str, path: &str, body: Option<Value>) {
        match net::write(method, path, body).await {
            Ok(()) => self.refresh().await,
            Err(refused) => widgets::refused(&refused),
        }
    }

    /// A new order: a 409 says the lists moved under it, and shows the current one.
    pub fn stale_order(self, refused: &Refused) {
        if refused.status == 409 {
            let _ = self.stale.try_set(true);
        } else {
            widgets::refused(refused);
        }
    }
}
