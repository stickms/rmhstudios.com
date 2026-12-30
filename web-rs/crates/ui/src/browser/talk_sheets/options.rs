//! What a conversation is set to, and what has been shared in it (`components/chat-plus/{ChatOptionsSheet,
//! ChatFoldersSection,SharedMediaPanel}.tsx`): the timer and the theme are both people's, the rest the reader's own.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement};

use super::{Done, failed, pressed, sheet, value};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, esc};
use crate::browser::lazy::Chat;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::Dialog;

struct Held {
    dialog: Dialog,
    chat: Chat,
    meta: RefCell<Value>,
    folders: RefCell<Vec<Value>>,
    done: Done,
}

type State = Rc<Held>;

fn base(state: &State, rest: &str) -> String {
    state.chat.path(rest)
}

fn panel(state: &State) -> Option<Element> {
    dom::find(state.dialog.content(), ".talk-panel")
}

fn choice(at: &str, said: &str, chosen: bool) -> String {
    ["<option value=\"", at, if chosen { "\" selected>" } else { "\">" }, &esc(said), "</option>"].concat()
}

fn select(label: &str, name: &str, options: &str) -> String {
    [
        "<label class=\"talk-set\"><span>",
        &esc(label),
        "</span><select class=\"surface-field\" data-set=\"",
        name,
        "\">",
        options,
        "</select></label>",
    ]
    .concat()
}

fn switch(label: &str, set: &str, at: &str, on: bool, off: bool) -> String {
    [
        "<label class=\"talk-set\"><span>",
        &esc(label),
        "</span><input type=\"checkbox\" role=\"switch\" data-set=\"",
        set,
        "\" data-at=\"",
        &esc(at),
        if on { "\" checked" } else { "\"" },
        if off { " disabled></label>" } else { "></label>" },
    ]
    .concat()
}

fn section(title: &str, help: &str, body: &str) -> String {
    ["<section><h3>", &esc(title), "</h3><p>", &esc(help), "</p>", body, "</section>"].concat()
}

fn settings(state: &State) {
    let t = use_t("f-messaging");
    let Some(panel) = panel(state) else { return };
    let meta = state.meta.borrow();
    let timer = meta["disappearAfterSec"].as_u64().unwrap_or_default();
    let times: String = [
        (0, t.s("disappear-off", "Off")),
        (3600, t.s("disappear-1h", "1 hour")),
        (86_400, t.s("disappear-1d", "1 day")),
        (604_800, t.s("disappear-7d", "7 days")),
    ]
    .iter()
    .map(|(at, said)| choice(&at.to_string(), said, *at == timer))
    .collect();
    let theme = meta["themeKey"].as_str().unwrap_or_default();
    let (accent, paper) = theme.split_once('.').unwrap_or(("default", "none"));
    let accents: String = [
        ("default", t.s("accent-default", "Default")),
        ("success", t.s("accent-success", "Green")),
        ("warning", t.s("accent-warning", "Amber")),
        ("danger", t.s("accent-danger", "Red")),
        ("mono", t.s("accent-mono", "Mono")),
    ]
    .iter()
    .map(|(at, said)| choice(at, said, *at == accent))
    .collect();
    let papers: String = [
        ("none", t.s("wallpaper-none", "None")),
        ("aurora", t.s("wallpaper-aurora", "Aurora")),
        ("dusk", t.s("wallpaper-dusk", "Dusk")),
        ("paper", t.s("wallpaper-paper", "Paper")),
        ("dots", t.s("wallpaper-dots", "Dots")),
        ("grid", t.s("wallpaper-grid", "Grid")),
    ]
    .iter()
    .map(|(at, said)| choice(at, said, *at == paper))
    .collect();
    let mut html = section(
        t.s("disappear-title", "Disappearing messages"),
        t.s("disappear-help", "New messages are hidden and deleted after this long. Anyone in the chat can change it, and the chat is told when they do."),
        &select(t.s("disappear-title", "Disappearing messages"), "timer", &times),
    );
    html += &section(
        t.s("theme-title", "Theme"),
        t.s("theme-help", "Everyone in this chat sees the same accent and wallpaper."),
        &[
            select(t.s("theme-accent", "Accent"), "accent", &accents),
            select(t.s("theme-wallpaper", "Wallpaper"), "paper", &papers),
        ]
        .concat(),
    );
    if !state.chat.group && meta["isSelf"] != true {
        let reason = || {
            let r = use_t("read-receipts");
            [
                "<p>",
                &esc(r.s("account-off", "Off for all conversations in Settings > Privacy.")),
                " <a href=\"/settings/privacy\">",
                &esc(r.s("account-off-link", "Change it")),
                "</a></p>",
            ]
            .concat()
        };
        let one = |label: &str, account: &str, own: &str| {
            let allowed = meta["account"][account] == true;
            let on = allowed && meta["prefs"][own] != true;
            let why = if allowed { String::new() } else { reason() };
            switch(label, own, "", on, !allowed) + &why
        };
        html += &section(
            t.s("privacy-title", "Receipts and typing"),
            t.s(
                "privacy-help",
                "These work both ways: if you turn one off here, you also stop seeing it from the other person.",
            ),
            &[
                one(t.s("privacy-receipts", "Read receipts"), "readReceipts", "hideReceipts"),
                one(t.s("privacy-typing", "Typing indicators"), "typingIndicators", "hideTyping"),
            ]
            .concat(),
        );
    }
    let key = [state.chat.kind(), ":", &state.chat.id].concat();
    let mut folders: String = state
        .folders
        .borrow()
        .iter()
        .map(|folder| {
            let name = folder["name"].as_str().unwrap_or_default();
            let held = folder["scopeKeys"].as_array().is_some_and(|keys| keys.iter().any(|k| k == key.as_str()));
            let label = t.with("folder-toggle", "Include this chat in {{name}}", &[("name", &name)]);
            switch(&label, "folder", folder["id"].as_str().unwrap_or_default(), held, false)
        })
        .collect();
    folders += &[
        "<form class=\"talk-new-folder\"><label class=\"talk-form-field\"><span>",
        &esc(t.s("folder-new-label", "New folder name")),
        "</span><input type=\"text\" dir=\"auto\" class=\"surface-field\" maxlength=\"40\" placeholder=\"",
        &esc(t.s("folder-new-placeholder", "New folder, e.g. Friends")),
        "\"></label>",
        &super::button(false, "folder", t.s("folder-create", "Create")),
        "</form>",
    ]
    .concat();
    html += &section(
        t.s("folders-title", "Folders"),
        t.s("folders-help", "Only you see your folders. They appear as tabs above your chats."),
        &folders,
    );
    drop(meta);
    panel.set_inner_html(&html);
}

async fn save(state: State, method: &'static str, body: Value) {
    match api::send::<Value>(method, &base(&state, "/settings"), &body).await {
        Ok(_) => {
            {
                let mut meta = state.meta.borrow_mut();
                for (key, value) in body.as_object().into_iter().flatten() {
                    match key.as_str() {
                        "hideReceipts" | "hideTyping" => meta["prefs"][key.as_str()] = value.clone(),
                        _ => meta[key.as_str()] = value.clone(),
                    }
                }
            }
            (state.done)();
        }
        Err(error) => {
            failed(error, use_t("f-messaging").s("settings-save-failed", "Could not save that setting"));
            // The control says again what is so.
            settings(&state);
        }
    }
}

async fn folder(state: State, id: String, member: bool) {
    let path = ["/api/chat-folders/", &segment(&id), "/items"].concat();
    let body = json!({ "chat": { "kind": state.chat.kind(), "id": state.chat.id }, "member": member });
    if let Err(error) = api::send::<Value>("PUT", &path, &body).await {
        failed(error, use_t("f-messaging").s("folder-failed", "Could not update the folder"));
    }
    load_folders(&state).await;
}

async fn load_folders(state: &State) {
    if let Ok(said) = api::get::<Value>("/api/chat-folders").await {
        *state.folders.borrow_mut() = said["folders"].as_array().cloned().unwrap_or_default();
    }
    settings(state);
}

fn new_folder(state: &State) {
    let Some(panel) = panel(state) else { return };
    let name = value(&panel, ".talk-new-folder input").trim().to_owned();
    if name.is_empty() {
        if let Some(input) = dom::find::<Element>(&panel, ".talk-new-folder input") {
            dom::focus(&input);
        }
        return;
    }
    let state = state.clone();
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/chat-folders", &json!({ "name": name })).await {
            // A folder made here starts with this chat in it.
            Ok(said) => folder(state, said["folder"]["id"].as_str().unwrap_or_default().to_owned(), true).await,
            Err(error) => failed(error, use_t("f-messaging").s("folder-failed", "Could not update the folder")),
        }
    });
}

/// A page of the media or the links, after what is already shown.
fn shared(state: &State, links: bool, cursor: Option<String>) {
    let t = use_t("f-messaging");
    let tab = if links { "links" } else { "media" };
    let mut path = base(state, "/media?tab=");
    path += tab;
    if let Some(cursor) = &cursor {
        path += "&cursor=";
        path += &segment(cursor);
    }
    let Some(panel) = panel(state) else { return };
    if cursor.is_none() {
        panel.set_inner_html(&["<p>", &esc(t.s("loading", "Loading…")), "</p>"].concat());
    }
    let state = state.clone();
    spawn_local(async move {
        let answer = api::get::<Value>(&path).await;
        // Another tab was chosen meanwhile.
        let selected = ["[role=tab][data-tab=", tab, "][aria-selected=true]"].concat();
        if dom::find::<Element>(state.dialog.content(), &selected).is_none() {
            return;
        }
        let Ok(said) = answer else {
            let wrong = t.s("media-error", "Could not load this right now.");
            panel.set_inner_html(&["<p role=\"alert\">", &esc(wrong), "</p>"].concat());
            return;
        };
        let rows: String = said["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| {
                let url = esc(item["url"].as_str().unwrap_or_default());
                if links {
                    [
                        "<li><a dir=\"ltr\" href=\"",
                        &url,
                        "\" target=\"_blank\" rel=\"noopener noreferrer nofollow\">",
                        &url,
                        "</a></li>",
                    ]
                    .concat()
                } else if item["type"] == "voice" {
                    let label = esc(t.s("media-voice", "Voice note"));
                    [
                        "<li class=\"talk-shared-wide\"><audio controls preload=\"none\" aria-label=\"",
                        &label,
                        "\" src=\"",
                        &url,
                        "\"></audio></li>",
                    ]
                    .concat()
                } else {
                    let label = esc(t.s("media-alt", "Shared image"));
                    [
                        "<li><a href=\"",
                        &url,
                        "\" target=\"_blank\" rel=\"noopener\"><img src=\"",
                        &url,
                        "\" alt=\"",
                        &label,
                        "\" loading=\"lazy\" width=\"96\" height=\"96\"></a></li>",
                    ]
                    .concat()
                }
            })
            .collect();
        if cursor.is_none() {
            let body = if rows.is_empty() {
                let none = if links {
                    t.s("links-empty", "No links have been shared yet.")
                } else {
                    t.s("media-empty", "No photos, GIFs or voice notes have been shared yet.")
                };
                ["<p>", &esc(none), "</p>"].concat()
            } else {
                ["<ul class=\"talk-shared talk-shared--", tab, "\"></ul>"].concat()
            };
            panel.set_inner_html(&body);
        }
        if let Some(more) = dom::find::<Element>(&panel, "[data-act=more]") {
            more.remove();
        }
        if let Some(list) = dom::find::<Element>(&panel, ".talk-shared") {
            let _ = list.insert_adjacent_html("beforeend", &rows);
        }
        if let Some(next) = said["nextCursor"].as_str() {
            let more = super::button(false, "more", t.s("media-load-more", "Load more"));
            let _ = panel.insert_adjacent_html("beforeend", &more);
            if let Some(more) = dom::find::<Element>(&panel, "[data-act=more]") {
                let _ = more.set_attribute("data-next", next);
                let _ = more.set_attribute("data-links", if links { "1" } else { "" });
            }
        }
    });
}

fn choose(state: &State, tab: &str) {
    for button in dom::all::<Element>(state.dialog.content(), "[role=tab]") {
        let on = button.get_attribute("data-tab").as_deref() == Some(tab);
        let _ = button.set_attribute("aria-selected", if on { "true" } else { "false" });
    }
    match tab {
        "settings" => settings(state),
        _ => shared(state, tab == "links", None),
    }
}

pub fn open(chat: Chat, done: Done) {
    let t = use_t("f-messaging");
    let tabs: String = [
        ("settings", Icon::SlidersHorizontal, t.s("tab-settings", "Settings")),
        ("media", Icon::ImagePlus, t.s("tab-media", "Media")),
        ("links", Icon::Link2, t.s("tab-links", "Links")),
    ]
    .iter()
    .map(|(tab, icon, said)| {
        [
            "<button type=\"button\" role=\"tab\" data-act=\"tab\" data-tab=\"",
            tab,
            if *tab == "settings" { "\" aria-selected=\"true\">" } else { "\" aria-selected=\"false\">" },
            &markup(*icon, "size-4"),
            "<span>",
            &esc(said),
            "</span></button>",
        ]
        .concat()
    })
    .collect();
    let body = [
        "<div class=\"talk-tabs\" role=\"tablist\" aria-label=\"",
        &esc(t.s("options-tabs", "Chat options sections")),
        "\">",
        &tabs,
        "</div><div class=\"talk-panel\" role=\"tabpanel\"><p>",
        &esc(t.s("loading", "Loading…")),
        "</p></div>",
    ]
    .concat();
    let about = t.s("options-description", "These apply to everyone in this chat unless noted.");
    let Some(dialog) = sheet(t.s("options-title", "Chat options"), about, &body) else { return };
    let state =
        Rc::new(Held { dialog: dialog.clone(), chat, meta: RefCell::default(), folders: RefCell::default(), done });
    let held = state.clone();
    spawn_local(async move {
        match api::get::<Value>(&base(&held, "/meta")).await {
            Ok(meta) => {
                *held.meta.borrow_mut() = meta;
                load_folders(&held).await;
            }
            Err(error) => failed(error, use_t("f-messaging").s("media-error", "Could not load this right now.")),
        }
    });
    let held = state.clone();
    dialog.on("click", move |_, event| {
        let Some((act, at)) = pressed(&event) else { return };
        match act.as_str() {
            "tab" => choose(&held, &at.get_attribute("data-tab").unwrap_or_default()),
            "more" => {
                let links = at.get_attribute("data-links").is_some_and(|l| !l.is_empty());
                let next = at.get_attribute("data-next");
                let _ = at.set_attribute("disabled", "");
                shared(&held, links, next);
            }
            // Stops the form sending itself as well: Enter in the field presses this button.
            "folder" => {
                event.prevent_default();
                new_folder(&held);
            }
            _ => {}
        }
    });
    let held = state.clone();
    dialog.on("submit", move |_, event| {
        event.prevent_default();
        new_folder(&held);
    });
    let held = state;
    dialog.on("change", move |content, event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(set) = at.get_attribute("data-set") else { return };
        let checked = at.dyn_ref::<HtmlInputElement>().is_some_and(HtmlInputElement::checked);
        let chosen = at.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default();
        let state = held.clone();
        match set.as_str() {
            "timer" => {
                let seconds = chosen.parse::<u64>().ok().filter(|s| *s > 0);
                spawn_local(save(state, "PATCH", json!({ "disappearAfterSec": seconds })));
            }
            "accent" | "paper" => {
                let accent = value(content, "[data-set=accent]");
                let paper = value(content, "[data-set=paper]");
                let key = (accent != "default" || paper != "none").then(|| [&accent, ".", &paper].concat());
                spawn_local(save(state, "PATCH", json!({ "themeKey": key })));
            }
            "hideReceipts" => spawn_local(save(state, "PUT", json!({ "hideReceipts": !checked }))),
            "hideTyping" => spawn_local(save(state, "PUT", json!({ "hideTyping": !checked }))),
            "folder" => {
                let id = at.get_attribute("data-at").unwrap_or_default();
                spawn_local(folder(state, id, checked));
            }
            _ => {}
        }
    });
}
