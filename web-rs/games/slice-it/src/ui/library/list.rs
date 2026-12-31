//! The library's markup: the toolbar, the artist facet, the rows and the table (`SongLibrary.tsx`, `SongTable.tsx`).

use kit::{Html, T, html, number, use_t};

use super::parts::{self as p, btn, icon, input_class, on};
use super::{Msg, Over, State};
use crate::engine::artist::artist_path;
use crate::engine::constants::{MAX_SONG_DURATION_SEC, SONG_SORTS};
use crate::engine::library_filters::{
    LIBRARY_TABLE_COLUMNS, LibrarySong, LibrarySort, LibraryView, SortDirection, format_song_duration,
};
use crate::engine::song_status::{RowChartState, row_chart_state};
use crate::ui::Shared;

fn sort_label(sort: LibrarySort, t: T) -> &'static str {
    match sort {
        LibrarySort::Popular => t.s("sort-popular", "Most played"),
        LibrarySort::Liked => t.s("sort-liked", "Most liked"),
        LibrarySort::Title => t.s("sort-title", "Title"),
        LibrarySort::Duration => t.s("sort-duration", "Shortest"),
        LibrarySort::Difficulty => t.s("sort-difficulty", "Hardest"),
        _ => t.s("sort-recent", "Newest"),
    }
}

fn base_sorts() -> impl Iterator<Item = LibrarySort> {
    SONG_SORTS.iter().filter_map(|sort| LibrarySort::from_word(sort.word()))
}

/// The `Select` of the `slice` tier, as the browser's own.
const SELECT: &str = "h-10 sm:h-9 pointer-coarse:h-11 w-full px-3 text-xs font-bold rounded-[var(--slice-radius,12px)] border-0 bg-(--slice-bg) text-(--slice-text) shadow-[inset_3px_3px_6px_var(--slice-shadow-dark),inset_-3px_-3px_6px_var(--slice-shadow-light)] focus-visible:ring-2 focus-visible:ring-(--slice-primary)";

const TOOL: &str = "h-9 w-9 pointer-coarse:h-11 pointer-coarse:w-11 shrink-0 rounded-lg p-0 touch-target max-sm:hidden";

fn tab(table: bool, on_table: bool, body: &'static str, label: &str) -> Html {
    let active = table == on_table;
    let class = [
        "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius,var(--site-control-radius))] font-medium whitespace-nowrap transition-colors duration-site-fast min-h-9 pointer-coarse:min-h-11 px-3.5 py-2 text-xs ",
        if active {
            "text-[color:var(--app-text,var(--site-text))]"
        } else {
            "text-[color:var(--app-text-muted,var(--site-text-muted))] hover:text-[color:var(--app-text,var(--site-text))]"
        },
    ]
    .concat();
    html! {
        button type="button" role="tab" aria-selected=(if active { "true" } else { "false" }) title=(label)
            data-has-icon="" data-tab-active=(if active { "true" } else { "false" }) class=(class)
            data-do=(on(Msg::View(on_table))) {
            @if active {
                span aria-hidden="true" data-tab-capsule="" class="absolute inset-0" {
                    span data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius,var(--site-control-radius))]" {}
                }
            }
            (icon(body, "relative z-1 size-4"))
            span class="relative z-1" { (label) }
        }
    }
}

fn menu_row(checked: Option<bool>, msg: Msg, body: Option<&'static str>, label: &str, hint: Option<u32>) -> Html {
    let role = if checked.is_some() { "menuitemradio" } else { "menuitem" };
    html! {
        button type="button" role=(role) aria-checked=[checked.map(|on| if on { "true" } else { "false" })]
            data-slot="menu-item" data-menu-item="" data-do=(on(msg))
            class="flex w-full min-h-11 items-center gap-2 px-3 py-2 text-start text-sm text-site-text hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle" {
            @if let Some(body) = body { (icon(body, "h-4 w-4 shrink-0")) }
            span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right" { (label) }
            @if let Some(hint) = hint { span class="shrink-0 text-xs tabular-nums text-site-text-muted" { (hint) } }
            @if checked == Some(true) { (icon(p::CHECK, "h-4 w-4 shrink-0 text-site-accent")) }
        }
    }
}

fn options_menu(state: &State, shared: &Shared) -> Html {
    let (t, ts) = (use_t("c-game"), use_t("r-slice-it"));
    let filters = &state.filters;
    let grid = filters.view == LibraryView::Grid;
    let label = t.s("library-options", "Library options");
    html! {
        div class="fixed inset-0 z-40" data-do=(on(Msg::Close)) {}
        div role="menu" aria-label=(label) data-slot="anchored-menu"
            class="anchored-menu surface-overlay py-1.5 slice-tokens slice-menu-panel w-64 absolute end-3 top-full z-50 max-h-[70dvh] overflow-y-auto" {
            div class="px-3 pb-1 pt-2 text-xs font-semibold text-site-text-muted" { (t.s("sort-by", "Sort by")) }
            @for sort in base_sorts() {
                (menu_row(Some(grid && filters.sort == sort), Msg::SortChoice(sort), None, sort_label(sort, t), None))
            }
            div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border" {}
            div class="px-3 pb-1 pt-2 text-xs font-semibold text-site-text-muted" { (ts.s("view-toggle", "Library view")) }
            (menu_row(Some(grid), Msg::View(false), Some(p::LAYOUT_GRID), ts.s("view-grid", "Grid"), None))
            (menu_row(Some(!grid), Msg::View(true), Some(p::TABLE), ts.s("view-table", "Table"), None))
            div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border" {}
            (menu_row(None, Msg::Random, Some(p::SHUFFLE), ts.s("random-title", "Surprise Me"), None))
            @if shared.user.is_some() {
                (menu_row(None, Msg::OpenPacks, Some(p::LAYERS), ts.s("packs-title", "Packs"), None))
                (menu_row(None, Msg::OpenUpload, Some(p::UPLOAD), t.s("upload-track-title", "UPLOAD TRACK"), None))
            }
            @if !state.facet.is_empty() {
                div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border" {}
                div class="px-3 pb-1 pt-2 text-xs font-semibold text-site-text-muted" { (ts.s("filtered-by-artist", "Artist")) }
                @for artist in state.facet.iter().take(12) {
                    @let on_it = filters.artist.as_deref() == Some(artist.key.as_str());
                    (menu_row(Some(on_it), Msg::Artist((!on_it).then(|| artist.key.clone())), None, &artist.display, Some(artist.song_count)))
                }
            }
        }
    }
}

fn toolbar(state: &State, shared: &Shared, sticky: bool) -> Html {
    let (t, ts) = (use_t("c-game"), use_t("r-slice-it"));
    let filters = &state.filters;
    let class = [
        "relative flex flex-wrap gap-2 items-center shrink-0 p-3 max-sm:py-2 border-b border-slice-shadow-dark/50 bg-slice-bg",
        if sticky { " sm:sticky sm:top-0 sm:z-20" } else { "" },
    ]
    .concat();
    let search = input_class(
        "pl-9 ps-9 bg-slice-card-bg border border-slice-shadow-dark/50 rounded-lg h-10 sm:h-9 pointer-coarse:h-11 text-sm text-slice-text",
    );
    let random = ts.s("random-button", "Pick a random song");
    let changed = filters.artist.is_some() || filters.sort != LibrarySort::Recent || filters.view != LibraryView::Grid;
    html! {
        div class=(class) data-key="toolbar" {
            div class="relative flex-1 min-w-[10rem] max-sm:min-w-0" {
                (icon(p::SEARCH, "absolute start-3 top-1/2 -translate-y-1/2 text-slice-text-light w-4 h-4"))
                input data-slot="input" class=(search) value=(state.q_input)
                    placeholder=(t.with("search-tracks", "Search {{count}} tracks…", &[("count", &number(state.total))]))
                    aria-label=(t.s("search-placeholder", "Search songs, artists..."))
                    data-input=(on(Msg::Typed(p::VALUE.into())));
            }
            button type="button" class="slice-opt sm:hidden" aria-haspopup="menu"
                aria-expanded=(if matches!(state.over, Over::Menu) { "true" } else { "false" })
                aria-label=(t.s("library-options", "Library options")) data-do=(on(Msg::Options)) {
                (icon(p::SLIDERS, "size-5"))
                @if changed { span class="slice-opt__dot" aria-hidden="true" {} }
            }
            @if matches!(state.over, Over::Menu) { (options_menu(state, shared)) }
            @if filters.view == LibraryView::Grid {
                span class="relative block shrink-0 w-32 max-sm:hidden" data-slot="select-control" {
                    select data-slot="select" class=(SELECT) aria-label=(t.s("sort-by", "Sort by"))
                        data-change=(on(Msg::Sort(p::VALUE.into()))) data-key=(filters.sort.word()) {
                        @for sort in base_sorts() {
                            option value=(sort.word()) selected[sort == filters.sort] { (sort_label(sort, t)) }
                        }
                    }
                }
            }
            div class="neumorphic-inset shrink-0 w-[11.75rem] p-1 max-sm:hidden" {
                div role="tablist" data-slot="liquid-tabs" data-tab-size="sm" data-tab-fit="equal"
                    data-tab-appearance="thumb" data-fade-start="false" data-fade-end="false"
                    class="relative w-full min-w-0 flex gap-1" aria-label=(ts.s("view-toggle", "Library view")) {
                    (tab(filters.view == LibraryView::Table, false, p::LAYOUT_GRID, ts.s("view-grid", "Grid")))
                    (tab(filters.view == LibraryView::Table, true, p::TABLE, ts.s("view-table", "Table")))
                }
            }
            button type="button" data-slot="button" data-variant="default" data-size="default"
                class=(btn(&["border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle ", TOOL].concat()))
                aria-label=(random) title=(random) data-do=(on(Msg::Random)) {
                (icon(p::SHUFFLE, "w-4 h-4"))
            }
            @if shared.user.is_some() {
                button type="button" data-slot="button" data-variant="ghost" data-size="default"
                    class=(btn(&["border-transparent text-slice-text-muted hover:text-slice-text hover:bg-slice-shadow-dark/30 ", TOOL].concat()))
                    aria-label=(ts.s("packs-title", "Packs")) data-do=(on(Msg::OpenPacks)) {
                    (icon(p::LAYERS, "w-4 h-4"))
                }
                button type="button" data-slot="button" data-variant="default" data-size="default"
                    class=(btn(&["border-site-border bg-blue-500 text-white hover:bg-blue-600 ", TOOL].concat()))
                    aria-label=(t.s("upload-track-title", "UPLOAD TRACK")) data-do=(on(Msg::OpenUpload)) {
                    (icon(p::UPLOAD, "w-4 h-4"))
                }
            }
        }
    }
}

fn facet(state: &State) -> Html {
    let ts = use_t("r-slice-it");
    let filtered = state.filters.artist.as_deref();
    if !state.filters.q.is_empty() || (filtered.is_none() && state.facet.is_empty() && !state.facet_loading) {
        return html! {};
    }
    // A phone's chips are in its menu: the band is there only to say what is filtered.
    let class = [
        "shrink-0 border-b border-slice-shadow-dark/50 px-3 py-2",
        if filtered.is_none() { " max-sm:hidden" } else { "" },
    ]
    .concat();
    html! {
        div class=(class) data-key="facet" {
            @if let Some(key) = filtered {
                div class="flex items-center gap-2 flex-wrap" {
                    span class="text-[11px] font-bold uppercase tracking-wide text-slice-text-light" { (ts.s("filtered-by-artist", "Artist")) }
                    span class="text-xs font-black text-slice-text truncate max-w-48" {
                        (state.facet.iter().find(|artist| artist.key == key).map_or(key, |artist| artist.display.as_str()))
                    }
                    a href=(artist_path(key)) class="text-[11px] font-bold text-blue-500 hover:underline" { (ts.s("open-artist-page", "Artist page")) }
                    button type="button" data-slot="button" data-variant="ghost" data-size="sm"
                        class=(btn("rounded-site border-transparent hover:bg-site-bg-subtle gap-1.5 pointer-coarse:h-11 h-6 px-2 text-[11px] font-bold text-slice-text-muted hover:text-slice-text"))
                        data-do=(on(Msg::Artist(None))) { (ts.s("clear-artist-filter", "Clear")) }
                }
            } @else if state.facet.is_empty() {
                div class="flex gap-1.5 overflow-x-auto -m-1.5 p-1.5" aria-hidden="true" {
                    @for width in [64, 88, 72, 96] {
                        div class="slice-skeleton h-[26px] shrink-0 rounded-full" style={ "width:" (width) "px" } {}
                    }
                }
            } @else {
                div class="flex gap-1.5 overflow-x-auto scroll-fade-x -m-1.5 p-1.5" {
                    @for artist in &state.facet {
                        button type="button" data-do=(on(Msg::Artist(Some(artist.key.clone()))))
                            class="neumorphic-chip shrink-0 px-3 py-1 text-[11px] font-bold text-slice-text-muted hover:text-slice-text touch-target" {
                            span class="truncate max-w-32 inline-block align-middle" { (artist.display) }
                            span class="ms-1.5 text-slice-text-light tabular-nums" { (artist.song_count) }
                        }
                    }
                }
            }
        }
    }
}

/// V8: one bar for each bucket of where the chart is busy.
fn density(strip: Option<&[f64]>) -> Html {
    html! {
        span class="slice-trow__dens" aria-hidden="true" {
            @for value in strip.unwrap_or_default() {
                span style={ "height:" (kit::js::short((value / 255.0 * 100.0).max(14.0))) "%" } {}
            }
        }
    }
}

fn row(state: &State, shared: &Shared, song: &LibrarySong, index: usize, now: f64) -> Html {
    let t = use_t("c-game");
    let ts = use_t("r-slice-it");
    let previewing = state.preview.as_ref().is_some_and(|preview| preview.playing && preview.id == song.id);
    let chart = row_chart_state(song.analysis_state.as_deref(), &song.created_at, now);
    let selected = state.selected.as_ref().is_some_and(|had| had.id == song.id);
    let odd = index % 2 == 1;
    let label = if state.adding { ts.s("library-add", "ADD") } else { ts.s("library-open", "OPEN") };
    html! {
        li data-key=(song.id) {
            div class={ "slice-trow group " (if selected { "is-sel" } else { "" }) } data-do=(on(Msg::Pick(song.id.clone()))) {
                span class="slice-trow__no" { "A" (index + 1) }
                button type="button" class={ "slice-trow__cover " (if song.cover_url.is_some() { "slice-duotone" } else { "" }) }
                    data-ink=[odd.then_some("pink")] data-do=(on(Msg::Preview(song.id.clone())))
                    aria-label=(t.s("preview", "Preview")) aria-pressed=(if previewing { "true" } else { "false" }) {
                    @if let Some(cover) = &song.cover_url {
                        img src=(cover) alt="" loading="lazy";
                    } @else {
                        span class={ "slice-trow__ph " (if odd { "slice-dots-pink" } else { "slice-dots-cyan" }) } {}
                    }
                    span class="slice-trow__cover-ic" data-on=[previewing.then_some("true")] {
                        (icon(if previewing { p::PAUSE } else { p::PLAY }, "size-4"))
                    }
                }
                div class="min-w-0" {
                    button type="button" class="slice-trow__title block w-full text-start" aria-pressed=(if selected { "true" } else { "false" })
                        data-do=(on(Msg::Pick(song.id.clone()))) { (song.title) }
                    div class="slice-trow__artist" {
                        span class="slice-trow__artist-name" {
                            @if let Some(key) = &song.artist_key {
                                a href=(artist_path(key)) class="hover:underline" { (song.artist) }
                            } @else {
                                (song.artist)
                            }
                        }
                        @if song.is_owner { span class="slice-trow__tag slice-trow__tag--own" { (t.s("your-track", "YOUR TRACK")) } }
                        @if chart == Some(RowChartState::Charting) {
                            span class="slice-trow__tag slice-trow__tag--live slice-trow__tag--inline" { (t.s("charting", "Charting…")) }
                        }
                        @if chart == Some(RowChartState::Failed) {
                            span class="slice-trow__tag slice-trow__tag--inline" { (t.s("chart-on-play", "Chart on play")) }
                        }
                    }
                }
                span class="slice-trow__dens-col" {
                    @match chart {
                        Some(RowChartState::Charting) => span class="slice-trow__state slice-trow__state--live" { (t.s("charting", "Charting…")) },
                        Some(RowChartState::Failed) => span class="slice-trow__state" { (t.s("chart-on-play", "Chart on play")) },
                        None => (density(song.density_strip.as_deref())),
                    }
                }
                span class="slice-trow__num slice-trow__num-col" {
                    @if song.bpm > 0.0 { (kit::js::round(song.bpm)) } @else { "—" }
                }
                span class="slice-trow__num slice-trow__num-col" { (format_song_duration(song.duration)) }
                div class="slice-trow__acts" {
                    @if song.is_owner {
                        button type="button" data-slot="button" data-variant="ghost" data-size="icon"
                            class=(btn("rounded-site border-transparent hover:bg-site-bg-subtle pointer-coarse:size-11 h-8 w-8 touch-target text-red-400 sm:opacity-0 sm:group-hover:opacity-100 sm:focus-visible:opacity-100"))
                            data-do=(on(Msg::AskDelete(song.id.clone()))) aria-label=(t.s("delete-song", "Delete Song")) {
                            (icon(p::X, "w-4 h-4"))
                        }
                    }
                    @if shared.user.is_some() {
                        button type="button" data-slot="button" data-variant="ghost" data-size="icon"
                            class=(btn(if song.is_liked {
                                "rounded-site border-transparent hover:bg-site-bg-subtle pointer-coarse:size-11 h-8 w-8 shrink-0 touch-target text-red-500"
                            } else {
                                "rounded-site border-transparent hover:bg-site-bg-subtle pointer-coarse:size-11 h-8 w-8 shrink-0 touch-target text-slice-text-light"
                            }))
                            data-do=(on(Msg::Like(song.id.clone()))) disabled[state.liking.as_deref() == Some(song.id.as_str())]
                            aria-label=(if song.is_liked { t.s("unlike", "Unlike") } else { t.s("like", "Like") }) {
                            (icon(p::HEART, if song.is_liked { "w-4 h-4 fill-current" } else { "w-4 h-4" }))
                        }
                    }
                    button type="button" class="slice-go touch-target" aria-label=(label) data-do=(on(Msg::Open(song.id.clone()))) {
                        (icon(if state.adding { p::PLUS } else { p::CHEVRON_RIGHT }, "size-4 sm:hidden"))
                        span class="hidden sm:inline" { (label) }
                    }
                }
            }
        }
    }
}

fn nothing_found(state: &State) -> Html {
    let t = use_t("c-game");
    html! {
        p class="text-center text-slice-text-light py-12 text-sm font-bold" {
            @if state.filters.q.is_empty() {
                (t.s("library-empty", "No tracks yet — upload the first one."))
            } @else {
                (t.with("no-search-results", "Nothing matches \"{{query}}\".", &[("query", &state.filters.q)]))
            }
        }
    }
}

fn grid(state: &State, shared: &Shared, now: f64) -> Html {
    let t = use_t("c-game");
    let empty = state.songs.is_empty();
    html! {
        div class="flex-1 overflow-y-auto px-2.5 pb-2" data-key="grid" {
            @if empty && !state.loading { (nothing_found(state)) }
            @if empty && state.loading {
                ul aria-hidden="true" data-testid="library-skeleton" {
                    @for _ in 0..6 {
                        li class="slice-trow slice-trow--skeleton" {
                            span class="slice-skeleton h-3 w-6" {}
                            span class="slice-skeleton size-11" {}
                            span class="min-w-0 space-y-1.5" {
                                span class="slice-skeleton block h-3.5 w-1/2 max-w-56" {}
                                span class="slice-skeleton block h-2.5 w-1/3 max-w-40" {}
                            }
                        }
                    }
                }
            }
            @if !empty {
                div class="slice-trow slice-trow--head" aria-hidden="true" {
                    span { "#" }
                    span {}
                    span { (t.s("col-title", "Title / artist")) }
                    span class="slice-trow__dens-col" { (t.s("col-density", "Density")) }
                    span class="slice-trow__num-col" { (t.s("col-bpm", "BPM")) }
                    span class="slice-trow__num-col" { (t.s("col-time", "Time")) }
                    span {}
                }
            }
            ul {
                @for (index, song) in state.songs.iter().enumerate() { (row(state, shared, song, index, now)) }
            }
            @if state.next_cursor.is_some() {
                div class="p-4 flex justify-center" {
                    button type="button" data-slot="button" data-variant="default" data-size="default"
                        class=(btn("border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 rounded-xl"))
                        data-do=(on(Msg::More)) disabled[state.loading] {
                        @if state.loading {
                            (p::spinner("w-4 h-4"))
                        } @else {
                            (t.count("load-more", "Load more ({{count}} total)", "Load more ({{count}} total)", state.total as i64))
                        }
                    }
                }
            }
        }
    }
}

const CELL: &str = "px-3 py-2 text-end tabular-nums text-slice-text-muted whitespace-nowrap";

fn table(state: &State, shared: &Shared) -> Html {
    let ts = use_t("r-slice-it");
    let filters = &state.filters;
    let authed = shared.user.is_some();
    let dir = filters.dir.unwrap_or(SortDirection::Desc);
    html! {
        // All the rows stand in the page: there is no window over them, and a button asks for more.
        div class="overflow-y-auto overflow-x-auto flex-1 min-h-0" data-key="table" {
            table class="w-full text-sm border-collapse" {
                thead class="neumorphic-chrome sticky top-0 z-10" {
                    tr {
                        @for col in &LIBRARY_TABLE_COLUMNS {
                            @let disabled = col.requires_auth && !authed;
                            @let active = filters.sort == col.key;
                            @let arrow = if !active { p::ARROW_UP_DOWN } else if dir == SortDirection::Asc { p::ARROW_UP } else { p::ARROW_DOWN };
                            @let sorted = if !active { "none" } else if dir == SortDirection::Asc { "ascending" } else { "descending" };
                            @let class = [
                                "flex w-full items-center gap-1 px-3 py-2.5 text-xs uppercase tracking-wide transition-colors touch-target",
                                if col.numeric { " justify-end" } else { "" },
                                if disabled { " cursor-not-allowed opacity-40" } else { " hover:text-slice-text active:text-blue-500" },
                                if active { " text-slice-text" } else { "" },
                            ].concat();
                            th scope="col" aria-sort=(sorted)
                                class={ "p-0 font-bold text-slice-text-muted whitespace-nowrap " (if col.numeric { "text-end" } else { "text-start" }) } {
                                button type="button" data-do=(on(Msg::TableSort(col.key))) disabled[disabled]
                                    title=[disabled.then(|| ts.s("table-sort-signin-required", "Sign in to sort by this column"))] class=(class) {
                                    @if col.numeric { (icon(arrow, "w-3 h-3 shrink-0")) }
                                    span class="truncate" { (ts.of(col.label_key, col.default_label)) }
                                    @if !col.numeric { (icon(arrow, "w-3 h-3 shrink-0")) }
                                }
                            }
                        }
                        th scope="col" class="p-0" { span class="sr-only" { (ts.s("table-col-actions", "Actions")) } }
                    }
                }
                tbody {
                    @for song in &state.songs {
                        @let selected = state.selected.as_ref().is_some_and(|had| had.id == song.id);
                        tr data-key=(song.id) aria-current=(if selected { "true" } else { "false" }) data-do=(on(Msg::Pick(song.id.clone())))
                            style="height:52px"
                            class={ "cursor-pointer border-b border-slice-shadow-dark/30 transition-colors hover:bg-slice-shadow-dark/20 " (if selected { "bg-blue-500/10" } else { "" }) } {
                            td class="px-3 py-2 min-w-0 max-w-0 w-[32%]" {
                                button type="button" class="block w-full truncate text-start font-bold text-slice-text" data-do=(on(Msg::Pick(song.id.clone()))) { (song.title) }
                            }
                            td class="px-3 py-2 min-w-0 max-w-0 w-[22%]" { span class="block truncate text-slice-text-muted" { (song.artist) } }
                            td class=(CELL) { @if song.bpm > 0.0 { (kit::js::round(song.bpm)) } @else { "—" } }
                            td class=(CELL) { (format_song_duration(song.duration)) }
                            td class=(CELL) { @if let Some(best) = song.best_score { (number(best)) } @else { "—" } }
                            td class=(CELL) { (number(song.plays)) }
                            td class="px-2 py-2 text-end whitespace-nowrap" {
                                button type="button" data-slot="button" data-variant="default" data-size="icon"
                                    class=(btn("border-site-border pointer-coarse:size-11 h-8 w-8 rounded-lg bg-blue-500 text-white hover:bg-blue-600 touch-target"))
                                    data-do=(on(Msg::Open(song.id.clone())))
                                    aria-label=(if state.adding {
                                        ts.with("add-song", "Add {{title}}", &[("title", &song.title)])
                                    } else {
                                        ts.with("open-song", "Open {{title}}", &[("title", &song.title)])
                                    }) {
                                    (icon(if state.adding { p::PLUS } else { p::CHEVRON_RIGHT }, "w-3.5 h-3.5"))
                                }
                            }
                        }
                    }
                }
            }
            @if state.loading {
                div class="flex items-center justify-center py-4" { (p::spinner("w-4 h-4 text-slice-text-light")) }
            } @else if state.next_cursor.is_some() {
                div class="p-4 flex justify-center" {
                    button type="button" data-slot="button" data-variant="default" data-size="default"
                        class=(btn("border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 rounded-xl"))
                        data-do=(on(Msg::More)) {
                        (use_t("c-game").count("load-more", "Load more ({{count}} total)", "Load more ({{count}} total)", state.total as i64))
                    }
                }
            }
        }
    }
}

pub fn view(state: &State, shared: &Shared) -> Html {
    let grid_view = state.filters.view == LibraryView::Grid;
    let class = [
        "slice-lib w-full h-full bg-slice-bg flex flex-col ",
        if grid_view { "overflow-y-auto overscroll-contain" } else { "overflow-hidden" },
    ]
    .concat();
    html! {
        div class=(class) {
            (toolbar(state, shared, grid_view))
            (facet(state))
            @if grid_view {
                (grid(state, shared, state.clock))
            } @else if state.songs.is_empty() && !state.loading {
                (nothing_found(state))
            } @else {
                (table(state, shared))
            }
        }
    }
}

pub fn random_dialog(state: &State, shared: &Shared) -> Html {
    let ts = use_t("r-slice-it");
    let authed = shared.user.is_some();
    let field = input_class("h-10 rounded-site bg-slice-card-bg text-slice-text border border-slice-shadow-dark/30");
    let length = |label: &str, value: Option<u32>, msg: Msg| {
        html! {
            label class="block space-y-1" {
                span class="text-xs font-bold text-slice-text-light uppercase" { (label) }
                input data-slot="input" type="number" min="0" max=(MAX_SONG_DURATION_SEC as u32) class=(field)
                    value=(value.map(|value| value.to_string()).unwrap_or_default()) data-change=(on(msg));
            }
        }
    };
    let toggle = |label: &str, checked: bool, msg: Msg| {
        html! {
            label class="flex items-center justify-between gap-3" {
                span class="text-sm font-bold text-slice-text" { (label) }
                (p::switch(checked, msg, None, Some(label), !authed))
            }
        }
    };
    let random = &state.random;
    let body = html! {
        div class="space-y-4" {
            div class="grid grid-cols-2 gap-3" {
                (length(ts.s("random-duration-min", "Min length (sec)"), random.duration_min, Msg::RandomMin(p::VALUE.into())))
                (length(ts.s("random-duration-max", "Max length (sec)"), random.duration_max, Msg::RandomMax(p::VALUE.into())))
            }
            (toggle(ts.s("random-unplayed-only", "Only songs I have not played"), random.unplayed_only, Msg::RandomUnplayed))
            (toggle(ts.s("random-liked-only", "Only songs I have liked"), random.liked_only, Msg::RandomLiked))
            @if !authed {
                p class="text-xs text-slice-text-light" { (ts.s("random-signin-hint", "Sign in to constrain by unplayed or liked tracks.")) }
            }
            button type="button" data-slot="button" data-variant="default" data-size="default"
                class=(btn("border-site-border pointer-coarse:h-11 px-4 w-full bg-blue-500 hover:bg-blue-600 text-white font-bold h-12 rounded-xl"))
                data-do=(on(Msg::Roll)) disabled[state.rolling] aria-busy=[state.rolling.then_some("true")] {
                @if state.rolling { (p::spinner("")) }
                (ts.s("random-submit", "Surprise Me"))
            }
        }
    };
    let close = use_t("c-ui").s("close", "Close");
    p::dialog("random", "max-w-sm", ts.s("random-title", "Surprise Me"), Msg::Close, close, body)
}

pub fn delete_dialog() -> Html {
    let t = use_t("c-game");
    html! {
        div data-key="delete" {
            div class="slice-tokens fixed inset-0 z-100 bg-black/65" data-do=(on(Msg::Close)) {}
            div role="dialog" aria-modal="true" aria-labelledby="slice-wipe-title" aria-describedby="slice-wipe-text"
                class="slice-tokens fixed left-[50%] top-[50%] z-101 w-[90%] max-w-md translate-x-[-50%] translate-y-[-50%] p-7 outline-none bg-slice-card-bg text-slice-text font-(family-name:--slice-body) rounded-[10px] border border-slice-primary/60 shadow-[0_0_0_1px_rgba(24,182,255,0.12),0_24px_60px_rgba(0,0,0,0.65)]" {
                div class="flex flex-col items-center text-center space-y-5" {
                    div class="w-14 h-14 rounded-[10px] bg-slice-input-bg border border-slice-danger/60 flex items-center justify-center text-slice-danger" {
                        (icon(p::ALERT, "w-7 h-7"))
                    }
                    div class="space-y-2" {
                        h2 id="slice-wipe-title" class="slice-display text-xl text-slice-text-darker uppercase" { (t.s("wipe-track-title", "Wipe Track Data?")) }
                        p id="slice-wipe-text" class="text-slice-text-muted font-medium leading-relaxed" {
                            (t.s("wipe-track-description", "This will permanently delete the song, analysis data, and leaderboard entries. This action is irreversible."))
                        }
                    }
                    div class="flex gap-3 w-full pt-2" {
                        button type="button" data-slot="button" data-variant="ghost" data-size="default"
                            class=(btn("flex-1 h-11 px-4 rounded-[10px] border-slice-border text-slice-text-muted font-bold hover:text-slice-text hover:bg-slice-surface-hover"))
                            data-do=(on(Msg::Close)) { (t.s("cancel", "CANCEL")) }
                        button type="button" data-slot="button" data-variant="default" data-size="default"
                            class=(btn("flex-1 h-11 px-4 rounded-[10px] border-site-border font-bold tracking-wider text-[#050921] bg-slice-danger hover:brightness-110"))
                            data-do=(on(Msg::Delete)) { (t.s("purge", "PURGE")) }
                    }
                }
                button type="button" class="absolute top-4 end-4 p-2 rounded-[8px] text-slice-text-muted hover:text-slice-text hover:bg-slice-surface-hover"
                    data-do=(on(Msg::Close)) aria-label=(t.s("close-neumorphic-modal", "Close")) {
                    (icon(p::X, "w-4 h-4"))
                }
            }
        }
    }
}
