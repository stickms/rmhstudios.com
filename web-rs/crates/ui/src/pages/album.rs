//! /library/albums/:albumId (`app/routes/library.albums.$albumId.tsx`): one photo or video of an album at a time, as
//! large as the window, with every other one in a strip under it. The first paint is the whole viewer;
//! `browser/album.rs` shuffles the order and works it.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Slide {
    r#type: String,
    src: String,
    full: String,
    thumb: String,
    alt: String,
    download: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Album {
    id: String,
    title: String,
    description: String,
    slides: Vec<Slide>,
}

#[derive(Deserialize)]
struct Said {
    album: Album,
    card: String,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/library/albums/", &segment(address.param("albumId"))].concat()]
}

/// An album that is not there, or is empty, is React's to answer as not found.
pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let Said { album, card } = answers.found(0)?;
    if album.slides.is_empty() {
        return None;
    }
    let id = segment(address.param("albumId"));
    let head = Head {
        title: [&album.title, " | RMH Studios Albums"].concat(),
        description: if album.description.is_empty() {
            "Browse this album in the RMH Studios library.".to_owned()
        } else {
            album.description.clone()
        },
        path: ["/library/albums/", &id].concat(),
        kind: "article",
        image: Some(Image {
            url: card,
            size: Some((1200, 630)),
            alt: Some([&album.title, ", an album in the RMH Studios library"].concat()),
        }),
        ..Head::default()
    };
    Some(drawn(page(album))?.with_head(head))
}

fn button(act: &'static str, class: &'static str, label: &'static str, mark: Icon) -> impl IntoView + use<> {
    view! {
        <button type="button" class=class data-act=act aria-label=label title=label>
            {icon(mark, "size-[18px]")}
        </button>
    }
}

/// The two copies of a photo a reader may take, under the button that opens them.
fn choice(act: &'static str, label: &'static str, mark: Icon) -> impl IntoView + use<> {
    let t = use_t("library");
    let item = |quality: &'static str, words: &'static str| {
        view! { <button type="button" role="menuitem" class="av__menu-item" data-act=act data-quality=quality>{words}</button> }
    };
    view! {
        <div class="av__menu-wrap">
            <button type="button" class="av__btn" data-act=act aria-label=label title=label aria-haspopup="menu" aria-expanded="false">
                {icon(mark, "size-[18px]")}
            </button>
            <div class="av__menu" data-menu=act data-motion="pop" data-state="open" role="menu" hidden>
                {item("full", t.s("album-quality-full", "Full resolution"))}
                {item("optimized", t.s("album-quality-optimized", "Optimized (web)"))}
            </div>
        </div>
    }
}

fn page(album: Album) -> impl IntoView {
    let t = use_t("library");
    let access = use_t("f-access");
    let count = album.slides.len().to_string();
    let first = &album.slides[0];
    let video = first.r#type == "video";
    let stage = if video {
        view! {
            <video class="av__video" src=first.src.clone() poster=first.thumb.clone() controls autoplay r#loop playsinline preload="auto"></video>
        }
        .into_any()
    } else {
        view! {
            <img class="av__placeholder" src=first.thumb.clone() alt="" aria-hidden="true" draggable="false" />
            <img class="av__img" src=first.src.clone() alt=first.alt.clone() draggable="false" />
        }
        .into_any()
    };
    let strip = album
        .slides
        .iter()
        .enumerate()
        .map(|(at, slide)| {
            let video = slide.r#type == "video";
            view! {
                <button
                    type="button"
                    role="tab"
                    class=if at == 0 { "av__thumb is-active" } else { "av__thumb" }
                    aria-selected=if at == 0 { "true" } else { "false" }
                    aria-label=slide.alt.clone()
                    data-kind=if video { "video" } else { "image" }
                    data-src=slide.src.clone()
                    data-full=slide.full.clone()
                    data-thumb=slide.thumb.clone()
                    data-name=slide.download.clone()
                >
                    <span class=video.then_some("av__thumb-video")>
                        <img src=slide.thumb.clone() alt="" loading="lazy" draggable="false" />
                        {video.then(|| icon(Icon::Play, "av__thumb-play size-4"))}
                    </span>
                </button>
            }
        })
        .collect_view();
    let close = t.s("album-close", "Close");
    let captions = access.s("cap-load", "Load captions (.vtt)");
    view! {
        <div class="av" role="dialog" aria-label=album.title.clone() data-album-viewer=album.id.clone()>
            <header class="av__bar av__bar--top">
                <div class="av__title-group">
                    <a href="/library" class="av__btn" data-act="close" aria-label=close title=close>{icon(Icon::X, "size-[18px]")}</a>
                    <div class="av__titles">
                        <h1 class="av__title">{album.title.clone()}</h1>
                        <span class="av__counter" aria-live="polite">{["1 / ", &count].concat()}</span>
                    </div>
                </div>
                <div class="av__tools">
                    <span data-for="video" hidden=!video>
                        {button("captions", "av__btn", captions, Icon::Captions)}
                        <input type="file" accept=".vtt,text/vtt" hidden />
                    </span>
                    <span data-for="image" hidden=video>
                        <button type="button" class="av__btn" data-act="out" aria-label=t.s("album-zoom-out", "Zoom out") title=t.s("album-zoom-out", "Zoom out") disabled>
                            {icon(Icon::ZoomOut, "size-[18px]")}
                        </button>
                        {button("in", "av__btn", t.s("album-zoom-in", "Zoom in"), Icon::ZoomIn)}
                    </span>
                    {button("shuffle", "av__btn", t.s("album-shuffle", "Shuffle"), Icon::Shuffle)}
                    {choice("share", t.s("album-share", "Share"), Icon::Share2)}
                    {choice("download", t.s("album-download", "Download"), Icon::Download)}
                </div>
            </header>
            <div class="av__stage" data-gesture="">
                <div class="av__shown">{stage}</div>
                {button("prev", "av__nav av__nav--prev", t.s("album-prev", "Previous"), Icon::ChevronLeft)}
                {button("next", "av__nav av__nav--next", t.s("album-next", "Next"), Icon::ChevronRight)}
                <div class="av__toast" role="status" hidden></div>
            </div>
            <div class="av__strip" role="tablist" aria-label=t.s("album-thumbnails", "Thumbnails")>{strip}</div>
        </div>
    }
}
