//! /library/albums/:id, the full-screen album viewer (`components/library/AlbumViewer.tsx`). The server draws the
//! first slide, every thumbnail and every control; `browser/album.rs` shuffles, turns, zooms, shares and saves. Its
//! stylesheet is the React route's own. Opening it here has no card flight (`album-flight.ts`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::{Size, Variant};

#[derive(Deserialize)]
struct Said {
    album: Album,
    card: String,
}

#[derive(Deserialize)]
struct Album {
    id: String,
    title: String,
    description: String,
    slides: Vec<Slide>,
}

#[derive(Deserialize)]
struct Slide {
    #[serde(rename = "type")]
    kind: String,
    src: String,
    full: Option<String>,
    thumb: String,
    alt: String,
    download: String,
}

impl Slide {
    fn video(&self) -> bool {
        self.kind == "video"
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/library/albums/", &segment(address.param("id"))].concat()]
}

/// A round button of the toolbar, named by its label and by the tooltip over it.
fn tool(act: &'static str, glyph: Icon, label: &'static str, disabled: bool, menu: bool) -> impl IntoView {
    view! {
        <span role="presentation" class="inline-flex">
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                data-size="icon-sm"
                class=Variant::Ghost.class(Size::IconSm)
                aria-label=label
                data-act=act
                disabled=disabled
                aria-haspopup=menu.then_some("menu")
                aria-expanded=menu.then_some("false")
            >
                {icon(glyph, "")}
            </button>
        </span>
    }
}

/// The "full or optimized" chooser of Share and Download.
fn chooser(of: &'static str) -> impl IntoView {
    let t = use_t("library");
    view! {
        <div class="av__menu" data-motion="pop" data-state="open" data-menu=of role="menu" hidden>
            <button type="button" role="menuitem" class="av__menu-item" data-act=[of, "-full"].concat()>
                {t.s("album-quality-full", "Full resolution")}
            </button>
            <button type="button" role="menuitem" class="av__menu-item" data-act=[of, "-optimized"].concat()>
                {t.s("album-quality-optimized", "Optimized (web)")}
            </button>
        </div>
    }
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A missing album is React's 404.
    let Said { album, card } = answers.found(0)?;
    let first = album.slides.first()?;
    let t = use_t("library");
    let access = use_t("f-access");
    let video = first.video();
    let count = ["1 / ", &album.slides.len().to_string()].concat();
    let head = Head {
        title: [&album.title, " | RMH Studios Albums"].concat(),
        description: album.description.clone(),
        path: address.path.to_string(),
        kind: "article",
        image: Some(Image {
            url: card,
            size: Some((1200, 630)),
            alt: Some([&album.title, ", an album in the RMH Studios library"].concat()),
        }),
        ..Head::default()
    };
    let media = if video {
        view! {
            <video
                class="av__video"
                src=first.src.clone()
                poster=first.thumb.clone()
                controls
                autoplay
                loop
                playsinline
                preload="auto"
            ></video>
        }
        .into_any()
    } else {
        view! {
            <img src=first.thumb.clone() alt="" aria-hidden="true" class="av__placeholder" draggable="false" />
            <img src=first.src.clone() alt=first.alt.clone() class="av__img" draggable="false" />
        }
        .into_any()
    };
    let thumbs = album
        .slides
        .iter()
        .enumerate()
        .map(|(at, slide)| {
            let active = at == 0;
            let picture = view! { <img src=slide.thumb.clone() alt="" loading="lazy" draggable="false" /> };
            let inside = if slide.video() {
                view! { <span class="av__thumb-video">{picture}{icon(Icon::Play, "size-4 av__thumb-play")}</span> }
                    .into_any()
            } else {
                picture.into_any()
            };
            view! {
                <button
                    type="button"
                    role="tab"
                    aria-selected=if active { "true" } else { "false" }
                    data-active=if active { "true" } else { "false" }
                    class=if active { "av__thumb is-active" } else { "av__thumb" }
                    aria-label=slide.alt.clone()
                    data-type=slide.kind.clone()
                    data-src=slide.src.clone()
                    data-full=slide.full.clone()
                    data-thumb=slide.thumb.clone()
                    data-download=slide.download.clone()
                >
                    {inside}
                </button>
            }
        })
        .collect_view();
    let view = view! {
        <div class="av outline-none" role="dialog" aria-label=album.title.clone() data-album=album.id.clone() data-title=album.title.clone()>
            <h1 class="sr-only">{album.title.clone()}</h1>
            <header class="av__bar av__bar--top">
                <div class="av__title-group">
                    <span role="presentation" class="inline-flex">
                        <a
                            href="/library"
                            data-slot="button"
                            data-variant="ghost"
                            data-size="icon-sm"
                            class=Variant::Ghost.class(Size::IconSm)
                            aria-label=t.s("album-close", "Close")
                            data-close
                        >
                            {icon(Icon::X, "")}
                        </a>
                    </span>
                    <div class="av__titles">
                        <span class="av__title">{album.title.clone()}</span>
                        <span class="av__counter">{count}</span>
                    </div>
                </div>
                <div class="av__tools">
                    <span class="contents" data-for="video" hidden=!video>
                        <span role="presentation" class="inline-flex">
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="ghost"
                                data-size="icon-sm"
                                class=Variant::Ghost.class(Size::IconSm)
                                aria-label=access.s("cap-load", "Load captions (.vtt)")
                                data-act="captions"
                            >
                                {icon(Icon::Captions, "")}
                            </button>
                        </span>
                        <input type="file" accept=".vtt,text/vtt" hidden data-captions />
                    </span>
                    <span class="contents" data-for="image" hidden=video>
                        {tool("zoom-out", Icon::ZoomOut, t.s("album-zoom-out", "Zoom out"), true, false)}
                        {tool("zoom-in", Icon::ZoomIn, t.s("album-zoom-in", "Zoom in"), false, false)}
                    </span>
                    {tool("shuffle", Icon::Shuffle, t.s("album-shuffle", "Shuffle"), false, false)}
                    <div class="av__menu-wrap">
                        {tool("share", Icon::Share2, t.s("album-share", "Share"), false, !video)} {chooser("share")}
                    </div>
                    <div class="av__menu-wrap">
                        {tool("download", Icon::Download, t.s("album-download", "Download"), false, !video)}
                        {chooser("download")}
                    </div>
                </div>
            </header>
            <div class="av__stage" data-gesture="">
                <div class="contents" data-media>{media}</div>
                <button
                    type="button"
                    class="av__nav av__nav--prev"
                    aria-label=t.s("album-prev", "Previous")
                    data-act="prev"
                >
                    {icon(Icon::ChevronLeft, "size-5")}
                </button>
                <button type="button" class="av__nav av__nav--next" aria-label=t.s("album-next", "Next") data-act="next">
                    {icon(Icon::ChevronRight, "size-5")}
                </button>
                <div class="av__toast" role="status" hidden></div>
            </div>
            <div class="av__strip" role="tablist" aria-label=t.s("album-thumbnails", "Thumbnails")>
                {thumbs}
            </div>
        </div>
    };
    Some(drawn(view)?.with_head(head))
}
