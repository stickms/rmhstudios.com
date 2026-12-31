//! /homes/listing/:id (`components/homes/listing/`): the film roll, the price, the ledger, the price as a stair and the
//! place on a small plate, with what a member may do about it.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::Address;
use site_ui::address::{href, segment};
use site_ui::dates::{Day, Moment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon, markup};
use site_ui::pages::{Answers, Drawn, Head, Image, Said, drawn};
use site_ui::ui::button::{Size, Variant};

use super::format::{self, Listing, grouped};
use super::index::{Widget, plat};
use super::{SELECT, SELECT_SM, TEXTAREA};
use crate::pages::shell;

#[derive(Deserialize)]
struct One {
    listing: Listing,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    changed_at: String,
    old_price: f64,
    new_price: f64,
    percent: f64,
}

#[derive(Deserialize)]
struct Changes {
    changes: Vec<Change>,
}

#[derive(Deserialize)]
struct Match {
    status: String,
    percent: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Profile {
    sleep: u8,
    guests: u8,
    cleanliness: u8,
    noise: u8,
    pets: String,
}

#[derive(Deserialize)]
struct Quiz {
    profile: Option<Profile>,
}

fn of(address: &Address) -> String {
    format!("/api/homes/listings/{}", segment(address.param("id")))
}

pub fn asks(address: &Address) -> Vec<String> {
    let of = of(address);
    // A drawing is not a viewing: the browser counts it (`browser/browse/listing.rs`).
    vec![format!("{of}?count=0"), format!("{of}/prices")]
}

pub fn member_asks(address: &Address) -> Vec<String> {
    vec![format!("{}/roommate", of(address)), "/api/homes/roommate".to_owned()]
}

/// The lot as a line drawing in its Sanborn fill.
pub fn elevation(kind: &str) -> String {
    let fill = format::fill_hex(format::lot(kind).1);
    let stroke = r#"stroke="currentColor" stroke-width="2" fill="none" stroke-linejoin="round""#;
    let rect = |x: i32, y: i32, w: i32, h: i32| format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" {stroke}/>"#);
    let house = |d: &str| {
        format!(r#"<path d="{d}" fill="{fill}" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#)
    };
    let body = match kind {
        "APARTMENT" => {
            let windows: String = (0..3)
                .flat_map(|r| (0..3).map(move |c| (r, c)))
                .map(|(r, c)| rect(98 + c * 48, 42 + r * 28, 26, 16))
                .collect();
            house("M80 132V30H240V132Z") + &windows + &rect(148, 108, 24, 24)
        }
        "CONDO" => {
            let windows: String = (0..4).map(|c| rect(78 + c * 46, 66, 28, 22)).collect();
            house("M60 132V50H260V132Z") + &windows + &rect(146, 102, 28, 30)
        }
        "TOWNHOUSE" => (0..3)
            .map(|k| {
                let at = k * 74;
                let outline = format!("M{} 132V70L{} 40L{} 70V132Z", 50 + at, 87 + at, 124 + at);
                format!(
                    "<g>{}{}{}{}</g>",
                    house(&outline),
                    rect(77 + at, 98, 20, 34),
                    rect(65 + at, 72, 14, 14),
                    rect(95 + at, 72, 14, 14)
                )
            })
            .collect(),
        "ROOM" => {
            house("M70 132V32H250V132Z")
                + &rect(132, 56, 56, 48)
                + r#"<path d="M160 56V104M132 80H188" stroke="currentColor" stroke-width="1.5"/>"#
        }
        _ => {
            house("M70 132V62L160 18L250 62V132Z")
                + &format!(r#"<path d="M214 40V24H228V52" {stroke}/>"#)
                + &rect(143, 92, 34, 40)
                + &rect(94, 74, 30, 26)
                + &rect(196, 74, 30, 26)
        }
    };
    format!(
        r#"<svg viewBox="0 0 320 150" aria-hidden="true" focusable="false" class="lp-elev-svg"><path d="M0 132H320" stroke="currentColor" stroke-width="1"/>{body}</svg>"#
    )
}

fn status_word(status: &str) -> Option<&'static str> {
    let t = use_t("c-homes");
    match status {
        "ACTIVE" => None,
        "RENTED" => Some(t.s("status-rented", "Rented")),
        "SOLD" => Some(t.s("status-sold", "Sold")),
        _ => Some(t.s("status-hidden", "Hidden")),
    }
}

fn film_roll(l: &Listing) -> AnyView {
    let t = use_t("c-homes");
    let count = l.images.len();
    let stamp = status_word(&l.status);
    if count == 0 {
        let label = t
            .with("elevation-alt", "A drawing of the lot, not a photo of {{title}}", &[("title", &l.title)])
            .into_owned();
        return view! {
            <section class="lp-elev" aria-label=t.s("no-photos-label", "No photos") data-roll>
                <div role="img" aria-label=label inner_html=elevation(&l.property_type)></div>
                <p>{t.s("no-photos-atlas", "No photo yet. This is the lot as the atlas draws it.")}</p>
                {stamp.map(|s| view! { <span class="lp-stamp">{s}</span> })}
            </section>
        }
        .into_any();
    }
    let alts = use_t("listing-photo-alt");
    let frames = l
        .images
        .iter()
        .enumerate()
        .map(|(i, src)| {
            let described = l.alt(i).map(str::to_owned);
            let alt = described.clone().unwrap_or_else(|| {
                let title = format!("\u{2068}{}\u{2069}", l.title);
                alts.with("photo-fallback", "Photo {{index}} of {{total}}: {{title}}", &[("index", &(i + 1)), ("total", &count), ("title", &title)]).into_owned()
            });
            view! {
                <figure data-i=i.to_string() class=if i == 0 { "lp-frame is-lit" } else { "lp-frame" }>
                    <span class="lp-holes" aria-hidden="true"></span>
                    <div class="lp-img">
                        <img src=src.clone() alt=alt loading=if i < 2 { "eager" } else { "lazy" } decoding="async" />
                        {l.ai_images.contains(src).then(|| view! { <span class="lp-ai">{t.s("ai-image", "Made by AI")}</span> })}
                        {(i == 0 && count > 1).then(|| view! { <span class="lp-cover">{t.s("cover", "Cover")}</span> })}
                        {(i == 0).then(|| stamp.map(|s| view! { <span class="lp-stamp">{s}</span> }))}
                    </div>
                    <figcaption class="lp-cap">
                        <b>{format!("{:02}", i + 1)}</b>
                        {described.map(|d| view! { <span dir="auto" aria-hidden="true">{d}</span> })}
                    </figcaption>
                    <span class="lp-holes" aria-hidden="true"></span>
                </figure>
            }
        })
        .collect_view();
    let blanks = (count..3)
        .map(|k| {
            view! {
                <figure class="lp-frame lp-blank" aria-hidden="true">
                    <span class="lp-holes"></span>
                    <div class="lp-img"></div>
                    <figcaption class="lp-cap"><b>{format!("{:02}", k + 1)}</b></figcaption>
                    <span class="lp-holes"></span>
                </figure>
            }
        })
        .collect_view();
    let photo_n = t.count("photo-n", "Photo {{n}} of {{count}}", "Photo {{n}} of {{count}}", count).into_owned();
    let ui = (count > 1).then(|| {
        view! {
            <div class="lp-roll-ui">
                <button type="button" class="lp-step" data-step="-1" disabled aria-label=t.s("prev-photo", "Previous photo")>
                    {icon(Icon::ChevronLeft, "lp-flip")}
                </button>
                <div
                    class="lp-ruler"
                    role="img"
                    data-label=photo_n.clone()
                    aria-label=photo_n.replace("{{n}}", "1")
                >
                    {(0..count).map(|i| view! { <i class=if i == 0 { "is-on" } else { "" }></i> }).collect_view()}
                </div>
                <button type="button" class="lp-step" data-step="1" aria-label=t.s("next-photo", "Next photo")>
                    {icon(Icon::ChevronRight, "lp-flip")}
                </button>
            </div>
        }
    });
    let failed = t.s("photo-failed-atlas", "The photo did not load. This is the lot as the atlas draws it.");
    view! {
        <section class="lp-roll" aria-label=t.s("roll-label", "Photos") data-roll>
            <div
                class="lp-strip"
                tabindex="0"
                role="group"
                aria-roledescription=t.s("roll-role", "film strip")
                aria-label=t.count("roll-strip", "{{count}} photos, scroll sideways", "{{count}} photos, scroll sideways", count).into_owned()
            >
                {frames}
                {blanks}
            </div>
            {ui}
            <template data-elev>
                <div class="lp-img-fail">
                    <span style="display:contents" inner_html=elevation(&l.property_type)></span>
                    <span class="lp-img-fail-note" aria-hidden="true">{failed}</span>
                </div>
            </template>
        </section>
    }
    .into_any()
}

/// `FavoriteNote`: what is saved, the button that adds one, and the editor the behaviour puts in their place.
pub fn note(id: &str, note: Option<&str>, class: &'static str, shown: bool) -> impl IntoView + use<> {
    let t = use_t("homes-compare");
    let has = note.is_some_and(|n| !n.is_empty());
    let ghost = Variant::Ghost.class(Size::Sm);
    view! {
        <div class=class data-note=id.to_owned() hidden=!shown data-failed=t.s("note-save-failed", "Could not save your note")>
            <div data-note-empty hidden=has>
                <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=ghost data-note-edit>
                    {icon(Icon::StickyNote, "")}
                    <span data-slot="button-label" class="contents">{t.s("note-add", "Add a note")}</span>
                </button>
            </div>
            <div data-note-read hidden=!has>
                <p class="t-label">{t.s("note-label", "Your note")}</p>
                <p dir="auto" class="t-body mt-0.5 whitespace-pre-wrap break-words" data-note-text>{note.unwrap_or_default().to_owned()}</p>
                <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=format!("{ghost} mt-1") data-note-edit>
                    {icon(Icon::Pencil, "")}
                    <span data-slot="button-label" class="contents">{t.s("note-edit", "Edit note")}</span>
                </button>
            </div>
            <template data-note-editor>
                <div data-note-form>
                    <textarea
                        data-slot="textarea"
                        dir="auto"
                        maxlength="1000"
                        class=format!("{TEXTAREA} min-h-16 textarea-autosize")
                        aria-label=t.s("note-field", "Your private note on this home")
                        aria-describedby=format!("note-hint-{id}")
                    ></textarea>
                    <p id=format!("note-hint-{id}") class="t-meta mt-1 flex flex-wrap justify-between gap-x-3">
                        <span>{t.s("note-hint", "Only you can see this. Enter saves.")}</span>
                        <span data-note-count=t.count("note-count", "{{count}} of {{max}}", "{{count}} of {{max}}", 2).replacen('2', "{{count}}", 1)></span>
                    </p>
                </div>
            </template>
        </div>
    }
}

/// `FavoriteButton`, full size, with the price-drop switch a saved home has.
pub fn save_button(id: &str, favorited: bool, alerts: bool) -> impl IntoView + use<> {
    let t = use_t("site");
    let prices = use_t("listing-prices");
    let base = Variant::Default.class(Size::Default);
    let class = if favorited {
        format!("{base} border-site-danger/40 text-site-danger hover:bg-site-danger/10")
    } else {
        base.to_owned()
    };
    let (saved, save) = (t.s("homes-saved", "Saved"), t.s("homes-save", "Save"));
    let label_id = format!("price-alerts-{id}");
    view! {
        <div class="flex flex-col items-end gap-2">
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="default"
                class=class
                data-save-full=id.to_owned()
                data-saved=saved
                data-save=save
                data-failed=t.s("homes-save-failed", "Could not update your saved listings")
                aria-pressed=favorited.to_string()
            >
                {icon(Icon::Heart, if favorited { "h-4 w-4 fill-site-danger text-site-danger" } else { "h-4 w-4" })}
                <span data-slot="button-label" class="contents">{if favorited { saved } else { save }}</span>
            </button>
            <div class="flex min-h-11 items-center gap-2" data-alerts-row hidden=!favorited>
                <span id=label_id.clone() class="t-body">{prices.s("alerts-switch", "Tell me if the price drops")}</span>
                <span class="inline-flex shrink-0">
                    <button
                        type="button"
                        role="switch"
                        data-slot="switch"
                        data-alerts=id.to_owned()
                        data-failed=t.s("homes-save-error", "Something went wrong. Try again.")
                        aria-checked=alerts.to_string()
                        aria-labelledby=label_id
                        class=format!(
                            "relative block h-5 w-11 shrink-0 cursor-pointer rounded-full bg-site-border transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] {}",
                            if alerts { "bg-site-accent" } else { "" },
                        )
                    >
                        <span
                            aria-hidden="true"
                            class=format!(
                                "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none {}",
                                if alerts { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" },
                            )
                        ></span>
                    </button>
                </span>
            </div>
        </div>
    }
}

fn stair(l: &Listing, answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("c-homes");
    let body = match answers.said::<Changes>(1) {
        Some(Said::Found(Changes { changes })) => {
            let at = |iso: &str| Moment::read(iso).map_or(0, Moment::ms);
            let steps: Vec<(i64, f64, f64)> =
                changes.iter().map(|c| (at(&c.changed_at), c.old_price, c.new_price)).collect();
            match format::stair_path(&steps, at(&l.created_at), format::now(), 320.0, 80.0) {
                None => view! { <p class="lp-quiet">{t.s("stair-none", "The price has not changed since it was listed.")}</p> }.into_any(),
                Some(d) => {
                    let rows = changes
                        .iter()
                        .map(|c| {
                            let date = Moment::read(&c.changed_at).map_or_else(String::new, |m| m.day(Day::Medium));
                            let percent = (c.percent * 10.0).round() / 10.0;
                            let sign = if percent > 0.0 { "+" } else { "" };
                            view! {
                                <li>
                                    <time datetime=c.changed_at.clone()>{date}</time>
                                    <span dir="ltr">{format!("${} → ${}", grouped(c.old_price), grouped(c.new_price))}</span>
                                    <b class=if c.percent < 0.0 { "is-down" } else { "is-up" }>{format!("{sign}{percent}%")}</b>
                                </li>
                            }
                        })
                        .collect_view();
                    view! {
                        <svg class="lp-stair-svg" viewBox="0 0 320 80" preserveAspectRatio="none" aria-hidden="true">
                            <path d=d fill="none" stroke="currentColor" stroke-width="2" vector-effect="non-scaling-stroke" stroke-linejoin="round"></path>
                        </svg>
                        <ul class="lp-stair-list">{rows}</ul>
                    }
                    .into_any()
                }
            }
        }
        _ => view! { <p class="lp-quiet" role="status">{t.s("stair-error", "Could not load the price history.")}</p> }
            .into_any(),
    };
    view! {
        <section class="lp-stair" aria-labelledby="lp-stair-h">
            <h2 id="lp-stair-h" class="lp-h">{t.s("stair-title", "Price history")}</h2>
            {body}
        </section>
    }
}

fn roommate(l: &Listing, answers: &Answers) -> Option<AnyView> {
    let t = use_t("f-ladder-homes");
    let heading = view! {
        <h2 class="mb-2 flex items-center gap-2 site-section-label">
            {icon(Icon::Users, "size-5")}
            {t.s("rm-heading", "Roommate match")}
        </h2>
    };
    let button = format!("{} mt-3 min-h-11", Variant::Default.class(Size::Sm));
    if !shell::member() {
        let back = format!("/homes/listing/{}", l.id);
        return Some(
            view! {
                <section class="mt-4 py-5">
                    {heading}
                    <p class="text-sm text-site-text-muted">{t.s("rm-signed-out", "Sign in and take a one-minute quiz to see how well you match with the poster.")}</p>
                    <a href=shell::login(&back) data-slot="button" data-variant="default" data-size="sm" class=button>{t.s("rm-sign-in", "Sign in")}</a>
                </section>
            }
            .into_any(),
        );
    }
    let found: Match = answers.found(2)?;
    if found.status == "not-applicable" {
        return None;
    }
    let mine = answers.found::<Quiz>(3).and_then(|q| q.profile).unwrap_or(Profile {
        sleep: 3,
        guests: 3,
        cleanliness: 3,
        noise: 3,
        pets: "fine".to_owned(),
    });
    let questions: [(&str, u8, &str, [&str; 5]); 4] = [
        (
            "sleep",
            mine.sleep,
            t.s("rm-q-sleep", "When do you sleep?"),
            [
                t.s("rm-sleep-1", "Early bird — asleep by 10pm"),
                t.s("rm-sleep-2", "Mostly early"),
                t.s("rm-sleep-3", "No fixed pattern"),
                t.s("rm-sleep-4", "Mostly late"),
                t.s("rm-sleep-5", "Night owl — up past 1am"),
            ],
        ),
        (
            "guests",
            mine.guests,
            t.s("rm-q-guests", "How often do you have guests over?"),
            [
                t.s("rm-guests-1", "Almost never"),
                t.s("rm-guests-2", "A few times a year"),
                t.s("rm-guests-3", "A few times a month"),
                t.s("rm-guests-4", "Most weeks"),
                t.s("rm-guests-5", "Constantly — open door"),
            ],
        ),
        (
            "cleanliness",
            mine.cleanliness,
            t.s("rm-q-clean", "How tidy do you keep shared spaces?"),
            [
                t.s("rm-clean-1", "Relaxed — I clean when it bugs me"),
                t.s("rm-clean-2", "Fairly relaxed"),
                t.s("rm-clean-3", "Tidy most days"),
                t.s("rm-clean-4", "Very tidy"),
                t.s("rm-clean-5", "Spotless, on a schedule"),
            ],
        ),
        (
            "noise",
            mine.noise,
            t.s("rm-q-noise", "How loud is your home?"),
            [
                t.s("rm-noise-1", "Silence, please"),
                t.s("rm-noise-2", "Quiet"),
                t.s("rm-noise-3", "Normal living sounds"),
                t.s("rm-noise-4", "Music and company"),
                t.s("rm-noise-5", "Lively, often loud"),
            ],
        ),
    ];
    let asked = questions
        .into_iter()
        .map(|(key, at, label, options)| {
            view! {
                <label class="block space-y-2 text-sm">
                    <span class="text-site-text-muted">{label}</span>
                    <select data-slot="select" name=key class=SELECT>
                        {options.iter().enumerate().map(|(i, o)| view! { <option value=(i + 1).to_string() selected=usize::from(at) == i + 1>{*o}</option> }).collect_view()}
                    </select>
                </label>
            }
        })
        .collect_view();
    let pets = [
        ("has", t.s("rm-pets-has", "I have pets")),
        ("fine", t.s("rm-pets-fine", "No pets, but fine with them")),
        ("no", t.s("rm-pets-no", "No pets, please")),
    ]
    .map(|(v, label)| view! { <option value=v selected=mine.pets == v>{label}</option> })
    .collect_view();
    let status = found.status.clone();
    let percent = found.percent.map_or_else(String::new, |p| p.to_string());
    let (start, retake) = (t.s("rm-start", "Take the quiz"), t.s("rm-retake", "Update my answers"));
    Some(
        view! {
            <section class="mt-4 py-5" data-roommate=l.id.clone() data-saved=t.s("rm-saved", "Answers saved.")>
                {heading}
                <p class="text-sm text-site-text" data-rm="match" hidden=status != "match">
                    <span class="text-2xl font-semibold text-site-accent"><span data-rm-percent>{percent}</span>"%"</span>
                    " "
                    {t.s("rm-match", "lifestyle match with the poster (sleep, guests, cleanliness, noise, pets).")}
                </p>
                <p class="text-sm text-site-text-muted" data-rm="poster-no-quiz" hidden=status != "poster-no-quiz">
                    {t.s("rm-poster-none", "The poster has not taken the roommate quiz yet, so there is no match score.")}
                </p>
                <p class="text-sm text-site-text-muted" data-rm="no-quiz" hidden=status != "no-quiz">
                    {t.s("rm-take", "Answer five quick questions to see how well you match with the poster. Others only ever see a percentage, never your answers.")}
                </p>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="sm"
                    class=button
                    aria-expanded="false"
                    data-quiz-toggle
                    data-start=start
                    data-retake=retake
                >
                    {if status == "no-quiz" { start } else { retake }}
                </button>
                <form class="mt-3 space-y-3 py-5" data-quiz hidden>
                    {asked}
                    <label class="block space-y-2 text-sm">
                        <span class="text-site-text-muted">{t.s("rm-q-pets", "Pets?")}</span>
                        <select data-slot="select" name="pets" class=SELECT>{pets}</select>
                    </label>
                    <button type="submit" data-slot="button" data-variant="primary" data-size="default" class=Variant::Primary.class(Size::Default)>
                        {t.s("rm-save", "Save answers")}
                    </button>
                </form>
            </section>
        }
        .into_any(),
    )
}

/// `RentSplitPanel`: the calculator is the behaviour's (`browser/browse/split.rs`).
fn split_panel(l: &Listing) -> impl IntoView + use<> {
    let t = use_t("f-ladder-homes");
    let words: Value = json!({
        "rent": t.s("rs-rent", "Total monthly rent ($)"),
        "shared": t.s("rs-shared", "Shared part, split evenly: {{pct}}%"),
        "sharedHint": t.s("rs-shared-hint", "Kitchen, living room, the address: everyone gets the same of these."),
        "roomName": t.s("rs-room-name", "Room name"),
        "area": t.s("rs-area", "Area (m² or ft²)"),
        "remove": t.s("rs-remove", "Remove room"),
        "features": t.s("rs-features", "Room features"),
        "pays": t.s("rs-pays", "{{name}} pays {{amount}} / month"),
        "points": t.s("rs-d-points", "Points: {{area}} area {{factors}} = {{points}}"),
        "dShared": t.s("rs-d-shared", "Shared part: {{total}} ({{pct}}% of the rent) ÷ {{rooms}} rooms = {{amount}}"),
        "dPrivate": t.s("rs-d-private", "Private part: {{total}} × {{points}} ÷ {{all}} points = {{amount}}"),
        "add": t.s("rs-add", "Add a room"),
        "copy": t.s("rs-copy", "Copy share link"),
        "check": t.s("rs-check", "Amounts are rounded to whole cents so the rooms add up to exactly {{total}} (sum: {{sum}})."),
        "bath": t.s("rs-f-bath", "Private bath"),
        "balcony": t.s("rs-f-balcony", "Balcony"),
        "closet": t.s("rs-f-closet", "Walk-in closet"),
        "nowindow": t.s("rs-f-nowindow", "No window"),
        "noise": t.s("rs-f-noise", "Noisy wall"),
    });
    let (show, hide) = (t.s("rsp-show", "Split the rent fairly"), t.s("rsp-hide", "Hide calculator"));
    view! {
        <section class="mt-4" data-split data-rent=l.price.round().to_string() data-beds=l.beds.to_string() data-sqft=l.sqft.map(|v| v.to_string()) data-words=words.to_string()>
            <h2 class="mb-2 flex items-center gap-2 site-section-label">
                {icon(Icon::Scale, "size-5")}
                {t.s("rsp-heading", "Splitting this with roommates?")}
            </h2>
            <p class="mb-3 text-sm text-site-text-muted">{t.s("rsp-body", "Work out what each room should pay, with every number explained.")}</p>
            <div class="flex flex-wrap gap-2">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=format!("{} min-h-11", Variant::Default.class(Size::Default))
                    aria-expanded="false"
                    data-split-toggle
                    data-show=show
                    data-hide=hide
                >
                    {show}
                </button>
                <a href="/homes/rent-split" data-slot="button" data-variant="ghost" data-size="default" class=format!("{} min-h-11", Variant::Ghost.class(Size::Default))>
                    {t.s("rsp-standalone", "Open full page")}
                </a>
            </div>
            <div data-split-host></div>
        </section>
    }
}

fn gone(address: &Address) -> Option<Drawn> {
    let t = use_t("c-homes");
    let body = view! {
        <section class="hm-status" aria-labelledby="lp-gone-h">
            {shell::mark(true, "hm-status-mark")}
            <h1 id="lp-gone-h" class="hm-status-h">{t.s("gone-title", "This listing is no longer available.")}</h1>
            <p class="hm-status-p">{t.s("gone-body", "It was filled, taken down, or the link is wrong.")}</p>
            <p class="hm-status-links">
                <a href="/homes" class="hm-textlink">{t.s("nf-browse", "Browse homes")}</a>
            </p>
        </section>
    }
    .into_any();
    // The share picture is drawn from the address, so a head always has one.
    let head = Head {
        title: "Listing | RMHHomes".to_owned(),
        path: format!("/homes/listing/{}", segment(address.param("id"))),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(shell::frame(body)).map(|d| d.with_head(head))
}

fn head(l: &Listing) -> Head {
    let rent = if l.listing_type == "RENT" { "/mo" } else { "" };
    let summary = format!("{} bed · {} bath · ${}{rent} · {}, {}.", l.beds, l.baths, grouped(l.price), l.city, l.state);
    let text = l.description.split_whitespace().collect::<Vec<_>>().join(" ");
    let description = if text.is_empty() { summary } else { format!("{summary} {text}").chars().take(300).collect() };
    Head {
        title: format!("{} — {}, {} | RMHHomes", l.title, l.city, l.state),
        description,
        path: href(&format!("/homes/listing/{}", segment(&l.id)), &[]),
        image: l.images.first().map(|url| Image {
            url: url.clone(),
            size: None,
            alt: Some(format!("{} in {}, {}.", l.title, l.city, l.state)),
        }),
        hidden: l.status != "ACTIVE",
        ..Head::default()
    }
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let l = match answers.said::<One>(0)? {
        Said::Found(one) => one.listing,
        Said::Missing => return gone(address),
    };
    let widget = answers.found::<Widget>(answers.0.len().checked_sub(1)?).and_then(|w| w.src);
    let t = use_t("c-homes");
    let reports = use_t("member-reports");
    let now = format::now();
    let member = shell::member();
    let location = l.location();
    let posted = format::posted_at(&l.created_at, now);
    let available = format::available(l.available_from.as_deref(), now);
    let author = l
        .author
        .as_ref()
        .and_then(|a| [&a.name, &a.handle].into_iter().flatten().find(|v| !v.is_empty()).cloned())
        .unwrap_or_else(|| t.s("member", "RMH member").to_owned());
    let (letter, fill) = format::lot(&l.property_type);
    let listing_type = if l.listing_type == "RENT" { "For rent" } else { "For sale" };
    let words = json!({
        "marked": t.s("marked", "Marked {{status}}"),
        "errStatus": t.s("err-status", "Could not update the status"),
        "deleteTitle": t.s("delete-title", "Delete this listing? This cannot be undone."),
        "deleted": t.s("deleted", "Listing deleted"),
        "errDelete": t.s("err-delete", "Could not delete the listing"),
        "errConversation": t.s("err-conversation", "Could not open the conversation"),
        "errMessage": t.s("err-message", "Could not message the poster"),
        "unsaveTitle": t.s("unsave-title", "Remove this saved home?"),
        "unsaveDesc": t.s("unsave-desc", "Your note on it is deleted with it."),
        "unsaveConfirm": t.s("unsave-confirm", "Remove and delete note"),
    });
    let owner = l.is_owner.then(|| {
        let options = [
            ("ACTIVE", t.s("opt-active", "Active")),
            ("RENTED", t.s("opt-rented", "Rented")),
            ("SOLD", t.s("opt-sold", "Sold")),
            ("REMOVED", t.s("opt-hidden", "Hidden")),
        ]
        .map(|(v, label)| view! { <option value=v selected=l.status == v>{label}</option> })
        .collect_view();
        view! {
            <div class="lp-owner">
                <span>{t.s("you-posted", "You posted this")}</span>
                {l.removed_by_moderator.then(|| view! { <span>{reports.s("removed-listing", "Removed by a moderator. It cannot be made active again.")}</span> })}
                <span class="relative block w-36" data-slot="select-control">
                    <select data-slot="select" data-status class=SELECT_SM aria-label=t.s("status-label", "Listing status") disabled=l.removed_by_moderator>
                        {options}
                    </select>
                </span>
                <span class="lp-owner-end">
                    <a href=href("/homes/submit", &[("edit", Some(&l.id))]) data-slot="button" data-variant="default" data-size="default" class=Variant::Default.class(Size::Default)>
                        {icon(Icon::Pencil, "size-4")} " " {t.s("edit", "Edit")}
                    </a>
                    <button type="button" data-slot="button" data-variant="default" data-size="default" class=Variant::Default.class(Size::Default) data-delete>
                        {icon(Icon::Trash2, "size-4")} " " {t.s("delete", "Delete")}
                    </button>
                </span>
            </div>
        }
    });
    let price = format::price(l.price, &l.listing_type);
    let meta = [
        (!posted.is_empty()).then(|| t.with("posted", "Posted {{when}}", &[("when", &posted)]).into_owned()),
        (!available.is_empty()).then_some(available),
        Some(t.count("views", "{{count}} views", "{{count}} views", l.views_count as usize).into_owned()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let amenities = (!l.amenities.is_empty()).then(|| {
        view! {
            <ul class="lp-amen" aria-label=t.s("amenities", "Amenities")>
                {l.amenities.iter().map(|a| view! { <li>{a.clone()}</li> }).collect_view()}
            </ul>
        }
    });
    let avatar = match l.author.as_ref().and_then(|a| a.image.clone()) {
        Some(src) => view! { <img src=src alt="" /> }.into_any(),
        None => author.chars().take(1).flat_map(char::to_uppercase).collect::<String>().into_any(),
    };
    let message = (!l.is_owner && l.author.is_some()).then(|| {
        let to = l.author.as_ref().map(|a| a.id.clone()).unwrap_or_default();
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="primary"
                data-size="default"
                class=format!("{} lp-msg", Variant::Primary.class(Size::Default))
                data-message=to
                data-login=(!member).then(|| shell::login(&format!("/homes/listing/{}", l.id)))
            >
                <span inner_html=markup(Icon::MessageCircle, "size-4") style="display:contents"></span>
                <span data-slot="button-label" class="contents">{t.s("message", "Message")}</span>
            </button>
        }
    });
    let shared = l.listing_type == "RENT" && l.property_type == "ROOM" && !l.is_owner;
    let split = l.listing_type == "RENT" && l.property_type != "ROOM" && l.beds >= 2.0;
    let body = view! {
        <div class="hm-page hm-p-listing lp" data-homes-listing=l.id.clone() data-words=words.to_string()>
            <div style="display:contents" data-swap="owner">{owner}</div>
            <div style="display:contents" data-swap="roll">{film_roll(&l)}</div>
            <div class="lp-body">
                <div class="lp-col lp-col-a">
                    <header class="lp-head" data-swap="head">
                        {shell::sheet_ref("listing")}
                        <p class="lp-code">
                            <span class=format!("hm-lot-{fill}") aria-hidden="true">{letter}</span>
                            {format::type_label(&l.property_type)} " · " {listing_type}
                        </p>
                        <h1 class="lp-title" dir="auto">{l.title.clone()}</h1>
                        <p class="lp-price">
                            <bdi dir="ltr">{price}</bdi>
                            {(l.status != "ACTIVE").then(|| view! { <small>{format::status_label(&l.status)}</small> })}
                        </p>
                        <p class="lp-addr" dir="auto">
                            {l.address.clone().filter(|a| !a.is_empty()).map_or_else(|| location.clone(), |a| format!("{a}, {location}"))}
                        </p>
                        <div class="lp-actions">
                            {(!l.is_owner).then(|| save_button(&l.id, l.favorited, l.price_alerts.unwrap_or(true)))}
                            {(member && !l.is_owner).then(|| view! {
                                <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) data-report>
                                    {icon(Icon::Flag, "size-4")}
                                    <span data-slot="button-label" class="contents">{reports.s("report-listing", "Report this listing")}</span>
                                </button>
                            })}
                        </div>
                    </header>
                    <dl class="lp-ledger">
                        <div>
                            <dt>{t.s("beds", "Bedrooms")}</dt>
                            <dd><bdi>{format::beds(l.beds)}</bdi></dd>
                        </div>
                        <div>
                            <dt>{t.s("baths", "Bathrooms")}</dt>
                            <dd><bdi>{format::baths(l.baths)}</bdi></dd>
                        </div>
                        <div>
                            <dt>{t.s("size", "Size")}</dt>
                            <dd><bdi>{Some(format::sqft(l.sqft)).filter(|s| !s.is_empty()).unwrap_or_else(|| "—".to_owned())}</bdi></dd>
                        </div>
                        <div>
                            <dt>{t.s("pets", "Pets")}</dt>
                            <dd>{if l.pets_allowed { t.s("pets-ok", "Allowed") } else { t.s("pets-no", "Not listed") }}</dd>
                        </div>
                    </dl>
                    <p class="lp-meta">{meta}</p>
                    {(member && !l.is_owner).then(|| note(&l.id, l.note.as_deref(), "lp-note", l.favorited))}
                </div>
                <div class="lp-col lp-col-b">
                    <section class="lp-about" aria-labelledby="lp-about-h">
                        <h2 id="lp-about-h" class="lp-h">{t.s("about", "About this place")}</h2>
                        <p class="lp-prose" dir="auto">{l.description.clone()}</p>
                        {amenities}
                    </section>
                    {stair(&l, answers)}
                    <section class="lp-poster" aria-labelledby="lp-poster-h">
                        <h2 id="lp-poster-h" class="lp-h">{t.s("posted-by", "Posted by")}</h2>
                        <div class="lp-poster-row">
                            <span class="lp-avatar" aria-hidden="true">{avatar}</span>
                            <span class="lp-poster-name" dir="auto">{author}</span>
                            {message}
                        </div>
                    </section>
                    {shared.then(|| roommate(&l, answers))}
                    {split.then(|| split_panel(&l))}
                    <section class="lp-where" aria-labelledby="lp-where-h">
                        <h2 id="lp-where-h" class="lp-h">{t.s("location", "Location")}</h2>
                        <div class="lp-plate">{plat(&[(&l, 1)], Some((l.lat, l.lng)), &l.id, true)}</div>
                    </section>
                </div>
            </div>
        </div>
        {widget.map(|src| view! { <script type="module" async src=src></script> })}
    }
    .into_any();
    let head = head(&l);
    drawn(shell::frame(body)).map(|d| d.with_head(head))
}
