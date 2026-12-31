//! What /history draws, as html: the server writes it once and `browser/history.rs` again after each change
//! (`components/history/HistoryList.tsx`).

use serde::Deserialize;

use crate::calc::html::esc;
use crate::dates::{Day, Moment, ago};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button;

/// The filters, in the order shown: `all` and then `HISTORY_ENTITY_TYPES`.
pub const KINDS: [&str; 6] = ["all", "tube_video", "song", "game", "library_doc", "news"];

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    entity_type: String,
    position: Option<f64>,
    duration: Option<f64>,
    updated_at: String,
    title: String,
    subtitle: Option<String>,
    href: Option<String>,
    thumbnail: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub items: Vec<Entry>,
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub paused: bool,
}

/// How far through it they are, in hundredths (`progressRatio`).
fn percent(position: Option<f64>, duration: Option<f64>) -> Option<u32> {
    let (at, of) = (position.filter(|&at| at != 0.0)?, duration.filter(|&of| of > 0.0)?);
    Some(((at / of).clamp(0.0, 1.0) * 100.0).round() as u32)
}

/// Worth picking up again: well in, and not finished (`shouldResume`).
fn resumable(position: Option<f64>, duration: Option<f64>) -> bool {
    position.is_some_and(|at| at >= 30.0 && duration.is_none_or(|of| of <= 0.0 || at / of < 0.95))
}

pub fn switch_class(on: bool) -> String {
    // One background only, as `cn` leaves React's: with both, the sheet's order picks the unlit one.
    let fill = if on { "bg-site-accent in-[.site-shell]:bg-site-text " } else { "bg-site-border " };
    [
        "relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] ",
        fill,
        "cursor-pointer",
    ]
    .concat()
}

pub fn thumb_class(on: bool) -> &'static str {
    if on {
        "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none translate-x-6 rtl:-translate-x-6"
    } else {
        "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none translate-x-0"
    }
}

pub fn tab_class(on: bool) -> String {
    let (ink, shown) = if on {
        ("text-site-text", "after:opacity-100")
    } else {
        ("text-site-text-muted hover:text-site-text", "after:opacity-0")
    };
    [
        "min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium transition-colors duration-(--m8) ease-(--m4-curve) pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-40 in-[.site-shell]:min-w-11 in-[.site-shell]:justify-center in-[.site-shell]:px-4 ",
        ink,
        " relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] ",
        shown,
    ]
    .concat()
}

fn controls(paused: bool) -> String {
    let t = use_t("c-history");
    let labels = [
        t.s("all", "All"),
        t.s("kind-tube_video", "Videos"),
        t.s("kind-song", "Songs"),
        t.s("kind-game", "Games"),
        t.s("kind-library_doc", "Reading"),
        t.s("kind-news", "News"),
    ];
    let mut tabs = String::new();
    for (index, (id, label)) in KINDS.iter().zip(labels).enumerate() {
        let on = index == 0;
        tabs.extend([
            r#"<button id="liquid-tab-_R_h_-"#,
            id,
            r#"" type="button" role="tab" aria-selected=""#,
            if on { "true" } else { "false" },
            r#"" tabindex=""#,
            if on { "0" } else { "-1" },
            r#"" data-tab-active=""#,
            if on { "true" } else { "false" },
            r#"" class=""#,
            &tab_class(on),
            r#""><span class="liquid-tabs__label relative z-1">"#,
            &esc(label),
            "</span></button>",
        ]);
    }
    let checked = if paused { "true" } else { "false" };
    [
        r#"<div class="mb-4 flex flex-wrap items-center justify-between gap-3"><label class="flex items-center gap-2 text-sm text-site-text-muted"><span class="inline-flex shrink-0"><button type="button" role="switch" aria-checked=""#,
        checked,
        r#"" data-slot="switch" class=""#,
        &switch_class(paused),
        r#""><span aria-hidden="true" class=""#,
        thumb_class(paused),
        r#""></span></button></span>"#,
        &esc(t.s("pause", "Pause history")),
        r#"</label></div><div role="tablist" aria-label=""#,
        &esc(t.s("filter-history", "Filter history")),
        r#"" data-slot="liquid-tabs" data-tab-size="default" data-tab-fit="content" data-tab-appearance="rule" data-fade-start="false" data-fade-end="false" class="relative w-full min-w-0 mb-4" style="--tab-i:0;--tab-n:6"><span aria-hidden="true" data-tab-indicator=""><span data-tab-indicator-slice="start"></span><span data-tab-indicator-slice="mid"></span><span data-tab-indicator-slice="end"></span></span>"#,
        &tabs,
        "</div>",
    ]
    .concat()
}

/// The pill that empties the list, offered only when there is something in it.
pub fn clear_button() -> String {
    [
        r#"<button data-slot="button" data-variant="danger" data-size="sm" class=""#,
        button::DANGER_SM,
        r#"">"#,
        &markup(Icon::Trash2, ""),
        &esc(use_t("c-history").s("clear-all", "Clear all")),
        "</button>",
    ]
    .concat()
}

fn row(item: &Entry, now: Option<Moment>, arrive: bool) -> String {
    let lead = match item.thumbnail.as_deref().filter(|url| !url.is_empty()) {
        Some(url) => [
            r#"<img src=""#,
            &esc(url),
            r#"" alt="" class="h-12 w-16 shrink-0 rounded-site-sm object-cover" loading="lazy">"#,
        ]
        .concat(),
        None => [
            r#"<span class="flex h-12 w-16 shrink-0 items-center justify-center rounded-site-sm bg-site-surface text-xs text-site-text-muted">"#,
            &esc(&item.entity_type.chars().take(4).collect::<String>()),
            "</span>",
        ]
        .concat(),
    };
    let play = if resumable(item.position, item.duration) {
        markup(Icon::Play, "size-3 shrink-0 text-site-accent")
    } else {
        String::new()
    };
    let subtitle =
        item.subtitle.as_deref().filter(|s| !s.is_empty()).map(|text| {
            [r#"<span class="block truncate text-xs text-site-text-muted">"#, &esc(text), "</span>"].concat()
        });
    let bar = percent(item.position, item.duration).map(|done| {
        [
            r#"<span class="mt-1 block h-1 w-full overflow-hidden rounded-full bg-site-surface-active"><span class="block h-full rounded-full bg-site-accent" style="width:"#,
            &done.to_string(),
            r#"%"></span></span>"#,
        ]
        .concat()
    });
    let at = Moment::read(&item.updated_at);
    let when = at.map_or_else(String::new, |at| match now {
        Some(now) => ago(at, now),
        None => at.day(Day::Short),
    });
    let inner = [
        &lead,
        r#"<span class="min-w-0 flex-1"><span class="flex items-center gap-2">"#,
        &play,
        r#"<span class="truncate text-sm font-medium text-site-text">"#,
        &esc(&item.title),
        "</span></span>",
        subtitle.as_deref().unwrap_or_default(),
        bar.as_deref().unwrap_or_default(),
        r#"</span><span class="shrink-0 text-xs text-site-text-muted"><time datetime=""#,
        &esc(&item.updated_at),
        r#"" data-ago="">"#,
        &when,
        "</time></span>",
    ]
    .concat();
    let linked = item.href.as_deref().filter(|href| !href.is_empty());
    let (open, close) = match linked {
        Some(href) => {
            ([r#"<a href=""#, &esc(href), r#"" class="flex min-w-0 flex-1 items-center gap-3">"#].concat(), "</a>")
        }
        None => (r#"<span class="flex min-w-0 flex-1 items-center gap-3">"#.to_owned(), "</span>"),
    };
    [
        if arrive { r#"<li class="arrive">"# } else { "<li>" },
        r#"<div class="flex items-center gap-3 border-b border-(--lq-rule) py-3"#,
        if linked.is_some() { " row-hover" } else { "" },
        r#"">"#,
        &open,
        &inner,
        close,
        r#"<span role="presentation" class="inline-flex"><button data-slot="button" data-variant="ghost" data-size="icon-sm" class=""#,
        button::GHOST_ICON_SM,
        r#"" aria-label=""#,
        &esc(use_t("c-history").s("remove", "Remove")),
        r#"">"#,
        &markup(Icon::Trash2, ""),
        "</button></span></div></li>",
    ]
    .concat()
}

fn empty() -> String {
    let t = use_t("c-history");
    [
        r#"<div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8"><p class="t-heading text-site-text">"#,
        &esc(t.s("empty-title", "No history yet")),
        r#"</p><p class="t-body max-w-prose text-site-text-muted">"#,
        &esc(t.s("empty-desc", "Things you watch, play, and read show up here.")),
        r#"</p><div class="mt-2"><a data-slot="button" data-variant="default" data-size="sm" class=""#,
        button::DEFAULT_SM,
        r#"" href="/games">"#,
        &esc(t.s("empty-games", "Browse games & apps")),
        "</a></div></div>",
    ]
    .concat()
}

/// What stands under the filters: the rows or the empty state, then what fetches more. `new` says which rows were not
/// there before, which arrive.
pub fn list(items: &[Entry], more: bool, loading: bool, now: Option<Moment>, new: impl Fn(&str) -> bool) -> String {
    let mut out = String::new();
    if items.is_empty() && !loading {
        out = empty();
    } else {
        out.push_str(r#"<ul class="space-y-3">"#);
        for item in items {
            out.push_str(&row(item, now, new(&item.id)));
        }
        out.push_str("</ul>");
    }
    if more {
        let (spin, hide, wait) = if loading { ("animate-spin", " opacity-0", "") } else { ("", "", " invisible") };
        out.extend([
            r#"<div class="mt-4 flex justify-center"><button data-slot="button" data-variant="default" data-size="default" class=""#,
            button::DEFAULT,
            if loading { r#"" data-loading="" disabled="" aria-busy="true"# } else { "" },
            r#""><span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]"><span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]"#,
            hide,
            r#"">"#,
            &esc(use_t("c-history").s("load-more", "Load more")),
            r#"</span><span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]"#,
            wait,
            r#"" aria-hidden="true">"#,
            &markup(Icon::Loader2, spin),
            "</span></span></button></div>",
        ]);
    } else if loading {
        out.extend([
            r#"<div class="mt-4 flex justify-center"><span class="inline-block shrink-0 align-middle animate-spin motion-reduce:animate-none rounded-full border-2 border-current border-t-transparent opacity-80 text-site-accent" style="width:24px;height:24px" role="status" aria-label=""#,
            &esc(use_t("c-ui").s("loading", "Loading…")),
            r#""></span></div>"#,
        ]);
    }
    out
}

/// Everything in the page's column.
pub fn body(history: &History) -> String {
    let mut out = controls(history.paused);
    if !history.items.is_empty() {
        // Inside the first row, after the switch's label.
        let at = out.find("</label>").map_or(0, |at| at + "</label>".len());
        out.insert_str(at, &clear_button());
    }
    out.push_str(&list(&history.items, history.next_cursor.is_some(), false, None, |_| false));
    out
}

#[cfg(test)]
mod tests {
    use super::{percent, resumable};

    #[test]
    fn progress_as_react_has_it() {
        assert_eq!(percent(Some(120.0), Some(600.0)), Some(20));
        assert_eq!(percent(Some(700.0), Some(600.0)), Some(100));
        assert_eq!(percent(Some(0.0), Some(600.0)), None);
        assert!(resumable(Some(30.0), None));
        assert!(!resumable(Some(29.0), None));
        assert!(!resumable(Some(95.0), Some(100.0)));
    }
}
