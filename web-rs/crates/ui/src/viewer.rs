//! Who the page is drawn for. A page drawn for everyone has a viewer with no user.

use leptos::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Viewer {
    pub user: Option<User>,
    /// The sidebar as they arranged it, and the tools they pinned. None before they saved any.
    pub layout: Option<Layout>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub name: Option<String>,
    pub image: Option<String>,
    pub handle: Option<String>,
    pub username: Option<String>,
    #[serde(default)]
    pub is_admin: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub sidebar: serde_json::Value,
    #[serde(default)]
    pub tool_pins: Vec<String>,
}

pub fn use_viewer() -> StoredValue<Viewer> {
    expect_context::<StoredValue<Viewer>>()
}

/// The member the page is drawn for.
pub fn use_user() -> Option<User> {
    use_viewer().with_value(|viewer| viewer.user.clone())
}
