//! A list that comes page by page: what is asked, and what came.

use serde::Deserialize;
use tf2_loadout::loadout::LoadoutSlots;

const PAGE: &str = "24";

#[derive(Clone, Deserialize)]
pub struct Author {
    pub name: String,
}

#[derive(Clone, Deserialize)]
pub struct Origin {
    pub title: String,
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Seen {
    #[default]
    Private,
    Unlisted,
    Public,
}

/// `HudSummary` of `lib/tf2-hud/api-types.ts`, as far as a card shows it.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hud {
    pub id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub visibility: Seen,
    #[serde(default)]
    pub removed: bool,
    pub author: Option<Author>,
    pub fork_of: Option<Origin>,
    #[serde(default)]
    pub like_count: f64,
    #[serde(default)]
    pub fork_count: f64,
    #[serde(default)]
    pub download_count: f64,
}

/// `LoadoutSummary` of `lib/tf2-loadout/api-types.ts`.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loadout {
    pub id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub tf_class: String,
    #[serde(default)]
    pub visibility: Seen,
    #[serde(default)]
    pub removed: bool,
    #[serde(default)]
    pub slots: LoadoutSlots,
    pub author: Option<Author>,
    pub fork_of: Option<Origin>,
    #[serde(default)]
    pub like_count: f64,
    #[serde(default)]
    pub fork_count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

impl<T> Default for Page<T> {
    fn default() -> Self {
        Self { items: Vec::new(), next_cursor: None }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Loading,
    Ready,
    Failed,
}

pub struct Feed<T> {
    pub items: Vec<T>,
    pub state: State,
    pub sort: String,
    pub class: String,
    /// What the field holds, and what of it was asked for: the list waits until the reader stops typing.
    pub query: String,
    pub asked: String,
    cursor: Option<String>,
    /// Counts what was asked: an answer to an older question is late.
    turn: u32,
    keys: u32,
    next: bool,
}

impl<T> Feed<T> {
    pub fn new(sort: &str) -> Self {
        Self {
            items: Vec::new(),
            state: State::Loading,
            sort: sort.into(),
            class: String::new(),
            query: String::new(),
            asked: String::new(),
            cursor: None,
            turn: 0,
            keys: 0,
            next: false,
        }
    }

    /// The number of the question, and its address.
    pub fn ask(&mut self, path: &str, mine: bool, next: bool) -> (u32, String) {
        self.turn += 1;
        self.state = State::Loading;
        self.next = next;
        let pairs = [
            ("mine", if mine { "true" } else { "" }),
            ("sort", &self.sort),
            ("tfClass", &self.class),
            ("q", &self.asked),
            ("cursor", if next { self.cursor.as_deref().unwrap_or_default() } else { "" }),
            ("limit", PAGE),
        ];
        (self.turn, tf2_ui::asking(path, &pairs))
    }

    /// None is no answer.
    pub fn came(&mut self, turn: u32, page: Option<Page<T>>) {
        if turn != self.turn {
            return;
        }
        let Some(page) = page else {
            self.state = State::Failed;
            return;
        };
        if self.next {
            self.items.extend(page.items);
        } else {
            self.items = page.items;
        }
        self.cursor = page.next_cursor;
        self.state = State::Ready;
    }

    pub fn has_more(&self) -> bool {
        self.cursor.is_some() && self.state == State::Ready
    }

    pub fn more_follows(&self) -> bool {
        self.cursor.is_some()
    }

    pub fn sorted(&mut self, sort: &str) -> bool {
        let new = self.sort != sort;
        self.sort = sort.into();
        new
    }

    pub fn of_class(&mut self, class: &str) -> bool {
        let new = self.class != class;
        self.class = class.into();
        new
    }

    pub fn typed(&mut self, text: String) -> u32 {
        self.query = text;
        self.keys += 1;
        self.keys
    }

    /// Whether the reader has stopped typing at something new.
    pub fn settled(&mut self, keys: u32) -> bool {
        if keys != self.keys || self.query.trim() == self.asked {
            return false;
        }
        self.asked = self.query.trim().into();
        true
    }
}
