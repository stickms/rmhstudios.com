//! /office-hours and /office-hours/:userId (`OfficeHoursManage`, `OfficeHoursBook`, `BookingRow`).

use serde::Deserialize;

use super::calendar::stamp;
use super::meet::{button, door, page};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::{apart, esc, isolated};
use crate::calc::time;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::use_user;

/// `OFFICE_HOURS_SLOT_LENGTHS`.
const LENGTHS: [i64; 4] = [15, 30, 45, 60];

#[derive(Deserialize)]
struct Person {
    #[serde(default)]
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

impl Person {
    fn called(&self) -> &str {
        self.name.as_deref().filter(|n| !n.is_empty()).or(self.handle.as_deref()).unwrap_or_default()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Booking {
    id: String,
    host: Person,
    guest: Person,
    starts_at: String,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Window {
    weekday: i64,
    start_minute: i64,
    end_minute: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    #[serde(default)]
    title: String,
    #[serde(default)]
    blurb: String,
    tz: Option<String>,
    slot_min: i64,
    max_per_week: Option<i64>,
    enabled: bool,
    #[serde(default)]
    windows: Vec<Window>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manage {
    config: Option<Config>,
    as_host: Vec<Booking>,
    as_guest: Vec<Booking>,
}

fn section(name: &str, id: &str, list: String) -> String {
    [
        "<section class=\"mt-bookings\" aria-labelledby=\"",
        id,
        "\"><h2 id=\"",
        id,
        "\">",
        &esc(name),
        "</h2>",
        &list,
        "</section>",
    ]
    .concat()
}

fn bookings(list: &[Booking], me: &str, empty: Option<&str>) -> String {
    let t = use_t("f-calendar");
    if list.is_empty() {
        return empty.map(|said| ["<p class=\"mt-quiet\">", &esc(said), "</p>"].concat()).unwrap_or_default();
    }
    let rows: String = list
        .iter()
        .map(|b| {
            let other = if b.host.id == me { &b.guest } else { &b.host };
            let note = b.note.as_deref().filter(|n| !n.is_empty()).map(|n| [" · ", &apart(n)].concat());
            let cancel = [&markup(Icon::X, "h-4 w-4"), &esc(t.s("oh-cancel", "Cancel"))[..]].concat();
            let attrs = ["data-act=\"cancel-booking\" data-id=\"", &esc(&b.id), "\""].concat();
            [
                "<li>",
                &crate::avatar::html(other.image.as_deref(), "", 44, "h-11 w-11"),
                "<div><p><b>",
                &stamp(&b.starts_at, "when"),
                "</b></p><p class=\"mt-quiet\"><bdi>",
                &esc(other.called()),
                "</bdi>",
                &note.map(|n| isolated(&n)).unwrap_or_default(),
                "</p></div><a data-slot=\"button\" class=\"",
                Variant::Default.class(Size::Sm),
                "\" download href=\"/api/office-hours/bookings/",
                &segment(&b.id),
                "/ics\">",
                &markup(Icon::Download, "h-4 w-4"),
                &esc(t.s("oh-ics", "Calendar file")),
                "</a>",
                &button(Variant::Default, Size::Sm, "button", &attrs, &cancel),
                "</li>",
            ]
            .concat()
        })
        .collect();
    ["<ul>", &rows, "</ul>"].concat()
}

/// What a confirm dialog and its failure say, on the block its bookings are in.
fn words() -> String {
    let t = use_t("f-calendar");
    [
        ("data-cancel-title", t.s("oh-cancel-title", "Cancel this booking?")),
        ("data-cancel-body", t.s("oh-cancel-body", "The slot opens up again and the other person is told.")),
        ("data-cancel-yes", t.s("oh-cancel-confirm", "Cancel booking")),
        ("data-cancel-failed", t.s("oh-cancel-failed", "Could not cancel.")),
    ]
    .iter()
    .map(|(name, said)| [" ", name, "=\"", &esc(said), "\""].concat())
    .collect()
}

pub(super) fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/office-hours".to_owned()]
}

fn weekdays() -> Vec<String> {
    (0..7).map(|d| super::calendar::weekday_name(d).to_owned()).collect()
}

fn days(chosen: i64, names: &[String]) -> String {
    [1i64, 2, 3, 4, 5, 6, 0]
        .iter()
        .map(|&d| {
            let on = if d == chosen { " selected" } else { "" };
            ["<option value=\"", &d.to_string(), "\"", on, ">", &esc(&names[d as usize]), "</option>"].concat()
        })
        .collect()
}

/// One weekly window's row. The script copies the blank one in the template for a new window.
fn window(w: &Window, names: &[String]) -> String {
    let t = use_t("f-calendar");
    let input = |name: &str, label: &str, minute: i64| {
        [
            "<label><span>",
            &esc(label),
            "</span><input class=\"mt-field\" type=\"time\" step=\"900\" required name=\"",
            name,
            "\" value=\"",
            &time::clock(minute % 1440),
            "\"></label>",
        ]
        .concat()
    };
    let remove =
        ["data-act=\"remove-window\" aria-label=\"", &esc(t.s("oh-remove-window", "Remove window")), "\""].concat();
    [
        "<li data-window><label><span>",
        &esc(t.s("oh-day", "Day")),
        "</span><select class=\"mt-field\" name=\"weekday\">",
        &days(w.weekday, names),
        "</select></label>",
        &input("start", t.s("oh-from", "From"), w.start_minute),
        &input("end", t.s("oh-to", "To"), w.end_minute),
        &button(Variant::Default, Size::IconSm, "button", &remove, &markup(Icon::Trash2, "h-4 w-4")),
        "</li>",
    ]
    .concat()
}

fn form(config: Option<&Config>, me: &str) -> String {
    let t = use_t("f-calendar");
    let names = weekdays();
    let enabled = config.is_none_or(|c| c.enabled);
    let slot_min = config.map_or(30, |c| c.slot_min);
    let windows: &[Window] = config.map_or(&[], |c| &c.windows);
    let spans: Vec<(i64, i64, i64)> = windows.iter().map(|w| (w.weekday, w.start_minute, w.end_minute)).collect();
    let lengths: String = LENGTHS
        .iter()
        .map(|&n| {
            let said = t
                .count("oh-minutes", "{{count}} minute", "{{count}} minutes", n as usize)
                .replace("{{count}}", &n.to_string());
            let on = if n == slot_min { " selected" } else { "" };
            ["<option value=\"", &n.to_string(), "\"", on, ">", &esc(&said), "</option>"].concat()
        })
        .collect();
    let accepting = esc(t.s("oh-enabled", "Accepting bookings"));
    let zone = config.and_then(|c| c.tz.as_deref());
    let help =
        t.with("oh-windows-help", "Times are in your timezone ({{tz}}) and repeat every week.", &[("tz", &"\u{1}")]);
    let rows: String = windows.iter().map(|w| window(w, &names)).collect();
    let url = ["https://rmhstudios.com/office-hours/", &segment(me)].concat();
    let copy = [&markup(Icon::Link, "h-4 w-4"), &esc(t.s("oh-copy-link", "Copy booking link"))[..]].concat();
    let add = [&markup(Icon::Plus, "h-4 w-4"), &esc(t.s("oh-add-window", "Add a window"))[..]].concat();
    let blank = Window { weekday: 2, start_minute: 18 * 60, end_minute: 20 * 60 };
    [
        "<form class=\"mt-office\" data-office autocomplete=\"off\" data-tz=\"",
        &esc(zone.unwrap_or_default()),
        "\" data-saved=\"",
        &esc(t.s("oh-saved", "Office hours saved.")),
        "\" data-failed=\"",
        &esc(t.s("oh-save-failed", "Could not save.")),
        "\" data-names=\"",
        &esc(&names.join("|")),
        "\"><ul class=\"mt-week\" aria-hidden=\"true\" data-week>",
        &time::week(&spans, &names),
        "</ul><div class=\"mt-fields\"><div class=\"mt-switch\"><h2>",
        &esc(t.s("oh-manage-title", "Your office hours")),
        "</h2><span class=\"mt-drag\"><button type=\"button\" role=\"switch\" aria-checked=\"",
        if enabled { "true" } else { "false" },
        "\" data-act=\"enabled\" data-slot=\"switch\" class=\"",
        &switch_class(enabled),
        "\" aria-label=\"",
        &accepting,
        "\"><span data-slot=\"switch-thumb\" class=\"",
        thumb_class(enabled),
        "\"></span></button>",
        &accepting,
        "</span></div><label><span>",
        &esc(t.s("oh-title-label", "Title")),
        "</span><input class=\"mt-field\" name=\"title\" maxlength=\"80\" value=\"",
        &esc(config.map_or("", |c| &c.title)),
        "\" placeholder=\"",
        &esc(t.s("oh-title-ph", "Feedback on your build")),
        "\"></label><label><span>",
        &esc(t.s("oh-blurb-label", "What can people book you for?")),
        "</span><textarea class=\"mt-field\" name=\"blurb\" maxlength=\"300\" rows=\"2\">",
        &esc(config.map_or("", |c| &c.blurb)),
        "</textarea></label><div class=\"mt-pairs\"><label><span>",
        &esc(t.s("oh-slot-label", "Session length")),
        "</span><select class=\"mt-field\" name=\"slot\">",
        &lengths,
        "</select></label><label><span>",
        &esc(t.s("oh-max-label", "Max bookings per week")),
        "</span><input class=\"mt-field\" type=\"number\" name=\"max\" min=\"1\" max=\"100\" value=\"",
        &config.and_then(|c| c.max_per_week).map(|n| n.to_string()).unwrap_or_default(),
        "\" placeholder=\"",
        &esc(t.s("oh-max-ph", "No limit")),
        "\"></label></div></div><fieldset class=\"mt-fields\"><legend>",
        &esc(t.s("oh-windows", "Weekly windows")),
        "</legend><p class=\"mt-quiet\">",
        &esc(&help).replace('\u{1}', &["<bdi data-zone>", &esc(zone.unwrap_or("UTC")), "</bdi>"].concat()),
        "</p><ul data-windows>",
        &rows,
        "</ul><template>",
        &window(&blank, &names),
        "</template><div>",
        &button(
            Variant::Default,
            Size::Sm,
            "button",
            if windows.len() >= 14 { "data-act=\"add-window\" hidden" } else { "data-act=\"add-window\"" },
            &add,
        ),
        "</div></fieldset><div class=\"mt-send mt-office-send\">",
        &button(
            Variant::Default,
            Size::Default,
            "button",
            &["data-act=\"copy\" data-url=\"", &esc(&url), "\""].concat(),
            &copy,
        ),
        "<a data-slot=\"button\" class=\"",
        Variant::Default.class(Size::Default),
        "\" href=\"",
        &esc(&localized(&["/office-hours/", &segment(me)].concat())),
        "\">",
        &esc(t.s("oh-preview", "View page")),
        "</a>",
        &button(Variant::Primary, Size::Default, "submit", "", &esc(t.s("oh-save", "Save"))),
        "</div></form>",
    ]
    .concat()
}

pub(super) fn manage(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-calendar");
    let title = t.s("oh-page-title", "Office hours");
    let body = match use_user() {
        None => door(
            t.s("oh-manage-signed-out", "Sign in to offer office hours"),
            None,
            "/office-hours",
            &[
                "<div class=\"mt-behind\"><ul class=\"mt-week\" aria-hidden=\"true\">",
                &time::week(&[(2, 1080, 1200), (4, 720, 840), (6, 600, 900)], &weekdays()),
                "</ul></div>",
            ]
            .concat(),
        ),
        Some(me) => {
            let found: Manage = answers.found(0)?;
            [
                form(found.config.as_ref(), &me.id),
                ["<div class=\"mt-two\"", &words(), " data-bookings>"].concat(),
                section(
                    t.s("oh-upcoming-host", "Upcoming bookings"),
                    "oh-host-list",
                    bookings(&found.as_host, &me.id, Some(t.s("oh-none-host", "No one has booked you yet."))),
                ),
                section(
                    t.s("oh-upcoming-mine", "Your bookings"),
                    "oh-guest-list",
                    bookings(&found.as_guest, &me.id, Some(t.s("oh-none-guest", "You have not booked anyone."))),
                ),
                "</div>".to_owned(),
            ]
            .concat()
        }
    };
    let head = Head {
        title: "Office hours | RMH Studios".to_owned(),
        description: "Offer office hours on RMH Studios, choose what people can book you for and see your bookings."
            .to_owned(),
        path: "/office-hours".to_owned(),
        noindex: true,
        ..Head::default()
    };
    drawn(page("mt-oh", title, String::new(), body, "office")).map(|d| d.with_head(head))
}

// ─── Booking ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Slot {
    starts_at: String,
    #[serde(default)]
    mine: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    host: Person,
    #[serde(default)]
    title: String,
    #[serde(default)]
    blurb: String,
    slot_min: i64,
    is_host: bool,
    slots: Vec<Slot>,
    #[serde(default)]
    bookings: Vec<Booking>,
}

#[derive(Deserialize)]
struct Answer {
    view: View,
}

pub(super) fn book_asks(address: &Address) -> Vec<String> {
    vec![["/api/office-hours/host/", &segment(address.param("userId"))].concat()]
}

fn open_times(view: &View, back: &str) -> String {
    let t = use_t("f-calendar");
    if view.slots.is_empty() {
        return ["<p class=\"mt-none\">", &esc(t.s("oh-no-slots", "Nothing is open in the next four weeks.")), "</p>"]
            .concat();
    }
    let signed = use_user().is_some();
    let login = esc(&localized(&["/login?callbackURL=", &segment(back)].concat()));
    let mut out = String::from("<ol class=\"mt-slots\" data-slots>");
    let mut day = "";
    for slot in &view.slots {
        let this = slot.starts_at.get(..10).unwrap_or_default();
        if this != day {
            if !day.is_empty() {
                out += "</ul></li>";
            }
            day = this;
            out += &["<li data-day=\"", &esc(day), "\"><h3>", &stamp(&slot.starts_at, "day"), "</h3><ul>"].concat();
        }
        let said = stamp(&slot.starts_at, "time");
        let at = esc(&slot.starts_at);
        out += &["<li data-at=\"", &at, "\">"].concat();
        out += &if slot.mine {
            button(Variant::Primary, Size::Sm, "button", "disabled", &[said, markup(Icon::Check, "h-4 w-4")].concat())
        } else if signed {
            button(Variant::Default, Size::Sm, "button", "data-act=\"pick\"", &said)
        } else {
            [
                "<a data-slot=\"button\" class=\"",
                Variant::Default.class(Size::Sm),
                "\" href=\"",
                &login,
                "\">",
                &said,
                "</a>",
            ]
            .concat()
        };
        out += "</li>";
    }
    out + "</ul></li></ol>"
}

pub(super) fn book(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-calendar");
    let host = address.param("userId");
    let back = ["/office-hours/", &segment(host)].concat();
    let fallback = t.s("oh-default-title", "Office hours");
    let mut name = None;
    let body = match answers.said::<Answer>(0)? {
        Said::Missing => [
            "<section class=\"mt-door\"><div><h2>",
            &esc(t.s("oh-missing-title", "No office hours here")),
            "</h2><p>",
            &esc(t.s("oh-missing-body", "This member has not published any bookable times.")),
            "</p></div></section>",
        ]
        .concat(),
        Said::Found(Answer { view }) => {
            name = Some(view.title.clone()).filter(|n| !n.is_empty());
            let with = t.with("oh-with", "with {{name}}", &[("name", &apart(view.host.called()))]);
            let info = t
                .count(
                    "oh-slot-info",
                    "{{count}}-minute sessions. Times are shown in your timezone ({{tz}}).",
                    "{{count}}-minute sessions. Times are shown in your timezone ({{tz}}).",
                    view.slot_min as usize,
                )
                .replace("{{count}}", &view.slot_min.to_string())
                .replace("{{tz}}", "\u{1}");
            let me = use_user().map(|u| u.id).unwrap_or_default();
            let mut out = [
                "<div class=\"mt-host\">",
                &crate::avatar::html(view.host.image.as_deref(), "", 144, "mt-face"),
                "<div><p class=\"mt-who\">",
                &isolated(&with),
                "</p>",
                &Some(&view.blurb)
                    .filter(|b| !b.is_empty())
                    .map(|b| ["<p class=\"mt-about\" dir=\"auto\">", &esc(b), "</p>"].concat())
                    .unwrap_or_default(),
                "<p class=\"mt-quiet\">",
                &esc(&info).replace('\u{1}', "<bdi data-zone>UTC</bdi>"),
                "</p></div></div>",
            ]
            .concat();
            if view.is_host {
                out += &[
                    "<p><a href=\"",
                    &esc(&localized("/office-hours")),
                    "\">",
                    &esc(t.s("oh-edit-link", "Edit your office hours")),
                    "</a></p>",
                ]
                .concat();
            }
            if !view.bookings.is_empty() {
                let label = if view.is_host {
                    t.s("oh-upcoming-host", "Upcoming bookings")
                } else {
                    t.s("oh-upcoming-mine", "Your bookings")
                };
                out += &[
                    "<div",
                    &words(),
                    " data-bookings>",
                    &section(label, "oh-bookings", bookings(&view.bookings, &me, None)),
                    "</div>",
                ]
                .concat();
            }
            if !view.is_host {
                out += &[
                    "<section aria-labelledby=\"oh-slots\" data-book data-host=\"",
                    &esc(host),
                    "\" data-title=\"",
                    &esc(t.s("oh-book-title", "Book this time")),
                    "\" data-note=\"",
                    &esc(t.s("oh-note", "What would you like to cover? (optional)")),
                    "\" data-cancel=\"",
                    &esc(t.s("cancel", "Cancel")),
                    "\" data-confirm=\"",
                    &esc(t.s("oh-confirm", "Book it")),
                    "\" data-booked=\"",
                    &esc(t.s("oh-booked", "Booked. You will get a notification and a calendar file.")),
                    "\" data-failed=\"",
                    &esc(t.s("oh-book-failed", "Could not book that slot.")),
                    "\"><h2 id=\"oh-slots\">",
                    &esc(t.s("oh-open-slots", "Open times")),
                    "</h2>",
                    &open_times(&view, &back),
                    &if use_user().is_none() {
                        ["<p class=\"mt-quiet\">", &esc(t.s("oh-sign-in-hint", "Sign in to book a time.")), "</p>"]
                            .concat()
                    } else {
                        String::new()
                    },
                    "</section>",
                ]
                .concat();
            }
            out
        }
    };
    let head = Head {
        title: "Book office hours | RMH Studios".to_owned(),
        description: "Pick an open time and book a short session.".to_owned(),
        path: back,
        noindex: true,
        ..Head::default()
    };
    drawn(page("mt-book", name.as_deref().unwrap_or(fallback), String::new(), body, "office"))
        .map(|d| d.with_head(head))
}
