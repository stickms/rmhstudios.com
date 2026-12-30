//! A group's dialog (`components/feed/group-chat/GroupInfoDialog.tsx` and what it holds): its name, the members and
//! their standing, the reader's notifications, where they were mentioned, the invite links, adding people and leaving.
//! A part of its own. The server says who may do what; a button that is not offered would be refused there too.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement};

use super::api::{self, ApiError};
use super::dom::{self, esc, set_attr};
use super::{lazy, page_locale, window};
use crate::address::segment;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::button::{DEFAULT, PRIMARY, html};

/// `MAX_LIVE_INVITES` and `ADD_BATCH_MAX`.
const LINKS: usize = 5;
const BATCH: usize = 10;
const TYPED: Duration = Duration::from_millis(250);

/// What the page behind does again once the group changed.
type Changed = Rc<dyn Fn()>;

#[derive(Default)]
struct Held {
    group: Value,
    mode: String,
    links: Option<Vec<Value>>,
    mentions: Vec<Value>,
    next: Option<String>,
    /// Found by the search, and picked to be added.
    found: Vec<Value>,
    picked: Vec<Value>,
    searched: u32,
    typing: Option<TimeoutHandle>,
}

struct Info {
    id: String,
    viewer: String,
    dialog: Dialog,
    held: RefCell<Held>,
    changed: Changed,
}

type State = Rc<Info>;

pub fn open(id: String, changed: Changed) {
    let title = use_t("group-chat-admin").s("group-info", "Group info");
    let head =
        ["<div class=\"", dialog::HEADER, "\"><h2 data-dialog-title class=\"t-heading pe-11\">", &esc(title)].concat();
    let body =
        [&head, "</h2></div><div class=\"talk-sheet talk-info\"><p class=\"talk-info__wait\">\u{2026}</p></div>"]
            .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_MD), &body, || {}) else { return };
    let viewer = super::document()
        .query_selector(".talk-pane")
        .ok()
        .flatten()
        .and_then(|p| p.get_attribute("data-viewer"))
        .unwrap_or_default();
    let state = Rc::new(Info { id, viewer, dialog: dialog.clone(), held: RefCell::default(), changed });
    let held = state.clone();
    dialog.on("click", move |_, event| clicked(&held, &event));
    let held = state.clone();
    dialog.on("submit", move |_, event| {
        event.prevent_default();
        rename(&held);
    });
    let held = state.clone();
    dialog.on("change", move |_, event| {
        if let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok())
            && select.get_attribute("data-set").as_deref() == Some("mode")
        {
            notify(&held, select.value());
        }
    });
    let held = state.clone();
    dialog.on("input", move |_, event| {
        if let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
            match input.get_attribute("data-field").as_deref() {
                Some("name") => weigh(&held),
                Some("people") => search(&held, input.value()),
                _ => {}
            }
        }
    });
    spawn_local(load(state, true));
}

fn path(state: &State, rest: &str) -> String {
    ["/api/group-chats/", &segment(&state.id), rest].concat()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn members(state: &State) -> Vec<Value> {
    state.held.borrow().group["members"].as_array().cloned().unwrap_or_default()
}

fn owner(state: &State) -> bool {
    text(&state.held.borrow().group, "ownerId") == state.viewer
}

fn manages(state: &State) -> bool {
    owner(state) || members(state).iter().any(|m| text(m, "id") == state.viewer && m["role"] == "admin")
}

/// What a person goes by: their name, else their handle.
fn called(person: &Value) -> String {
    let name = text(person, "name");
    let handle = text(person, "handle");
    if !name.is_empty() {
        name.to_owned()
    } else if !handle.is_empty() {
        ["@", handle].concat()
    } else {
        use_t("group-chat-admin").s("member", "Member").to_owned()
    }
}

fn failed(error: ApiError) {
    let ours = use_t("group-chat-admin").s("could-not-change", "Could not change the group");
    toast::error(error.message.filter(|m| !m.is_empty()).unwrap_or_else(|| ours.into()));
}

/// Everything, asked again. `all`: the notifications and mentions too, which nothing here but itself changes.
async fn load(state: State, all: bool) {
    let Ok(said) = api::get::<Value>(&path(&state, "?limit=1")).await else {
        let ours = use_t("notifications-inbox").s("messages-load-failed", "Could not load your messages.");
        toast::error(ours);
        state.dialog.close();
        return;
    };
    state.held.borrow_mut().group = said["group"].clone();
    if all {
        let key = segment(&["group:", &state.id].concat()).to_string();
        let pref = api::get::<Value>(&["/api/preferences/conversation?scopeKey=", &key].concat()).await;
        state.held.borrow_mut().mode =
            pref.ok().and_then(|p| p["mode"].as_str().map(str::to_owned)).unwrap_or_default();
    }
    if manages(&state) {
        let links = api::get::<Value>(&path(&state, "/invites")).await;
        state.held.borrow_mut().links = links.ok().and_then(|l| l["invites"].as_array().cloned());
    }
    draw(&state);
    if all {
        mentions(state).await;
    }
}

async fn mentions(state: State) {
    let next = state.held.borrow().next.clone();
    let rest = next.map_or_else(|| "/mentions".to_owned(), |c| ["/mentions?cursor=", &segment(&c)].concat());
    let said = api::get::<Value>(&path(&state, &rest)).await;
    let Some(list) = dom::find::<Element>(state.dialog.content(), ".talk-info__mentions") else { return };
    let t = use_t("group-mentions");
    let Ok(said) = said else {
        list.set_inner_html(
            &[
                "<p>",
                &esc(t.s("mentions-failed", "Could not load your mentions.")),
                "</p>",
                &button(false, "mentions", t.s("retry", "Try again")),
            ]
            .concat(),
        );
        return;
    };
    {
        let mut held = state.held.borrow_mut();
        held.mentions.extend(said["mentions"].as_array().cloned().unwrap_or_default());
        held.next = said["next"].as_str().map(str::to_owned);
    }
    list.set_inner_html(&mentioned(&state));
}

fn mentioned(state: &State) -> String {
    let t = use_t("group-mentions");
    let held = state.held.borrow();
    if held.mentions.is_empty() {
        return ["<p>", &esc(t.s("mentions-empty", "No one has mentioned you here.")), "</p>"].concat();
    }
    let rows: String = held
        .mentions
        .iter()
        .map(|m| {
            [
                "<li><a class=\"talk-info__mention\" href=\"/groups/",
                &esc(&segment(&state.id)),
                "#group-message-",
                &esc(text(m, "messageId")),
                "\" data-act=\"goto\" data-to=\"",
                &esc(text(m, "messageId")),
                "\"><span class=\"talk-card__note\"><bdi>",
                &esc(&called(&m["sender"])),
                "</bdi> \u{b7} ",
                &esc(&day(text(m, "createdAt"))),
                "</span><span dir=\"auto\">",
                &esc(text(m, "snippet")),
                "</span></a></li>",
            ]
            .concat()
        })
        .collect();
    let more =
        if held.next.is_some() { button(false, "mentions", t.s("show-more", "Show more")) } else { String::new() };
    ["<ul>", &rows, "</ul>", &more].concat()
}

fn day(at: &str) -> String {
    let at = js_sys::Date::new(&at.into());
    String::from(at.to_locale_date_string(page_locale().code, &wasm_bindgen::JsValue::UNDEFINED))
}

fn button(primary: bool, act: &str, label: &str) -> String {
    let (variant, class) = if primary { ("primary", PRIMARY) } else { ("default", DEFAULT) };
    html(variant, "default", class, act, &esc(label)).replacen("<button ", "<button type=\"button\" ", 1)
}

fn icon_button(act: &str, icon: Icon, label: &str, at: &str, pressed: Option<bool>) -> String {
    [
        "<button type=\"button\" class=\"talk-icon\" data-act=\"",
        act,
        "\" data-at=\"",
        &esc(at),
        "\" aria-label=\"",
        &esc(label),
        "\" title=\"",
        &esc(label),
        "\"",
        pressed.map_or("", |on| if on { " aria-pressed=\"true\"" } else { " aria-pressed=\"false\"" }),
        ">",
        &markup(icon, "size-5"),
        "</button>",
    ]
    .concat()
}

fn section(title: &str, body: &str) -> String {
    ["<section><h3>", &esc(title), "</h3>", body, "</section>"].concat()
}

fn member_rows(state: &State) -> String {
    let t = use_t("group-chat-admin");
    let admins = use_t("group-admins");
    let (owns, manages) = (owner(state), manages(state));
    let owner_id = text(&state.held.borrow().group, "ownerId").to_owned();
    let rows: String = members(state)
        .iter()
        .map(|m| {
            let id = text(m, "id");
            let who = called(m);
            let (is_owner, is_admin) = (id == owner_id, m["role"] == "admin");
            let mut standing = String::new();
            if id == state.viewer {
                standing += &[" <span>", &esc(t.s("you-marker", "(you)")), "</span>"].concat();
            }
            let role = if is_owner {
                t.s("owner", "Owner")
            } else if is_admin {
                admins.s("marker-admin", "Admin")
            } else {
                ""
            };
            let role = if role.is_empty() {
                String::new()
            } else {
                ["<span class=\"talk-card__note\">", &esc(role), "</span>"].concat()
            };
            let mut acts = String::new();
            // An admin removes ordinary members only; standing and the owner's seat are the owner's to give.
            if manages && !is_owner && id != state.viewer && (owns || !is_admin) {
                if owns {
                    let label = if is_admin {
                        admins.with("remove-admin-name", "Remove {{name}} as admin", &[("name", &who)])
                    } else {
                        admins.with("make-admin-name", "Make {{name}} admin", &[("name", &who)])
                    };
                    let icon = if is_admin { Icon::ShieldOff } else { Icon::ShieldCheck };
                    acts += &icon_button("admin", icon, &label, id, Some(is_admin));
                    let label = t.with("make-owner-name", "Make {{name}} owner", &[("name", &who)]);
                    acts += &icon_button("own", Icon::Crown, &label, id, None);
                }
                let label = t.with("remove-name", "Remove {{name}}", &[("name", &who)]);
                acts += &icon_button("remove", Icon::UserMinus, &label, id, None);
            }
            [
                "<li class=\"talk-info__member\">",
                &crate::avatar::html(m["image"].as_str(), "", 32, "talk-info__face"),
                "<span class=\"talk-info__who\"><span><bdi>",
                &esc(&who),
                "</bdi>",
                &standing,
                "</span>",
                &role,
                "</span><span class=\"talk-info__acts\">",
                &acts,
                "</span></li>",
            ]
            .concat()
        })
        .collect();
    ["<ul>", &rows, "</ul>"].concat()
}

fn notifications(state: &State) -> String {
    let t = use_t("group-mentions");
    let mode = state.held.borrow().mode.clone();
    let option = |at: &str, said: &str| {
        ["<option value=\"", at, if mode == at { "\" selected>" } else { "\">" }, &esc(said), "</option>"].concat()
    };
    let label = t.s("notifications", "Notifications");
    let about = t
        .s("notifications-mentions-desc", "When someone writes your @handle, you are told. Other messages stay quiet.");
    [
        "<label class=\"talk-set\"><span>",
        &esc(label),
        "</span><select class=\"surface-field\" data-set=\"mode\">",
        &option("all", t.s("notifications-all", "All")),
        &option("mentions", t.s("notifications-mentions", "Mentions only")),
        &option("none", t.s("notifications-none", "Muted")),
        "</select></label><p class=\"talk-card__note\"",
        if mode == "mentions" { ">" } else { " hidden>" },
        &esc(about),
        "</p>",
    ]
    .concat()
}

fn links(state: &State) -> String {
    let t = use_t("group-invites");
    let held = state.held.borrow();
    let option = |at: &str, said: &str, chosen: bool| {
        ["<option value=\"", at, if chosen { "\" selected>" } else { "\">" }, &esc(said), "</option>"].concat()
    };
    let expiry: String = [1usize, 7, 30]
        .iter()
        .map(|d| option(&d.to_string(), &t.count("expiry-days", "{{count}} day", "{{count}} days", *d), *d == 7))
        .chain([option("never", t.s("expiry-never", "Never"), false)])
        .collect();
    let uses: String = [1usize, 5, 10, 25]
        .iter()
        .map(|n| option(&n.to_string(), &n.to_string(), *n == 10))
        .chain([option("unlimited", t.s("uses-unlimited", "Unlimited"), false)])
        .collect();
    let select = |label: &str, name: &str, options: &str| {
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
    };
    let full = held.links.as_ref().is_some_and(|l| l.len() >= LINKS);
    let mut make = button(true, "link", t.s("create-link", "Create link"));
    if full {
        make = make.replacen("<button ", "<button disabled ", 1);
        make += &[
            "<p class=\"talk-card__note\">",
            &esc(&t.count(
                "limit-reached",
                "A group can have {{count}} link at a time. Revoke one to make another.",
                "A group can have {{count}} links at a time. Revoke one to make another.",
                LINKS,
            )),
            "</p>",
        ]
        .concat();
    }
    let live = match &held.links {
        None => ["<p role=\"alert\">", &esc(t.s("load-error", "Could not load the links.")), "</p>"].concat(),
        Some(rows) if rows.is_empty() => ["<p>", &esc(t.s("empty", "No live links.")), "</p>"].concat(),
        Some(rows) => {
            let rows: String = rows.iter().map(link_row).collect();
            ["<ul>", &rows, "</ul>"].concat()
        }
    };
    [
        "<p class=\"talk-card__note\">",
        &esc(t.s(
            "invite-links-description",
            "Anyone signed in who opens a link can join, until it expires, runs out or you revoke it.",
        )),
        "</p>",
        &select(t.s("expires-label", "Expires"), "expiry", &expiry),
        &select(t.s("uses-label", "Maximum uses"), "uses", &uses),
        &make,
        &live,
    ]
    .concat()
}

/// One live link. Only the end of its code is shown; copying gives the whole of it.
fn link_row(row: &Value) -> String {
    let t = use_t("group-invites");
    let code = text(row, "code");
    let tail = &code[code.len().saturating_sub(4)..];
    let joined = row["uses"].as_u64().unwrap_or_default() as usize;
    let used = match row["maxUses"].as_u64() {
        None => t.count("uses-count-unlimited", "{{count}} joined", "{{count}} joined", joined).into_owned(),
        Some(max) => t
            .count("uses-count", "{{count}} of {{max}} joined", "{{count}} of {{max}} joined", joined)
            .replace("{{max}}", &max.to_string()),
    };
    let until = match row["expiresAt"].as_str() {
        Some(at) => t.with("expires-on", "Expires {{date}}", &[("date", &day(at))]).into_owned(),
        None => t.s("never-expires", "Never expires").to_owned(),
    };
    let by = row["createdByName"].as_str().map_or_else(String::new, |name| {
        let said = use_t("group-admins").with("created-by", "Made by {{name}}", &[("name", &name)]);
        ["<span class=\"talk-card__note\">", &esc(&said), "</span>"].concat()
    });
    [
        "<li class=\"talk-info__link\"><span class=\"talk-info__who\"><span dir=\"ltr\">\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}",
        &esc(tail),
        "</span><span class=\"talk-card__note\">",
        &esc(&used),
        " \u{b7} ",
        &esc(&until),
        "</span>",
        &by,
        "</span><span class=\"talk-info__acts\">",
        &icon_button("copy", Icon::Copy, &t.with("copy-name", "Copy link ending {{tail}}", &[("tail", &tail)]), code, None),
        &icon_button(
            "revoke",
            Icon::Trash2,
            &t.with("revoke-name", "Revoke link ending {{tail}}", &[("tail", &tail)]),
            text(row, "id"),
            None,
        ),
        "</span></li>",
    ]
    .concat()
}

/// The people the search found who are neither members nor picked, and those picked.
fn people(state: &State) {
    let Some(holder) = dom::find::<Element>(state.dialog.content(), ".talk-info__people") else { return };
    let t = use_t("group-chat-admin");
    let taken = members(state);
    let held = state.held.borrow();
    let picked: String = held
        .picked
        .iter()
        .map(|p| {
            let who = called(p);
            let label = t.with("unpick-name", "Do not add {{name}}", &[("name", &who)]);
            [
                "<button type=\"button\" class=\"talk-info__picked\" data-act=\"unpick\" data-at=\"",
                &esc(text(p, "id")),
                "\" aria-label=\"",
                &esc(&label),
                "\"><bdi>",
                &esc(&who),
                "</bdi>",
                &markup(Icon::X, "size-4"),
                "</button>",
            ]
            .concat()
        })
        .collect();
    let full = held.picked.len() >= BATCH;
    let found: String = held
        .found
        .iter()
        .filter(|u| {
            let id = text(u, "id");
            !taken.iter().any(|m| text(m, "id") == id) && !held.picked.iter().any(|p| text(p, "id") == id)
        })
        .map(|u| {
            let handle = text(u, "handle");
            let handle = if handle.is_empty() { text(u, "username") } else { handle };
            [
                "<li><button type=\"button\" class=\"talk-info__person\" data-act=\"pick\" data-at=\"",
                &esc(text(u, "id")),
                "\">",
                &crate::avatar::html(u["image"].as_str(), "", 32, "talk-info__face"),
                "<bdi>",
                &esc(&called(u)),
                "</bdi><span dir=\"ltr\">",
                &if handle.is_empty() { String::new() } else { ["@", &esc(handle)].concat() },
                "</span></button></li>",
            ]
            .concat()
        })
        .collect();
    let rest = if full {
        let said = t.count(
            "batch-full",
            "You can add up to {{count}} person at a time.",
            "You can add up to {{count}} people at a time.",
            BATCH,
        );
        ["<p class=\"talk-card__note\">", &esc(&said), "</p>"].concat()
    } else {
        ["<ul>", &found, "</ul>"].concat()
    };
    holder.set_inner_html(&["<div class=\"talk-info__chosen\">", &picked, "</div>", &rest].concat());
    if let Some(add) = dom::find::<Element>(state.dialog.content(), "[data-act=add]") {
        set_attr(&add, "disabled", held.picked.is_empty().then_some(""));
    }
}

fn draw(state: &State) {
    if !state.dialog.is_open() {
        return;
    }
    let content = state.dialog.content();
    let Some(body) = dom::find::<Element>(content, ".talk-info") else { return };
    let t = use_t("group-chat-admin");
    let manages = manages(state);
    let name = text(&state.held.borrow().group, "name").to_owned();
    let count = members(state).len();
    // What was open stays open.
    let was: Vec<String> =
        dom::all::<Element>(&body, "details[open]").iter().filter_map(|d| d.get_attribute("data-name")).collect();
    let fold = |key: &str, title: &str, inner: &str| {
        [
            "<details data-name=\"",
            key,
            "\"",
            if was.iter().any(|w| w == key) { " open" } else { "" },
            "><summary>",
            &esc(title),
            "</summary>",
            inner,
            "</details>",
        ]
        .concat()
    };
    let mut html = if manages {
        [
            "<form class=\"talk-info__name\"><label class=\"talk-form-field\"><span>",
            &esc(t.s("group-name", "Group name")),
            "</span><input type=\"text\" dir=\"auto\" class=\"surface-field\" maxlength=\"60\" data-field=\"name\" data-was=\"",
            &esc(&name),
            "\" value=\"",
            &esc(&name),
            "\"></label>",
            &html_submit(t.s("save", "Save")),
            "</form>",
        ]
        .concat()
    } else {
        ["<p dir=\"auto\"><bdi>", &esc(&name), "</bdi></p>"].concat()
    };
    let counted = t.count("group-info-description", "{{count}} member", "{{count}} members", count);
    html += &section(&[t.s("members", "Members"), " \u{b7} ", &counted].concat(), &member_rows(state));
    if manages {
        let adding = [
            "<label class=\"talk-form-field\"><span>",
            &esc(t.s("search-people", "Search people")),
            "</span><input type=\"search\" dir=\"auto\" autocomplete=\"off\" class=\"surface-field\" data-field=\"people\"></label><div class=\"talk-info__people\"></div>",
            &button(true, "add", t.s("add", "Add")).replacen("<button ", "<button disabled ", 1),
            "<p class=\"talk-info__added\" role=\"status\"></p>",
        ]
        .concat();
        html += &fold("add", t.s("add-people", "Add people"), &adding);
        let invites = use_t("group-invites");
        html += &fold("links", invites.s("invite-links-title", "Invite links"), &links(state));
    }
    html += &notifications(state);
    let mentions_title = use_t("group-mentions").s("your-mentions", "Your mentions");
    html += &fold(
        "mentions",
        mentions_title,
        &["<div class=\"talk-info__mentions\">", &mentioned(state), "</div>"].concat(),
    );
    html += &["<div class=\"talk-sheet-foot\">", &button(false, "quit", t.s("leave-group", "Leave group")), "</div>"]
        .concat();
    body.set_inner_html(&html);
    weigh(state);
    if manages {
        people(state);
    }
}

fn html_submit(label: &str) -> String {
    html("default", "default", DEFAULT, "rename", &esc(label))
}

/// The name is saved only once it is another one.
fn weigh(state: &State) {
    let content = state.dialog.content();
    let Some(field) = dom::find::<HtmlInputElement>(content, "[data-field=name]") else { return };
    let typed = field.value();
    let same = typed.trim().is_empty() || Some(typed.trim()) == field.get_attribute("data-was").as_deref();
    if let Some(save) = dom::find::<Element>(content, "[data-act=rename]") {
        set_attr(&save, "disabled", same.then_some(""));
    }
}

/// One change to the group, then the dialog and the page as they are now.
fn change(state: &State, method: &'static str, rest: String, body: Option<Value>) {
    let state = state.clone();
    spawn_local(async move {
        let at = path(&state, &rest);
        let sent = match &body {
            Some(body) => api::send::<Value>(method, &at, body).await,
            None => api::act::<Value>(method, &at).await,
        };
        match sent {
            Ok(said) => {
                load(state.clone(), false).await;
                added(&state, &said);
                (state.changed)();
            }
            Err(error) => {
                failed(error);
                load(state, false).await;
            }
        }
    });
}

/// How many were added and how many could not be: counts, never who or why.
fn added(state: &State, said: &Value) {
    let (Some(added), Some(refused)) = (said["added"].as_u64(), said["refused"].as_u64()) else { return };
    let t = use_t("group-chat-admin");
    let mut line =
        t.count("added-count", "{{count}} person added", "{{count}} people added", added as usize).into_owned();
    if refused > 0 {
        let lost = t.count(
            "refused-count",
            "{{count}} person could not be added",
            "{{count}} people could not be added",
            refused as usize,
        );
        line = [&line, ". ", &lost].concat();
    }
    if let Some(status) = dom::find::<Element>(state.dialog.content(), ".talk-info__added") {
        status.set_text_content(Some(&line));
    } else {
        toast::success(line);
    }
}

fn rename(state: &State) {
    let name = dom::find::<HtmlInputElement>(state.dialog.content(), "[data-field=name]")
        .map(|i| i.value().trim().to_owned())
        .unwrap_or_default();
    if !name.is_empty() && name != text(&state.held.borrow().group, "name") {
        change(state, "PATCH", "/manage".into(), Some(json!({ "name": name })));
    }
}

fn notify(state: &State, mode: String) {
    // `muteFieldsFor`: muted is a time past any conversation; mentions only is its own flag.
    let until = (mode == "none").then_some("9999-12-31T00:00:00.000Z");
    let scope = ["group:", &state.id].concat();
    let body = json!({
        "scopeKey": scope,
        "muteUntil": until,
        "mentionsOnly": mode == "mentions",
    });
    let state = state.clone();
    spawn_local(async move {
        match api::send::<Value>("PUT", "/api/preferences/conversation", &body).await {
            Ok(_) => state.held.borrow_mut().mode = mode,
            Err(_) => {
                let ours = "Could not change notifications for this group.";
                toast::error(use_t("group-mentions").s("notifications-error", ours));
            }
        }
        draw(&state);
    });
}

fn search(state: &State, typed: String) {
    let asked = {
        let mut held = state.held.borrow_mut();
        if let Some(timer) = held.typing.take() {
            timer.clear();
        }
        held.searched += 1;
        held.searched
    };
    let typed = typed.trim().to_owned();
    if typed.is_empty() {
        state.held.borrow_mut().found.clear();
        return people(state);
    }
    let held = state.clone();
    let ask = move || {
        spawn_local(async move {
            let said = api::get::<Value>(&["/api/users/search?q=", &segment(&typed)].concat()).await;
            if held.held.borrow().searched != asked {
                return;
            }
            held.held.borrow_mut().found = said.ok().and_then(|s| s["users"].as_array().cloned()).unwrap_or_default();
            people(&held);
        })
    };
    state.held.borrow_mut().typing = set_timeout_with_handle(ask, TYPED).ok();
}

/// Asks first, then does `act`.
fn sure(title: String, about: Option<String>, label: &str, danger: bool, act: impl FnOnce() + 'static) {
    let question =
        Confirm { title, description: about, confirm_label: Some(label.to_owned()), danger, ..Confirm::default() };
    spawn_local(async move {
        if let Ok(answer) = lazy::confirm(question).await
            && answer.await
        {
            act();
        }
    });
}

fn clicked(state: &State, event: &web_sys::Event) {
    let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(button) = at.closest("[data-act]").ok().flatten() else { return };
    let act = button.get_attribute("data-act").unwrap_or_default();
    let id = button.get_attribute("data-at").unwrap_or_default();
    let t = use_t("group-chat-admin");
    let member = members(state).into_iter().find(|m| text(m, "id") == id);
    let who = member.as_ref().map(called).unwrap_or_default();
    let held = state.clone();
    match act.as_str() {
        "admin" => {
            let admins = use_t("group-admins");
            let give = member.is_some_and(|m| m["role"] != "admin");
            let rest = ["/members/", &segment(&id), "/role"].concat();
            let send = move || change(&held, "PUT", rest, Some(json!({ "admin": give })));
            if give {
                send();
            } else {
                let title = admins.with("remove-admin-confirm", "Remove {{name}} as admin?", &[("name", &who)]);
                let about = admins.s("remove-admin-description", "Invite links they made stop working.");
                let label = admins.s("remove-admin", "Remove as admin");
                sure(title.into_owned(), Some(about.to_owned()), label, true, send);
            }
        }
        "own" => {
            let title = t.with("owner-confirm", "Make {{name}} the owner?", &[("name", &who)]).into_owned();
            let about =
                t.s("owner-confirm-description", "You become an ordinary member and can no longer change the group.");
            sure(title, Some(about.to_owned()), t.s("make-owner", "Make owner"), false, move || {
                change(&held, "PUT", "/owner".into(), Some(json!({ "userId": id })))
            });
        }
        "remove" => {
            let title = t.with("remove-confirm", "Remove {{name}} from the group?", &[("name", &who)]).into_owned();
            let rest = ["/members/", &segment(&id)].concat();
            sure(title, None, t.s("remove", "Remove"), true, move || change(&held, "DELETE", rest, None));
        }
        "pick" => {
            {
                let mut all = state.held.borrow_mut();
                if let Some(user) = all.found.iter().find(|u| text(u, "id") == id).cloned()
                    && all.picked.len() < BATCH
                {
                    all.picked.push(user);
                }
            }
            people(state);
        }
        "unpick" => {
            state.held.borrow_mut().picked.retain(|p| text(p, "id") != id);
            people(state);
        }
        "add" => {
            let ids: Vec<String> = state.held.borrow().picked.iter().map(|p| text(p, "id").to_owned()).collect();
            if ids.is_empty() || button.has_attribute("disabled") {
                return;
            }
            set_attr(&button, "disabled", Some(""));
            {
                let mut all = state.held.borrow_mut();
                all.picked.clear();
                all.found.clear();
            }
            change(state, "POST", "/members".into(), Some(json!({ "members": ids })));
        }
        "link" => {
            let chosen = |name: &str| {
                dom::find::<HtmlSelectElement>(state.dialog.content(), &["[data-set=", name, "]"].concat())
                    .and_then(|s| s.value().parse::<u32>().ok())
            };
            set_attr(&button, "disabled", Some(""));
            let body = json!({ "expiresInDays": chosen("expiry"), "maxUses": chosen("uses") });
            change(state, "POST", "/invites".into(), Some(body));
        }
        "copy" => {
            let origin = window().location().origin().unwrap_or_default();
            let link = [&origin, "/groups/join/", &id].concat();
            let _ = window().navigator().clipboard().write_text(&link);
            toast::success(use_t("group-invites").s("copied", "Link copied"));
        }
        "revoke" => {
            let t = use_t("group-invites");
            let rest = ["/invites/", &segment(&id)].concat();
            let about = t.s(
                "revoke-confirm-description",
                "Nobody new can join with it. People who already joined stay in the group.",
            );
            sure(
                t.s("revoke-confirm", "Revoke this link?").to_owned(),
                Some(about.to_owned()),
                t.s("revoke", "Revoke"),
                true,
                move || change(&held, "DELETE", rest, None),
            );
        }
        "mentions" => spawn_local(mentions(held)),
        "goto" => state.dialog.close(),
        "quit" => {
            let feed = use_t("feed");
            let title = feed.s("leave-group-confirm", "Leave this group?").to_owned();
            sure(title, None, feed.s("leave-group", "Leave group"), true, move || {
                spawn_local(async move {
                    dom::leaving(true);
                    match api::act::<Value>("POST", &path(&held, "/leave")).await {
                        Ok(_) => super::go("/messages?tab=groups"),
                        Err(error) => {
                            dom::leaving(false);
                            failed(error);
                        }
                    }
                })
            });
        }
        _ => {}
    }
}
