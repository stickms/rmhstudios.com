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
use crate::link::localized;
use crate::viewer::use_viewer;

/// The tools, as the Vite build hands them over (`tools()` in `scripts/web-rs/bridge.ts`).
#[derive(Default, Deserialize)]
pub struct Catalogue {
    categories: Vec<Category>,
    pub(super) items: Vec<Tool>,
}

/// A translation key of the `toolbox` namespace, and its English.
type Words = (String, String);

#[derive(Deserialize)]
struct Category {
    id: String,
    label: Words,
}

#[derive(Deserialize)]
pub(super) struct Tool {
    pub(super) slug: String,
    pub(super) category: String,
    pub(super) name: Words,
    pub(super) description: Words,
    keywords: String,
    pub(super) icon: String,
}

static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();

/// Given once, when the server starts.
pub fn provide(catalogue: Catalogue) {
    let _ = CATALOGUE.set(catalogue);
}

pub(super) fn catalogue() -> &'static Catalogue {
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
pub fn sidebar_pins(path: &str) -> impl IntoView + use<> {
    let t = use_t("toolbox");
    let pins = account_pins().unwrap_or_default();
    let rows = pinned(&pins)
        .map(|tool| {
            // The catalogue's drawing is sized for the hub's rows; the sidebar sizes its own.
            let drawing = tool.icon.replacen(" size-5", "", 1);
            let inner = [&drawing, "<span>", &escaped(t.s(&tool.name.0, &tool.name.1)), "</span>"].concat();
            let current = path.strip_prefix("/tools/") == Some(&*tool.slug);
            view! {
                <li>
                    <a
                        class="site-sidebar__sub-link"
                        href=localized(&["/tools/", &tool.slug].concat())
                        aria-current=current.then_some("page")
                        inner_html=inner
                    ></a>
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

/// The drawer seen from above: a tray a category, every tool in its own cutout. A pinned tool is lifted into the tray
/// at the top, and its cutout below shows the bright layer under the foam.
fn view(catalogue: &'static Catalogue) -> impl IntoView {
    let t = use_t("toolbox");
    let account = account_pins();
    let pins = account.clone().unwrap_or_default();
    let count = pinned(&pins).count();
    let copies = pinned(&pins).map(|tool| cell(t, tool, true, false).into_any()).collect_view();
    let filter = t.s("hub-filter-label", "Filter tools");
    let strip = catalogue
        .categories
        .iter()
        .map(|category| {
            let held = catalogue.items.iter().filter(|tool| tool.category == category.id).count();
            view! {
                <li>
                    <a href=["#tools-", &category.id].concat()>
                        {t.s(&category.label.0, &category.label.1).to_owned()}
                        <span>{held}</span>
                    </a>
                </li>
            }
            .into_any()
        })
        .collect_view();
    let trays = catalogue
        .categories
        .iter()
        .map(|category| {
            let cells = catalogue
                .items
                .iter()
                .filter(|tool| tool.category == category.id)
                .map(|tool| {
                    let held = pins.contains(&tool.slug);
                    cell(t, tool, held, held).into_any()
                })
                .collect_view();
            let id = ["tools-", &category.id].concat();
            let labelled = id.clone();
            view! {
                <section class="tbx-tray" aria-labelledby=labelled>
                    <h2 id=id>{t.s(&category.label.0, &category.label.1).to_owned()}</h2>
                    <ul>{cells}</ul>
                </section>
            }
            .into_any()
        })
        .collect_view();
    view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div
                class="tbx-root"
                data-toolbox
                data-account=account.map(|pins| serde_json::Value::from(pins).to_string())
                data-say-pin=t.with("hub-pin-tool", "Pin {{name}} to the top", &[("name", &"%s")])
                data-say-unpin=t.with("hub-unpin-tool", "Unpin {{name}}", &[("name", &"%s")])
            >
                <header class="tbx-head">
                    <div class="tbx-lead">
                        <h1>{t.s("hub-title", "Toolbox")}</h1>
                        <p>
                            {t
                                .s(
                                    "hub-description-exceptions",
                                    "Small, private utilities that run on your device. The media downloader and the AI helpers you start yourself use the server, and each says what it sends.",
                                )}
                        </p>
                    </div>
                    <div class="tbx-search" data-slot="search-field">
                        {icon(Icon::Search, "tbx-glass")}
                        <input type="search" placeholder=t.s("hub-filter-placeholder", "Filter tools") aria-label=filter value="" />
                        <button type="button" hidden aria-label=use_t("c-ui").s("clear-search", "Clear search")>
                            {icon(Icon::X, "")}
                        </button>
                    </div>
                    <ul class="tbx-strip">{strip}</ul>
                </header>
                <p class="tbx-empty" role="status" hidden>
                    {t.s("hub-empty", "No tool matches that filter.")}
                </p>
                <section class="tbx-tray tbx-lifted" aria-labelledby="tools-pinned" data-pinned hidden={count == 0}>
                    <h2 id="tools-pinned">{t.s("hub-pinned", "Pinned")}</h2>
                    <ul>{copies}</ul>
                </section>
                // The pressed pin, for the browser to swap in.
                <template>{icon(Icon::PinOff, "")}{icon(Icon::Pin, "")}</template>
                <div class="tbx-trays">{trays}</div>
            </div>
        </div>
    }
}

/// One tool in its cutout. `taken` is a tool lifted to the pinned tray, seen from its old place.
fn cell(t: T, tool: &'static Tool, pinned: bool, taken: bool) -> impl IntoView + use<> {
    let name = t.s(&tool.name.0, &tool.name.1).to_owned();
    let description = t.s(&tool.description.0, &tool.description.1);
    let inner = [
        r#"<span class="tbx-well" aria-hidden="true"><span class="tbx-chip">"#,
        &tool.icon,
        r#"</span></span><span class="tbx-words"><span class="tbx-name">"#,
        &escaped(&name),
        r#"</span><span class="tbx-about">"#,
        &escaped(description),
        "</span></span>",
    ]
    .concat();
    view! {
        <li data-slug=&*tool.slug data-words=&*tool.keywords data-taken=taken.then_some("")>
            <a class="tbx-tool" href=localized(&["/tools/", &tool.slug].concat()) inner_html=inner></a>
            <button
                type="button"
                class="tbx-pin"
                aria-label=match pinned {
                    true => t.with("hub-unpin-tool", "Unpin {{name}}", &[("name", &name)]),
                    false => t.with("hub-pin-tool", "Pin {{name}} to the top", &[("name", &name)]),
                }
                aria-pressed=pinned.to_string()
            >
                {icon(if pinned { Icon::PinOff } else { Icon::Pin }, "")}
            </button>
        </li>
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
