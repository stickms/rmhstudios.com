//! The toolbox's index (`components/toolbox/ToolboxHub.tsx`). A member's pinned tools are on their account and drawn
//! here; a signed-out reader's are on their device. `browser/tools.rs` filters and pins.

use std::sync::OnceLock;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::calc::tools as calc;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::PageLayout;
use crate::link::localized;
use crate::viewer::use_viewer;

/// The tools, as the Vite build hands them over (`tools()` in `scripts/web-rs/bridge.ts`).
#[derive(Default, Deserialize)]
pub struct Catalogue {
    categories: Vec<Category>,
    items: Vec<Tool>,
}

/// A translation key of the `toolbox` namespace, and its English.
type Words = (String, String);

#[derive(Deserialize)]
struct Category {
    id: String,
    label: Words,
}

#[derive(Deserialize)]
struct Tool {
    slug: String,
    category: String,
    name: Words,
    description: Words,
    keywords: String,
    icon: String,
}

static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();

/// Given once, when the server starts.
pub fn provide(catalogue: Catalogue) {
    let _ = CATALOGUE.set(catalogue);
}

fn catalogue() -> &'static Catalogue {
    CATALOGUE.get_or_init(Catalogue::default)
}

pub fn tools(_: &Address, _: &Answers) -> Option<Drawn> {
    drawn(view(catalogue()))
}

/// A member's pinned tools, in their order. None signed out.
fn account_pins() -> Option<Vec<String>> {
    use_viewer().with_value(|viewer| {
        viewer.user.as_ref()?;
        let stored = viewer.layout.as_ref().map(|layout| layout.tool_pins.clone()).unwrap_or_default();
        Some(calc::pins(stored, |slug| catalogue().items.iter().any(|tool| tool.slug == slug)))
    })
}

fn pinned(pins: &[String]) -> impl Iterator<Item = &'static Tool> {
    pins.iter().filter_map(|pin| catalogue().items.iter().find(|tool| tool.slug == *pin))
}

/// Their pinned tools under Toolbox in the sidebar, while a toolbox page is open (`ToolboxSidebarTabs.tsx`).
pub fn sidebar_pins() -> impl IntoView {
    let t = use_t("toolbox");
    let pins = account_pins().unwrap_or_default();
    let rows = pinned(&pins)
        .map(|tool| {
            // The catalogue's drawing is sized for the hub's rows; the sidebar sizes its own.
            let drawing = tool.icon.replacen(" size-5", "", 1);
            let inner = [&drawing, "<span>", &escaped(t.s(&tool.name.0, &tool.name.1)), "</span>"].concat();
            view! {
                <li>
                    <a class="site-sidebar__sub-link" href=localized(&["/tools/", &tool.slug].concat()) inner_html=inner></a>
                </li>
            }
            .into_any()
        })
        .collect_view();
    view! {
        <div class="site-sidebar__local" data-label=t.s("hub-pinned", "Pinned")>
            {(!pins.is_empty())
                .then(|| {
                    view! {
                        <ul class="site-sidebar__sub" aria-label=t.s("hub-pinned", "Pinned")>
                            {rows}
                        </ul>
                    }
                })}
        </div>
    }
}

const BUTTON: &str = "inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 absolute end-[calc(var(--rule-inset)+0.25rem)] top-5 text-site-text-muted";

fn view(catalogue: &'static Catalogue) -> impl IntoView {
    let t = use_t("toolbox");
    let account = account_pins();
    let pins = account.clone().unwrap_or_default();
    // The pinned group is copies of the rows below.
    let count = pinned(&pins).count();
    let copies = pinned(&pins)
        .enumerate()
        .map(|(at, tool)| row(t, tool, at >= count.saturating_sub(1) / 2 * 2, true).into_any())
        .collect_view();
    let filter = t.s("hub-filter-label", "Filter tools");
    let groups = catalogue
        .categories
        .iter()
        .map(|category| {
            let tools: Vec<_> = catalogue.items.iter().filter(|tool| tool.category == category.id).collect();
            let last_row = tools.len().saturating_sub(1) / 2 * 2;
            let rows = tools
                .into_iter()
                .enumerate()
                .map(|(at, tool)| row(t, tool, at >= last_row, pins.contains(&tool.slug)).into_any())
                .collect_view();
            let id = ["tools-", &category.id].concat();
            let labelled = id.clone();
            view! {
                <section class="rule-section mt-0" aria-labelledby=labelled>
                    <h2 id=id class="t-heading text-site-text">
                        {t.s(&category.label.0, &category.label.1).to_owned()}
                    </h2>
                    <ul class="rule-cells mt-3" data-columns="2">
                        {rows}
                    </ul>
                </section>
            }
            .into_any()
        })
        .collect_view();
    view! {
        <PageLayout
            wide=true
            title=t.s("hub-title", "Toolbox")
            description=t
                .s(
                    "hub-description-exceptions",
                    "Small, private utilities that run on your device. The media downloader and the AI helpers you start yourself use the server, and each says what it sends.",
                )
        >
            <div
                class="flex flex-col gap-6 pt-4 pb-12"
                data-toolbox
                data-account=account.map(|pins| serde_json::Value::from(pins).to_string())
                data-say-pin=t.with("hub-pin-tool", "Pin {{name}} to the top", &[("name", &"%s")])
                data-say-unpin=t.with("hub-unpin-tool", "Unpin {{name}}", &[("name", &"%s")])
            >
                <div class="relative min-w-0" data-slot="search-field">
                    {icon(
                        Icon::Search,
                        "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
                    )}
                    <input
                        type="search"
                        class="h-10 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-11 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted"
                        placeholder=t.s("hub-filter-placeholder", "Filter tools")
                        aria-label=filter
                        value=""
                    />
                    <button
                        type="button"
                        hidden
                        class="absolute end-1 top-1/2 grid size-9 -translate-y-1/2 place-items-center rounded-site text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text pointer-coarse:size-11"
                        aria-label=use_t("c-ui").s("clear-search", "Clear search")
                    >
                        {icon(Icon::X, "h-3.5 w-3.5")}
                    </button>
                </div>
                <p class="t-body text-site-text-muted" role="status" hidden>
                    {t.s("hub-empty", "No tool matches that filter.")}
                </p>
                <section class="rule-section mt-0" aria-labelledby="tools-pinned" data-pinned hidden={count == 0}>
                    <h2 id="tools-pinned" class="t-heading text-site-text">
                        {t.s("hub-pinned", "Pinned")}
                    </h2>
                    <ul class="rule-cells mt-3" data-columns="2">
                        {copies}
                    </ul>
                </section>
                // The pressed pin, for the browser to swap in.
                <template>{icon(Icon::PinOff, "")}{icon(Icon::Pin, "")}</template>
                {groups}
            </div>
        </PageLayout>
    }
}

fn row(t: T, tool: &'static Tool, last: bool, pinned: bool) -> impl IntoView + use<> {
    let name = t.s(&tool.name.0, &tool.name.1).to_owned();
    let description = t.s(&tool.description.0, &tool.description.1);
    let inner = [
        r#"<span class="flex size-11 shrink-0 items-center justify-center rounded-site-sm text-site-accent">"#,
        &tool.icon,
        r#"</span><span class="min-w-0 flex-1"><span class="block text-lg font-semibold tracking-[-0.015em] text-site-text">"#,
        &escaped(&name),
        r#"</span><span class="mt-1 block text-sm text-site-text-muted">"#,
        &escaped(description),
        "</span></span>",
    ]
    .concat();
    view! {
        <li
            class="flex [@media(hover:hover)]:[&:hover>.hub-link-row]:before:bg-site-bg-subtle"
            data-last-row=last.then_some("")
            data-slug=&*tool.slug
            data-words=&*tool.keywords
        >
            <a
                class="row-hover hub-link-row group flex min-w-0 flex-1 items-start gap-4 py-2 pe-10"
                href=localized(&["/tools/", &tool.slug].concat())
                inner_html=inner
            ></a>
            <span role="presentation" class="inline-flex">
                <button
                    data-slot="button"
                    data-variant="ghost"
                    data-size="icon-sm"
                    class=BUTTON
                    aria-label=match pinned {
                        true => t.with("hub-unpin-tool", "Unpin {{name}}", &[("name", &name)]),
                        false => t.with("hub-pin-tool", "Pin {{name}} to the top", &[("name", &name)]),
                    }
                    aria-pressed=pinned.to_string()
                >
                    {icon(if pinned { Icon::PinOff } else { Icon::Pin }, "")}
                </button>
            </span>
        </li>
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
