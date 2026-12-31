//! What the cards take from the React app's modules (`scripts/web-rs/bridge.ts`): the catalog and the copy of the
//! section cards.

use std::collections::HashMap;

use serde::Deserialize;

use crate::chrome::Stat;

#[derive(Clone, Default, Deserialize)]
pub struct Data {
    /// `STATIC_CARDS`.
    pub statics: Vec<StaticCard>,
    /// The figures a section draws from the catalog, by its file.
    pub stats: HashMap<String, Vec<Stat>>,
    /// `STATIC_CARD_INDEX`: a path and its card's file.
    pub index: Vec<(String, String)>,
    /// `cardVersionFor`, for every file and kind that is named, and `OG_CARD_VERSION` under the empty name.
    pub versions: HashMap<String, String>,
    pub games: Vec<Entry>,
    pub apps: Vec<Entry>,
}

#[derive(Clone, Default, Deserialize)]
pub struct StaticCard {
    pub path: String,
    pub file: String,
    pub eyebrow: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub stats: Option<Vec<Stat>>,
    #[serde(default)]
    pub art: Option<String>,
    #[serde(default)]
    pub gallery: Option<String>,
}

/// A game or an app.
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub image_path: Option<String>,
    pub og_image_path: Option<String>,
    pub status: Option<String>,
    pub href: String,
    pub hidden: bool,
    pub unlisted: bool,
}

fn clean(path: &str) -> &str {
    let path = path.split(['?', '#']).next().unwrap_or("");
    let path = path.trim_end_matches('/');
    if path.is_empty() { "/" } else { path }
}

/// The entry of `list` that answers for `path`: the longest match.
fn longest<'a, T>(list: &'a [T], path: &str, at: impl Fn(&T) -> &str) -> Option<&'a T> {
    let path = clean(path);
    if path == "/" {
        return list.iter().find(|entry| at(entry) == "/");
    }
    let answers = |entry: &&T| {
        let of = at(entry);
        of != "/" && path.strip_prefix(of).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    // The first of the longest, as a stable sort has it.
    list.iter().filter(answers).rev().max_by_key(|entry| at(entry).len())
}

impl Data {
    pub fn static_card_for(&self, path: &str) -> Option<&StaticCard> {
        longest(&self.statics, path, |card| &card.path)
    }

    pub fn static_card(&self, file: &str) -> Option<&StaticCard> {
        self.statics.iter().find(|card| card.file == file)
    }

    pub fn file_for(&self, path: &str) -> Option<&str> {
        longest(&self.index, path, |(of, _)| of).map(|(_, file)| file.as_str())
    }

    pub fn version(&self, name: &str) -> &str {
        self.versions.get(name).or_else(|| self.versions.get("")).map_or("", String::as_str)
    }

    /// `staticCardImageFor`.
    pub fn image_for(&self, file: &str) -> String {
        if file == "default" {
            format!("/images/og/default.png?v={}", self.version(""))
        } else {
            format!("/api/og/section/{file}?v={}", self.version(file))
        }
    }

    pub fn game(&self, id: &str) -> Option<&Entry> {
        self.games.iter().find(|entry| entry.id == id)
    }

    pub fn app(&self, id: &str) -> Option<&Entry> {
        self.apps.iter().find(|entry| entry.id == id)
    }

    /// The key art of the catalog entry a path is about.
    pub fn catalog_art(&self, path: &str) -> Option<&str> {
        let segments: Vec<&str> = path.split('/').collect();
        // Only under the catalog's own addresses: `/rmh-fashion/studio` is not the app called Studio.
        let listed = ["/games/", "/builds/", "/discord/"].iter().any(|head| path.starts_with(head));
        self.games
            .iter()
            .chain(&self.apps)
            .find(|entry| {
                entry.href == path
                    || path.strip_prefix(&entry.href).is_some_and(|rest| rest.starts_with('/'))
                    || listed && segments.contains(&entry.id.as_str())
            })?
            .image_path
            .as_deref()
    }
}
