//! What happens by the calendar: recurring threads (`ModRecurring.tsx`), read-alongs (`ReadAlongStart.tsx`), and the
//! owner's offer of the community to a moderator (`HandoverPanel.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Here, answer, around, failed, nothing};
use crate::address::segment;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::pages::Answers;
use crate::ui::button::{Size, Variant};

const MONTH_DAYS: u32 = 28;
const READ_ALONGS_MAX: usize = 2;
/// Monday first, as the forms list them. Sunday is 0.
const WEEK: [usize; 7] = [1, 2, 3, 4, 5, 6, 0];
/// In English; `browser/community_mod` names them in the page's language.
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

#[derive(Deserialize, Default)]
struct Author {
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    id: String,
    title: String,
    body: String,
    flair_id: Option<String>,
    cadence: String,
    weekday: Option<usize>,
    day_of_month: Option<u32>,
    time: String,
    time_zone: String,
    next_at: String,
    active: bool,
    paused_reason: Option<String>,
    last_post_id: Option<String>,
    last_posted_at: Option<String>,
    author: Option<Author>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Threads {
    threads: Vec<Thread>,
    max_active: usize,
}

fn weekday(day: usize) -> AnyView {
    view! { <span data-dow=day % 7>{WEEKDAYS[day % 7]}</span> }.into_any()
}

fn status(thread: &Thread) -> &'static str {
    let t = use_t("recurring-threads");
    if thread.active {
        return t.s("status-active", "Active");
    }
    match thread.paused_reason.as_deref() {
        Some("author_not_moderator") => {
            t.s("paused-author", "Paused: the author is no longer a moderator. Save it to post as you.")
        }
        Some("author_sanctioned") => t.s("paused-sanctioned", "Paused: the author cannot post here right now"),
        Some("community_gone") => t.s("paused-community", "Paused: the community is not available"),
        Some("gate_refused") => t.s("paused-refused", "Paused: the community rules refused the post"),
        Some("held_by_automod") => t.s("paused-automod", "Paused: AutoMod would have held the post"),
        Some("publish_failed") => t.s("paused-failed", "Paused: posting failed several times"),
        _ => t.s("paused-manual", "Paused"),
    }
}

fn thread_row(thread: Thread, full: bool) -> AnyView {
    let t = use_t("recurring-threads");
    let cadence = if thread.cadence == "weekly" {
        let line = t
            .s("cadence-weekly", "Every {{weekday}} at {{time}} ({{zone}})")
            .replace("{{time}}", &thread.time)
            .replace("{{zone}}", &thread.time_zone);
        let (before, after) = around(&line, "{{weekday}}");
        view! { {before} {weekday(thread.weekday.unwrap_or(0))} {after} }.into_any()
    } else {
        let words = t.with(
            "cadence-monthly",
            "On day {{day}} of every month at {{time}} ({{zone}})",
            &[("day", &thread.day_of_month.unwrap_or(1)), ("time", &thread.time), ("zone", &thread.time_zone)],
        );
        view! { {words.into_owned()} }.into_any()
    };
    let next = if thread.active {
        let line = super::dated(t.s("next", "Next post: {{date}}"), "{{date}}", &thread.next_at, "datetime");
        view! { {line} " · " {status(&thread)} }.into_any()
    } else {
        view! { {status(&thread)} }.into_any()
    };
    let handle = thread.author.as_ref().and_then(|a| a.handle.clone());
    let last = thread.last_posted_at.as_ref().map(|at| {
        let open = thread.last_post_id.as_ref().zip(handle.as_ref()).map(|(post, handle)| {
            let to = crate::link::localized(&["/u/", &segment(handle), "/post/", post].concat());
            view! { " · " <a class="md-link" href=to>{t.s("last-open", "Open")}</a> }
        });
        let line = super::dated(t.s("last", "Last post: {{date}}"), "{{date}}", at, "datetime");
        view! { <p class="t-meta">{line} {open}</p> }
    });
    let edit = t.s("edit", "Edit");
    let delete = t.s("delete", "Delete");
    let toggle = if thread.active { t.s("pause", "Pause") } else { t.s("resume", "Resume") };
    view! {
        <li
            class="md-row"
            data-id=thread.id.clone()
            data-title=thread.title.clone()
            data-body=thread.body.clone()
            data-flair=thread.flair_id.clone().unwrap_or_default()
            data-cadence=thread.cadence.clone()
            data-weekday=thread.weekday.unwrap_or(1)
            data-day=thread.day_of_month.unwrap_or(1)
            data-time=thread.time.clone()
            data-zone=thread.time_zone.clone()
        >
            <p><strong dir="auto">{thread.title.clone()}</strong></p>
            <p class="t-meta">{cadence}</p>
            <p class="t-meta">{next}</p>
            {last}
            <div class="md-acts">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::Sm)
                    data-act="now"
                    data-ask=t.s("now-confirm", "Post this thread now?")
                    data-ask-body=t.s("now-confirm-hint", "It is posted at once. The schedule does not change.")
                    data-ask-yes=t.s("now", "Post now")
                    data-done=t.s("now-done", "Posted")
                >
                    {t.s("now", "Post now")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::Sm)
                    data-act="pause"
                    data-to=(!thread.active).to_string()
                    disabled=!thread.active && full
                >
                    {toggle}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-act="thread-edit"
                    aria-label=edit
                    title=edit
                >
                    {icon(Icon::Pencil, "h-4 w-4")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-act="thread-delete"
                    data-ask=t.s("delete-confirm", "Delete this recurring thread?")
                    data-ask-body=t
                        .s("delete-confirm-hint", "It stops posting. Posts it already made stay. The deletion is logged.")
                    data-ask-yes=delete
                    data-danger=""
                    aria-label=delete
                    title=delete
                >
                    {icon(Icon::Trash2, "h-4 w-4")}
                </button>
            </div>
        </li>
    }
    .into_any()
}

/// The head of a dialog the browser opens from a template.
fn dialog_head(title: AnyView, hint: &str) -> AnyView {
    let hint = hint.to_owned();
    view! {
        <div class=crate::islands::dialog::HEADER>
            <h2 data-dialog-title="" class="t-heading">{title}</h2>
            <p data-dialog-description="" class="text-sm text-site-text-muted">{hint}</p>
        </div>
    }
    .into_any()
}

fn days_of_week(selected: usize) -> AnyView {
    WEEK.into_iter()
        .map(|day| view! { <option value=day data-dow=day selected=day == selected>{WEEKDAYS[day]}</option> })
        .collect_view()
        .into_any()
}

#[derive(Deserialize)]
struct Flair {
    id: String,
    name: String,
}

fn dialog_button(variant: Variant, act: &'static str, label: &str, off: bool) -> AnyView {
    let label = label.to_owned();
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            class=variant.class(Size::Default)
            data-act=act
            disabled=off
        >
            {label}
        </button>
    }
    .into_any()
}

/// The form for one recurring thread (`RecurringThreadDialog.tsx`), for the browser to open.
fn thread_form(here: &Here) -> AnyView {
    let t = use_t("recurring-threads");
    let flairs: Vec<Flair> = here.ctx.extras.get("flairs").and_then(|f| Vec::deserialize(f).ok()).unwrap_or_default();
    let title = view! {
        <span data-for="new">{t.s("dialog-new", "New recurring thread")}</span>
        <span data-for="edit" hidden="">{t.s("dialog-edit", "Edit recurring thread")}</span>
    }
    .into_any();
    let flair = (!flairs.is_empty()).then(|| {
        let options = flairs.into_iter().map(|f| view! { <option value=f.id>{f.name}</option> }).collect_view();
        view! {
            <label class="md-label">
                {t.s("field-flair", "Flair")}
                <select data-slot="select" class="md-field" name="flair">
                    <option value="">{t.s("no-flair", "No flair")}</option>
                    {options}
                </select>
            </label>
        }
    });
    let days = (1..=MONTH_DAYS).map(|d| view! { <option value=d>{d}</option> }).collect_view();
    let hint =
        t.s("dialog-hint", "Posts as you, from your account, with the same rules as a post you write. Text only.");
    view! {
        <template
            data-thread-form=""
            data-no-title=t.s("error-title", "Add a title")
            data-too-long=t.s("error-length", "The title and body must fit one post (280 characters)")
            data-no-time=t.s("error-time", "Choose a time")
            data-no-zone=t.s("error-zone", "Use a time zone name such as Europe/London")
            data-fail=t.s("action-failed", "Could not save that")
        >
            {dialog_head(title, hint)}
            <div class="md-form md-form--dialog">
                <label class="md-label">
                    {t.s("field-title", "Title")}
                    <input data-slot="input" class="md-field" name="title" maxlength="120" dir="auto" />
                </label>
                <label class="md-label">
                    {t.s("field-body", "Body")}
                    <textarea data-slot="textarea" class="md-field" name="body" rows="3" maxlength="2000" dir="auto"></textarea>
                </label>
                {flair}
                <label class="md-label">
                    {t.s("field-cadence", "Repeats")}
                    <select data-slot="select" class="md-field" name="cadence">
                        <option value="weekly">{t.s("cadence-weekly-option", "Weekly")}</option>
                        <option value="monthly">{t.s("cadence-monthly-option", "Monthly")}</option>
                    </select>
                </label>
                <label class="md-label" data-weekly="">
                    {t.s("field-weekday", "Day of the week")}
                    <select data-slot="select" class="md-field" name="weekday">{days_of_week(1)}</select>
                </label>
                <label class="md-label" data-monthly="" hidden="">
                    {t.s("field-day", "Day of the month")}
                    <select data-slot="select" class="md-field" name="day">{days}</select>
                </label>
                <label class="md-label">
                    {t.s("field-time", "Time")}
                    <input data-slot="input" class="md-field" type="time" name="time" value="09:00" />
                </label>
                <label class="md-label">
                    {t.s("field-zone", "Time zone")}
                    <input data-slot="input" class="md-field" name="zone" maxlength="64" autocomplete="off" dir="ltr" />
                </label>
                <p class="md-failed" role="alert" data-error="" hidden=""></p>
            </div>
            <div class=crate::islands::dialog::FOOTER>
                {dialog_button(Variant::Ghost, "dismiss", t.s("cancel", "Cancel"), false)}
                {dialog_button(Variant::Primary, "save", t.s("save", "Save"), false)}
            </div>
        </template>
    }
    .into_any()
}

pub(super) fn recurring(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("recurring-threads");
    let found = answer::<Threads>(answers, 0);
    let max = found.as_ref().map_or(5, |f| f.max_active);
    let lost = found.is_none();
    let list = match found {
        None => failed(t.s("load-failed", "Could not load the recurring threads.")),
        Some(found) if found.threads.is_empty() => nothing(
            t.s("empty", "No recurring threads"),
            Some(t.s("empty-hint", "Set up a weekly showcase or a monthly check-in and it posts itself.")),
        ),
        Some(found) => {
            let full = found.threads.iter().filter(|r| r.active).count() >= max;
            let rows = found.threads.into_iter().map(|r| thread_row(r, full)).collect_view();
            view! { <ul class="md-rows">{rows}</ul> }.into_any()
        }
    };
    let hint = t
        .with(
            "hint",
            "Threads that post themselves, weekly or monthly. Up to {{max}} can be active. Only moderators see this list.",
            &[("max", &max)],
        )
        .into_owned();
    view! {
        <div class="md-head">
            <p class="t-meta">{hint}</p>
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                class=Variant::Default.class(Size::Sm)
                data-act="thread-new"
                disabled=lost
            >
                {t.s("add", "New thread")}
            </button>
        </div>
        <div data-live="threads" data-fail=t.s("action-failed", "Could not save that")>{list}</div>
        {thread_form(here)}
    }
    .into_any()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadAlong {
    id: String,
    book_title: String,
    status: String,
    part_count: usize,
    opened_count: usize,
    next_opens_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadAlongs {
    read_alongs: Vec<ReadAlong>,
    max_active: usize,
}

pub(super) fn read_alongs(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("read-alongs");
    let found = answer::<ReadAlongs>(answers, 0);
    let full =
        found.as_ref().is_none_or(|f| f.read_alongs.iter().filter(|r| r.status == "active").count() >= f.max_active);
    let list = match found {
        None => failed(t.s("load-failed", "Could not load the read-alongs.")),
        Some(found) if found.read_alongs.is_empty() => nothing(
            t.s("empty-title", "No read-alongs"),
            Some(t.s("empty-hint", "Pick a book from the library and set a weekly pace.")),
        ),
        Some(found) => {
            let rows = found.read_alongs.into_iter().map(|r| read_along(&here.ctx.slug, r)).collect_view();
            view! { <ul class="md-rows">{rows}</ul> }.into_any()
        }
    };
    let hint = t
        .with(
            "mod-hint",
            "Read a library book together, a part a week, with a discussion thread behind a spoiler warning for each part. Up to {{max}} can run at once.",
            &[("max", &READ_ALONGS_MAX)],
        )
        .into_owned();
    view! {
        <div class="md-head">
            <p class="t-meta">{hint}</p>
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                class=Variant::Default.class(Size::Sm)
                data-act="read-new"
                disabled=full
            >
                {t.s("start-button", "Start a read-along")}
            </button>
        </div>
        <div data-live="reads">{list}</div>
        {start_form()}
    }
    .into_any()
}

fn read_along(slug: &str, r: ReadAlong) -> AnyView {
    let t = use_t("read-alongs");
    let to = crate::link::localized(&["/c/", &segment(slug), "/read/", &segment(&r.id)].concat());
    let line = match r.status.as_str() {
        "paused" => view! { {t.s("status-paused-short", "Paused. Open it to see why and resume.")} }.into_any(),
        "done" => view! { {t.s("status-done", "Finished")} }.into_any(),
        _ => match &r.next_opens_at {
            Some(at) => super::dated(t.s("next-part", "Next part opens {{date}}"), "{{date}}", at, "datetime"),
            None => view! { {t.s("status-active", "Running")} }.into_any(),
        },
    };
    let progress = t
        .with(
            "part-progress",
            "{{opened}} of {{total}} parts opened",
            &[("opened", &r.opened_count), ("total", &r.part_count)],
        )
        .into_owned();
    view! {
        <li class="md-row">
            <p>
                <a class="md-link" dir="auto" href=to>{r.book_title}</a>
            </p>
            <p class="t-meta">{progress} " · " {line}</p>
        </li>
    }
    .into_any()
}

/// The dialog that starts a read-along, for the browser to open and fill.
fn start_form() -> AnyView {
    let t = use_t("read-alongs");
    let title = view! { {t.s("start-title", "Start a read-along")} }.into_any();
    let hint = t.s("start-threads", "Each part gets a discussion thread behind a spoiler warning when it opens.");
    view! {
        <template
            data-read-form=""
            data-part-word=t.s("part-word", "Part")
            data-pages=t.s("pages-count", "{{n}} pages")
            data-part-label=t.s("part-label", "Part {{n}} label")
            data-part-start=t.s("part-start", "Part {{n}} first page")
            data-part-end=t.s("part-end", "Part {{n}} last page")
            data-toc=t.s("plan-toc", "Suggested from the book’s table of contents.")
            data-equal=t.s("plan-pages", "Suggested as equal page ranges.")
            data-plan-failed=t.s("plan-failed", "Could not suggest parts for this book.")
            data-books-empty=t.s("books-empty", "No books match.")
            data-books-failed=t.s("books-failed", "Could not load the library.")
            data-bad-count=t.s("problem-count", "A read-along has 2 to 20 parts.")
            data-bad-label=t.s("problem-label", "Every part needs a short label.")
            data-bad-range=t.s("problem-range", "Each part needs a page range inside the book.")
            data-bad-order=t.s("problem-order", "The parts must follow each other without overlapping.")
            data-no-time=t.s("error-time", "Choose a time.")
            data-no-zone=t.s("error-zone", "Use a time zone name such as Europe/London.")
            data-no-day=t.s("error-day", "Choose a start date.")
            data-fail=t.s("action-failed", "Could not do that. Try again.")
            data-started=t.s("started", "Read-along started")
        >
            {dialog_head(title, hint)}
            <div class="md-form md-form--dialog">
                <div class="md-head" data-chosen="" hidden="">
                    <p dir="auto"><strong data-book=""></strong></p>
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="ghost"
                        class=Variant::Ghost.class(Size::Sm)
                        data-act="change-book"
                    >
                        {t.s("change-book", "Change book")}
                    </button>
                </div>
                <div data-choose="">
                    <form class="md-inline" data-search="">
                        <label class="md-label">
                            {t.s("search-label", "Find a book in the library")}
                            <input data-slot="input" class="md-field" name="q" maxlength="100" dir="auto" />
                        </label>
                        <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>
                            {t.s("search", "Search")}
                        </button>
                    </form>
                    <ul class="md-rows" data-books=""></ul>
                    <p class="t-meta" data-books-note=""></p>
                </div>
                <div class="md-form md-form--dialog" data-plan="" hidden="">
                    <label class="md-label">
                        {t.s("count-label", "Number of parts")}
                        <input data-slot="input" class="md-field" type="number" name="count" min="2" max="20" />
                    </label>
                    <p class="t-meta" data-from=""></p>
                    <ol class="md-rows" data-parts=""></ol>
                    <label class="md-label">
                        {t.s("start-day", "Start date")}
                        <input data-slot="input" class="md-field" type="date" name="day" />
                    </label>
                    <p class="t-meta">
                        {t.s("start-day-hint", "The first part opens on the first chosen weekday on or after this date.")}
                    </p>
                    <label class="md-label">
                        {t.s("weekday", "Weekday")}
                        <select data-slot="select" class="md-field" name="weekday">{days_of_week(1)}</select>
                    </label>
                    <label class="md-label">
                        {t.s("time", "Time")}
                        <input data-slot="input" class="md-field" type="time" name="time" value="09:00" />
                    </label>
                    <label class="md-label">
                        {t.s("zone", "Time zone")}
                        <input data-slot="input" class="md-field" name="zone" maxlength="64" autocomplete="off" dir="ltr" />
                    </label>
                </div>
                <p class="md-failed" role="alert" data-error="" hidden=""></p>
            </div>
            <div class=crate::islands::dialog::FOOTER>
                {dialog_button(Variant::Ghost, "dismiss", t.s("dialog-cancel", "Close"), false)}
                {dialog_button(Variant::Primary, "start", t.s("start", "Start"), true)}
            </div>
        </template>
    }
    .into_any()
}

/* ── Ownership ───────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default)]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    to: Member,
    state: String,
    expires_at: String,
}

#[derive(Deserialize)]
struct Handover {
    viewer: String,
    offer: Option<Offer>,
    #[serde(default)]
    candidates: Vec<Member>,
}

fn who(member: &Member) -> String {
    match &member.handle {
        Some(handle) => ["@", handle].concat(),
        None => member.name.clone().unwrap_or_default(),
    }
}

pub(super) fn handover(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("community-handover");
    let body = match answer::<Value>(answers, 0).and_then(|v| Handover::deserialize(v).ok()) {
        None => failed(t.s("error-load", "Couldn't load the ownership settings.")),
        Some(data) if data.viewer != "owner" => ().into_any(),
        Some(data) => owned(data, here.ctx.now),
    };
    view! {
        <section
            class="md-block"
            data-handover=""
            data-pending=t.s("error-pending", "There is already a pending offer.")
            data-recipient=t.s("error-recipient", "That member can't be offered ownership.")
            data-fail=t.s("error-generic", "Something went wrong. Try again.")
        >
            <h3 class="t-heading">{t.s("heading", "Ownership")}</h3>
            <div data-live="handover">{body}</div>
        </section>
    }
    .into_any()
}

fn owned(data: Handover, now: Moment) -> AnyView {
    let t = use_t("community-handover");
    if let Some(offer) = data.offer.as_ref().filter(|o| o.state == "pending") {
        let days = Moment::read(&offer.expires_at)
            .map_or(0, |at| (at.ms() - now.ms()).max(0).unsigned_abs().div_ceil(86_400_000) as usize);
        let words = t
            .count(
                "pending",
                "Offered to {{name}}, expires in {{count}} day",
                "Offered to {{name}}, expires in {{count}} days",
                days,
            )
            .replace("{{name}}", &who(&offer.to));
        return view! {
            <div class="md-head">
                <p>{words}</p>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="offer-cancel"
                    data-done=t.s("cancelled", "Offer cancelled.")
                >
                    {t.s("cancel", "Cancel offer")}
                </button>
            </div>
        }
        .into_any();
    }
    let intro = match data.offer.as_ref().filter(|o| o.state == "expired") {
        Some(offer) => t
            .with("expired", "The offer to {{name}} expired. You can offer it again.", &[("name", &who(&offer.to))])
            .into_owned(),
        None => t
            .s(
                "intro",
                "Hand the community to one of your moderators. They have to accept, and you become a moderator.",
            )
            .to_owned(),
    };
    let choose = if data.candidates.is_empty() {
        let words = t.s("no-moderators", "Make someone a moderator first, then you can offer them ownership.");
        view! { <p class="t-meta">{words}</p> }.into_any()
    } else {
        let options =
            data.candidates.iter().map(|c| view! { <option value=c.id.clone()>{who(c)}</option> }).collect_view();
        view! {
            <div class="md-inline">
                <label class="md-label">
                    {t.s("moderator", "Moderator")}
                    <select data-slot="select" class="md-field" data-to="">
                        <option value="">{t.s("choose", "Choose a moderator")}</option>
                        {options}
                    </select>
                </label>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="offer"
                    data-ask=t.s("confirm-title", "Offer ownership to {{name}}?")
                    data-ask-body=t.s("confirm-body", "You will become a moderator if they accept.")
                    data-ask-yes=t.s("offer", "Offer ownership")
                    data-ask-no=t.s("cancel-dialog", "Keep ownership")
                    data-done=t.s("offered", "Offer sent.")
                    disabled=""
                >
                    {t.s("offer", "Offer ownership")}
                </button>
            </div>
        }
        .into_any()
    };
    view! {
        <p class="t-meta">{intro}</p>
        {choose}
    }
    .into_any()
}
