//! The election share card (`lib/og/elections-card.server.tsx` and `api/og.elections.server.ts`): one ruled frame of
//! cells, with numbers and our own words only. Nothing from the address is ever drawn.
//!
//! The snapshot is what `GET /api/elections` answers, asked of the site itself: fetching and normalising the results
//! stays where it is. The sums over it (`lib/elections/{summary,card-stats,predict,swing}.ts`) are here.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bytes::Bytes;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

use crate::chrome::SANS;
use crate::html::{data_uri, div, esc, img};
use crate::{Env, Size, Undrawn};

const INK: &str = "#000000";
const PAPER: &str = "#F4F3F7";
const CELL: &str = "#FFFFFF";
const PURPLE: &str = "#6D28FF";
const DEM: &str = "#6D28FF";
const GOP: &str = "#0B0B0C";
const W: u32 = 1200;
const H: u32 = 630;

static PORTRAIT: LazyLock<String> = LazyLock::new(|| data_uri("image/png", include_bytes!("../assets/briefer.png")));
const PORTRAIT_SIZE: (f64, f64) = (537.0, 560.0);

const OFFICES: [&str; 4] = ["president", "senate", "house", "governor"];

fn office_name(office: &str) -> &'static str {
    match office {
        "president" => "President",
        "senate" => "Senate",
        "governor" => "Governors",
        _ => "House",
    }
}

fn party(party: &str) -> &'static str {
    match party {
        "DEM" => "Dem",
        "GOP" => "GOP",
        _ => "Ind",
    }
}

/// `SECTION_CARD_WORD` and the description of `SECTION_HEAD` (lib/elections/site.ts).
const SECTIONS: [(&str, &str, &str); 9] = [
    (
        "map",
        "The map",
        "Every state as an equal tile, coloured by who leads each office. Tap a state for every race on its ballot, live.",
    ),
    (
        "races",
        "Races",
        "Filter, search and sort every Senate, House, governor and presidential race by closest margin. Calls land as they happen.",
    ),
    (
        "ballot",
        "Ballot",
        "Statewide measures, city and county questions and down-ballot races, with live yes and no counts and what each needs to pass.",
    ),
    (
        "forecast",
        "Forecast",
        "Paint your own map, share the link, and get graded race by race as the calls come in. Plus the coin markets.",
    ),
    (
        "leagues",
        "Leagues",
        "Start a league, share the code, and see who among your friends calls the most races right.",
    ),
    (
        "calendar",
        "Calendar",
        "When the last polls close in every state, Eastern time, and every primary, runoff and special election of the year.",
    ),
    (
        "newswire",
        "Newswire",
        "Calls, flips and closing polls in order, headlines from the wires as they land, and a plain-English desk summary.",
    ),
    (
        "watch",
        "Watch",
        "Put a live stream on, argue about it in the chat, or open the Briefing Room: up to four panes of streams, graphs and the map.",
    ),
    (
        "methodology",
        "Methods",
        "Where the numbers come from, how often they refresh, what a call means, how swing and the predictor grade are computed.",
    ),
];

#[derive(Deserialize)]
pub struct Answer {
    cycle: Cycle,
    phase: String,
    snapshot: Snapshot,
}

#[derive(Deserialize)]
struct Cycle {
    year: i64,
    kind: String,
    date: String,
}

#[derive(Deserialize)]
struct Snapshot {
    live: bool,
    chambers: HashMap<String, Chamber>,
    races: Vec<Race>,
}

#[derive(Deserialize, Default, Clone, Copy)]
struct Seats {
    #[serde(rename = "DEM", default)]
    dem: i64,
    #[serde(rename = "GOP", default)]
    gop: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chamber {
    seats_up: i64,
    seats: Seats,
    not_up: Seats,
    races_called: i64,
    derived: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Race {
    id: String,
    office: String,
    state: String,
    district: Option<String>,
    rating: Option<String>,
    status: String,
    winner_party: Option<String>,
    pct_reporting: Option<f64>,
    total_votes: f64,
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    last_name: String,
    party: String,
    pct: f64,
}

/// What the address asks, already checked for length.
#[derive(Default)]
pub struct Asked {
    pub cycle: Option<String>,
    pub p: Option<String>,
    pub race: Option<String>,
    pub section: Option<String>,
}

struct Stat {
    value: String,
    label: String,
    /// For a result: the two sides.
    sides: Option<(i64, i64)>,
}

fn called(snapshot: &Snapshot) -> usize {
    snapshot.races.iter().filter(|race| race.status == "called").count()
}

fn chambers(snapshot: &Snapshot) -> impl Iterator<Item = (&'static str, &Chamber)> {
    OFFICES.iter().filter_map(|office| Some((*office, snapshot.chambers.get(*office)?)))
}

/// `headline`.
fn headline(snapshot: &Snapshot) -> String {
    let total = snapshot.races.len();
    if total == 0 {
        return "Results will appear here as soon as polls report.".to_owned();
    }
    if !snapshot.live {
        let bits: Vec<String> =
            chambers(snapshot).map(|(office, c)| format!("{} {}", c.seats_up, office_name(office))).collect();
        return if bits.is_empty() {
            format!("{total} races on the ballot. Live results the moment polls close.")
        } else {
            format!("On the ballot: {}. Live results the moment polls close.", bits.join(" · "))
        };
    }
    let called = called(snapshot);
    let parts: Vec<String> = chambers(snapshot)
        .filter(|(office, _)| matches!(*office, "senate" | "house"))
        .map(|(office, c)| format!("{} GOP {}–Dem {}", office_name(office), c.seats.gop, c.seats.dem))
        .collect();
    if parts.is_empty() {
        format!("{called} of {total} races called")
    } else {
        format!("{} · {called}/{total} races called", parts.join(" · "))
    }
}

/// `cardStats`.
fn card_stats(snapshot: &Snapshot) -> Vec<Stat> {
    let called = called(snapshot);
    let mut out = Vec::new();
    if !snapshot.live || called == 0 {
        for (office, c) in chambers(snapshot).filter(|(_, c)| c.seats_up > 0) {
            out.push(Stat {
                value: c.seats_up.to_string(),
                label: format!("{} on the ballot", office_name(office)),
                sides: None,
            });
        }
        out.truncate(4);
        return out;
    }
    for (office, c) in chambers(snapshot) {
        // A tally from called races only says nothing until one is.
        if c.derived && c.races_called == 0 {
            continue;
        }
        out.push(Stat {
            value: format!("{}–{}", c.seats.dem, c.seats.gop),
            label: format!("{} D–R{}", office_name(office), if c.derived { " · called" } else { "" }),
            sides: Some((c.seats.dem, c.seats.gop)),
        });
    }
    out.push(Stat { value: format!("{called}/{}", snapshot.races.len()), label: "races called".into(), sides: None });
    out.truncate(4);
    out
}

/// `raceKey`: the id without its date.
fn race_key(id: &str) -> String {
    id.split('-').take(3).collect::<Vec<_>>().join("-")
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn fingerprint(keys: &[String]) -> String {
    let mut h: u32 = 2_166_136_261;
    for unit in keys.join("|").encode_utf16() {
        h ^= u32::from(unit);
        h = h.wrapping_mul(16_777_619);
    }
    [0, 6, 12, 18].iter().map(|shift| char::from(B64[((h >> shift) & 63) as usize])).collect()
}

/// `decodeAnyPicks`: a race's key and its call, `D`, `R` or neither.
fn decode_picks(raw: &str, keys: &[String]) -> HashMap<String, char> {
    let mut picks = HashMap::new();
    if let Some(compact) = raw.strip_prefix('~') {
        let (Some(print), Some(body)) = (compact.get(..4), compact.get(4..)) else { return picks };
        if raw.len() > 400 || print != fingerprint(keys) || body.len() != keys.len().div_ceil(3) {
            return picks;
        }
        for (i, c) in body.bytes().enumerate() {
            let Some(value) = B64.iter().position(|b| *b == c) else { return HashMap::new() };
            for j in 0..3 {
                let call = [None, Some('d'), Some('r'), Some('t')][(value >> (j * 2)) & 3];
                if let (Some(key), Some(call)) = (keys.get(i * 3 + j), call) {
                    picks.insert(key.clone(), call);
                }
            }
        }
        return picks;
    }
    for part in raw.split(',') {
        let Some((key, code)) = part.rsplit_once('.') else { continue };
        let call = match code {
            "d" => 'd',
            "r" => 'r',
            "t" => 't',
            _ => continue,
        };
        if keys.iter().any(|known| known == key) && shaped(key) {
            picks.insert(key.to_owned(), call);
        }
    }
    picks
}

/// `^[A-Z]{2}-[A-Z_]+-[A-Z]$`.
fn shaped(key: &str) -> bool {
    let parts: Vec<&str> = key.split('-').collect();
    let upper = |part: &str, more: bool| part.bytes().all(|b| b.is_ascii_uppercase() || more && b == b'_');
    matches!(parts[..], [state, office, kind]
        if state.len() == 2 && upper(state, false) && !office.is_empty() && upper(office, true)
            && kind.len() == 1 && upper(kind, false))
}

/// `signedMargin`.
fn signed_margin(race: &Race) -> Option<f64> {
    if race.total_votes <= 0.0 {
        return None;
    }
    let best = |of: &str| race.candidates.iter().filter(|c| c.party == of).map(|c| c.pct).fold(0.0, f64::max);
    let (dem, gop) = (best("DEM"), best("GOP"));
    (dem != 0.0 || gop != 0.0).then(|| (((dem - gop) * 10.0) + 0.5).floor() / 10.0)
}

fn margin_text(margin: f64) -> String {
    if margin == 0.0 {
        "Even".to_owned()
    } else {
        format!("{}+{:.1}", if margin > 0.0 { "D" } else { "R" }, margin.abs())
    }
}

/// What a card draws.
pub struct Card {
    key: String,
    date: String,
    line1: String,
    line2: String,
    sub: String,
    stats: Vec<Stat>,
    sticker: String,
    ttl: Duration,
}

pub fn model(answer: &Answer, asked: &Asked) -> Card {
    let Answer { cycle, phase, snapshot } = answer;
    let keys: Vec<String> = snapshot
        .races
        .iter()
        .filter(|r| matches!(r.office.as_str(), "senate" | "governor" | "president"))
        .map(|r| race_key(&r.id))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let p = asked.p.as_deref().filter(|p| !p.is_empty());
    let picks = p.map_or_else(HashMap::new, |p| decode_picks(p, &keys));
    let is_map = !picks.is_empty();
    let mut line1 = format!("Vote {}", cycle.year);
    let mut line2 = match cycle.kind.as_str() {
        "midterm" => "Midterms",
        "presidential" => "President",
        _ => "Results",
    }
    .to_owned();
    let sub: String;
    let sticker: &str;
    let mut stats: Vec<Stat>;

    let focus = asked.race.as_deref().and_then(|id| snapshot.races.iter().find(|r| r.id == id));

    if let Some(focus) = focus {
        line1 = if focus.office == "house" {
            format!("{}-{}", focus.state, focus.district.as_deref().unwrap_or(""))
        } else {
            focus.state.clone()
        };
        line2 = if focus.office == "governor" { "Governor" } else { office_name(&focus.office) }.to_owned();
        let (a, b) = (focus.candidates.first(), focus.candidates.get(1));
        let margin = signed_margin(focus);
        let winner = focus.winner_party.as_deref().filter(|_| focus.status == "called");
        sub = match (winner, a, b) {
            (Some(winner), a, _) => {
                let name = a.map_or_else(String::new, |a| format!(" · {}", a.last_name));
                format!("{} win projected{name}", party(winner))
            }
            (None, Some(a), Some(b)) if focus.total_votes > 0.0 => {
                let by = margin.map_or_else(String::new, |m| format!(" ({})", margin_text(m)));
                let counted =
                    focus.pct_reporting.map_or_else(String::new, |pct| format!(" · {}% in", (pct + 0.5).floor()));
                format!("{} leads {}{by}{counted}", a.last_name, b.last_name)
            }
            _ => match focus.rating.as_deref().filter(|r| !r.is_empty()) {
                Some(rating) => {
                    format!("Rated {}. Live results the moment polls close.", rating.replacen('-', " ", 1))
                }
                None => "Live results the moment polls close.".to_owned(),
            },
        };
        sticker = match focus.status.as_str() {
            "called" => "Called",
            "counting" => "Live",
            _ => "Soon",
        };
        stats = focus
            .candidates
            .iter()
            .take(2)
            .map(|c| Stat {
                value: if focus.total_votes > 0.0 { format!("{}%", c.pct) } else { party(&c.party).to_owned() },
                label: site_api::js::head(&format!("{} ({})", c.last_name, party(&c.party)), 22).to_owned(),
                sides: None,
            })
            .collect();
    } else if is_map {
        // Only the sharer's calls become numbers.
        line1 = format!("My {}", cycle.year);
        line2 = "Map".to_owned();
        sub = "Paint yours and get graded as the races are called.".to_owned();
        sticker = "My call";
        stats = Vec::new();
        for office in ["senate", "governor", "president"] {
            let races: Vec<&Race> = snapshot.races.iter().filter(|r| r.office == office).collect();
            if races.is_empty() {
                continue;
            }
            let chamber = snapshot.chambers.get(office);
            let held = chamber.map_or_else(Seats::default, |c| c.not_up);
            let (mut dem, mut gop, mut open) = (held.dem, held.gop, 0);
            for race in races {
                match picks.get(&race_key(&race.id)) {
                    Some('d') => dem += 1,
                    Some('r') => gop += 1,
                    _ => open += 1,
                }
            }
            stats.push(Stat {
                value: format!("{dem}–{gop}"),
                label: format!("{} D–R", office_name(office)),
                sides: Some((dem, gop)),
            });
            if open > 0 {
                stats.push(Stat { value: open.to_string(), label: format!("{office} open"), sides: None });
            }
        }
    } else {
        let section = SECTIONS.iter().find(|(known, _, _)| asked.section.as_deref() == Some(known));
        sticker = if phase == "archive" {
            "Final"
        } else if snapshot.live {
            "Live"
        } else if phase == "election-day" {
            "Today"
        } else {
            "Soon"
        };
        stats = card_stats(snapshot);
        sub = match section {
            Some((_, word, description)) => {
                line2 = (*word).to_owned();
                (*description).to_owned()
            }
            None if snapshot.races.is_empty() => {
                "Live results, race calls and your own map — the moment polls report.".to_owned()
            }
            None => site_api::js::head(&headline(snapshot), 120).to_owned(),
        };
    }

    let kind = match focus {
        Some(focus) => format!("race:{}", focus.id),
        None if is_map => "map".to_owned(),
        None => "board".to_owned(),
    };
    let figures: Vec<String> = stats.iter().map(|s| format!("{}{}", s.value, s.label)).collect();
    let soon = called(snapshot) > 0 || phase == "election-day";
    stats.truncate(4);
    Card {
        key: format!("elections:{kind}:{sub}:{}:{sticker}:{line1}:{line2}:{}", cycle.date, figures.join(",")),
        date: cycle.date.clone(),
        line1,
        line2,
        sub,
        stats,
        sticker: sticker.to_owned(),
        ttl: Duration::from_secs(if soon { 60 } else { 30 * 60 }),
    }
}

fn stat_cell(i: usize, stat: &Stat) -> String {
    let value = match stat.sides {
        Some((dem, gop)) => format!(
            "<span style=\"display:flex;color:{DEM}\">{dem}</span><span style=\"display:flex;margin:0 8px\">-</span><span style=\"display:flex;color:{GOP}\">{gop}</span>"
        ),
        None => esc(&stat.value),
    };
    div(
        &format!(
            "display:flex;flex-direction:column;justify-content:flex-end;background:{};padding:12px 18px 14px;height:118px;flex:1",
            if i % 2 == 1 { PAPER } else { CELL }
        ),
        &(div(
            "display:flex;font-size:56px;font-weight:700;line-height:0.9;letter-spacing:-3px;white-space:nowrap",
            &value,
        ) + &div(
            "display:flex;font-size:15px;font-weight:700;letter-spacing:1px;text-transform:uppercase;margin-top:8px",
            &esc(&stat.label),
        )),
    )
}

fn pill(text: &str, dark: bool) -> String {
    let (fill, ink) = if dark { (INK, PAPER) } else { (PAPER, INK) };
    div(
        &format!(
            "display:flex;border:3px solid {INK};border-radius:6px;background:{fill};color:{ink};font-size:20px;font-weight:700;padding:2px 16px;letter-spacing:0.5px"
        ),
        &esc(text),
    )
}

fn html(card: &Card) -> String {
    let (word, rest) = card.line1.split_once(' ').unwrap_or((card.line1.as_str(), ""));
    let mut letters = card.line2.chars();
    let kind = letters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().collect::<String>() + &letters.as_str().to_lowercase());
    let second = format!("{rest} {kind}");

    let head = div(
        &format!("display:flex;flex-direction:column;width:748px;background:{PAPER};padding:30px 38px 26px"),
        &(div("display:flex;gap:10px;align-items:center", &(pill("RMH VOTE", true) + &pill(&card.date, false)))
            + &div(
                "display:flex;margin-top:22px;font-size:188px;font-weight:700;line-height:0.86;letter-spacing:-11px",
                &esc(word),
            )
            + &div(
                "display:flex;margin-top:4px;font-size:104px;font-weight:700;line-height:0.95;letter-spacing:-6px",
                &esc(second.trim()),
            )
            + &div(
                "display:flex;margin-top:20px;font-size:24px;font-weight:400;line-height:1.22;max-width:640px;height:60px;overflow:hidden",
                &esc(&card.sub),
            )),
    );
    let height = (430.0 * PORTRAIT_SIZE.1 / PORTRAIT_SIZE.0).round();
    let sticker_size = if site_api::js::len(&card.sticker) > 6 { 26 } else { 34 };
    // The host faces the headline; the sticker sits over his jacket, never over his face.
    let host = div(
        &format!("display:flex;flex:1;background:{PURPLE};position:relative;overflow:hidden"),
        &(img(&PORTRAIT, 430.0, height, "position:absolute;left:-10px;bottom:-6px")
            + &div(
                &format!(
                    "display:flex;position:absolute;left:16px;bottom:14px;background:{CELL};color:{INK};border:3px solid {INK};border-radius:6px;padding:2px 12px;font-size:{sticker_size}px;font-weight:700;letter-spacing:-1px;text-transform:uppercase"
                ),
                &esc(&card.sticker),
            )),
    );
    let cells: String = card.stats.iter().take(2).enumerate().map(|(i, stat)| stat_cell(i, stat)).collect();
    let side = div("display:flex;flex-direction:column;flex:1;gap:4px", &(host + &div("display:flex;gap:4px", &cells)));
    let frame = div(
        &format!(
            "display:flex;flex:1;background:{INK};border:4px solid {INK};border-radius:14px;box-shadow:12px 12px 0 {INK};overflow:hidden;gap:4px"
        ),
        &(head + &side),
    );
    div(
        &format!(
            "display:flex;width:{W}px;height:{H}px;background:{PAPER};padding:22px 34px 34px 22px;font-family:{}",
            *SANS
        ),
        &frame,
    )
}

/// The card for what was asked, or why there is none.
pub async fn card(env: &Arc<Env>, asked: &Asked) -> Result<Bytes, Undrawn> {
    let answer = snapshot(env, asked.cycle.as_deref()).await;
    let answer = answer.ok_or_else(|| Undrawn::Failed("no election snapshot".into()))?;
    let card = model(&answer, asked);
    let (key, ttl) = (card.key.clone(), card.ttl);
    env.kept(key, ttl, async { env.draw(html(&card), Size::new(W, H)).await }).await
}

/// `GET /api/elections`. A cycle it does not know gives the current one, as Node's card does.
async fn snapshot(env: &Env, cycle: Option<&str>) -> Option<Answer> {
    // A year or a date: nothing else is put into an address.
    let cycle = cycle.filter(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
    let mut body = match cycle {
        Some(cycle) => env.host.own(&format!("/api/elections?cycle={cycle}")).await,
        None => None,
    };
    if body.is_none() {
        body = env.host.own("/api/elections").await;
    }
    serde_json::from_slice(&body?).map_err(|why| eprintln!("[cards] /api/elections: {why}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_are_read_from_either_form() {
        let keys = vec!["GA-S-G".to_owned(), "PA-G-G".to_owned()];
        assert_eq!(decode_picks("GA-S-G.d,PA-G-G.r,XX-S-G.d", &keys).len(), 2);
        // Two races in one character: D then R.
        let compact = format!("~{}{}", fingerprint(&keys), char::from(B64[1 | 2 << 2]));
        assert_eq!(decode_picks(&compact, &keys).get("PA-G-G"), Some(&'r'));
        assert!(decode_picks("~AAAAJ", &keys).is_empty());
    }
}
