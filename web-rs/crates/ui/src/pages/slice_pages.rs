//! Slice It!'s artist and player pages (`app/routes/slice-it/artist.$key.tsx`, `player.$handle.tsx`). They are part of
//! the game, not of the site's frame: its own built sheet gives them its faces, tokens and material
//! (`scripts/web-rs/bridge.ts`), and `sheets/slice_pages.css` their layout. The name is the page's one large thing.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::{Answers, Drawn, Head, Said};
use crate::address::{Address, segment};
use crate::calc::store::coins;
use crate::i18n::{Locale, T, use_t};
use crate::icons::{Icon, icon};

/// What the recents keep of a visit (`RecentsTracker`, `features/slice-it/catalog.ts`): `browser/overlays/playing.rs`
/// reads it, and counts a member's time here as React does under `/slice-it`.
fn playing() -> String {
    json!({
        "id": "slice-it", "href": "/slice-it", "title": "Slice It!", "kind": "game",
        "gradient": "from-(--neon-cyan) to-(--neon-blue)", "image": "/images/games/slice_it.webp",
    })
    .to_string()
}

fn number(n: i64) -> String {
    coins(Locale::current().code, n)
}

fn count(n: i64) -> usize {
    usize::try_from(n).unwrap_or_default()
}

/// `formatSongDuration`.
pub(super) fn duration(seconds: f64) -> String {
    let total = seconds.round().max(0.0) as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// `gradeFor` over `GRADE_THRESHOLDS`.
fn grade(accuracy: f64) -> &'static str {
    [("SS", 1.0), ("S", 0.95), ("A", 0.9), ("B", 0.8), ("C", 0.7), ("D", 0.6)]
        .into_iter()
        .find(|(_, min)| accuracy >= *min)
        .map_or("F", |(grade, _)| grade)
}

/// The page's frame: the way back to the game, then `body`.
fn page(back: String, class: &str, body: AnyView) -> AnyView {
    view! {
        <main class=["slice-theme slp ", class].concat() data-playing=playing()>
            <nav class="slp-top">
                <a class="slp-back" href="/slice-it">{icon(Icon::ArrowLeft, "rtl:-scale-x-100")} <span>{back}</span></a>
            </nav>
            <div class="slp-body">{body}</div>
        </main>
    }
    .into_any()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Artist {
    key: String,
    display: String,
    song_count: i64,
    total_plays: i64,
    avg_bpm: Option<f64>,
    top_rating: Option<f64>,
}

#[derive(Deserialize)]
struct Song {
    title: String,
    #[serde(default)]
    album: Option<String>,
    duration: f64,
    plays: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Album {
    id: String,
    title: String,
    song_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArtistAnswer {
    artist: Artist,
    songs: Vec<Song>,
    albums: Vec<Album>,
    has_more: bool,
}

pub fn artist_asks(address: &Address) -> Vec<String> {
    vec![["/api/slice-it/songs/artist/", &segment(address.param("key"))].concat()]
}

pub fn artist(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-slice-it");
    let key = address.param("key");
    // React shows the same message for any failure; a failure that is not "no such artist" is left to it.
    let found = match answers.said::<ArtistAnswer>(0)? {
        Said::Found(found) => Some(found),
        Said::Missing => None,
    };
    let body = match found {
        Some(found) => artist_body(t, found),
        None => no_artist(t, key),
    };
    let path = ["/slice-it/artist/", &segment(key)].concat();
    let head = Head {
        title: format!("{key} \u{2014} Slice It! | RMH Studios"),
        description: format!("Every Slice It! chart by {key}."),
        path,
        ..Head::default()
    };
    let view = page(t.s("back-to-library", "Back to library").to_owned(), "slp--artist", body);
    Some(Drawn { view, head: Some(head), status: 200 })
}

/// The name set as large as the page, with what kind of thing it names over it.
fn masthead(label: &'static str, name: String) -> AnyView {
    // Very long names step down so that a word is not broken in the middle more than it has to be.
    let long = name.split_whitespace().map(|word| word.chars().count()).max().unwrap_or(0);
    let size = match long {
        0..=7 => "slp-name",
        8..=14 => "slp-name slp-name--long",
        _ => "slp-name slp-name--longer",
    };
    view! {
        <p class="slice-label">{label}</p>
        <h1 class=["slice-display ", size].concat() dir="auto">{name}</h1>
        <span class="slice-slash" aria-hidden="true"></span>
    }
    .into_any()
}

fn figure(label: &'static str, value: String) -> AnyView {
    view! {
        <div>
            <dt class="slice-label">{label}</dt>
            <dd class="slice-figure">{value}</dd>
        </div>
    }
    .into_any()
}

/// No tracks: the sleeve at its full size, its places open.
fn no_artist(t: T, key: &str) -> AnyView {
    view! {
        <header class="slp-head">
            {masthead(t.s("artist-label", "Artist"), key.to_owned())}
        </header>
        <section class="slp-sec">
            <p class="slp-said">{t.s("artist-missing", "No tracks by that artist yet.")}</p>
            <ol class="slp-tracks slp-tracks--open" aria-hidden="true">
                {(1..=5).map(|n| view! { <li><span class="slp-no slice-figure">{format!("{n:02}")}</span></li> }).collect_view()}
            </ol>
        </section>
    }
    .into_any()
}

fn artist_body(t: T, found: ArtistAnswer) -> AnyView {
    let ArtistAnswer { artist, songs, albums, has_more } = found;
    let most = songs.iter().map(|song| song.plays).max().unwrap_or(0).max(1);
    let browse = ["/slice-it?artist=", &segment(&artist.key)].concat();
    let albums = (!albums.is_empty()).then(|| {
        let sleeves = albums
            .into_iter()
            .map(|album| {
                view! {
                    <li>
                        <a class="neumorphic slp-album" href=["/slice-it?packId=", &segment(&album.id)].concat()>
                            {icon(Icon::Disc3, "")}
                            <span>
                                <b dir="auto">{album.title}</b>
                                <span class="slice-label">
                                    {t.count("pack-track-count", "{{count}} track", "{{count}} tracks", count(album.song_count))}
                                </span>
                            </span>
                        </a>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="slp-sec">
                <h2 class="slice-display">{t.s("artist-albums", "Albums")}</h2>
                <ul class="slp-albums">{sleeves}</ul>
            </section>
        }
    });
    let tracks = songs
        .into_iter()
        .enumerate()
        .map(|(at, song)| {
            let share = format!("--share:{:.3}", song.plays.max(0) as f64 / most as f64);
            view! {
                <li style=share>
                    <span class="slp-no slice-figure" aria-hidden="true">{format!("{:02}", at + 1)}</span>
                    <span class="slp-what">
                        <b dir="auto">{song.title}</b>
                        {song.album.filter(|a| !a.is_empty()).map(|album| view! { <span dir="auto">{album}</span> })}
                    </span>
                    <span class="slp-time slice-figure">{duration(song.duration)}</span>
                    <span class="slp-plays slice-figure">
                        {t.count("artist-play-count", "{{count}} play", "{{count}} plays", count(song.plays))}
                    </span>
                </li>
            }
        })
        .collect_view();
    view! {
        <header class="slp-head">
            {masthead(t.s("artist-label", "Artist"), artist.display)}
            <div class="slp-under">
                <dl class="slp-figures">
                    {figure(t.s("artist-tracks", "Tracks"), artist.song_count.to_string())}
                    {figure(t.s("artist-plays", "Plays"), number(artist.total_plays))}
                    {artist.avg_bpm.map(|bpm| figure(t.s("artist-avg-bpm", "Avg BPM"), format!("{}", bpm.round())))}
                    {artist.top_rating.map(|top| figure(t.s("artist-top-rating", "Hardest"), format!("{top:.1}")))}
                </dl>
                <a class="slice-btn-primary" href=browse>
                    {icon(Icon::Play, "")} {t.s("artist-browse", "Browse in library")}
                </a>
            </div>
        </header>
        {albums}
        <section class="slp-sec">
            <h2 class="slice-display">{t.s("artist-track-list", "Tracks")}</h2>
            <ol class="slp-tracks">{tracks}</ol>
            {has_more
                .then(|| {
                    view! {
                        <p class="slice-label slp-more">
                            {t.s("artist-more", "Showing the most played \u{2014} open the library for the rest.")}
                        </p>
                    }
                })}
        </section>
    }
    .into_any()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Who {
    handle: Option<String>,
    name: String,
    image: Option<String>,
    is_verified: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Career {
    total_score: i64,
    games_played: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tier {
    difficulty: String,
    played: i64,
    cleared: i64,
    full_combo: i64,
    perfect: i64,
}

/// A personal best or a recent run: `mod_pool` is only a best's.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    title: String,
    artist: String,
    score: i64,
    accuracy: Option<f64>,
    difficulty: String,
    #[serde(default)]
    mod_pool: Option<String>,
    lamp: String,
}

#[derive(Deserialize)]
struct Profile {
    user: Who,
    career: Option<Career>,
    lamps: Vec<Tier>,
    best: Vec<Run>,
    recent: Vec<Run>,
    uploads: i64,
    charts: i64,
}

pub fn player_asks(address: &Address) -> Vec<String> {
    vec![["/api/slice-it/players/", &segment(address.param("handle"))].concat()]
}

pub fn player(at: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-slice-it");
    // A handle nobody holds is React's 404.
    let profile: Profile = answers.found(0)?;
    // The canonical address is the handle's, also when the reader came by the id (the lobby links by id).
    let step = profile.user.handle.as_deref().filter(|handle| !handle.is_empty()).unwrap_or(at.param("handle"));
    let path = ["/slice-it/player/", &segment(step)].concat();
    let name = profile.user.name.clone();
    let head = Head {
        title: format!("{name} \u{2014} Slice It! | RMH Studios"),
        description: format!("{name}'s Slice It! scores: personal bests, clear lamps and recent runs."),
        path,
        ..Head::default()
    };
    let view = page(t.s("player-back", "Back to Slice It").to_owned(), "slp--player", player_body(t, profile));
    Some(Drawn { view, head: Some(head), status: 200 })
}

fn player_body(t: T, profile: Profile) -> AnyView {
    let Profile { user, career, lamps, best, recent, uploads, charts } = profile;
    let career = career.unwrap_or_default();
    let face = match user.image.as_deref().filter(|image| !image.is_empty()) {
        Some(src) => {
            view! { <span class="slp-face" inner_html=crate::avatar::html(Some(src), "", 96, "slp-img")></span> }
                .into_any()
        }
        None => {
            let letter: String = user.name.chars().take(1).flat_map(char::to_uppercase).collect();
            view! { <span class="slp-face slice-display" aria-hidden="true">{letter}</span> }.into_any()
        }
    };
    let verified = user.is_verified.then(|| view! { <span class="slp-verified">{icon(Icon::BadgeCheck, "")}</span> });
    let handle = user.handle.filter(|handle| !handle.is_empty());
    let none = t.s("player-no-scores", "No scores on the board yet.");
    let tiers = lamps.iter().any(|tier| tier.played > 0);
    view! {
        <header class="slp-head">
            <div class="slp-who">
                {face}
                {handle.map(|handle| view! { <p class="slp-handle"><bdi dir="ltr">{["@", &handle].concat()}</bdi> {verified}</p> })}
            </div>
            <h1 class="slice-display slp-name slp-name--long" dir="auto">{user.name}</h1>
            <span class="slice-slash" aria-hidden="true"></span>
            <div class="slp-under">
                <dl class="slp-figures slp-figures--score">
                    <div class="slp-total">
                        <dt class="slice-label">{t.s("player-total-score", "Total score")}</dt>
                        <dd class="slice-figure">{number(career.total_score)}</dd>
                    </div>
                    {figure(t.s("player-games-played", "Runs"), number(career.games_played))}
                </dl>
                <p class="slp-made">
                    <span>
                        {icon(Icon::Music4, "")}
                        {t.count("player-uploads", "{{count}} song uploaded", "{{count}} songs uploaded", count(uploads))}
                    </span>
                    <span>
                        {icon(Icon::PenLine, "")}
                        {t.count("player-charts", "{{count}} chart authored", "{{count}} charts authored", count(charts))}
                    </span>
                </p>
            </div>
        </header>
        <section class="slp-sec">
            <h2 class="slice-display">{t.s("player-lamps", "Clear lamps")}</h2>
            {(!tiers).then(|| view! { <p class="slp-said">{none}</p> })}
            <ul class=["slp-tiers", if tiers { "" } else { " slp-tiers--open" }].concat()>
                {lamps.into_iter().map(|tier| tier_card(t, tier)).collect_view()}
            </ul>
        </section>
        <div class="slp-two">
            {runs(t, t.s("player-best", "Personal bests"), none, best, true)}
            {runs(t, t.s("player-recent", "Recent runs"), t.s("player-no-runs", "No runs recorded yet."), recent, false)}
        </div>
    }
    .into_any()
}

/// A lamp is a shape and a word, never a colour alone.
fn lamp(t: T, lamp: &str) -> AnyView {
    let (kind, word) = match lamp {
        "failed" => ("failed", t.s("player-lamp-name-failed", "Failed")),
        "cleared" => ("cleared", t.s("player-lamp-name-cleared", "Cleared")),
        "fc" => ("fc", t.s("lamp-full-combo", "Full Combo")),
        "perfect" => ("perfect", t.s("lamp-perfect", "Perfect")),
        _ => return view! { <span class="slp-lamp" aria-hidden="true"></span> }.into_any(),
    };
    view! { <span class="slp-lamp" data-lamp=kind role="img" aria-label=word title=word></span> }.into_any()
}

fn tier_card(t: T, tier: Tier) -> impl IntoView + use<> {
    let played = tier.played.max(1) as f64;
    let line = |kind: &'static str, n: i64, words: std::borrow::Cow<'static, str>| {
        let share = format!("--share:{:.3}", n.max(0) as f64 / played);
        view! {
            <li style=share data-lamp=kind>
                <span class="slp-lamp" data-lamp=kind aria-hidden="true"></span>
                {words}
            </li>
        }
    };
    view! {
        <li class="neumorphic-inset">
            <p class="slice-label">{tier.difficulty}</p>
            <p class="slp-played slice-figure">{tier.played}</p>
            <ul>
                {line("cleared", tier.cleared, t.count("player-lamp-cleared", "{{count}} cleared", "{{count}} cleared", count(tier.cleared)))}
                {line("fc", tier.full_combo, t.count("player-lamp-fc", "{{count}} full combo", "{{count}} full combo", count(tier.full_combo)))}
                {line("perfect", tier.perfect, t.count("player-lamp-perfect", "{{count}} perfect", "{{count}} perfect", count(tier.perfect)))}
            </ul>
        </li>
    }
}

/// The bests (with their grade and pool) or the recent runs, one list each.
fn runs(t: T, title: &'static str, none: &'static str, list: Vec<Run>, best: bool) -> AnyView {
    let body = if list.is_empty() {
        view! {
            <p class="slp-said">{none}</p>
            <a class="slice-btn-alt" href="/slice-it">{icon(Icon::Play, "")} {t.s("hub-play", "Play Slice It!")}</a>
        }
        .into_any()
    } else {
        let rows = list
            .into_iter()
            .map(|run| {
                let pool = run.mod_pool.filter(|pool| best && pool != "none");
                let under = [Some(run.difficulty), pool].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
                let accuracy = run.accuracy.map(|accuracy| {
                    let percent = format!("{:.1}%", accuracy * 100.0);
                    if best { [grade(accuracy), " \u{b7} ", &percent].concat() } else { percent }
                });
                view! {
                    <li>
                        {lamp(t, &run.lamp)}
                        <span class="slp-what">
                            <b dir="auto">{run.title}</b>
                            <span><bdi>{run.artist}</bdi> " \u{b7} " {under}</span>
                        </span>
                        <span class="slp-score slice-figure">
                            <b>{number(run.score)}</b>
                            {accuracy.map(|accuracy| view! { <span dir="ltr">{accuracy}</span> })}
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ol class="slp-runs">{rows}</ol> }.into_any()
    };
    view! {
        <section class="slp-sec">
            <h2 class="slice-display">{title}</h2>
            {body}
        </section>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::{duration, grade};

    #[test]
    fn a_time_and_a_grade_read_as_react_writes_them() {
        assert_eq!((duration(61.4), duration(-3.0), duration(600.0)), ("1:01".into(), "0:00".into(), "10:00".into()));
        for (accuracy, said) in [(1.0, "SS"), (0.95, "S"), (0.9499, "A"), (0.6, "D"), (0.1, "F")] {
            assert_eq!(grade(accuracy), said);
        }
    }
}
