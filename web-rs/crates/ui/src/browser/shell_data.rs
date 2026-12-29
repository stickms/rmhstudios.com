//! `/assets/rs/shell.json` (`scripts/web-rs/data.ts`): the catalogue, the editions and the fonts, asked for once.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde::Deserialize;

use super::api;

#[derive(Deserialize)]
pub struct ShellData {
    pub pages: Vec<Destination>,
    pub games: Vec<Entry>,
    pub apps: Vec<Entry>,
    pub styles: Vec<Style>,
    pub fonts: Fonts,
    /// Each font's stylesheet, "" for one the site's own sheet carries.
    pub sheets: HashMap<String, String>,
}

#[derive(Deserialize)]
pub struct Destination {
    pub id: String,
    pub title: String,
    pub href: String,
    pub icon: String,
    pub keywords: String,
    pub member: bool,
}

#[derive(Deserialize)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub href: String,
    pub keywords: String,
}

#[derive(Deserialize)]
pub struct Style {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub group: String,
    pub bg: String,
}

#[derive(Deserialize)]
pub struct Fonts {
    pub defaults: HashMap<String, String>,
    pub text: Vec<String>,
    pub mono: Vec<String>,
}

pub async fn load() -> Option<Rc<ShellData>> {
    thread_local!(static HELD: RefCell<Option<Rc<ShellData>>> = const { RefCell::new(None) });
    if let Some(data) = HELD.with_borrow(Clone::clone) {
        return Some(data);
    }
    let data = Rc::new(api::get::<ShellData>("/assets/rs/shell.json").await.ok()?);
    HELD.set(Some(data.clone()));
    Some(data)
}
