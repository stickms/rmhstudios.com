//! What `me/tracker` and `me/chances` answer, and the tracker page's one refresh.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::widgets::Changed;
use crate::query::Query;
use crate::web;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tracker {
    pub sharing_available: bool,
    pub cycles: Vec<i32>,
    pub cycle: Option<Cycle>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cycle {
    pub cycle_year: i32,
    pub home_state: Option<String>,
    pub share_anonymously: bool,
    pub applications: Vec<Application>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Application {
    pub id: String,
    pub school: School,
    pub program: String,
    pub notes: Option<String>,
    pub milestones: Vec<Milestone>,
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

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Milestone {
    #[serde(rename = "type")]
    pub kind: String,
    pub date: String,
}

#[derive(Deserialize)]
pub struct Chances {
    pub chances: Vec<Chance>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chance {
    pub application_id: String,
    pub status: String,
    pub complete_from: Option<String>,
    pub invited_on: Option<String>,
    pub as_of: Option<String>,
    pub basis: Option<u32>,
    pub points: Vec<Point>,
    pub waiting_weeks: Option<i64>,
    pub typical: Option<Typical>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Point {
    pub on: String,
    pub percent: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Typical {
    pub half_week: i64,
    pub most_week: i64,
    pub last_week: i64,
}

/// `GET me/tracker`, of one cycle or the newest.
pub fn tracker_path(cycle: Option<i32>) -> String {
    match cycle {
        Some(cycle) => format!("/api/medschools/me/tracker?cycle={cycle}"),
        None => "/api/medschools/me/tracker".to_owned(),
    }
}

/// The page's queries. All of it is `Copy`.
#[derive(Clone, Copy)]
pub struct Held {
    pub query: Query<Tracker>,
    pub chances: Query<Chances>,
    pub path: Memo<Option<String>>,
    pub changed: Changed,
}

impl Held {
    /// After a change: the tracker is read again (and waited for), then what hangs off it.
    pub async fn refresh(self) {
        if let Some(path) = self.path.try_get_untracked().flatten() {
            match web::get::<Tracker>(&path).await {
                Ok(data) => {
                    let _ = self.query.error.try_set(None);
                    let _ = self.query.data.try_set(Some(Arc::new(data)));
                }
                Err(error) => {
                    let _ = self.query.error.try_set(Some(error));
                }
            }
        }
        self.chances.refetch();
        let _ = self.changed.0.try_update(|v| *v += 1);
    }
}
