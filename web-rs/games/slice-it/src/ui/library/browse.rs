//! What the list asks for and does: the address, pages, the artist facet, previews, likes, deletes and the random pick.

use kit::cx::Answer;
use kit::{Cx, Start, use_t};

use super::data::{Artists, Liked, Random};
use super::{Msg, Over, Preview, State, details};
use crate::engine::artist::encode_uri_component;
use crate::engine::constants::{MAX_SONG_DURATION_SEC, SONG_SORTS, SONGS_PAGE_SIZE_MAX};
use crate::engine::library_filters::{
    LIBRARY_TABLE_COLUMNS, LibrarySearch, LibrarySong, LibrarySongPage, LibrarySort, LibraryView, SortDirection,
    normalize_library_search,
};
use crate::engine::preview::{PREVIEW_SECONDS, preview_fragment};
use crate::engine::song_status::{RowChartState, row_chart_state};
use crate::ui::{Intent, Msg as Root, Shared};

pub const SONGS: &str = "/api/slice-it/songs";

/// A query's value as it was before it was written into an address.
fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| value.get(i + 1..i + 3).and_then(|two| u8::from_str_radix(two, 16).ok()))
            .flatten();
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
                i += 1;
            }
        }
    }
    let text = String::from_utf8_lossy(&out).into_owned();
    // The router writes a value that would read as JSON in quotes.
    if text.starts_with('"') { kit::json::read(&text).unwrap_or(text) } else { text }
}

pub fn from_address(start: &Start) -> LibrarySearch {
    let pairs: Vec<(&str, String)> = ["q", "sort", "artist", "packId", "dir", "view"]
        .into_iter()
        .filter_map(|name| Some((name, decode(start.query(name)?))))
        .collect();
    normalize_library_search(pairs.iter().map(|(name, value)| (*name, value.as_str())))
}

fn pair(into: &mut String, name: &str, value: &str) {
    if !into.is_empty() {
        into.push('&');
    }
    into.push_str(name);
    into.push('=');
    into.push_str(value);
}

/// Writes the filters into the address, and asks for what they name.
fn filtered(state: &mut State, cx: &mut Cx<Root>) {
    let filters = &state.filters;
    let mut query = String::new();
    if let Some(lobby) = &state.lobby {
        pair(&mut query, "lobby", lobby);
    }
    if !filters.q.is_empty() {
        pair(&mut query, "q", &encode_uri_component(&filters.q));
    }
    if filters.sort != LibrarySort::Recent {
        pair(&mut query, "sort", filters.sort.word());
    }
    if let Some(artist) = &filters.artist {
        pair(&mut query, "artist", &encode_uri_component(artist));
    }
    if let Some(pack) = &filters.pack_id {
        pair(&mut query, "packId", pack);
    }
    if let Some(dir) = filters.dir {
        pair(&mut query, "dir", dir.word());
    }
    if filters.view == LibraryView::Table {
        pair(&mut query, "view", "table");
    }
    cx.address(&["?", &query].concat());
    state.polling = false;
    state.poll_turn += 1;
    load(state, cx, false);
}

pub fn load(state: &mut State, cx: &mut Cx<Root>, append: bool) {
    state.loading = true;
    state.load_turn += 1;
    let turn = state.load_turn;
    let filters = &state.filters;
    let mut query = String::new();
    pair(&mut query, "sort", filters.sort.word());
    if let Some(dir) = filters.dir {
        pair(&mut query, "dir", dir.word());
    }
    if !filters.q.is_empty() {
        pair(&mut query, "q", &encode_uri_component(&filters.q));
    }
    if let Some(artist) = filters.artist.as_deref().filter(|artist| !artist.is_empty()) {
        pair(&mut query, "artist", &encode_uri_component(artist));
    }
    if append && let Some(cursor) = &state.next_cursor {
        pair(&mut query, "cursor", &encode_uri_component(cursor));
    }
    // The table is scanned, not paged.
    if filters.view == LibraryView::Table {
        pair(&mut query, "limit", &SONGS_PAGE_SIZE_MAX.to_string());
    }
    cx.get(&[SONGS, "?", &query].concat(), move |answer| Root::Library(Msg::Loaded(turn, append, answer)));
}

pub fn load_facet(cx: &mut Cx<Root>) {
    cx.get("/api/slice-it/songs/artists?limit=12", |answer| Root::Library(Msg::Facet(answer)));
}

fn charting(state: &State, now: f64) -> bool {
    state.songs.iter().any(|song| {
        row_chart_state(song.analysis_state.as_deref(), &song.created_at, now) == Some(RowChartState::Charting)
    })
}

/// Asks again while a song is being charted: ten times over about three minutes.
fn watch(state: &mut State, cx: &mut Cx<Root>) {
    if !charting(state, cx.clock) {
        state.polling = false;
        state.poll_turn += 1;
    } else if !state.polling {
        state.polling = true;
        state.poll_attempts = 0;
        state.poll_turn += 1;
        cx.later(5000.0, Root::Library(Msg::Poll(state.poll_turn)));
    }
}

fn loaded(state: &mut State, turn: u32, append: bool, answer: Answer, cx: &mut Cx<Root>) {
    if turn != state.load_turn {
        return;
    }
    state.loading = false;
    let Some(page) = answer.found::<LibrarySongPage>() else {
        if !append {
            state.songs.clear();
        }
        let t = use_t("c-game");
        state.say(cx, t.s("library-load-failed", "Could not load the song library."));
        return;
    };
    if append {
        state.songs.extend(page.songs);
    } else {
        state.songs = page.songs;
    }
    state.next_cursor = page.next_cursor;
    if let Some(total) = page.total {
        state.total = total;
    }
    watch(state, cx);
}

/// Opens a song's record.
pub fn pick(state: &mut State, shared: &mut Shared, song: LibrarySong, cx: &mut Cx<Root>) {
    state.preview = None;
    let again = state.selected.as_ref().is_some_and(|had| had.id == song.id);
    let id = song.id.clone();
    state.selected = Some(song);
    if !again {
        details::opened(state, &id, cx);
        shared.ask(Intent::ShowLeaderboard(Some(id.clone())));
    }
    shared.ask(Intent::SongPicked(id));
}

fn preview(state: &mut State, shared: &Shared, id: &str, cx: &mut Cx<Root>) {
    state.preview_turn += 1;
    let turn = state.preview_turn;
    let gain = shared.settings.music_gain();
    let left = match &mut state.preview {
        Some(playing) if playing.id == id => {
            if playing.playing {
                playing.playing = false;
                playing.left = (playing.left - (cx.now - playing.since)).max(0.0);
                cx.media("audio[data-preview]", None);
                return;
            }
            playing.playing = true;
            playing.since = cx.now;
            playing.turn = turn;
            playing.left
        }
        _ => {
            let Some(song) = state.song(id) else { return };
            let start = song.preview_start.unwrap_or(0.0);
            let heard =
                if song.duration > start { (song.duration - start).min(PREVIEW_SECONDS) } else { PREVIEW_SECONDS };
            let left = heard * 1000.0;
            let src = preview_fragment(&song.audio_url, start);
            state.preview = Some(Preview { id: id.to_owned(), src, playing: true, turn, left, since: cx.now });
            left
        }
    };
    cx.media("audio[data-preview]", Some(gain));
    cx.later(left, Root::Library(Msg::PreviewOver(turn)));
}

fn set_filters_view(state: &mut State, table: bool, cx: &mut Cx<Root>) {
    state.filters.view = if table { LibraryView::Table } else { LibraryView::Grid };
    // The grid's list has only the base sorts.
    if !table && !SONG_SORTS.iter().any(|sort| sort.word() == state.filters.sort.word()) {
        state.filters.sort = LibrarySort::Recent;
        state.filters.dir = None;
    }
    filtered(state, cx);
}

fn roll(state: &mut State, cx: &mut Cx<Root>) {
    state.rolling = true;
    let random = state.random;
    let mut query = String::from("random=1");
    if let Some(min) = random.duration_min {
        pair(&mut query, "durationMin", &min.to_string());
    }
    if let Some(max) = random.duration_max {
        pair(&mut query, "durationMax", &max.to_string());
    }
    if random.unplayed_only {
        pair(&mut query, "unplayedOnly", "true");
    }
    if random.liked_only {
        pair(&mut query, "likedOnly", "true");
    }
    cx.get(&[SONGS, "?", &query].concat(), |answer| Root::Library(Msg::Rolled(answer)));
}

fn length(raw: &str) -> Option<u32> {
    let value = raw.parse::<f64>().ok().filter(|value| value.is_finite())?;
    Some(value.clamp(0.0, MAX_SONG_DURATION_SEC) as u32)
}

pub fn update(state: &mut State, shared: &mut Shared, msg: Msg, cx: &mut Cx<Root>) {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    match msg {
        Msg::Typed(text) => {
            state.q_input = text;
            state.q_turn += 1;
            cx.later(250.0, Root::Library(Msg::Debounced(state.q_turn)));
        }
        Msg::Debounced(turn) => {
            let trimmed = state.q_input.trim();
            if turn == state.q_turn && trimmed != state.filters.q {
                state.filters.q = trimmed.to_owned();
                filtered(state, cx);
            }
        }
        Msg::Sort(word) => {
            if let Some(sort) = LibrarySort::from_word(&word) {
                state.filters.sort = sort;
                state.filters.dir = None;
                filtered(state, cx);
            }
        }
        Msg::SortChoice(sort) => {
            state.over = Over::Nothing;
            state.filters.sort = sort;
            state.filters.dir = None;
            state.filters.view = LibraryView::Grid;
            filtered(state, cx);
        }
        Msg::View(table) => {
            state.over = Over::Nothing;
            set_filters_view(state, table, cx);
        }
        Msg::TableSort(column) => {
            if state.filters.sort == column {
                let asc = state.filters.dir == Some(SortDirection::Asc);
                state.filters.dir = Some(if asc { SortDirection::Desc } else { SortDirection::Asc });
            } else {
                state.filters.sort = column;
                let col = LIBRARY_TABLE_COLUMNS.iter().find(|col| col.key == column);
                state.filters.dir = Some(col.map_or(SortDirection::Asc, |col| col.default_dir));
            }
            filtered(state, cx);
        }
        Msg::Artist(key) => {
            state.over = Over::Nothing;
            state.filters.artist = key;
            filtered(state, cx);
        }
        Msg::More => {
            if !state.loading && state.next_cursor.is_some() {
                load(state, cx, true);
            }
        }
        Msg::Loaded(turn, append, answer) => loaded(state, turn, append, answer, cx),
        Msg::Poll(turn) => {
            if turn == state.poll_turn && state.poll_attempts < 10 {
                state.poll_attempts += 1;
                load(state, cx, false);
                let wait = (0..state.poll_attempts).fold(5000.0, |wait, _| wait * 1.5);
                cx.later(f64::min(30_000.0, wait), Root::Library(Msg::Poll(turn)));
            }
        }
        Msg::Facet(answer) => {
            state.facet_loading = false;
            if let Some(found) = answer.found::<Artists>() {
                state.facet = found.artists;
            }
        }
        Msg::Pick(id) => {
            if let Some(song) = state.song(&id).cloned() {
                pick(state, shared, song, cx);
            }
        }
        Msg::Open(id) => {
            if let Some(song) = state.song(&id).cloned() {
                if state.adding {
                    state.preview = None;
                    state.adding = false;
                    shared.ask(Intent::SongChosen(id));
                } else {
                    pick(state, shared, song, cx);
                }
            }
        }
        Msg::Preview(id) => preview(state, shared, &id, cx),
        Msg::PreviewOver(turn) => {
            if state.preview.as_ref().is_some_and(|preview| preview.turn == turn && preview.playing) {
                state.preview = None;
            }
        }
        Msg::StopPreview => state.preview = None,
        Msg::Like(id) => {
            if shared.user.is_none() || state.liking.is_some() {
                return;
            }
            state.liking = Some(id.clone());
            // The panel's heart turns at once; the answer has the count.
            state.patch(&id, |song| {
                song.song.like_count += if song.is_liked { -1.0 } else { 1.0 };
                song.song.is_liked = !song.is_liked;
            });
            let path = [SONGS, "/", &id, "/like"].concat();
            cx.send("POST", &path, None::<&()>, move |answer| Root::Library(Msg::Liked(id, answer)));
        }
        Msg::Liked(id, answer) => {
            state.liking = None;
            match answer.found::<Liked>() {
                Some(body) => state.patch(&id, |song| {
                    song.song.is_liked = body.liked;
                    song.song.like_count = body.like_count;
                }),
                None => {
                    state.patch(&id, |song| {
                        song.song.like_count += if song.is_liked { -1.0 } else { 1.0 };
                        song.song.is_liked = !song.is_liked;
                    });
                    state.say(cx, t.s("like-failed", "Could not update that like."));
                }
            }
        }
        Msg::Delete => {
            if let Over::Delete(id) = std::mem::take(&mut state.over) {
                let path = [SONGS, "/", &id].concat();
                cx.send("DELETE", &path, None::<&()>, move |answer| Root::Library(Msg::Deleted(id, answer)));
            }
        }
        Msg::Deleted(id, answer) => {
            if answer.ok() {
                state.songs.retain(|song| song.id != id);
                state.total = (state.total - 1.0).max(0.0);
                if state.selected.as_ref().is_some_and(|song| song.id == id) {
                    state.selected = None;
                    shared.ask(Intent::ShowLeaderboard(None));
                }
                state.say(cx, t.s("delete-success", "Track purged from system library"));
            } else {
                state.say(cx, t.s("delete-failed", "Failure: Could not delete track."));
            }
        }
        Msg::RandomMin(raw) => state.random.duration_min = length(&raw),
        Msg::RandomMax(raw) => state.random.duration_max = length(&raw),
        Msg::RandomUnplayed => state.random.unplayed_only = !state.random.unplayed_only,
        Msg::RandomLiked => state.random.liked_only = !state.random.liked_only,
        Msg::Roll => roll(state, cx),
        Msg::Rolled(answer) => {
            state.rolling = false;
            match answer.found::<Random>() {
                Some(Random { song: Some(song) }) => {
                    state.over = Over::Nothing;
                    let song = LibrarySong { song, ..LibrarySong::default() };
                    pick(state, shared, song, cx);
                }
                Some(_) => state.say(cx, ts.s("random-no-match", "No song matches those constraints.")),
                None => state.say(cx, ts.s("random-failed", "Could not pick a random song.")),
            }
        }
        _ => {}
    }
}
