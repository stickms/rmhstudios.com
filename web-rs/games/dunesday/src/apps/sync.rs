//! Sync Center (`SyncApp.tsx`, `Connect.tsx`, `MarathonLink.tsx`): turning sync on and off, the live calendar, RSS and
//! Discord. The saving itself is `ui::sync`'s.

use kit::{Html, Start, T, use_t};
use maud::html;
use serde::{Deserialize, Serialize};

use super::planner::glyphs::{self, glyph};
use super::planner::parts;
use crate::engine::ics::encode_component;
use crate::engine::value::Object;
use crate::ui::app::{App, At, Ctx};
use crate::ui::msg::Msg as Desktop;
use crate::ui::sync::{Msg as Cloud, Slot, Status};

const ARMED_MS: f64 = 6000.0;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Copy {
    Device,
    Calendar,
    Rss,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Enable,
    /// The first press arms, the second turns it off.
    Disable,
    Disarm(u32),
    Copy(Copy),
    Copied(bool, Copy),
    Url(String),
    Name(String),
    Daily,
    Progress,
    Save,
    Remove,
    Test,
    /// The feed it was about, whether the webhook was removed, and the answer.
    Saved(String, bool, u16, String),
    Tested(u16, String),
}

/// What the server keeps of Discord: the webhook is masked.
#[derive(Deserialize)]
struct Discord {
    webhook: Option<String>,
    daily: bool,
    progress: bool,
    name: Option<String>,
}

#[derive(Default)]
pub struct Sync {
    url: String,
    /// What the reader changed and has not saved; else the server's shows.
    name: Option<String>,
    daily: Option<bool>,
    progress: Option<bool>,
    /// A save or a test is on its way.
    busy: bool,
    armed: Option<u32>,
    serial: u32,
}

/// The server's `{error}`.
fn refusal(text: &str) -> Option<String> {
    Object::read(text).get::<String>("error").filter(|e| !e.is_empty())
}

fn discord(json: Option<&str>) -> Option<Discord> {
    json.and_then(kit::json::read)
}

fn origin() -> String {
    let home = Start::address_of("/");
    home.strip_suffix('/').unwrap_or(&home).to_owned()
}

fn feeds(slot: &Slot) -> (String, String) {
    let base = [&origin(), "/api/dunesday/feeds/", &slot.feed_id].concat();
    ([&base, "/calendar.ics"].concat(), [&base, "/rss.xml"].concat())
}

fn webcal(https: &str) -> String {
    let rest = https.split_once("://").map_or(https, |(_, rest)| rest);
    ["webcal://", rest].concat()
}

impl App for Sync {
    type Msg = Msg;

    fn open(_: &mut Ctx<Msg>) -> Self {
        Self::default()
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        if !matches!(msg, Msg::Disable | Msg::Disarm(_)) {
            self.armed = None;
        }
        match msg {
            Msg::Enable => ctx.desktop(Desktop::Sync(Cloud::Enable)),
            Msg::Disable => {
                if self.armed.take().is_some() {
                    ctx.desktop(Desktop::Sync(Cloud::Disable));
                } else {
                    self.serial += 1;
                    self.armed = Some(self.serial);
                    ctx.later(ARMED_MS, Msg::Disarm(self.serial));
                }
            }
            Msg::Disarm(serial) => {
                if self.armed == Some(serial) {
                    self.armed = None;
                }
            }
            Msg::Copy(what) => {
                let Some(slot) = &ctx.desk.sync.slot else { return };
                let (calendar, rss) = feeds(slot);
                let text = match what {
                    Copy::Device => format!("{}/dunesday#sync={}.{}", origin(), slot.feed_id, slot.token),
                    Copy::Calendar => calendar,
                    Copy::Rss => rss,
                };
                parts::copy_then(ctx, &text, move |done| Msg::Copied(done, what));
            }
            Msg::Copied(done, what) => {
                let t = ctx.desk.words();
                let said = match what {
                    _ if !done => t.s("copy-failed", "Couldn’t copy — your browser blocked the clipboard."),
                    Copy::Device => t.s(
                        "device-copied",
                        "Link copied. Open it on your other device — keep it private, it can edit your plan.",
                    ),
                    Copy::Calendar => t.s("cal-copied", "Calendar URL copied."),
                    Copy::Rss => t.s("rss-copied", "RSS URL copied."),
                };
                parts::toast(ctx, said);
            }
            Msg::Url(url) => self.url = url,
            Msg::Name(name) => self.name = Some(name),
            Msg::Daily => self.daily = Some(!self.settings(ctx).1),
            Msg::Progress => self.progress = Some(!self.settings(ctx).2),
            Msg::Save => {
                let url = self.url.trim().to_owned();
                self.save(ctx, (!url.is_empty()).then_some(url), false);
            }
            Msg::Remove => self.save(ctx, None, true),
            Msg::Test => {
                let saved = discord(ctx.desk.sync.discord.as_deref()).and_then(|d| d.webhook);
                let url = self.url.trim().to_owned();
                if self.busy || url.is_empty() && saved.is_none() {
                    return;
                }
                let Some(slot) = ctx.desk.sync.slot.clone() else { return };
                let mut body = Object::default();
                body.set("webhookUrl", &(!url.is_empty()).then_some(url));
                self.busy = true;
                post(ctx, "POST", &slot, body, Msg::Tested);
            }
            Msg::Saved(feed, removed, status, text) => {
                self.busy = false;
                let t = ctx.desk.words();
                if status / 100 != 2 {
                    let said = refusal(&text).unwrap_or_else(|| "Could not save.".to_owned());
                    return parts::toast(ctx, &said);
                }
                let view = Object::read(&text).get::<kit::json::Raw>("discord").map(|r| r.0).filter(|d| d != "null");
                if view.is_some() && ctx.desk.sync.slot.as_ref().is_some_and(|s| s.feed_id == feed) {
                    ctx.desk.sync.discord = view;
                    (self.name, self.daily, self.progress) = (None, None, None);
                }
                self.url.clear();
                parts::toast(
                    ctx,
                    if removed {
                        t.s("discord-removed", "Discord webhook removed.")
                    } else {
                        t.s("discord-saved", "Discord settings saved.")
                    },
                );
            }
            Msg::Tested(status, text) => {
                self.busy = false;
                if status / 100 == 2 {
                    let t = ctx.desk.words();
                    parts::toast(ctx, t.s("discord-test-ok", "Test message sent — check the channel."));
                } else {
                    let said = refusal(&text).unwrap_or_else(|| "Discord rejected the message.".to_owned());
                    parts::toast(ctx, &said);
                }
            }
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let sync = &at.desk.sync;
        let status = match sync.status {
            Status::Saving => t.s("sync-saving", "Saving…"),
            Status::Error => t.s("sync-error", "Couldn’t save — will retry on your next change"),
            _ => t.s("sync-saved", "Synced"),
        };
        let extra = sync.slot.as_ref().map(|_| {
            html! { span class="ds-hint" style="margin-left:auto" role="status" { (status) } }
        });
        let body = html! {
            @match &sync.slot {
                None => div class="ds-stack" style="gap:12px" data-key="off" {
                    p style="margin:0" {
                        (t.s("connect-intro", "Subscribe to your plan in Apple, Google or Outlook Calendar, follow it in any RSS reader, and get tonight’s lineup and your progress posted to a Discord channel. Everything updates by itself as you tick titles off."))
                    }
                    p class="ds-hint" style="margin:0" {
                        (t.s("connect-privacy", "This saves a copy of your plan on RMH Studios under a private, unguessable link. No account needed. Anyone with the calendar or RSS link can see your watch list, but only this browser can change it. You can turn it off any time, which deletes the copy."))
                    }
                    div {
                        button type="button" class="ds-btn ds-btn--green" disabled[sync.status == Status::Saving]
                            data-do=(at.act(Msg::Enable)) {
                            (glyph(glyphs::CLOUD_UPLOAD, 16))
                            (t.s("sync-enable", "Turn on sync"))
                        }
                    }
                },
                Some(slot) => {
                    (self.panels(at, slot))
                    div class="ds-row ds-no-print" data-key="ways" {
                        button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::Copy(Copy::Device))) {
                            (glyph(glyphs::SMARTPHONE, 14))
                            (t.s("device-link", "Open on another device"))
                        }
                        button type="button" data-do=(at.act(Msg::Disable))
                            class=(if self.armed.is_some() { "ds-btn ds-btn--sand ds-btn--sm" } else { "ds-btn ds-btn--ghost ds-btn--sm" }) {
                            (glyph(glyphs::CLOUD_OFF, 14))
                            @if self.armed.is_some() {
                                (t.s("sync-disable-confirm", "Click again — links will stop working"))
                            } @else {
                                (t.s("sync-disable", "Turn off sync"))
                            }
                        }
                    }
                },
            }
        };
        let id = format!("ds-connect-{}", at.win.id);
        let title = t.s("connect-title", "Calendar, RSS & Discord");
        parts::group(&id, title, Some(glyph(glyphs::CALENDAR_CHECK, 16)), extra, "ds-stack", None, body)
    }
}

/// A send to the Discord route, with the slot's token.
fn post(
    ctx: &mut Ctx<Msg>,
    method: &'static str,
    slot: &Slot,
    body: Object,
    then: impl FnOnce(u16, String) -> Msg + 'static,
) {
    let path = ["/api/dunesday/sync/", &slot.feed_id, "/discord"].concat();
    let headers = vec![("x-dunesday-token", slot.token.clone()), ("content-type", "application/json".to_owned())];
    ctx.send_once(method, &path, Some(body.text()), headers, |a| then(a.status, a.text));
}

/// The head of a card: an icon and a name.
fn head(icon: &str, name: &str, extra: Option<Html>) -> Html {
    html! {
        div class="ds-row" style="margin-bottom:8px" {
            (glyph(icon, 18))
            strong { (name) }
            @if let Some(extra) = extra { (extra) }
        }
    }
}

impl Sync {
    /// The name, and the two posts, as they stand.
    fn shown(&self, saved: Option<&Discord>) -> (String, bool, bool) {
        (
            self.name.clone().or_else(|| saved.and_then(|d| d.name.clone())).unwrap_or_default(),
            self.daily.or(saved.map(|d| d.daily)).unwrap_or(true),
            self.progress.or(saved.map(|d| d.progress)).unwrap_or(true),
        )
    }

    fn settings(&self, ctx: &Ctx<Msg>) -> (String, bool, bool) {
        self.shown(discord(ctx.desk.sync.discord.as_deref()).as_ref())
    }

    /// `url` None keeps the saved webhook, unless it is to be removed.
    fn save(&mut self, ctx: &mut Ctx<Msg>, url: Option<String>, remove: bool) {
        let saved = discord(ctx.desk.sync.discord.as_deref());
        let held = saved.as_ref().is_some_and(|d| d.webhook.is_some());
        if self.busy || url.is_none() && !held {
            return;
        }
        let Some(slot) = ctx.desk.sync.slot.clone() else { return };
        let (name, daily, progress) = self.shown(saved.as_ref());
        let mut body = Object::default();
        if url.is_some() || remove {
            body.set("webhookUrl", &url);
        }
        body.set("daily", &daily);
        body.set("progress", &progress);
        let name = name.trim();
        body.set("name", &(!name.is_empty()).then(|| name.to_owned()));
        self.busy = true;
        let feed = slot.feed_id.clone();
        post(ctx, "PUT", &slot, body, move |status, text| Msg::Saved(feed, remove, status, text));
    }

    fn panels(&self, at: &At<Msg>, slot: &Slot) -> Html {
        let t = at.t;
        let (calendar, rss) = feeds(slot);
        let google = ["https://calendar.google.com/calendar/r?cid=", &encode_component(&webcal(&calendar))].concat();
        let outlook = [
            "https://outlook.live.com/calendar/0/addfromweb?url=",
            &encode_component(&calendar),
            "&name=",
            &encode_component("Dunesday Marathon"),
        ]
        .concat();
        let marathon: T = use_t("f-tools");
        let copy_url = t.s("copy-url", "Copy URL");
        html! {
            div class="ds-stack" data-key="panels" {
                div class="ds-card" style="padding:16px" {
                    (head(glyphs::CALENDAR_CHECK, t.s("cal-title", "Live calendar"), None))
                    p class="ds-hint" style="margin:0 0 12px" {
                        (t.s("cal-hint", "A subscription, not a one-off file: every watch night appears at your start time, and your calendar re-plans itself when you tick titles off or skip a night (calendars refresh every hour or so)."))
                    }
                    div class="ds-row" {
                        a class="ds-btn ds-btn--sm" href=(webcal(&calendar)) { (t.s("cal-apple", "Apple Calendar")) }
                        a class="ds-btn ds-btn--sm" href=(google) target="_blank" rel="noopener noreferrer" {
                            (t.s("cal-google", "Google Calendar"))
                            (glyph(glyphs::EXTERNAL_LINK, 12))
                        }
                        a class="ds-btn ds-btn--sm" href=(outlook) target="_blank" rel="noopener noreferrer" {
                            (t.s("cal-outlook", "Outlook"))
                            (glyph(glyphs::EXTERNAL_LINK, 12))
                        }
                        button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::Copy(Copy::Calendar))) {
                            (glyph(glyphs::COPY, 14))
                            (copy_url)
                        }
                    }
                }
                div class="ds-card" style="padding:16px" {
                    (head(glyphs::RSS, t.s("rss-title", "RSS feed"), None))
                    p class="ds-hint" style="margin:0 0 12px" {
                        (t.s("rss-hint", "Tonight’s lineup plus every title you finish. Works with any feed reader or RSS-to-anything bridge."))
                    }
                    div class="ds-row" {
                        input class="ds-input" style="flex:1 1 240px" readonly value=(rss)
                            aria-label=(t.s("rss-title", "RSS feed"));
                        button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::Copy(Copy::Rss))) {
                            (glyph(glyphs::COPY, 14))
                            (copy_url)
                        }
                        a class="ds-btn ds-btn--ghost ds-btn--sm" href=(rss) target="_blank" rel="noopener noreferrer" {
                            (glyph(glyphs::EXTERNAL_LINK, 14))
                            (t.s("open", "Open"))
                        }
                    }
                }
                (self.card(at))
                div class="ds-card" style="padding:16px" {
                    div class="ds-row" style="margin-bottom:8px" {
                        strong { (marathon.s("marathon-link-title", "Plan a marathon of your own")) }
                    }
                    p class="ds-hint" style="margin:0 0 12px" {
                        (marathon.s("marathon-link-body", "Build a watch list for any franchise, set a deadline, and share the schedule."))
                    }
                    a class="ds-btn ds-btn--ghost ds-btn--sm" href="/marathon" {
                        (glyph(glyphs::EXTERNAL_LINK, 14))
                        (marathon.s("marathon-link-open", "Open the marathon planner"))
                    }
                }
            }
        }
    }

    fn card(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let saved = discord(at.desk.sync.discord.as_deref());
        let webhook = saved.as_ref().and_then(|d| d.webhook.as_deref());
        let (name, daily, progress) = self.shown(saved.as_ref());
        let nothing = self.url.trim().is_empty() && webhook.is_none();
        let connected = webhook.map(|_| {
            html! { span class="ds-tag ds-tag--extra" { (t.s("discord-connected", "Connected")) } }
        });
        html! {
            div class="ds-card" style="padding:16px" {
                (head(glyphs::MESSAGE_SQUARE, t.s("discord-title", "Discord updates"), connected))
                p class="ds-hint" style="margin:0 0 12px" {
                    (t.s("discord-hint", "In Discord: Channel Settings → Integrations → Webhooks → New Webhook → Copy Webhook URL, then paste it here. Great for a watch-party server."))
                }
                div class="ds-stack" style="gap:12px" {
                    label class="ds-field" {
                        span class="ds-label" {
                            @if let Some(masked) = webhook {
                                (t.with("discord-replace", "Webhook ({{masked}}) — paste a new one to replace it", &[("masked", &masked)]))
                            } @else {
                                (t.s("discord-url", "Webhook URL"))
                            }
                        }
                        input class="ds-input" type="url" inputmode="url" autocomplete="off"
                            placeholder="https://discord.com/api/webhooks/…" value=(self.url) data-controlled
                            data-input=(at.act(Msg::Url("$value".into())));
                    }
                    label class="ds-field" {
                        span class="ds-label" { (t.s("discord-name", "Your name in posts (optional)")) }
                        input class="ds-input" maxlength="40" value=(name) data-input=(at.act(Msg::Name("$value".into())));
                    }
                    label class="ds-check" {
                        input type="checkbox" checked[daily] data-change=(at.act(Msg::Daily));
                        span { (t.s("discord-daily", "Post tonight’s lineup an hour before I start")) }
                    }
                    label class="ds-check" {
                        input type="checkbox" checked[progress] data-change=(at.act(Msg::Progress));
                        span { (t.s("discord-progress", "Post when I finish titles and phases")) }
                    }
                    div class="ds-row" {
                        button type="button" class="ds-btn ds-btn--sm" disabled[self.busy || nothing]
                            data-do=(at.act(Msg::Save)) { (t.s("discord-save", "Save")) }
                        button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" disabled[self.busy || nothing]
                            data-do=(at.act(Msg::Test)) {
                            (glyph(glyphs::SEND, 14))
                            (t.s("discord-test", "Send a test"))
                        }
                        @if webhook.is_some() {
                            button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" disabled[self.busy]
                                data-do=(at.act(Msg::Remove)) {
                                (glyph(glyphs::TRASH_2, 14))
                                (t.s("discord-remove", "Remove"))
                            }
                        }
                    }
                }
            }
        }
    }
}
