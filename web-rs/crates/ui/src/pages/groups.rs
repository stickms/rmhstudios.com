//! The group chats: their cabinet (/messages?tab=groups and /groups), the same one the direct messages are sorted in,
//! and the page an invite link opens.

use leptos::prelude::*;
use serde::Deserialize;

use super::messages::{self, Me, button, now, when};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::layout::{Waiting, early};
use crate::ui::button::{Size, Variant};

/// `GROUP_NAME_MAX` (`lib/group-chat/manage.ts`).
pub(super) const NAME_MAX: &str = "60";

#[derive(Deserialize)]
struct Groups {
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Group {
    pub(super) id: String,
    name: String,
    member_count: usize,
    #[serde(default)]
    last_message: Option<String>,
    last_message_at: String,
    #[serde(default)]
    unread: bool,
}

/// Whether /messages was asked for its groups.
pub(super) fn tab(address: &Address) -> bool {
    address.query("tab") == Some("groups")
}

fn list_path(address: &Address) -> String {
    if address.query("filter") == Some("unread") {
        "/api/group-chats?filter=unread".into()
    } else {
        match address.query("folder").filter(|f| !f.is_empty()) {
            Some(folder) => ["/api/group-chats?folder=", &segment(folder)].concat(),
            None => "/api/group-chats".into(),
        }
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    vec!["/api/auth/get-session".into(), list_path(address), "/api/chat-folders".into()]
}

pub(super) fn face_of() -> String {
    ["<span class=\"mail-face mail-face--mark\">", &markup(Icon::Users, "size-6"), "</span>"].concat()
}

pub(super) fn members(count: usize) -> String {
    use_t("feed").count("member-count", "{{count}} member", "{{count}} members", count).into_owned()
}

/// One group in the cabinet, and in the list beside an open one (`current`).
pub(super) fn row(g: &Group, current: &str, now: Moment) -> String {
    let preview = match g.last_message.as_deref().filter(|m| !m.trim().is_empty()) {
        Some(said) => ["<bdi>", &esc(said), "</bdi>"].concat(),
        None => esc(&members(g.member_count)).to_string(),
    };
    let stamp = if g.unread {
        [
            "<span class=\"mail-stamp\"><span aria-hidden=\"true\">\u{2022}</span><span class=\"sr-only\"> ",
            &esc(use_t("notifications-inbox").s("unread-sr", "Unread")),
            "</span></span>",
        ]
        .concat()
    } else {
        String::new()
    };
    [
        "<li class=\"mail-hole\" data-id=\"",
        &esc(&g.id),
        "\" data-at=\"",
        &esc(&g.last_message_at),
        "\" data-unread=\"",
        if g.unread { "1" } else { "0" },
        "\" data-name=\"",
        &esc(&g.name),
        "\"><a class=\"mail-letter\" href=\"/groups/",
        &esc(&segment(&g.id)),
        "\"",
        if g.id == current { " aria-current=\"page\"" } else { "" },
        ">",
        &face_of(),
        "<span class=\"mail-text\"><span class=\"mail-top\"><span class=\"mail-name\"><bdi>",
        &esc(&g.name),
        "</bdi></span></span><span class=\"mail-preview\" dir=\"auto\">",
        &preview,
        "</span><span class=\"mail-tail\">",
        &when(&g.last_message_at, now),
        "</span></span>",
        &stamp,
        "</a></li>",
    ]
    .concat()
}

struct Sorted {
    unread: usize,
    chips: String,
    rows: String,
    folders: String,
}

fn sorted(address: &Address, answers: &Answers) -> Option<Sorted> {
    let Me { user } = answers.found(0)?;
    user?;
    let Groups { groups } = answers.found(1)?;
    let folders = answers.found::<messages::Folders>(2).map(|f| f.folders).unwrap_or_default();
    let shown = messages::view_of(address);
    let now = now();
    let mut rows: String = groups.iter().map(|g| row(g, "", now)).collect();
    if groups.is_empty() {
        let t = use_t("feed");
        let none = esc(t.s("no-group-chats-yet", "No group chats yet."));
        rows = if shown == "all" {
            [
                "<li class=\"mail-note\" data-slot=\"empty-state\"><p class=\"t-heading\">",
                &none,
                "</p>",
                &button(Variant::Primary, "new", None, t.s("new-group", "New group"), ""),
                "</li>",
            ]
            .concat()
        } else {
            ["<li class=\"mail-note\"><p>", &none, "</p></li>"].concat()
        };
    }
    Some(Sorted {
        unread: groups.iter().filter(|g| g.unread).count(),
        chips: messages::chips(&folders, shown),
        rows,
        folders: messages::folder_dialog(&folders),
    })
}

fn new_group_dialog() -> String {
    let t = use_t("feed");
    let field = "surface-field min-h-11 w-full rounded-site-sm px-3 text-sm text-site-text";
    let name = t.s("group-name-placeholder", "Group name");
    let who = t.s("members-placeholder", "Members by @handle, comma-separated");
    [
        "<h2 data-dialog-title class=\"t-heading pe-11\">",
        &esc(t.s("new-group", "New group")),
        "</h2><form data-form=\"group\" class=\"mail-form\"><label class=\"t-label\">",
        &esc(t.s("field-group-name", "Group name")),
        "<input name=\"name\" required dir=\"auto\" autocomplete=\"off\" maxlength=\"",
        NAME_MAX,
        "\" class=\"",
        field,
        "\" placeholder=\"",
        &esc(name),
        "\"></label><label class=\"t-label\">",
        &esc(t.s("field-group-members", "Members, by handle")),
        "<input name=\"members\" dir=\"ltr\" autocomplete=\"off\" autocapitalize=\"none\" spellcheck=\"false\" class=\"",
        field,
        "\" placeholder=\"",
        &esc(who),
        "\"></label><p class=\"mail-error\" role=\"alert\"></p><div class=\"mail-form__row mail-form__end\">",
        &button(Variant::Default, "close", None, t.s("cancel", "Cancel"), ""),
        &messages::submit(t.s("create-group", "Create group")),
        "</div></form>",
    ]
    .concat()
}

/// The words the behaviour needs that only the server can pick.
fn said() -> String {
    let t = use_t("feed");
    let admin = use_t("group-chat-admin");
    [
        ("data-create-failed", t.s("could-not-create", "Could not create")),
        ("data-none-match", t.s("no-groups-match", "No groups match your search.")),
        ("data-refused-one", admin.s("refused-count_one", "{{count}} person could not be added")),
        ("data-refused-other", admin.s("refused-count_other", "{{count}} people could not be added")),
        ("data-open", use_t("group-invites").s("open-group", "Open the group")),
        ("data-folder-failed", use_t("f-messaging").s("folder-failed", "Could not update the folder")),
        ("data-load-failed", use_t("notifications-inbox").s("messages-load-failed", "Could not load your messages.")),
    ]
    .iter()
    .map(|(name, value)| [" ", name, "=\"", &esc(value), "\""].concat())
    .collect()
}

/// The counter (postmark, search, views, acts) over the cabinet.
fn desk(sorted: &Sorted) -> String {
    let t = use_t("feed");
    let more = use_t("f-messaging");
    let acts = [
        button(Variant::Primary, "new", Some(Icon::Users), t.s("new-group", "New group"), ""),
        button(Variant::Default, "folders", Some(Icon::FolderCog), more.s("folders-manage", "Manage folders"), ""),
    ]
    .concat();
    [
        "<div class=\"mail-counter\"><p class=\"mail-post\"",
        if sorted.unread == 0 { " data-none" } else { "" },
        "><span class=\"mail-post__count\">",
        &sorted.unread.to_string(),
        "</span><span class=\"mail-post__word\">",
        &esc(use_t("notifications-inbox").s("tape-new", "new")),
        "</span></p><input type=\"search\" class=\"mail-search surface-field min-h-11 rounded-site px-3 text-sm text-site-text\" dir=\"auto\" autocomplete=\"off\" aria-label=\"",
        &esc(t.s("search-groups", "Search groups")),
        "\" placeholder=\"",
        &esc(t.s("search-groups-placeholder", "Search groups\u{2026}")),
        "\"><div class=\"mail-chips\" role=\"group\" aria-label=\"",
        &esc(more.s("folder-tabs", "Chat folders")),
        "\">",
        &sorted.chips,
        "</div><div class=\"mail-acts\">",
        &acts,
        "</div></div><p class=\"sr-only mail-status\" role=\"status\"></p><div class=\"mail-body\"><ul class=\"mail-rows\">",
        &sorted.rows,
        "</ul><p class=\"mail-note\" data-none-match hidden></p></div><template class=\"mail-t-folders\">",
        &sorted.folders,
        "</template><template class=\"mail-t-new\">",
        &new_group_dialog(),
        "</template><template class=\"mail-t-words\"><span",
        &said(),
        "></span></template>",
    ]
    .concat()
}

/// A change of view, or a fresh look at the list.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let sorted = sorted(address, answers)?;
    let html = [
        "<div class=\"mail-part\" data-unread=\"",
        &sorted.unread.to_string(),
        "\"><div class=\"mail-chips\">",
        &sorted.chips,
        "</div><ul class=\"mail-rows\">",
        &sorted.rows,
        "</ul><template class=\"mail-t-folders\">",
        &sorted.folders,
        "</template></div>",
    ]
    .concat();
    drawn(view! { <div class="mail-got" inner_html=html></div> })
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let own = address.path.ends_with("/groups");
    let title = if own { t.s("group-chats", "Group chats") } else { t.s("inbox-title", "Inbox") };
    // A member's answers are the list's and the build's words; a visitor has the words alone.
    let body = if early() {
        view! { <Waiting count=6 class="mail-waits" height="5.5rem" /> }.into_any()
    } else if answers.0.len() > 1 {
        let html = desk(&sorted(address, answers)?);
        view! { <div class="mail-desk" inner_html=html></div> }.into_any()
    } else {
        signed_out(t.s("sign-in-to-use-group-chats", "Sign in to use group chats")).into_any()
    };
    let view = view! {
        <div data-slot="site-main-column" class="tape-page mail-page w-full min-w-0 pb-dock" data-kind="group">
            <span hidden data-shell-margin="off" data-shell-wide></span>
            {super::inbox::sign("groups")}
            {body}
        </div>
    };
    let about = if own {
        "Group chats on RMH Studios. Start one with friends or join a public room."
    } else {
        "Your group chats on RMH Studios."
    };
    Some(
        drawn(view)?.with_head(Head {
            title: format!("{title} | RMH Studios"),
            description: use_t("notifications-inbox")
                .s(if own { "groups-description" } else { "groups-tab-description" }, about)
                .to_owned(),
            path: address.path.to_string(),
            ..Head::default()
        }),
    )
}

fn signed_out(said: &str) -> impl IntoView + use<> {
    let said = said.to_owned();
    view! {
        <div class="mail-note mail-note--out" data-slot="empty-state">
            <p class="t-heading">{said}</p>
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href="/login">
                {use_t("feed").s("sign-in", "Sign in")}
            </a>
        </div>
    }
}

/// A group's page for a visitor, under the page's own title.
pub(super) fn for_a_visitor(address: &Address, title: &str, description: &str) -> Option<Drawn> {
    let view = view! {
        <div data-slot="site-main-column" class="tape-page mail-page w-full min-w-0 pb-dock">
            {super::inbox::sign("groups")}
            {signed_out(use_t("feed").s("sign-in-to-view-this-group", "Sign in to view this group"))}
        </div>
    };
    Some(drawn(view)?.with_head(Head {
        title: format!("{title} | RMH Studios"),
        description: description.to_owned(),
        path: address.path.to_string(),
        hidden: true,
        ..Head::default()
    }))
}

// ---- The invite link ----

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum Invite {
    Invalid,
    SignedOut {
        name: String,
    },
    #[serde(rename_all = "camelCase")]
    Member {
        chat_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Valid {
        name: String,
        member_count: usize,
        member_names: Vec<String>,
    },
}

/// The code an address names, when it could be one: nothing else is asked about.
fn code_of(address: &Address) -> Option<&str> {
    Some(address.param("code")).filter(|c| c.len() == 10 && c.bytes().all(|b| b.is_ascii_alphanumeric()))
}

pub fn join_asks(address: &Address) -> Vec<String> {
    code_of(address).map_or_else(Vec::new, |code| vec![["/api/group-invites/", code, "/join"].concat()])
}

fn link(href: &str, variant: Variant, said: &str) -> String {
    [
        "<a data-slot=\"button\" data-variant=\"",
        if matches!(variant, Variant::Primary) { "primary" } else { "default" },
        "\" class=\"",
        variant.class(Size::Default),
        "\" href=\"",
        &esc(href),
        "\">",
        &esc(said),
        "</a>",
    ]
    .concat()
}

fn note(title: &str, about: &str, act: &str) -> String {
    let about = if about.is_empty() { String::new() } else { ["<p>", &esc(about), "</p>"].concat() };
    ["<h1 class=\"t-title\">", &esc(title), "</h1>", &about, act].concat()
}

pub fn join(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("group-invites");
    let code = code_of(address);
    let invite = match code {
        Some(_) => answers.found::<Invite>(0)?,
        None => Invite::Invalid,
    };
    let groups = "/messages?tab=groups";
    let asked = |name: &str, about: &str, act: &str| {
        let name = if name.is_empty() { t.s("unnamed", "Group chat") } else { name };
        [
            "<p class=\"t-label\">",
            &esc(t.s("you-are-invited", "You are invited to a group chat")),
            "</p><h1 class=\"t-title\" dir=\"auto\">",
            &esc(name),
            "</h1>",
            about,
            "<p class=\"mail-error\" role=\"alert\" hidden></p>",
            act,
        ]
        .concat()
    };
    let html = match invite {
        Invite::Invalid => note(
            t.s("invalid-title", "This invite can't be used"),
            t.s("invalid-body", "Ask the person who sent it for a new link."),
            &link(groups, Variant::Default, t.s("back-to-groups", "Your groups")),
        ),
        Invite::Member { chat_id } => note(
            t.s("member-title", "You are already in this group"),
            "",
            &link(&["/groups/", &segment(&chat_id)].concat(), Variant::Primary, t.s("open-group", "Open the group")),
        ),
        Invite::SignedOut { name } => {
            let back = ["/login?callbackURL=", &segment(&["/groups/join/", code?].concat())].concat();
            asked(&name, "", &link(&back, Variant::Primary, t.s("sign-in-to-join", "Sign in to join")))
        }
        Invite::Valid { name, member_count, member_names } => {
            let count = t.count("member-count", "{{count}} member", "{{count}} members", member_count);
            let names: Vec<String> = member_names.iter().map(|n| ["<bdi>", &esc(n), "</bdi>"].concat()).collect();
            let about = [
                "<p>",
                &esc(&count),
                "</p>",
                &if names.is_empty() { String::new() } else { ["<p>", &names.join(", "), "</p>"].concat() },
            ]
            .concat();
            let join = button(
                Variant::Primary,
                "join",
                None,
                t.s("join", "Join group"),
                &["data-code=\"", code?, "\""].concat(),
            );
            asked(&name, &about, &join)
        }
    };
    let title = t.s("page-title", "Group invite");
    let html = html
        + &[
            "<template class=\"mail-t-words\"><span data-join-failed=\"",
            &esc(t.s("invalid-title", "This invite can't be used")),
            "\"></span></template>",
        ]
        .concat();
    let view = view! {
        <div data-slot="site-main-column" class="tape-page mail-page w-full min-w-0 pb-dock" data-kind="invite">
            <div class="mail-note mail-invite" inner_html=html></div>
        </div>
    };
    Some(drawn(view)?.with_head(Head {
        title: format!("{title} | RMH Studios"),
        description: t.s("page-description", "An invitation to a group chat on RMH Studios.").to_owned(),
        path: address.path.to_string(),
        // An invite link is a credential: kept out of search, and never sent on as where a reader came from.
        hidden: true,
        no_referrer: true,
        no_canonical: true,
        ..Head::default()
    }))
}
