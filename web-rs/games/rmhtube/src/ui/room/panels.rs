//! What opens over the room: settings, the ban list, the invite, the report, the shortcuts and the first tour.

use kit::{Answer, Cx, Html, html, json, use_t};
use serde::{Deserialize, Serialize};

use super::super::icons::icon;
use super::super::parts::{button_class, dialog};
use super::super::{Msg as App, Stage};
use super::queue::{add_dialog, add_to_dialog, heading, modal, save_dialog, subtitles_dialog};
use super::{Field, Msg, REACTIONS, RoomUi, SUBTITLE_KEY, Sheet, act, app, later, members};
use crate::engine::text::reactions;
use crate::engine::types::Room;

pub const REPORT_DETAILS_MAX: usize = 1000;
const MAX_MEMBERS: u32 = 50;
const TOUR_STEPS: u32 = 5;

/// The host's copy of the room's settings while it is edited.
#[derive(Default)]
pub struct RoomForm {
    public: bool,
    max: u32,
    max_text: String,
    password: String,
    allow_queue: bool,
    allow_skip: bool,
    auto_play: bool,
    wait: bool,
    voting: bool,
    sort: bool,
    looping: bool,
    custom: bool,
    emoji: String,
    saved: u32,
}

impl RoomForm {
    pub fn of(room: Option<&Room>) -> Self {
        let Some(s) = room.map(|r| &r.settings) else { return Self::default() };
        Self {
            public: s.is_public,
            max: s.max_members,
            max_text: s.max_members.to_string(),
            password: s.password.clone().unwrap_or_default(),
            allow_queue: s.allow_member_queue,
            allow_skip: s.allow_member_skip,
            auto_play: s.auto_play,
            wait: s.wait_for_slow_peers,
            voting: s.queue_voting,
            sort: s.auto_sort_by_votes,
            looping: s.loop_queue,
            custom: s.custom_reactions.is_some(),
            emoji: s.custom_reactions.clone().unwrap_or_else(|| REACTIONS.map(String::from).to_vec()).join(" "),
            saved: 0,
        }
    }
    fn invalid(&self) -> bool {
        self.custom && !(4..=12).contains(&reactions(&self.emoji).len())
    }
}

/// A switch of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Toggle {
    Theater,
    Captions,
    Times,
    Notices,
    Public,
    Queue,
    Skip,
    AutoPlay,
    Wait,
    Voting,
    Sort,
    Loop,
    Custom,
}

#[derive(Serialize, Deserialize)]
pub enum Act {
    Toggle(Toggle),
    Theme(String),
    Density(String),
    SubtitleTrack(String),
    SubtitleSize(String),
    SaveRoom,
    Unsaved(u32),
    Expiry(String),
    Uses(u32),
    CopyLink,
    #[serde(skip)]
    Copied(bool),
    Uncopied,
    CreateInvite,
    Reason(String),
    SendReport,
    #[serde(skip)]
    Reported(Box<Answer>),
    TourNext,
    TourBack,
    TourClose,
}

fn p(act_: Act) -> Msg {
    Msg::Settings(act_)
}

fn on(act_: Act) -> String {
    act(p(act_))
}

pub fn field(ui: &mut RoomUi, _app: &mut Stage, field: Field, value: String) {
    let Some(Sheet::Settings(form)) = &mut ui.sheet else { return };
    match field {
        Field::Reactions => form.emoji = value,
        Field::Password => form.password = value.chars().take(64).collect(),
        Field::MaxMembers => {
            if let Ok(n) = value.parse::<u32>() {
                form.max = n.clamp(2, MAX_MEMBERS);
            }
            form.max_text = value;
        }
        _ => {}
    }
}

fn keep_subtitles(ui: &RoomUi, app_: &mut Stage, cx: &mut Cx<App>) {
    #[derive(Serialize)]
    struct Kept<'a> {
        v: u32,
        data: Data<'a>,
    }
    #[derive(Serialize)]
    struct Data<'a> {
        label: Option<&'a str>,
        size: &'a str,
    }
    let kept = Kept { v: 1, data: Data { label: ui.subtitle_label.as_deref(), size: &ui.subtitle_size } };
    app_.kept_subtitles = json::write(&kept);
    cx.store_json(SUBTITLE_KEY, &kept);
}

pub fn update(ui: &mut RoomUi, app_: &mut Stage, cx: &mut Cx<App>, what: Act) {
    match what {
        Act::Toggle(which) => {
            let own = &mut app_.own;
            match which {
                Toggle::Theater => own.theater_mode = !own.theater_mode,
                Toggle::Captions => own.captions_enabled = !own.captions_enabled,
                Toggle::Times => own.show_timestamps = !own.show_timestamps,
                Toggle::Notices => own.show_system_messages = !own.show_system_messages,
                _ => {
                    if let Some(Sheet::Settings(form)) = &mut ui.sheet {
                        let flag = match which {
                            Toggle::Public => &mut form.public,
                            Toggle::Queue => &mut form.allow_queue,
                            Toggle::Skip => &mut form.allow_skip,
                            Toggle::AutoPlay => &mut form.auto_play,
                            Toggle::Wait => &mut form.wait,
                            Toggle::Voting => &mut form.voting,
                            Toggle::Sort => &mut form.sort,
                            Toggle::Loop => &mut form.looping,
                            _ => &mut form.custom,
                        };
                        *flag = !*flag;
                    }
                    return;
                }
            }
            app_.keep(cx);
        }
        Act::Theme(theme) => {
            app_.own.theme = theme;
            app_.keep(cx);
        }
        Act::Density(density) => {
            app_.own.layout_density = density;
            app_.keep(cx);
        }
        Act::SubtitleTrack(label) => {
            ui.subtitle_label = Some(label).filter(|l| !l.is_empty());
            keep_subtitles(ui, app_, cx);
            ui.load_cues(cx);
        }
        Act::SubtitleSize(size) => {
            ui.subtitle_size = size;
            keep_subtitles(ui, app_, cx);
        }
        Act::SaveRoom => {
            let n = ui.number();
            let Some(Sheet::Settings(form)) = &mut ui.sheet else { return };
            if form.invalid() {
                return;
            }
            #[derive(Serialize)]
            struct Update<'a> {
                settings: Settings<'a>,
            }
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Settings<'a> {
                is_public: bool,
                max_members: u32,
                password: Option<&'a str>,
                allow_member_queue: bool,
                allow_member_skip: bool,
                auto_play: bool,
                wait_for_slow_peers: bool,
                queue_voting: bool,
                auto_sort_by_votes: bool,
                loop_queue: bool,
                custom_reactions: Option<Vec<String>>,
            }
            let settings = Settings {
                is_public: form.public,
                max_members: form.max,
                password: Some(form.password.trim()).filter(|p| !p.is_empty()),
                allow_member_queue: form.allow_queue,
                allow_member_skip: form.allow_skip,
                auto_play: form.auto_play,
                wait_for_slow_peers: form.wait,
                queue_voting: form.voting,
                auto_sort_by_votes: form.sort,
                loop_queue: form.looping,
                custom_reactions: form.custom.then(|| reactions(&form.emoji)),
            };
            cx.emit("rmhtube:room:update_settings", &Update { settings });
            form.saved = n;
            later(cx, 2000.0, p(Act::Unsaved(n)));
        }
        Act::Unsaved(n) => {
            if let Some(Sheet::Settings(form)) = &mut ui.sheet
                && form.saved == n
            {
                form.saved = 0;
            }
        }
        Act::Expiry(value) => {
            if let Some(Sheet::Invite { expiry, .. }) = &mut ui.sheet {
                *expiry = value;
            }
        }
        Act::Uses(value) => {
            if let Some(Sheet::Invite { uses, .. }) = &mut ui.sheet {
                *uses = value;
            }
        }
        Act::CopyLink => {
            let link = format!("{}/rmhtube/{}", ui.origin, ui.code);
            cx.copy(&link, |done| app(p(Act::Copied(done))));
        }
        Act::Copied(done) => {
            if let Some(Sheet::Invite { copied, .. }) = &mut ui.sheet
                && done
            {
                *copied = true;
                later(cx, 2000.0, p(Act::Uncopied));
            }
        }
        Act::Uncopied => {
            if let Some(Sheet::Invite { copied, .. }) = &mut ui.sheet {
                *copied = false;
            }
        }
        Act::CreateInvite => {
            if let Some(Sheet::Invite { expiry, uses, .. }) = &ui.sheet {
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Invite<'a> {
                    expires_in: &'a str,
                    max_uses: u32,
                }
                cx.emit("rmhtube:room:create_invite", &Invite { expires_in: expiry, max_uses: *uses });
                ui.sheet = None;
            }
        }
        Act::Reason(value) => {
            if let Some(Sheet::Report { reason, .. }) = &mut ui.sheet {
                *reason = value;
            }
        }
        Act::SendReport => {
            if let Some(Sheet::Report { kind, id, reason, details, sending }) = &mut ui.sheet
                && !reason.is_empty()
                && !*sending
            {
                *sending = true;
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Report<'a> {
                    entity_type: &'a str,
                    entity_id: &'a str,
                    reason: &'a str,
                    #[serde(skip_serializing_if = "Option::is_none")]
                    details: Option<&'a str>,
                }
                let details = Some(details.trim()).filter(|d| !d.is_empty());
                let body = Report { entity_type: kind, entity_id: id, reason, details };
                cx.send("POST", "/api/moderation/report", Some(&body), |a| app(p(Act::Reported(Box::new(a)))));
            }
        }
        Act::Reported(answer) => {
            #[derive(Default, Deserialize)]
            #[serde(rename_all = "camelCase", default)]
            struct Sent {
                already_reported: bool,
            }
            let t = use_t("c-moderation");
            if answer.ok() {
                let sent: Sent = json::read(&answer.text).unwrap_or_default();
                if sent.already_reported {
                    let text = use_t("my-reports").s("already-reported", "You already have an open report on this.");
                    app_.toast(cx, "info", text.into());
                } else {
                    app_.toast(cx, "success", t.s("toast-success", "Thanks — our team will review this.").into());
                }
                if matches!(ui.sheet, Some(Sheet::Report { .. })) {
                    ui.sheet = None;
                }
            } else {
                let text = if answer.status == 401 {
                    t.s("toast-sign-in", "Please sign in to report content.")
                } else {
                    t.s("toast-error", "Could not submit report. Please try again.")
                };
                app_.toast(cx, "error", text.into());
                if let Some(Sheet::Report { sending, .. }) = &mut ui.sheet {
                    *sending = false;
                }
            }
        }
        Act::TourNext => {
            if ui.toured + 1 < TOUR_STEPS {
                ui.toured += 1;
            } else {
                update(ui, app_, cx, Act::TourClose);
            }
        }
        Act::TourBack => ui.toured = ui.toured.saturating_sub(1),
        Act::TourClose => {
            app_.own.has_seen_tour = true;
            app_.keep(cx);
            ui.toured = 0;
        }
    }
}

fn section(title: &str, note: Option<&str>) -> Html {
    html! {
        div class="mb-3 flex items-baseline justify-between gap-2" {
            h4 class="text-xs font-semibold uppercase tracking-wider text-app-text-muted" { (title) }
            @if let Some(note) = note { span class="text-xs text-app-text-dim" { (note) } }
        }
    }
}

fn switch(label: &str, description: Option<&str>, on_: bool, which: Toggle) -> Html {
    html! {
        div class="flex items-center justify-between gap-3" {
            div class="min-w-0" {
                span class="text-sm font-medium text-app-text" { (label) }
                @if let Some(description) = description { p class="text-xs text-app-text-dim" { (description) } }
            }
            span class="inline-flex shrink-0" {
                button type="button" role="switch" aria-checked=(on_.to_string()) aria-label=(label) data-slot="switch" data-do=(on(Act::Toggle(which)))
                    class={ "relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] cursor-pointer border-app-border before:bg-app-accent [&>span]:bg-app-text aria-checked:[&>span]:bg-app-accent-fg " (if on_ { "bg-site-accent in-[.site-shell]:bg-site-text" } else { "bg-app-border" }) } {
                    span aria-hidden="true" class={ "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none " (if on_ { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" }) } {}
                }
            }
        }
    }
}

const SELECT: &str = "shrink-0 rounded-app-sm border border-app-border bg-app-bg px-2 py-1.5 text-sm text-app-text outline-none focus:ring-1 focus:ring-app-accent";

fn select(
    id: &str,
    label: &str,
    description: Option<&str>,
    value: &str,
    options: &[(&str, &str)],
    then: String,
) -> Html {
    html! {
        div class="flex items-center justify-between gap-3" {
            div class="min-w-0" {
                label for=(id) class="text-sm font-medium text-app-text" { (label) }
                @if let Some(description) = description { p class="text-xs text-app-text-dim" { (description) } }
            }
            select id=(id) dir="auto" data-change=(then) data-value=(value) class=(SELECT) {
                @for (v, name) in options { option value=(v) selected[*v == value] { (name) } }
            }
        }
    }
}

fn settings(ui: &RoomUi, app_: &Stage, room: &Room, form: &RoomForm) -> Html {
    let t = use_t("c-rmhtube");
    let subs = use_t("rmhtube-subtitles");
    let own = &app_.own;
    let title = t.s("settings", "Settings");
    let names: Vec<&str> = room
        .current_item
        .as_ref()
        .and_then(|i| i.subtitles.as_ref())
        .map(|tracks| tracks.iter().map(|t| t.label.as_str()).collect())
        .unwrap_or_default();
    let current = ui
        .subtitle_label
        .as_ref()
        .and_then(|l| names.iter().find(|n| n.to_lowercase() == l.to_lowercase()))
        .copied()
        .unwrap_or("");
    let mut tracks = vec![("", subs.s("picker-off", "Off"))];
    tracks.extend(names.iter().map(|n| (*n, *n)));
    let input = "shrink-0 rounded-app-sm border border-app-border bg-app-bg px-2 py-1.5 text-sm text-app-text outline-none focus:ring-1 focus:ring-app-accent";
    let count = reactions(&form.emoji).len();
    dialog(
        "app-glass max-h-[85dvh] max-w-md gap-0 p-6 text-app-text",
        "tube-settings-title",
        html! {
            div class="mb-4" { h2 id="tube-settings-title" class="text-lg font-semibold text-app-text" { (title) } }
            section {
                (section(t.s("your-settings", "Yours"), Some(t.s("your-settings-note", "Saved on this device only"))))
                div class="space-y-4 mb-6" {
                    (select("tube-theme", t.s("appearance", "Appearance"), None, &own.theme, &[
                        ("dark", t.s("theme-dark", "Dark")), ("light", t.s("theme-light", "Light")), ("high-contrast", t.s("theme-high-contrast", "High contrast")),
                    ], on(Act::Theme("$value".into()))))
                    (select("tube-density", t.s("density", "Density"), None, &own.layout_density, &[
                        ("compact", t.s("density-compact", "Compact")), ("comfortable", t.s("density-comfortable", "Comfortable")), ("spacious", t.s("density-spacious", "Spacious")),
                    ], on(Act::Density("$value".into()))))
                    (switch(t.s("theater-mode", "Theater mode"), Some(t.s("theater-mode-desc", "Bigger video, chat in a drawer (T)")), own.theater_mode, Toggle::Theater))
                    (switch(t.s("enable-captions", "Enable captions"), Some(t.s("captions-desc", "Show subtitles when the video has them (C)")), own.captions_enabled, Toggle::Captions))
                    (select("tube-subtitles", subs.s("picker-label", "Subtitles"),
                        Some(if names.is_empty() { subs.s("picker-none", "This video has no subtitle files") } else { subs.s("picker-desc", "Added to this video by the person who queued it") }),
                        current, &tracks, on(Act::SubtitleTrack("$value".into()))))
                    (select("tube-subtitle-size", subs.s("size-label", "Subtitle size"), None, &ui.subtitle_size, &[
                        ("small", subs.s("size-small", "Small")), ("medium", subs.s("size-medium", "Medium")), ("large", subs.s("size-large", "Large")),
                    ], on(Act::SubtitleSize("$value".into()))))
                    (switch(t.s("show-timestamps", "Message times"), None, own.show_timestamps, Toggle::Times))
                    (switch(t.s("show-system-messages", "Room notices"), Some(t.s("show-system-messages-desc", "Joins, leaves and now-playing lines in chat")), own.show_system_messages, Toggle::Notices))
                }
            }
            @if room.is_host() {
                section {
                    (section(t.s("room-settings", "Room Settings"), Some(t.s("room-settings-note", "Applies to everyone here"))))
                    div class="space-y-4 mb-6" {
                        (switch(t.s("public-room", "Public Room"), Some(t.s("public-room-desc", "Visible in room browser")), form.public, Toggle::Public))
                        div class="flex items-center justify-between gap-3" {
                            label for="tube-max" class="text-sm font-medium text-app-text" { (t.s("max-members", "Member limit")) }
                            input id="tube-max" type="number" min="2" max=(MAX_MEMBERS) value=(form.max_text) data-input=(act(Msg::Field(Field::MaxMembers, "$value".into()))) class={ "w-20 " (input) };
                        }
                        div class="flex items-center justify-between gap-3" {
                            div class="min-w-0" {
                                label for="tube-password" class="text-sm font-medium text-app-text" { (t.s("room-password", "Password")) }
                                p class="text-xs text-app-text-dim" { (t.s("room-password-desc", "Leave empty for no password")) }
                            }
                            input id="tube-password" type="text" maxlength="64" value=(form.password) data-input=(act(Msg::Field(Field::Password, "$value".into())))
                                placeholder=(t.s("room-password-placeholder", "No password")) class={ "w-32 placeholder:text-app-text-dim " (input) };
                        }
                    }
                    (section(t.s("participation", "Participation"), None))
                    div class="space-y-4 mb-6" {
                        (switch(t.s("members-can-add-videos", "Members Can Add Videos"), None, form.allow_queue, Toggle::Queue))
                        (switch(t.s("members-can-vote-skip", "Members Can Vote Skip"), None, form.allow_skip, Toggle::Skip))
                    }
                    (section(t.s("playback", "Playback"), None))
                    div class="space-y-4 mb-6" {
                        (switch(t.s("auto-play", "Auto-Play"), None, form.auto_play, Toggle::AutoPlay))
                        (switch(t.s("wait-for-slow-peers", "Wait for buffering viewers"), Some(t.s("wait-for-slow-peers-desc", "Pause the room for a moment when someone is still loading, instead of leaving them behind")), form.wait, Toggle::Wait))
                    }
                    (section(t.s("queue", "Queue"), None))
                    div class="space-y-4 mb-6" {
                        (switch(t.s("allow-queue-voting", "Allow Queue Voting"), None, form.voting, Toggle::Voting))
                        @if form.voting { div data-key="sort" { (switch(t.s("auto-sort-by-votes", "Auto-Sort by Votes"), None, form.sort, Toggle::Sort)) } }
                        (switch(t.s("loop-queue", "Loop Queue"), None, form.looping, Toggle::Loop))
                    }
                    (section(t.s("reactions", "Reactions"), None))
                    div class="space-y-4 mb-6" {
                        (switch(t.s("custom-reactions", "Custom Reactions"), None, form.custom, Toggle::Custom))
                        @if form.custom {
                            div data-key="custom" class="pl-1" {
                                label class="block text-xs font-medium text-app-text-muted mb-1" for="rmhtube-custom-reactions" { (t.s("custom-reactions-input", "Between 4 and 12 emoji, separated by spaces")) }
                                input id="rmhtube-custom-reactions" type="text" value=(form.emoji) data-input=(act(Msg::Field(Field::Reactions, "$value".into()))) aria-invalid=(form.invalid().to_string())
                                    class="w-full rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm text-app-text placeholder:text-app-text-dim outline-none focus:ring-1 focus:ring-app-accent";
                                p class={ "mt-1 text-xs " (if form.invalid() { "text-app-danger" } else { "text-app-text-dim" }) } { (t.count("custom-reactions-count", "{{count}} selected", "{{count}} selected", count as i64)) }
                            }
                        }
                    }
                    button type="button" data-do=(on(Act::SaveRoom)) disabled[form.invalid()]
                        class="w-full py-2.5 rounded-app-sm font-semibold text-app-accent-fg transition-colors disabled:opacity-50 bg-app-accent hover:bg-app-accent-hover" {
                        (if form.saved != 0 { t.s("room-settings-saved", "Saved") } else { t.s("save-room-settings", "Save room settings") })
                    }
                }
            } @else {
                p class="mt-6 text-xs text-app-text-dim" { (t.s("room-settings-host-only", "Room settings — the queue, reactions and who can do what — are set by the host.")) }
            }
        },
    )
}

fn ban_list(app_: &Stage, room: &Room) -> Html {
    let t = use_t("c-rmhtube");
    let title = t.s("banned-users", "Banned Users");
    modal(
        "max-w-sm",
        title,
        html! {
            (heading(title))
            @if room.banned_users.is_empty() {
                p class="text-sm text-center py-6 text-app-text-dim" { (t.s("no-banned-users", "No banned users")) }
            } @else {
                div class="space-y-2 max-h-72 overflow-y-auto" {
                    @for ban in &room.banned_users {
                        div data-key=(ban.user_id) class="flex items-center justify-between p-3 rounded-app-sm bg-app-bg border border-app-border" {
                            div class="min-w-0 flex-1" {
                                p class="text-sm font-medium truncate text-app-text" { (ban.user_name) }
                                p class="text-xs text-app-text-dim" {
                                    (t.with("banned-at", "Banned {{time}}", &[("time", &super::super::dates::since(ban.banned_at, app_.clock))]))
                                    @if let Some(reason) = ban.reason.as_deref().filter(|r| !r.is_empty()) { " · " (reason) }
                                }
                            }
                            button type="button" data-do=(act(Msg::Members(members::Act::Unban(ban.user_id.clone())))) title=(t.s("unban-user-title", "Unban user"))
                                class="shrink-0 ml-2 flex items-center gap-1 rounded-app-sm px-2 py-1 text-xs transition-colors bg-app-surface-hover text-app-text-muted hover:text-app-success hover:bg-app-success-dim" {
                                (icon("undo-2", "h-3 w-3")) (t.s("unban", "Unban"))
                            }
                        }
                    }
                }
            }
        },
    )
}

fn invite(ui: &RoomUi, expiry: &str, uses: u32, copied: bool) -> Html {
    let t = use_t("c-rmhtube");
    let title = t.s("invite-to-room", "Invite to Room");
    let chip = |on_: bool| {
        if on_ {
            "border-app-accent bg-app-accent-dim text-app-accent"
        } else {
            "border-app-border text-app-text-muted hover:border-app-border-bright"
        }
    };
    let link = format!("{}/rmhtube/{}", ui.origin, ui.code);
    let label = "block text-xs font-medium mb-1.5 text-app-text-dim";
    modal(
        "max-w-sm",
        title,
        html! {
            div class="flex items-center justify-between mb-4" {
                div class="flex items-center gap-2" { (icon("link-2", "h-5 w-5 text-app-accent")) h3 class="text-lg font-semibold text-app-text" { (title) } }
                (super::queue::close_button())
            }
            div class="mb-5" {
                label class=(label) { (t.s("room-link", "Room Link")) }
                div class="flex items-center gap-2" {
                    input aria-label=(t.s("field-room-link", "Room link")) type="text" readonly value=(link)
                        class="flex-1 min-w-0 px-3 py-2 rounded-app-sm text-xs font-mono border border-app-border bg-app-bg text-app-text-muted outline-none";
                    button type="button" data-do=(on(Act::CopyLink)) title=(t.s("copy-link", "Copy link")) aria-label=(t.s("copy-link", "Copy link"))
                        class="shrink-0 rounded-app-sm px-3 py-2 transition-colors bg-app-surface-hover text-app-text-muted hover:text-app-text" {
                        @if copied { (icon("check", "h-4 w-4 text-app-success")) } @else { (icon("copy", "h-4 w-4")) }
                    }
                }
            }
            div class="space-y-4" {
                div {
                    label class=(label) { (t.s("expires-after", "Expires After")) }
                    div class="flex flex-wrap gap-1.5" {
                        @for (value, key, english) in [("1h", "expiry-1h", "1 hour"), ("6h", "expiry-6h", "6 hours"), ("24h", "expiry-24h", "24 hours"), ("7d", "expiry-7d", "7 days"), ("never", "expiry-never", "Never")] {
                            button type="button" data-do=(on(Act::Expiry(value.to_owned()))) aria-pressed=((expiry == value).to_string())
                                class={ "text-xs px-2.5 py-1 rounded-app-sm transition-colors border " (chip(expiry == value)) } { (t.of(key, english)) }
                        }
                    }
                }
                div {
                    label class=(label) { (t.s("max-uses", "Max Uses")) }
                    div class="flex flex-wrap gap-1.5" {
                        @for (value, key, english) in [(0, "uses-no-limit", "No limit"), (1, "uses-1", "1 use"), (5, "uses-5", "5 uses"), (10, "uses-10", "10 uses"), (25, "uses-25", "25 uses")] {
                            button type="button" data-do=(on(Act::Uses(value))) aria-pressed=((uses == value).to_string())
                                class={ "text-xs px-2.5 py-1 rounded-app-sm transition-colors border " (chip(uses == value)) } { (t.of(key, english)) }
                        }
                    }
                }
            }
            button type="button" data-do=(on(Act::CreateInvite)) class="w-full mt-5 py-2.5 rounded-app-sm font-semibold text-app-accent-fg transition-colors bg-app-accent hover:bg-app-accent-hover" {
                (t.s("create-invite-link", "Create Invite Link"))
            }
        },
    )
}

fn report(reason: &str, details: &str, sending: bool) -> Html {
    let t = use_t("c-moderation");
    let reasons = [
        ("SPAM", "reason-spam", "Spam or scam"),
        ("HARASSMENT", "reason-harassment", "Harassment or bullying"),
        ("HATE", "reason-hate", "Hate speech"),
        ("VIOLENCE", "reason-violence", "Violence or threats"),
        ("SEXUAL", "reason-sexual", "Sexual or explicit content"),
        ("SELF_HARM", "reason-self-harm", "Self-harm"),
        ("MISINFORMATION", "reason-misinformation", "Misinformation"),
        ("ILLEGAL", "reason-illegal", "Illegal content"),
        ("OTHER", "reason-other", "Something else"),
    ];
    dialog(
        "sm:max-w-md",
        "report-title",
        html! {
            div class="flex flex-col gap-1.5" {
                h2 id="report-title" class="text-lg font-semibold" { (t.s("dialog-title", "Report content")) }
                p class="text-sm text-site-text-muted" { (t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting.")) }
            }
            fieldset class="space-y-1.5" {
                @for (value, key, english) in reasons {
                    label class={ "flex cursor-pointer items-center gap-3 rounded-site-sm border px-3 py-2 text-sm transition-colors " (if reason == value { "border-site-accent bg-site-bg-subtle text-site-text" } else { "border-site-border text-site-text-muted hover:bg-site-surface-hover" }) } {
                        input type="radio" name="report-reason" value=(value) checked[reason == value] data-change=(on(Act::Reason(value.to_owned()))) class="size-4 accent-site-accent";
                        (t.of(key, english))
                    }
                }
            }
            textarea aria-label=(t.s("field-report-details", "Report details")) maxlength=(REPORT_DETAILS_MAX) rows="3" data-value=(details)
                data-input=(act(Msg::Field(Field::ReportDetails, "$value".into()))) placeholder=(t.s("details-placeholder", "Add any details (optional)"))
                class="surface-field min-h-0 w-full resize-none rounded-site-sm px-3 py-2 text-sm text-site-text" {}
            div class="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end" {
                button type="button" data-do=(act(Msg::Close)) disabled[sending] class=(button_class("ghost", "")) { (t.s("cancel", "Cancel")) }
                button type="button" data-do=(on(Act::SendReport)) disabled[reason.is_empty() || sending] class=(button_class("default", "")) {
                    (if sending { t.s("submitting", "Submitting…") } else { t.s("submit-report", "Submit report") })
                }
            }
        },
    )
}

fn shortcuts() -> Html {
    let t = use_t("c-rmhtube");
    let groups = [
        (
            t.s("shortcuts-group-playback", "Playback"),
            [
                ("Space", t.s("shortcut-play-pause", "Play / Pause")),
                ("←", t.s("shortcut-seek-back", "Seek back 10s")),
                ("→", t.s("shortcut-seek-forward", "Seek forward 10s")),
                ("N", t.s("shortcut-skip-next", "Skip to next")),
            ],
        ),
        (
            t.s("shortcuts-group-audio-video", "Audio & Video"),
            [
                ("↑", t.s("shortcut-volume-up", "Volume up")),
                ("↓", t.s("shortcut-volume-down", "Volume down")),
                ("M", t.s("shortcut-toggle-mute", "Toggle mute")),
                ("C", t.s("shortcut-toggle-captions", "Toggle captions")),
            ],
        ),
        (
            t.s("shortcuts-group-display", "Display"),
            [
                ("F", t.s("shortcut-toggle-fullscreen", "Toggle fullscreen")),
                ("T", t.s("shortcut-toggle-theater", "Toggle theater mode")),
                ("P", t.s("shortcut-toggle-pip", "Toggle picture-in-picture")),
                ("?", t.s("shortcut-show-help", "Show this help")),
            ],
        ),
    ];
    let title = t.s("keyboard-shortcuts-title", "Keyboard Shortcuts");
    html! {
        div class="rmhtube-shortcuts-overlay" {
            div class="absolute inset-0 app-scrim" data-do=(act(Msg::Close)) {}
            div role="dialog" aria-modal="true" aria-label=(title) class="relative w-full max-w-md rounded-app app-glass p-6" {
                div class="flex items-center justify-between mb-5" { h3 class="text-lg font-semibold text-app-text" { (title) } (super::queue::close_button()) }
                div class="space-y-5" {
                    @for (name, keys) in groups {
                        div {
                            h4 class="text-xs font-semibold uppercase tracking-wider mb-2 text-app-text-dim" { (name) }
                            div class="space-y-1.5" {
                                @for (key, label) in keys {
                                    div class="flex items-center justify-between text-sm" {
                                        span class="text-app-text-muted" { (label) }
                                        div class="flex items-center gap-1" { kbd { (key) } }
                                    }
                                }
                            }
                        }
                    }
                }
                p class="mt-5 text-xs text-center text-app-text-dim" { (t.s("shortcuts-disabled-hint", "Shortcuts are disabled when a text input is focused")) }
            }
        }
    }
}

pub fn tour(ui: &RoomUi) -> Html {
    let t = use_t("c-rmhtube");
    let steps = [
        ("🎬", t.s("tour-welcome-title-v2", "Welcome to RMH Tube"), t.s("tour-welcome-desc", "Watch videos together in real-time with friends. The host controls playback and everyone stays in sync.")),
        ("➕", t.s("tour-add-videos-title", "Add Videos"), t.s("tour-add-videos-desc", "Click the \"Add\" button in the queue panel to add YouTube, Twitch, or direct video links.")),
        ("💬", t.s("tour-chat-title", "Chat & React"), t.s("tour-chat-desc", "Chat with everyone in real-time. React to messages, mention others with @, and send emoji reactions.")),
        ("⌨️", t.s("tour-shortcuts-title", "Keyboard Shortcuts"), t.s("tour-shortcuts-desc", "Press Shift+? to see all keyboard shortcuts. Use Space to play/pause, arrows to seek, and more.")),
        ("🔗", t.s("tour-share-title", "Share the Room"), t.s("tour-share-desc", "Click the room code in the header to copy the invite link. Share it with friends to watch together!")),
    ];
    let step = (ui.toured as usize).min(steps.len() - 1);
    let (picture, title, description) = steps[step];
    let last = step == steps.len() - 1;
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center p-4" {
            div class="absolute inset-0 app-scrim" data-do=(on(Act::TourClose)) {}
            div role="group" aria-label=(title) class="relative w-full max-w-sm rounded-app app-glass p-6" {
                button type="button" data-do=(on(Act::TourClose)) aria-label=(use_t("c-ui").s("close", "Close")) class="absolute top-3 right-3 rounded-app-sm p-1 text-app-text-dim hover:text-app-text" { (icon("x", "h-4 w-4")) }
                div class="flex items-center gap-1 mb-4" {
                    @for i in 0..steps.len() { div class={ "h-1 flex-1 rounded-full transition-colors " (if i <= step { "bg-app-accent" } else { "bg-app-border" }) } {} }
                }
                div class="text-center mb-6" {
                    span class="text-4xl mb-3 block" { (picture) }
                    h3 class="text-lg font-semibold mb-2 text-app-text" { (title) }
                    p class="text-sm text-app-text-muted" { (description) }
                }
                div class="flex items-center justify-between" {
                    button type="button" data-do=(on(Act::TourBack)) disabled[step == 0]
                        class="flex items-center gap-1 text-sm px-3 py-1.5 rounded-app-sm transition-colors disabled:opacity-30 text-app-text-muted hover:text-app-text hover:bg-app-surface-hover" {
                        (icon("chevron-left", "h-3.5 w-3.5")) (t.s("back", "Back"))
                    }
                    span class="text-xs text-app-text-dim" { (step + 1) " / " (steps.len()) }
                    button type="button" data-do=(on(Act::TourNext)) class="flex items-center gap-1 text-sm px-3 py-1.5 rounded-app-sm transition-colors bg-app-accent text-app-accent-fg hover:bg-app-accent-hover" {
                        @if last { (icon("sparkles", "h-3.5 w-3.5")) (t.s("get-started", "Get Started")) }
                        @else { (t.s("next", "Next")) (icon("chevron-right", "h-3.5 w-3.5")) }
                    }
                }
                @if !last {
                    button type="button" data-do=(on(Act::TourClose)) class="w-full mt-3 text-xs text-center text-app-text-dim hover:text-app-text-muted" { (t.s("skip-tour", "Skip tour")) }
                }
            }
        }
    }
}

pub fn sheet(ui: &RoomUi, app_: &Stage, room: &Room) -> Html {
    match &ui.sheet {
        None => html! {},
        Some(Sheet::Shortcuts) => shortcuts(),
        Some(Sheet::BanList) => ban_list(app_, room),
        Some(Sheet::Invite { expiry, uses, copied }) => invite(ui, expiry, *uses, *copied),
        Some(Sheet::Settings(form)) => settings(ui, app_, room, form),
        Some(Sheet::Add(add)) => add_dialog(add),
        Some(Sheet::Save(save)) => save_dialog(save, &room.queue),
        Some(Sheet::Subtitles(upload)) => subtitles_dialog(upload, room),
        Some(Sheet::AddTo(to)) => add_to_dialog(to),
        Some(Sheet::Ban { name, reason, .. }) => members::ban_dialog(name, reason),
        Some(Sheet::Report { reason, details, sending, .. }) => report(reason, details, *sending),
    }
}
