//! Light or dark, kept on this device (`useMedMode.ts`). The pre-paint script applies a stored choice before the first
//! paint; the sheet follows the system otherwise. Here: the switch, and following the system while nothing is stored.

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use crate::web;

const KEY: &str = "rmh-medschool-mode";

/// Whether the app is dark now; None until the page is on.
#[derive(Clone, Copy)]
pub struct Mode(RwSignal<Option<bool>>);

fn stored() -> Option<bool> {
    let value: serde_json::Value = serde_json::from_str(&web::stored(KEY)?).ok()?;
    value.get("dark")?.as_bool()
}

fn paint(dark: bool) {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        let Some(root) = leptos::prelude::document().document_element() else { return };
        let _ = root.set_attribute("data-app-dark", if dark { "1" } else { "0" });
        let style = root.unchecked_ref::<web_sys::HtmlElement>().style();
        // The grounds of `/med` in `APP_ROUTE_THEME_BG` (`stores/themeStore.ts`).
        let _ = style.set_property("background-color", if dark { "#1b1e2a" } else { "#f6f1e7" });
        let _ = style.set_property("color-scheme", if dark { "dark" } else { "light only" });
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = dark;
    }
}

impl Mode {
    pub(crate) fn provide() {
        let mode = Mode(RwSignal::new(None));
        Effect::new(move || {
            web::watch_media("(prefers-color-scheme: dark)", move |system| {
                let dark = stored().unwrap_or(system);
                paint(dark);
                mode.0.set(Some(dark));
            });
        });
        provide_context(mode);
    }
}

/// The bar's switch.
#[component]
pub fn ThemeToggle() -> impl IntoView {
    let Mode(mode) = expect_context::<Mode>();
    let toggle = move |_| {
        let Some(dark) = mode.get_untracked() else { return };
        web::store(KEY, Some(if dark { r#"{"dark":false}"# } else { r#"{"dark":true}"# }));
        paint(!dark);
        mode.set(Some(!dark));
    };
    view! {
        <button
            type="button"
            class="medapp-round"
            aria-label=use_t("medschools").s("shell-theme-label", "Dark mode")
            aria-pressed=move || mode.get().map(|dark| dark.to_string())
            on:click=toggle
        >
            {move || icon(if mode.get() == Some(true) { Icon::Sun } else { Icon::Moon }, "size-4.5")}
        </button>
    }
}
