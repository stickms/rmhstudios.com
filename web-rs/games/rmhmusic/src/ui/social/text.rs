//! Every sentence the board, friends and shared links say: `social/board-text.ts`, `friends-text.ts` and
//! `share-text.ts`.

use std::borrow::Cow;
use std::fmt::Display;

use kit::T;

use super::intl;
use crate::engine::sprint::social::{
    BoardMe, BoardRow, Friend, FriendDaily, FriendSong, Payload, SongMode, UnitsDone, next_board_at,
};
use crate::ui::shell::t;

/// A counted phrase with more than `{{count}}` to fill.
pub fn counted(
    t: T,
    key: &str,
    one: &'static str,
    other: &'static str,
    count: i64,
    vars: &[(&str, &dyn Display)],
) -> String {
    let mut out = t.count(key, one, other, count).into_owned();
    for (name, value) in vars {
        out = out.replace(&["{{", name, "}}"].concat(), &value.to_string());
    }
    out
}

fn whole(x: f64) -> i64 {
    x as i64
}

pub fn learner_name(name: Option<&str>) -> String {
    match name {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => t().s("board-a-learner", "A learner").to_owned(),
    }
}

/// One row as a screen reader hears it.
pub fn board_row_sentence(row: &BoardRow) -> String {
    let t = t();
    let name = learner_name(row.user.name.as_deref());
    let score = whole(row.score);
    let vars: [(&str, &dyn Display); 3] = [("rank", &row.rank), ("name", &name), ("score", &score)];
    let Some(avg) = row.avg_ms else {
        return if row.without_chords {
            t.with("board-row-chordless", "Place {{rank}}, {{name}}, {{score}} points, without chords", &vars)
        } else {
            t.with("board-row", "Place {{rank}}, {{name}}, {{score}} points", &vars)
        }
        .into_owned();
    };
    let seconds = intl::seconds(avg);
    // `count: Number(seconds)`: only exactly one takes the singular.
    let count = if seconds.parse::<f64>() == Ok(1.0) { 1 } else { 2 };
    let vars: [(&str, &dyn Display); 4] =
        [("rank", &row.rank), ("name", &name), ("score", &score), ("seconds", &seconds)];
    if row.without_chords {
        counted(
            t,
            "board-row-time-chordless",
            "Place {{rank}}, {{name}}, {{score}} points, {{seconds}} second a note, without chords",
            "Place {{rank}}, {{name}}, {{score}} points, {{seconds}} seconds a note, without chords",
            count,
            &vars,
        )
    } else {
        counted(
            t,
            "board-row-time",
            "Place {{rank}}, {{name}}, {{score}} points, {{seconds}} second a note",
            "Place {{rank}}, {{name}}, {{score}} points, {{seconds}} seconds a note",
            count,
            &vars,
        )
    }
}

/// Where the viewer's own run of the day stands, on the board shown.
pub fn board_status_sentence(me: &BoardMe, yesterday: bool, friends: bool) -> Cow<'static, str> {
    let t = t();
    match me {
        BoardMe::NotPlayed if yesterday => {
            t.s("board-me-not-played-yesterday", "You didn't play yesterday's challenge.").into()
        }
        BoardMe::NotPlayed => t.s("board-me-not-played", "You haven't played today's challenge yet.").into(),
        BoardMe::Started => {
            t.s("board-me-started", "Your run started but didn't finish, so this day has no score.").into()
        }
        BoardMe::Ranked { rank, total, .. } => {
            let vars: [(&str, &dyn Display); 2] = [("rank", rank), ("total", total)];
            if friends {
                t.with("board-me-ranked-friends", "Place {{rank}} of {{total}} among your friends", &vars)
            } else {
                t.with("board-me-ranked", "Place {{rank}} of {{total}}", &vars)
            }
        }
        BoardMe::Private { rank, total, score } => t.with(
            "board-me-private",
            "Your {{score}} would place {{rank}} of {{total}}. Only you can see this.",
            &[("score", &whole(*score)), ("rank", rank), ("total", total)],
        ),
        BoardMe::Unranked { reason: None, .. } => {
            t.s("board-me-before-board", "This run was before the board started.").into()
        }
        BoardMe::Unranked { reason: Some(reason), .. } if reason == "no-start" => {
            t.s("board-me-no-start", "This run is not on the board: the start of this run did not reach us.").into()
        }
        BoardMe::Unranked { .. } => {
            t.s("board-me-checks", "This run is not on the board: it did not pass the board's timing checks.").into()
        }
        BoardMe::Hidden { .. } => t.s("board-me-hidden", "A moderator took this run off the board.").into(),
    }
}

pub fn next_board_line(now: f64) -> Cow<'static, str> {
    let time = intl::clock(next_board_at(now));
    t().with("board-next", "The board starts again at {{time}} your time.", &[("time", &time)])
}

pub fn friend_daily_line(daily: FriendDaily) -> Cow<'static, str> {
    let t = t();
    if daily.streak == 0 {
        return t.s("friends-daily-none", "Daily challenge: no streak yet").into();
    }
    if daily.today {
        t.count(
            "friends-daily-streak-today",
            "Daily challenge: {{count}} day in a row, done today",
            "Daily challenge: {{count}} days in a row, done today",
            i64::from(daily.streak),
        )
    } else {
        t.count(
            "friends-daily-streak",
            "Daily challenge: {{count}} day in a row",
            "Daily challenge: {{count}} days in a row",
            i64::from(daily.streak),
        )
    }
}

pub fn friend_units_line(units: &UnitsDone) -> String {
    let t = t();
    let count = i64::from(units.total);
    match &units.last {
        None => counted(
            t,
            "friends-units",
            "{{finished}} of {{total}} unit finished",
            "{{finished}} of {{total}} units finished",
            count,
            &[("finished", &units.finished), ("total", &units.total)],
        ),
        Some(last) => counted(
            t,
            "friends-units-last",
            "{{finished}} of {{total}} unit finished, last {{last}}",
            "{{finished}} of {{total}} units finished, last {{last}}",
            count,
            &[("finished", &units.finished), ("total", &units.total), ("last", last)],
        ),
    }
}

/// The home's short line.
pub fn friend_short_line(friend: &Friend) -> String {
    counted(
        t(),
        "friends-short",
        "Daily: {{count}} day · {{finished}} of {{total}} units",
        "Daily: {{count}} days · {{finished}} of {{total}} units",
        i64::from(friend.daily.streak),
        &[("finished", &friend.units.finished), ("total", &friend.units.total)],
    )
}

fn mode_name(mode: SongMode) -> &'static str {
    match mode {
        SongMode::Play => t().s("song-mode-play", "Play along"),
        SongMode::Wait => t().s("song-mode-wait", "Wait for me"),
    }
}

pub fn friend_song_line(song: &FriendSong) -> Cow<'static, str> {
    t().with(
        "friends-song",
        "{{title}}, {{mode}}: {{score}}",
        &[("title", &song.title), ("mode", &mode_name(song.mode)), ("score", &whole(song.best_score))],
    )
}

fn date_of_day(date: &str) -> String {
    intl::short_date(crate::engine::history::days_of(date) as f64 * 86_400_000.0)
}

fn daily_lead(date: &str) -> Cow<'static, str> {
    let date = date_of_day(date);
    t().with("share-daily-lead", "Daily sight reading · {{date}}", &[("date", &date)])
}

fn song_lead(title: Option<&str>, composer: Option<&str>) -> String {
    match (title.filter(|s| !s.is_empty()), composer.filter(|s| !s.is_empty())) {
        (Some(title), Some(composer)) => t()
            .with("share-song-lead", "{{title}} — {{composer}}", &[("title", &title), ("composer", &composer)])
            .into_owned(),
        (Some(title), None) => title.to_owned(),
        _ => t().s("share-song-unknown", "A song").to_owned(),
    }
}

pub struct CardLines {
    pub lead: String,
    pub title: String,
    pub subtitle: String,
    pub stars: String,
}

/// The result's lines: what the dialog previews and (in English) the card draws.
pub fn share_text(payload: &Payload) -> CardLines {
    let t = t();
    let (score, stars) = match payload {
        Payload::Daily { score, stars, .. } | Payload::Song { score, stars, .. } => (whole(*score), *stars),
    };
    let title = counted(t, "share-points", "{{score}} point", "{{score}} points", score, &[("score", &score)]);
    let stars = t.with("share-stars", "{{stars}} of 3 stars", &[("stars", &stars)]).into_owned();
    match payload {
        Payload::Daily { date, right, played, skipped, avg_ms, .. } => {
            let mut parts: Vec<String> = Vec::new();
            if let Some(right) = right {
                parts.push(
                    t.with("share-right", "{{right}} of {{played}} right", &[("right", right), ("played", played)])
                        .into_owned(),
                );
            }
            if let Some(avg) = avg_ms {
                let seconds = intl::seconds(*avg);
                parts.push(t.with("share-seconds", "{{seconds}} s a note", &[("seconds", &seconds)]).into_owned());
            }
            if *skipped > 0 {
                parts.push(t.s("share-without-chords", "without chords").to_owned());
            }
            CardLines { lead: daily_lead(date).into_owned(), title, subtitle: parts.join(" · "), stars }
        }
        Payload::Song { title: song, composer, mode, version, .. } => {
            let version = match version.as_str() {
                "guitar" => t.s("share-version-guitar", "guitar"),
                "voice" => t.s("share-version-voice", "voice"),
                _ => t.s("share-version-piano", "piano"),
            };
            CardLines {
                lead: song_lead(song.as_deref(), composer.as_deref()),
                title,
                subtitle: [mode_name(*mode), version].join(" · "),
                stars,
            }
        }
    }
}

/// A link in the Shared links list: what it shares.
pub fn share_link_label(payload: &Payload) -> Cow<'static, str> {
    match payload {
        Payload::Daily { date, .. } => daily_lead(date),
        Payload::Song { title, composer, mode, .. } => {
            let song = song_lead(title.as_deref(), composer.as_deref());
            t().with("share-link-song", "{{song}}, {{mode}}", &[("song", &song), ("mode", &mode_name(*mode))])
        }
    }
}

pub fn share_expiry_line(expires_at: &str) -> Cow<'static, str> {
    let date = intl::short_date(intl::date_parse(expires_at));
    t().with("share-works-until", "Works until {{date}}", &[("date", &date)])
}
