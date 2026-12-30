use leptos::prelude::*;
use site_ui::address::Address;

use crate::query::Cache;

pub const READY: bool = false;

pub fn asks(_: &Address) -> Vec<String> {
    Vec::new()
}

pub fn member_asks(_: &Address) -> Vec<String> {
    Vec::new()
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    None
}

#[component]
pub fn PracticePage() -> impl IntoView {
    view! {}
}
