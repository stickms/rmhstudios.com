//! What the page needs of the browser that the kit has not: its address (the app's pages are one document), Enter in a
//! field, the clipboard, the software keyboard's height and the timer's notification.

use kit::Cx;

use super::Msg;

/// Listens for as long as the page lasts, and says where it is.
#[cfg(target_arch = "wasm32")]
pub fn begin(cx: &mut Cx<Msg>) {
    cx.outside(browser::begin);
}
#[cfg(not(target_arch = "wasm32"))]
pub fn begin(_: &mut Cx<Msg>) {}

/// Shows `path` in the address bar, as a new entry or in place of this one.
pub fn address(cx: &mut Cx<Msg>, path: String, replace: bool) {
    #[cfg(target_arch = "wasm32")]
    cx.outside(move |_| browser::address(&path, replace));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (cx, path, replace);
}

/// Back to where the reader was, or to `href` if they came from nowhere here.
pub fn back(cx: &mut Cx<Msg>, href: &'static str) {
    #[cfg(target_arch = "wasm32")]
    cx.outside(move |_| browser::back(href));
    #[cfg(not(target_arch = "wasm32"))]
    cx.go(href);
}

pub fn title(cx: &mut Cx<Msg>, title: &'static str) {
    #[cfg(target_arch = "wasm32")]
    cx.outside(move |_| kit::browser::document().set_title(&[title, " | RMH Studios"].concat()));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (cx, title);
}

/// Copies an invite to `path` of this site.
pub fn copy_link(cx: &mut Cx<Msg>, path: String) {
    #[cfg(target_arch = "wasm32")]
    cx.outside(move |_| {
        let window = kit::browser::window();
        let origin = window.location().origin().unwrap_or_default();
        let _ = window.navigator().clipboard().write_text(&[origin, path].concat());
    });
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (cx, path);
}

/// Keeps a chat that is read at its end there when a line is added: asked before the line is on the page.
pub fn follow_chat(cx: &mut Cx<Msg>) {
    #[cfg(target_arch = "wasm32")]
    cx.outside(|_| browser::follow_chat());
    #[cfg(not(target_arch = "wasm32"))]
    let _ = cx;
}

/// The one notification of the running timer: its words and where a press on it goes, or none.
pub fn activity(cx: &mut Cx<Msg>, shown: Option<(String, String, String)>) {
    #[cfg(target_arch = "wasm32")]
    cx.outside(move |_| wasm_bindgen_futures::spawn_local(browser::activity(shown)));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (cx, shown);
}

pub fn visible() -> bool {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::document().visibility_state() == web_sys::VisibilityState::Visible;
    #[cfg(not(target_arch = "wasm32"))]
    true
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::Cell;

    use kit::Say;
    use kit::browser::{document, window};
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    use super::super::Msg;

    thread_local! {
        /// How many addresses of this page lie behind.
        static DEPTH: Cell<u32> = const { Cell::new(0) };
    }

    fn on(target: &web_sys::EventTarget, kind: &str, heard: impl FnMut(web_sys::Event) + 'static) {
        let heard = Closure::<dyn FnMut(web_sys::Event)>::new(heard).into_js_value();
        let _ = target.add_event_listener_with_callback(kind, heard.unchecked_ref());
    }

    fn here() -> Msg {
        let location = window().location();
        Msg::Went {
            path: location.pathname().unwrap_or_default(),
            search: location.search().unwrap_or_default().trim_start_matches('?').to_owned(),
        }
    }

    pub fn begin(say: Say<Msg>) {
        let popped = say.clone();
        on(&window(), "popstate", move |_| {
            DEPTH.set(DEPTH.get().saturating_sub(1));
            popped(here());
        });
        let entered = say.clone();
        on(&document(), "keydown", move |event| {
            let key: &web_sys::KeyboardEvent = event.unchecked_ref();
            if key.key() != "Enter" || key.is_composing() {
                return;
            }
            let field = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok());
            let msg = field.and_then(|field| field.get_attribute("data-enter"));
            if let Some(msg) = msg.and_then(|msg| kit::json::read(&msg)) {
                event.prevent_default();
                entered(msg);
            }
        });
        // A link to another page of this app stays in this document, unless the reader asked for a tab.
        let pressed = say.clone();
        on(&document(), "click", move |event| {
            let click: &web_sys::MouseEvent = event.unchecked_ref();
            if click.button() != 0 || click.meta_key() || click.ctrl_key() || click.shift_key() || click.alt_key() {
                return;
            }
            let from = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok());
            let link = from.and_then(|from| from.closest("a[data-nav]").ok().flatten());
            if let Some(path) = link.and_then(|link| link.get_attribute("href")) {
                event.prevent_default();
                address(&path, false);
                pressed(here());
            }
        });
        // A picture that does not load says so (it does not bubble: heard on the way down).
        let broke = say.clone();
        let heard = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            let target = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok());
            if let Some(src) = target.filter(|t| t.has_attribute("data-embed")).and_then(|t| t.get_attribute("src")) {
                broke(Msg::Room(super::super::room::Msg::Broke(src)));
            }
        })
        .into_js_value();
        let _ = document().add_event_listener_with_callback_and_bool("error", heard.unchecked_ref(), true);
        keyboard();
        say(here());
    }

    pub fn address(path: &str, replace: bool) {
        let Ok(history) = window().history() else { return };
        let _ = if replace {
            history.replace_state_with_url(&JsValue::NULL, "", Some(path))
        } else {
            DEPTH.set(DEPTH.get() + 1);
            history.push_state_with_url(&JsValue::NULL, "", Some(path))
        };
    }

    pub fn back(href: &str) {
        let own = window().location().origin().unwrap_or_default();
        if DEPTH.get() > 0 || !own.is_empty() && document().referrer().starts_with(&own) {
            if let Ok(history) = window().history() {
                let _ = history.back();
            }
        } else {
            let _ = window().location().assign(href);
        }
    }

    pub fn follow_chat() {
        let Ok(logs) = document().query_selector_all("[data-chat-log]") else { return };
        for log in (0..logs.length()).filter_map(|i| logs.item(i)?.dyn_into::<web_sys::Element>().ok()) {
            if log.scroll_height() - log.scroll_top() - log.client_height() < 100 {
                let then = Closure::once_into_js(move || log.set_scroll_top(log.scroll_height()));
                let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(then.unchecked_ref(), 0);
            }
        }
    }

    /// `useKeyboardInset`: `.app-viewport` ends where the software keyboard begins.
    fn keyboard() {
        let get = |on: &JsValue, name: &str| js_sys::Reflect::get(on, &name.into()).ok();
        let Some(visual) = get(&window(), "visualViewport").filter(|v| v.is_object()) else { return };
        let measured = visual.clone();
        let measure = move |_: web_sys::Event| {
            let number = |name: &str| get(&measured, name).and_then(|v| v.as_f64());
            let Some(root) = document().document_element() else { return };
            let layout = f64::from(root.client_height());
            let height = number("height").unwrap_or(0.0);
            let covered = layout - (height + number("offsetTop").unwrap_or(0.0));
            let zoomed = number("scale").unwrap_or(1.0) > 1.01;
            let inset = if zoomed || height <= 0.0 || covered < 100.0 { 0.0 } else { covered.round() };
            let style = root.unchecked_ref::<web_sys::HtmlElement>().style();
            let _ = if inset == 0.0 {
                style.remove_property("--kb-inset").map(drop)
            } else {
                style.set_property("--kb-inset", &[inset.to_string().as_str(), "px"].concat())
            };
        };
        let target: web_sys::EventTarget = visual.unchecked_into();
        on(&target, "resize", measure.clone());
        on(&target, "scroll", measure);
    }

    /// `showActivity` and `clearActivity` (`lib/access/activity.ts`).
    pub async fn activity(shown: Option<(String, String, String)>) {
        const TAG: &str = "rmh-activity";
        let get = |on: &JsValue, name: &str| js_sys::Reflect::get(on, &name.into()).ok();
        let navigator: JsValue = window().navigator().into();
        let Some(workers) = get(&navigator, "serviceWorker").filter(|w| w.is_object()) else { return };
        if get(&window(), "Notification").is_none_or(|n| n.is_undefined()) {
            return;
        }
        let workers: web_sys::ServiceWorkerContainer = workers.unchecked_into();
        let Ok(found) = wasm_bindgen_futures::JsFuture::from(workers.get_registration()).await else { return };
        let Ok(registration) = found.dyn_into::<web_sys::ServiceWorkerRegistration>() else { return };
        let Some((title, body, url)) = shown else {
            let Ok(wanted) = js_sys::JSON::parse(&["{\"tag\":\"", TAG, "\"}"].concat()) else { return };
            let Some(ask) = get(&registration, "getNotifications").and_then(|f| f.dyn_into::<js_sys::Function>().ok())
            else {
                return;
            };
            let Ok(promise) = ask.call1(&registration, &wanted) else { return };
            let Ok(all) = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(promise)).await else { return };
            for one in js_sys::Array::from(&all).iter() {
                one.unchecked_into::<web_sys::Notification>().close();
            }
            return;
        };
        if web_sys::Notification::permission() != web_sys::NotificationPermission::Granted {
            return;
        }
        let options = web_sys::NotificationOptions::new();
        options.set_body(&body);
        options.set_tag(TAG);
        options.set_icon("/images/icons/icon-192.png");
        options.set_silent(Some(true));
        options.set_require_interaction(true);
        let data = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&data, &"url".into(), &url.into());
        options.set_data(&data);
        let _ = registration.show_notification_with_options(&title, &options);
    }
}
