//! /mjify (`app/routes/_site/mjify.tsx`, `features/mjify/ui/`): any picture turned into Marlon Jack. Every control is
//! drawn here, and `browser/mjify/` works them. The built files it needs (the solver's worker and core, the pictures)
//! are the React build's own, named by `scripts/web-rs/bridge.ts`.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::calc::mjify::DRAW_COLORS;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::PageLayout;
use crate::ui::EmptyState;
use crate::ui::button::{DEFAULT, DEFAULT_SM, GHOST_ICON_SM, PRIMARY};
use crate::ui::history::{switch_class, thumb_class};

const SELECT: &str = "flex w-full cursor-pointer appearance-none items-center justify-between gap-2 transition-colors duration-(--m1) ease-[ease] h-10 px-3 py-2 pe-9 disabled:cursor-not-allowed disabled:opacity-50 [&>span:first-child]:min-w-0 [&>span:first-child]:truncate [&>span:first-child]:text-start rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm";

#[derive(Deserialize)]
struct Files {
    worker: String,
    core: String,
    marlon: String,
    weights: String,
    /// Each built-in preset: its id, name, picture and assignments.
    presets: Vec<[String; 4]>,
}

fn switch(act: &'static str, on: bool, label: &'static str, disabled: bool) -> impl IntoView {
    let id = ["mjify-", act, "-label"].concat();
    view! {
        <span class="flex items-center gap-2">
            <span class="inline-flex shrink-0">
                <button
                    type="button"
                    role="switch"
                    aria-checked=if on { "true" } else { "false" }
                    aria-labelledby=id.clone()
                    data-act=act
                    data-testid=["mjify-", act].concat()
                    data-slot="switch"
                    class=switch_class(on)
                    disabled=disabled
                >
                    <span aria-hidden="true" class=thumb_class(on)></span>
                </button>
            </span>
            <span id=id class="text-sm font-medium text-site-text">{label}</span>
        </span>
    }
}

fn button(act: &'static str, class: &'static str, variant: &'static str, label: &'static str) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant
            data-act=act
            data-testid=["mjify-", act].concat()
            class=class
            disabled=matches!(act, "play" | "gif" | "new" | "draw")
        >
            {label}
        </button>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let files: Files = answers.found(0)?;
    let t = use_t("mjify");
    let title = t.s("title", "MJify");
    let description = t.s("description", "Turn any image into Marlon Jack.");
    let loading = t.s("loading", "Loading…");
    let presets = serde_json::to_string(&files.presets).unwrap_or_default();
    let names = [
        t.s("draw.black", "Black"),
        t.s("draw.sky", "Sky"),
        t.s("draw.charcoal", "Charcoal"),
        t.s("draw.skin", "Skin"),
        t.s("draw.brown", "Brown"),
    ];
    let swatches = DRAW_COLORS
        .into_iter()
        .zip(names)
        .enumerate()
        .map(|(at, (color, name))| {
            let label = format!("{name} ({})", at + 1);
            view! {
                <button
                    type="button"
                    class="mj-swatch"
                    style=format!("background-color:#{color:06x}")
                    aria-label=label.clone()
                    title=label
                    aria-pressed=if at == 0 { "true" } else { "false" }
                    data-act="swatch"
                    data-color=at.to_string()
                    data-testid=format!("mjify-swatch-{}", at + 1)
                ></button>
            }
        })
        .collect_view();
    let header = switch("idle", true, t.s("idle", "MJify the site when I'm idle"), false).into_any();
    let page = view! {
        <PageLayout title=title description=description header_right=header wide=true>
            <div
                class="mj-page"
                data-mjify=""
                data-worker=files.worker
                data-core=files.core
                data-marlon=files.marlon
                data-weights=files.weights
                data-presets=presets
            >
                <div class="mj-main">
                    <div class="mj-stage surface-field" data-mj-stage="" data-testid="mjify-stage">
                        <canvas data-mj-canvas="" role="img" aria-label=title></canvas>
                    </div>
                    <div data-mj-nogl="" hidden="">
                        <EmptyState
                            title=t.s("unsupported.title", "MJify needs WebGL2")
                            description=t
                                .s("unsupported.description", "This browser or device cannot draw the animation.")
                                .to_owned()
                        />
                    </div>
                    <div data-mj-failed="" hidden="">
                        <EmptyState
                            title=t.s("failed.title", "MJify could not start")
                            description=t.s("failed.description", "Reload the page to try again.").to_owned()
                        />
                    </div>
                    <div
                        class="flex flex-col gap-2"
                        aria-live="polite"
                        data-testid="mjify-progress"
                        data-mj-progress=""
                        hidden=""
                    >
                        <div class="flex items-center justify-between gap-3 text-sm text-site-text-muted">
                            <span data-mj-label="">{t.s("solving.preparing", "Preparing…")}</span>
                            <span class="tabular-nums" data-mj-percent="">"0%"</span>
                        </div>
                        <div
                            role="progressbar"
                            aria-valuemin="0"
                            aria-valuemax="100"
                            aria-valuenow="0"
                            aria-label=t.s("solving.preparing", "Preparing…")
                            class="surface-field h-2.5 overflow-hidden rounded-full"
                        >
                            <div class="h-full rounded-full bg-site-accent" style="width:0%"></div>
                        </div>
                        <div>
                            <button
                                type="button"
                                data-slot="button"
                                data-act="cancel"
                                data-testid="mjify-cancel"
                                class=DEFAULT_SM
                            >
                                {t.s("cancel", "Cancel")}
                            </button>
                        </div>
                    </div>
                </div>
                <div class="mj-side">
                    <div class="flex flex-col gap-5" data-mj-controls="">
                        <div class="flex flex-col gap-1.5">
                            <label class="text-sm font-medium text-site-text" for="mj-preset">
                                {t.s("preset", "Preset")}
                            </label>
                            <div class="flex items-center gap-2">
                                <span class="relative block min-w-0 flex-1" data-slot="select-control">
                                    <button
                                        type="button"
                                        role="combobox"
                                        id="mj-preset"
                                        aria-expanded="false"
                                        aria-haspopup="listbox"
                                        aria-autocomplete="none"
                                        data-state="closed"
                                        data-slot="select"
                                        data-testid="mjify-preset"
                                        data-value=""
                                        class=SELECT
                                        disabled=true
                                    >
                                        <span>{loading}</span>
                                        {icon(
                                            Icon::ChevronDown,
                                            "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2",
                                        )}
                                    </button>
                                </span>
                                <span data-mj-delete="" hidden="">
                                    <button
                                        type="button"
                                        data-slot="button"
                                        data-act="delete"
                                        data-testid="mjify-delete"
                                        class=GHOST_ICON_SM
                                        aria-label=t.s("delete", "Delete preset")
                                        title=t.s("delete", "Delete preset")
                                        disabled=true
                                    >
                                        {icon(Icon::Trash2, "")}
                                    </button>
                                </span>
                            </div>
                        </div>
                        <div class="flex flex-wrap items-center gap-4">
                            {button("play", PRIMARY, "primary", t.s("play", "Play"))}
                            {switch("reverse", false, t.s("reverse", "Reverse"), true)}
                        </div>
                        <div class="flex flex-wrap items-center gap-3">
                            {button("gif", DEFAULT, "default", t.s("saveGif", "Save GIF"))}
                        </div>
                        <div class="flex flex-wrap items-center gap-3">
                            {button("new", DEFAULT, "default", t.s("newImage", "MJify an image"))}
                            {button("draw", DEFAULT, "default", t.s("draw.button", "Draw"))}
                        </div>
                    </div>
                    <div class="flex flex-col gap-4" data-mj-drawing="" hidden="">
                        <p class="text-sm text-site-text-muted">
                            {t.s("draw.hint", "Draw on the canvas. Keys 1 to 5 pick the color.")}
                        </p>
                        <div class="flex flex-wrap gap-3" role="group" aria-label=t.s("draw.colors", "Brush color")>
                            {swatches}
                        </div>
                        <div class="flex flex-wrap gap-3">
                            <button
                                type="button"
                                data-slot="button"
                                data-act="reset"
                                data-testid="mjify-draw-reset"
                                class=DEFAULT
                            >
                                {t.s("draw.reset", "Reset")}
                            </button>
                            <button
                                type="button"
                                data-slot="button"
                                data-act="back"
                                data-testid="mjify-draw-back"
                                class=DEFAULT
                            >
                                {t.s("draw.back", "Back")}
                            </button>
                        </div>
                    </div>
                </div>
            </div>
            <input
                type="file"
                accept=".png,.jpg,.jpeg,.webp"
                class="sr-only"
                tabindex="-1"
                aria-label=t.s("file", "Choose an image")
                data-testid="mjify-file"
            />
        </PageLayout>
    };
    drawn(page).map(|d| {
        d.with_head(Head {
            title: "MJify | RMH Studios".into(),
            description: "Turn any image into Marlon Jack.".into(),
            path: "/mjify".into(),
            ..Head::default()
        })
    })
}
