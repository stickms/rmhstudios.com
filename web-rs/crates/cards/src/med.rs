//! The RMH Med Schools cards (`lib/og/med-card.server.tsx`): one design for a school, the index and the live page, in
//! the app's own look. The palette is `features/medschools/ui/medschools/palette.css`, light, restated.
//!
//! What a school's card says is what its pages say: it is read from the public API the pages read, so the floor that
//! keeps small counts unsaid is Node's alone and is not written a second time here.

use std::io::Cursor;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{Rgb, RgbImage};
use serde::Deserialize;

use crate::draw::{Size, family};
use crate::html::{data_uri, div, esc, img, span};
use crate::media::{self, Fit};
use crate::theme::truncate;
use crate::{Env, Undrawn};

const W: f64 = 1200.0;
const H: f64 = 630.0;
const BG: &str = "#f6f1e7";
const SURFACE: &str = "#fffcf6";
const BORDER: &str = "#e2d9cb";
const TEXT: &str = "#2a2731";
const MUTED: &str = "#5f5a68";
const PAD_X: f64 = 72.0;
const PAD_TOP: f64 = 54.0;
const PAD_BOTTOM: f64 = 46.0;
const RADIUS: f64 = 24.0;
const KEEP: Duration = Duration::from_secs(30 * 60);

/// A decision's swatch, its ink (the text is the ink too), its icon and its word.
#[derive(Clone, Copy)]
struct Status {
    swatch: &'static str,
    ink: &'static str,
    icon: &'static str,
    label: &'static str,
}

const ACCEPTANCE: Status = Status { swatch: "#cfe8d2", ink: "#3e7a4c", icon: "M5 12l5 5 9-10", label: "Acceptance" };
const REJECTION: Status =
    Status { swatch: "#f8d3d0", ink: "#b3261e", icon: "M6 6l12 12M18 6L6 18", label: "Rejection" };
const HOLD: Status = Status { swatch: "#ddd2ee", ink: "#4a2d7a", icon: "M9 6v12M15 6v12", label: "Hold" };
const SECONDARY: Status =
    Status { swatch: "#e9eaed", ink: "#696c73", icon: "M4 6h16v12H4zM4 7l8 6 8-6", label: "Secondary" };
const WAITLIST: Status = Status {
    swatch: "#f6e7b4",
    ink: "#7d5f0e",
    icon: "M12 7v5l3 2M12 3a9 9 0 100 18 9 9 0 000-18z",
    label: "Waitlist",
};
const INTERVIEW: Status =
    Status { swatch: "#d6e9f7", ink: "#2f6795", icon: "M4 5h16v10H8l-4 4z", label: "Interview invite" };
const WITHDRAWN: Status =
    Status { swatch: "#e7e1d6", ink: "#5f5a68", icon: "M12 3a9 9 0 100 18 9 9 0 000-18zM8 12h8", label: "Withdrawn" };

fn status_of(event: &str) -> Status {
    match event {
        "ACCEPTANCE" => ACCEPTANCE,
        "REJECTION" => REJECTION,
        "HOLD" => HOLD,
        "SECONDARY" => SECONDARY,
        "WAITLIST" => WAITLIST,
        "INTERVIEW" => INTERVIEW,
        _ => WITHDRAWN,
    }
}

/// The wash on the paper ground, 1200×630. None draws the plain ground.
async fn wash(env: &Env) -> Option<String> {
    let bytes = media::public(env, "/images/medschools/wash-light.webp").await?;
    tokio::task::spawn_blocking(move || {
        let source = image::load_from_memory(&bytes).ok()?;
        let height = (f64::from(source.height()) * W / f64::from(source.width())).round() as u32;
        let top = 150.min(height.saturating_sub(630));
        let scaled = source.resize_exact(1200, height, FilterType::Lanczos3);
        let cut = scaled.crop_imm(0, top, 1200, 630).to_rgba8();
        let flat = RgbImage::from_fn(cut.width(), cut.height(), |x, y| {
            let [r, g, b, a] = cut.get_pixel(x, y).0;
            let on =
                |c: u8, under: u32| ((u32::from(c) * u32::from(a) + under * (255 - u32::from(a)) + 127) / 255) as u8;
            Rgb([on(r, 0xf6), on(g, 0xf1), on(b, 0xe7)])
        });
        let mut out = Vec::new();
        flat.write_with_encoder(JpegEncoder::new_with_quality(Cursor::new(&mut out), 88)).ok()?;
        Some(data_uri("image/jpeg", &out))
    })
    .await
    .ok()?
}

async fn crest(env: &Env, slug: &str, px: f64) -> Option<String> {
    let plain = !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !plain {
        return None;
    }
    let source = format!("/images/medschools/crests/{slug}.webp");
    Some(media::load(env, &source, px, px, Fit::Cover, false).await?.src)
}

/// Up to two capitals from the significant words of a school's name.
fn initials(name: &str) -> String {
    name.split(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | ',' | '(' | ')'))
        .filter(|word| word.starts_with(|c: char| c.is_ascii_alphabetic()))
        .filter(|word| !["the", "of", "at", "and", "for"].contains(&word.to_ascii_lowercase().as_str()))
        .take(2)
        .filter_map(|word| word.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn frame(wash: Option<&str>, children: &str) -> String {
    let wash = wash.map_or_else(String::new, |src| img(src, W, H, "position:absolute;left:0;top:0"));
    let column = div(
        &format!(
            "display:flex;flex-direction:column;position:relative;width:{W}px;height:{H}px;padding:{PAD_TOP}px {PAD_X}px {PAD_BOTTOM}px"
        ),
        children,
    );
    div(
        &format!(
            "display:flex;position:relative;width:{W}px;height:{H}px;background:{BG};color:{TEXT};font-family:{}, {}",
            family::DM_SANS,
            family::OTHERS
        ),
        &(wash + &column),
    )
}

/// The app's name, as its top bar prints it.
fn wordmark() -> String {
    div(
        "display:flex;align-items:center;gap:14px",
        &(div(&format!("display:flex;width:18px;height:18px;border-radius:9px;background:{TEXT}"), "")
            + &div("display:flex;font-size:30px;font-weight:600;letter-spacing:-0.015em", "RMH Med Schools")),
    )
}

/// `left` is HTML.
fn footer(left: &str, url: &str) -> String {
    div(
        "display:flex;align-items:center;justify-content:space-between;gap:24px;min-height:40px",
        &(div(&format!("display:flex;align-items:center;gap:14px;font-size:26px;color:{MUTED}"), left)
            + &div(&format!("display:flex;font-size:24px;color:{MUTED}"), &esc(url))),
    )
}

/// The status disc: the swatch and its stroke icon.
fn disc(status: Status, size: f64) -> String {
    let icon = (size * 0.56).round();
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{icon}\" height=\"{icon}\" viewBox=\"0 0 24 24\"><path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>",
        status.icon, status.ink
    );
    div(
        &format!(
            "display:flex;align-items:center;justify-content:center;width:{size}px;height:{size}px;border-radius:{}px;background:{};flex-shrink:0",
            size / 2.0,
            status.swatch
        ),
        &img(&data_uri("image/svg+xml", svg.as_bytes()), icon, icon, ""),
    )
}

fn crest_tile(src: Option<&str>, name: &str, size: f64) -> String {
    let inside = match src {
        Some(src) => img(src, size - 4.0, size - 4.0, ""),
        None => {
            let mut letters = initials(name);
            if letters.is_empty() {
                letters = "?".to_owned();
            }
            div(
                &format!("display:flex;font-size:{}px;font-weight:600;color:{MUTED}", (size * 0.36).round()),
                &esc(&letters),
            )
        }
    };
    div(
        &format!(
            "display:flex;align-items:center;justify-content:center;width:{size}px;height:{size}px;border-radius:{}px;border:2px solid {BORDER};background:{SURFACE};overflow:hidden;flex-shrink:0",
            (size * 0.22).round()
        ),
        &inside,
    )
}

struct Tile {
    value: String,
    label: String,
    note: Option<String>,
    grow: f64,
}

fn tiles(list: &[Tile]) -> String {
    let inner: String = list
        .iter()
        .map(|tile| {
            let width = if list.len() == 1 { "width:520px".to_owned() } else { format!("flex:{}", tile.grow) };
            let mut words = div(
                "display:flex;font-size:58px;font-weight:600;line-height:1;letter-spacing:-0.02em",
                &esc(&tile.value),
            );
            words += &div(
                &format!("display:flex;margin-top:10px;font-size:25px;font-weight:500;color:{MUTED};line-height:1.2"),
                &esc(&tile.label),
            );
            if let Some(note) = &tile.note {
                words += &div(
                    &format!("display:flex;margin-top:4px;font-size:22px;color:{MUTED};line-height:1.2"),
                    &esc(&truncate(note, 26)),
                );
            }
            div(
                &format!(
                    "display:flex;flex-direction:column;{width};padding:20px 26px 22px;border-radius:{RADIUS}px;background:{SURFACE};border:2px solid {BORDER}"
                ),
                &words,
            )
        })
        .collect();
    div("display:flex;gap:20px", &inner)
}

fn spacer() -> String {
    div("display:flex;flex:1", "")
}

async fn drawn(env: &Arc<Env>, html: String) -> Result<Bytes, Undrawn> {
    env.draw(html, Size::new(1200, 630)).await
}

/* ---- the school card ------------------------------------------------------ */

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    cycle_year: i32,
    schools: Vec<School>,
}

#[derive(Deserialize, Clone)]
struct School {
    slug: String,
    name: String,
    degree: String,
    city: String,
    state: String,
    reported: Option<Reported>,
    latest: Option<Latest>,
}

#[derive(Deserialize, Clone)]
struct Reported {
    count: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Latest {
    event_type: String,
    occurred_at: String,
}

#[derive(Deserialize)]
struct Facts {
    #[serde(default)]
    classes: Vec<Class>,
}

#[derive(Deserialize)]
struct Class {
    stats: Vec<Stat>,
}

#[derive(Deserialize)]
struct Stat {
    kind: String,
    program: String,
    value: String,
    qualifier: Option<String>,
}

/// Words that only restate a figure's kind (`RESTATING`).
const RESTATING: &str = "mcat gpa gpas score scores exam class average avg mean median overall cumulative total grade point undergraduate undergrad ug science bcpm composite matriculating matriculants matriculated entering students student new applicants applicant applications application received interviewed interviews interview enrolled enrollment size incoming number of the is and for a an highest standard granted completed amcas candidates in state in-state resident residents currently faq answer";

/// The qualifier as a reader sees it under a figure, or None when it adds nothing (`profileQualifierNote`).
fn qualifier_note(qualifier: Option<&str>) -> Option<String> {
    let mut q = qualifier.filter(|q| !q.is_empty())?.to_owned();
    // `\s*\(page [^)]*\)`, in any case.
    while let Some(at) = q.to_ascii_lowercase().find("(page ") {
        let Some(end) = q[at..].find(')') else { break };
        let head = q[..at].trim_end().len();
        q.replace_range(head..at + end + 1, "");
    }
    // `;\s*page says.*$`.
    let lower = q.to_ascii_lowercase();
    if let Some((at, _)) =
        lower.match_indices(';').find(|(at, _)| lower[at + 1..].trim_start().starts_with("page says"))
    {
        q.truncate(at);
    }
    let q = q.trim();
    let lower = q.to_ascii_lowercase();
    if q.is_empty() || ["labelled", "labeled", "pdf label", "row "].iter().any(|head| lower.starts_with(head)) {
        return None;
    }
    let restates = |word: &str| {
        RESTATING.split(' ').any(|known| known == word)
            || word.len() == 4 && word.starts_with("20") && word.bytes().all(|b| b.is_ascii_digit())
    };
    let mut words = lower.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
    (!words.all(|word| word.is_empty() || restates(word))).then(|| q.to_owned())
}

/// The newest class's MCAT and GPA, as the Facts tab prints them (`headlineFigures`).
fn figures(classes: &[Class]) -> Vec<Tile> {
    let Some(newest) = classes.first() else { return Vec::new() };
    let pick = |order: [(&str, &str); 3]| {
        order.iter().find_map(|(kind, label)| {
            let stat =
                newest.stats.iter().find(|s| s.kind == *kind && s.program == "REG" && !s.value.trim().is_empty())?;
            Some(Tile {
                value: stat.value.trim().to_owned(),
                label: (*label).to_owned(),
                note: qualifier_note(stat.qualifier.as_deref()),
                grow: 1.0,
            })
        })
    };
    [
        pick([("MCAT_MEDIAN", "Median MCAT"), ("MCAT_MEAN", "Mean MCAT"), ("MCAT_SCORE", "MCAT")]),
        pick([("GPA_MEDIAN", "Median GPA"), ("GPA_MEAN", "Mean GPA"), ("GPA_SCORE", "GPA")]),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The year of a day counted from 1970-01-01.
fn year_of(day: i64) -> i64 {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let month_from_march = (5 * doy + 2) / 153;
    yoe + era * 400 + i64::from(month_from_march >= 10)
}

/// "Nov 24", the year too when it is not this year.
fn card_day(iso: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut parts = iso.split(['-', 'T']);
    let year = parts.next().and_then(|y| y.parse::<i64>().ok());
    let month = parts.next().and_then(|m| m.parse::<usize>().ok());
    let day = parts.next().and_then(|d| d.parse::<u32>().ok());
    let (Some(year), Some(month @ 1..=12), Some(day)) = (year, month, day) else { return String::new() };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |at| at.as_secs());
    let same = year_of((now / 86_400) as i64) == year;
    let month = MONTHS[month - 1];
    if same { format!("{month} {day}") } else { format!("{month} {day}, {year}") }
}

fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Name sizes by length: two lines at most, then an ellipsis.
fn name_size(name: &str) -> f64 {
    match site_api::js::len(name) {
        0..=22 => 72.0,
        23..=34 => 64.0,
        35..=52 => 56.0,
        _ => 50.0,
    }
}

/// What `/api/og/med-school/$slug` draws. None when the site's API does not say, and Node is left to answer.
pub async fn school(env: &Arc<Env>, slug: &str) -> Option<Result<Bytes, Undrawn>> {
    let listed: Listed = serde_json::from_slice(&env.host.own("/api/medschools/schools").await?).ok()?;
    let school = listed.schools.iter().find(|school| school.slug == slug)?.clone();
    let facts = env.host.own(&format!("/api/medschools/schools/{}/facts", school.slug)).await?;
    let facts: Facts = serde_json::from_slice(&facts).ok()?;

    let mut list = figures(&facts.classes);
    if let Some(reported) = school.reported.as_ref().filter(|r| r.count > 0.0) {
        list.push(Tile {
            value: grouped(reported.count as u64),
            label: "Reported interview invites".to_owned(),
            note: Some(format!("{}–{} cycle", listed.cycle_year - 1, listed.cycle_year)),
            grow: if list.len() >= 2 { 1.4 } else { 1.0 },
        });
    }
    list.truncate(3);
    let latest = school.latest.as_ref().map(|l| (status_of(&l.event_type), card_day(&l.occurred_at)));
    let has_crest = env.public.join(format!("images/medschools/crests/{}.webp", school.slug)).is_file();
    let drawn_tiles: Vec<String> =
        list.iter().map(|t| format!("{}={}/{}", t.label, t.value, t.note.as_deref().unwrap_or(""))).collect();
    let key = format!(
        "med:school|{}|{}|{}|{}|{}|{has_crest}|{}|{}",
        school.slug,
        school.name,
        school.degree,
        school.city,
        school.state,
        drawn_tiles.join("|"),
        latest.as_ref().map_or_else(|| "no-latest".to_owned(), |(status, day)| format!("{}@{day}", status.label)),
    );
    let shared = env.clone();
    Some(
        env.kept(key, KEEP, async move {
            let env = shared;
            let (wash, crest) = tokio::join!(wash(&env), crest(&env, &school.slug, 300.0));
            let roomy = list.is_empty();
            let mut words = div(
                &format!(
                    "display:block;font-size:{}px;font-weight:600;line-height:1.08;letter-spacing:-0.02em;line-clamp:{};overflow:hidden",
                    name_size(&school.name),
                    if roomy { 3 } else { 2 }
                ),
                &esc(&school.name),
            );
            words += &div(
                &format!("display:flex;margin-top:14px;font-size:32px;font-weight:500;color:{MUTED}"),
                &esc(&format!("{} · {}, {}", school.degree, school.city, school.state)),
            );
            if roomy {
                words += &div(
                    &format!("display:flex;margin-top:18px;font-size:26px;color:{MUTED};line-height:1.3"),
                    "Invites and decisions by day, secondaries, interview questions.",
                );
            }
            let head = div(
                "display:flex;align-items:center;gap:36px",
                &(crest_tile(crest.as_deref(), &school.name, if roomy { 168.0 } else { 136.0 })
                    + &div("display:flex;flex-direction:column;flex:1;min-width:0", &words)),
            );
            let left = match &latest {
                Some((status, day)) => {
                    disc(*status, 34.0)
                        + &div(
                            "display:flex;gap:10px",
                            &(span("display:flex", "Latest:")
                                + &span(&format!("display:flex;color:{};font-weight:600", status.ink), status.label)
                                + &span("display:flex", &format!("· {day}"))),
                        )
                }
                None => span("", "Reported events, not applicants."),
            };
            let mut body = wordmark() + &spacer() + &head;
            if !roomy {
                body += &div("display:flex;height:34px", "");
                body += &tiles(&list);
            }
            body += &spacer();
            body += &footer(&left, "rmhstudios.com/med");
            drawn(&env, frame(wash.as_deref(), &body)).await
        })
        .await,
    )
}

/* ---- the index and live cards --------------------------------------------- */

/// The index card's row of crests: a fixed mix of MD and DO schools.
const INDEX_CRESTS: [&str; 9] = [
    "harvard",
    "johns-hopkins",
    "duke",
    "rocky-vista",
    "stanford",
    "pennsylvania",
    "a-t-still-kirksville",
    "michigan",
    "yale",
];

/// The index card (`kind` "index") and the live page's (`live`).
pub async fn section(env: &Arc<Env>, kind: &str, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let key = format!("med:section|{kind}|{title}|{subtitle}");
    env.kept(key, KEEP, async {
        let wash = wash(env).await;
        let mut headline = div(
            "display:flex;font-size:72px;font-weight:600;line-height:1.04;letter-spacing:-0.025em;max-width:820px",
            &esc(title),
        );
        headline += &div(
            &format!("display:flex;margin-top:20px;font-size:30px;color:{MUTED};line-height:1.3;max-width:940px"),
            &esc(subtitle),
        );
        let strip = if kind == "index" {
            let mut crests = String::new();
            for slug in INDEX_CRESTS {
                crests += &crest_tile(crest(env, slug, 200.0).await.as_deref(), slug, 96.0);
            }
            div("display:flex;gap:18px", &crests)
        } else {
            let pills: String = [INTERVIEW, SECONDARY, ACCEPTANCE, WAITLIST, REJECTION]
                .iter()
                .map(|status| {
                    div(
                        &format!(
                            "display:flex;align-items:center;gap:10px;padding:8px 18px 8px 8px;border-radius:999px;background:{SURFACE};border:2px solid {BORDER}"
                        ),
                        &(disc(*status, 36.0)
                            + &div(
                                &format!("display:flex;font-size:23px;font-weight:600;color:{}", status.ink),
                                status.label,
                            )),
                    )
                })
                .collect();
            div("display:flex;gap:12px", &pills)
        };
        let url = if kind == "live" { "rmhstudios.com/med/live" } else { "rmhstudios.com/med" };
        let body = wordmark()
            + &spacer()
            + &headline
            + &div("display:flex;height:40px", "")
            + &strip
            + &spacer()
            + &footer(&span("", "Reported events, not applicants."), url);
        drawn(env, frame(wash.as_deref(), &body)).await
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_qualifier_is_shown_only_when_it_says_more_than_the_label() {
        assert_eq!(qualifier_note(Some("Average MCAT")), None);
        assert_eq!(
            qualifier_note(Some("five-year average (page spells it out)")).as_deref(),
            Some("five-year average")
        );
        assert_eq!(qualifier_note(Some("Oregon Campus column; page says x")).as_deref(), Some("Oregon Campus column"));
        assert_eq!(initials("The University of Arizona, Tucson"), "UA");
    }
}
