//! Signing out (`components/settings/useDeviceSignOut.tsx`, `UnsentWorkDialog.tsx`, `lib/device-data/sign-out.ts`). A
//! member who asked for this device to be cleared has it cleared first, and is asked what to do with work that exists
//! only here.

use super::menu::MenuState;
#[cfg(feature = "hydrate")]
use crate::i18n::use_t;

/// What a click on "Sign out" does, in `menu` if it is in one.
pub fn begin(menu: Option<MenuState>) {
    #[cfg(feature = "hydrate")]
    {
        use crate::browser::device_data;
        if BUSY.replace(true) {
            return;
        }
        leptos::task::spawn_local(async move {
            if device_data::clears_on_sign_out() {
                let unsent = device_data::unsent().await;
                if unsent.any() {
                    // The question takes the menu's place, and hands focus back to its trigger.
                    if let Some(menu) = menu {
                        menu.close();
                    }
                    ask(unsent, menu.and_then(MenuState::anchor));
                    return;
                }
                device_data::clear(false).await;
            }
            end_session().await;
        });
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = menu;
}

#[cfg(feature = "hydrate")]
thread_local!(static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Asks about work that would be lost, then signs out unless they would rather not.
#[cfg(feature = "hydrate")]
fn ask(unsent: crate::browser::device_data::Unsent, back: Option<leptos::web_sys::Element>) {
    let t = use_t("device-data");
    let (projects, samples, drafts) = (unsent.projects, unsent.samples, unsent.drafts);
    let lines = [
        (projects > 0)
            .then(|| t.count("unsent-projects", "{{count}} Studio project", "{{count}} Studio projects", projects)),
        (samples > 0)
            .then(|| t.count("unsent-samples", "{{count}} Studio sample", "{{count}} Studio samples", samples)),
        (drafts > 0).then(|| t.count("unsent-drafts", "{{count}} unsent draft", "{{count}} unsent drafts", drafts)),
    ];
    let lines: Vec<_> = lines.into_iter().flatten().map(String::from).collect();
    // The dialog hands focus back to what had it.
    if let Some(back) = back {
        crate::browser::dom::focus(&back);
    }
    leptos::task::spawn_local(async move {
        let answer = match crate::browser::lazy::unsent_work(lines).await {
            Ok(answer) => answer.await,
            Err(_) => None,
        };
        let Some(delete) = answer else { return BUSY.set(false) };
        crate::browser::device_data::clear(delete).await;
        end_session().await;
    });
}

#[cfg(feature = "hydrate")]
async fn end_session() {
    use crate::browser::{api, storage};
    let out = api::send::<serde_json::Value>("POST", "/api/auth/sign-out", &serde_json::json!({})).await;
    if out.is_err() {
        // The next click tries again.
        BUSY.set(false);
        return;
    }
    // Other tabs are told as Better Auth tells them.
    let seconds = ((js_sys::Date::now() / 1000.0) as u64).to_string();
    let told = [r#"{"event":"session","data":{"trigger":"signout"},"timestamp":"#, &seconds, "}"].concat();
    storage::write("better-auth.message", &told);
    // A page restored from the back/forward cache can sign out again.
    BUSY.set(false);
    let _ = leptos::prelude::window().location().assign("/");
}
