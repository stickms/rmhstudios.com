//! /admin/albums and /admin/albums/:id (`albums/index.tsx`, `albums/$id.tsx`, `AlbumUploader.tsx`): the albums as
//! sleeves on a shelf, the first one empty and waiting for a title; one album is its pictures, dropped in by the
//! handful and put in order by hand. `browser/admin_publish.rs` uploads and reorders.

use leptos::prelude::*;
use serde::Deserialize;

use super::desk::{self, Act, Frame};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
struct Albums {
    albums: Vec<Album>,
}

#[derive(Deserialize)]
struct Album {
    id: String,
    slug: String,
    title: String,
    description: String,
    slides: Vec<Slide>,
}

#[derive(Deserialize)]
struct Slide {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    thumb: String,
}

pub(crate) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/albums".to_owned()])
}

pub(crate) fn list(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let of = answers.found::<Albums>(1);
    let failed = of.is_none().then(desk::trouble);
    let albums = of.map(|of| of.albums).unwrap_or_default();
    let title_label = t.s("field-new-album-title", "New album title");
    let make = view! {
        <li class="pb-sleeve pb-sleeve--new">
            <form
                class="dk-form"
                data-send="POST"
                data-to="/api/admin/albums"
                data-then=["go:", &localized("/admin/albums/{album.id}")].concat()
                data-said=t.s("album-created", "Created \"{{title}}\". Now upload media.").replace("{{title}}", "{{album.title}}")
            >
                <input class="pb-title" name="title" required maxlength="120" dir="auto" aria-label=title_label placeholder=t.s("album-title-placeholder", "New album title…") />
                <button type="submit" class="dk-btn dk-btn--primary">{icon(Icon::Plus, "size-4")} {t.s("create-album", "Create album")}</button>
            </form>
        </li>
    };
    let empty = albums.is_empty();
    let cards = albums
        .into_iter()
        .map(|a| {
            let images = a.slides.iter().filter(|s| s.kind == "image").count();
            let videos = a.slides.len() - images;
            let cover = match a.slides.first() {
                Some(s) => view! { <img src=s.thumb.clone() alt="" loading="lazy" decoding="async" width="320" height="240" /> }.into_any(),
                None => view! { <span class="pb-nocover">{icon(Icon::Images, "size-8")}</span> }.into_any(),
            };
            view! {
                <li class="pb-sleeve">
                    <a href=localized(&["/admin/albums/", &segment(&a.id)].concat())>
                        <span class="pb-cover">{cover}</span>
                        <b dir="auto">{a.title}</b>
                        <code>{["/library/albums/", &a.slug].concat()}</code>
                        <span class="dk-line dk-note">
                            <span>{icon(Icon::Images, "size-3")} {images}</span>
                            <span>{icon(Icon::Video, "size-3")} {videos}</span>
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let ghosts = empty.then(|| {
        (0..5).map(|_| view! { <li class="pb-sleeve pb-sleeve--ghost" aria-hidden="true"><span class="pb-cover"></span></li> }).collect_view()
    });
    let none = empty.then(|| view! { <p class="pb-shout">{t.s("albums-empty", "No albums yet")}</p> });
    let frame = Frame::of("/admin/albums").title(t.s("albums-title", "Library Albums"));
    desk::page(address, answers, frame, view! { {failed} {none} <ul class="pb-sleeves">{make} {cards} {ghosts}</ul> })
}

pub(crate) fn one(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let id = address.param("id").to_owned();
    let of = answers.found::<Albums>(1);
    let failed = of.is_none();
    let album = of.and_then(|of| of.albums.into_iter().find(|a| a.id == id));
    let back = view! { <a class="dk-btn dk-btn--quiet" href=localized("/admin/albums")>{t.s("back-to-albums", "All albums")}</a> };
    let Some(album) = album else {
        let said = if failed { desk::trouble() } else { desk::empty(t.s("album-not-found", "Album not found.")) };
        let frame = Frame::of("/admin/albums").title(t.s("manage-album", "Manage Album")).actions(back);
        return desk::page(address, answers, frame, said);
    };
    let api = ["/api/admin/albums/", &segment(&album.id)].concat();
    let title_label = t.s("album-title-label", "Album title");
    let description = album.description.clone();
    let details = view! {
        <form class="dk-form" data-send="PATCH" data-to=api.clone() data-said=t.s("album-saved", "Saved.") data-failed=t.s("album-save-failed", "Save failed")>
            <input class="pb-title" name="title" required maxlength="120" dir="auto" aria-label=title_label placeholder=title_label value=album.title.clone() />
            <textarea
                name="description"
                data-empty=""
                rows="2"
                maxlength="2000"
                dir="auto"
                aria-label=t.s("field-album-description", "Album description")
                placeholder=t.s("album-description-placeholder", "Description (shown on the card + share preview)…")
                prop:value=description.clone()
            >{description.clone()}</textarea>
            <p class="dk-line">
                <button type="submit" class="dk-btn dk-btn--primary">{t.s("save-details", "Save details")}</button>
                <code>{["/library/albums/", &album.slug].concat()}</code>
            </p>
        </form>
    };
    // What the uploader says is written here, so that no other page carries it.
    let uploader = view! {
        <div
            class="pb-drop"
            data-uploader=album.id.clone()
            data-queued=t.s("upload-queued", "Queued")
            data-uploading=t.s("upload-uploading", "Uploading {{percent}}%")
            data-retrying=t.s("upload-retrying", "Retrying ({{n}}/{{max}})…")
            data-processing=t.s("upload-processing", "Processing…")
            data-added=t.s("upload-added", "Added")
            data-failed=t.s("upload-failed", "Upload failed")
            data-network=t.s("upload-network", "Network error")
            data-unsupported=t.s("upload-unsupported", "Unsupported file type")
            data-video-big=t.s("upload-video-big", "Video too large (max 1 GB)")
            data-image-big=t.s("upload-image-big", "Image too large (max 64 MB)")
            data-busy-count=t.s("upload-busy-count", "Uploading {{done}}/{{total}}…")
            data-done-count=t.s("upload-done-count", "{{done}}/{{total}} uploaded")
            data-failed-count=t.s("upload-failed-count", "{{failed}} failed")
            data-retry=t.s("upload-retry", "Retry")
            data-remove=t.s("upload-remove", "Remove")
        >
            <label class="pb-drop__zone">
                {icon(Icon::Upload, "size-8")}
                <b>{t.s("upload-drop", "Drop photos & videos, or click to choose")}</b>
                <span class="dk-note">{t.s("upload-hint", "Select many at once. Images → WebP, videos → compressed MP4 + poster.")}</span>
                <input type="file" accept="image/*,video/*" multiple class="sr-only" data-upload-input="" />
            </label>
            <div class="pb-queue" data-queue="" hidden>
                <p class="dk-line">
                    <span role="status" data-queue-count=""></span>
                    <progress max="100" value="0" aria-hidden="true" data-queue-bar=""></progress>
                    <button type="button" class="dk-btn dk-btn--quiet" data-queue-clear="" hidden>{t.s("upload-clear", "Clear finished")}</button>
                </p>
                <ul class="dk-rows" data-queue-rows=""></ul>
            </div>
        </div>
    };
    let count = album.slides.len();
    let slides = album
        .slides
        .into_iter()
        .enumerate()
        .map(|(at, slide)| {
            let said = t
                .with(
                    "delete-slide",
                    "Delete {{type}} {{index}}",
                    &[("type", &slide.kind), ("index", &(at + 1).to_string())],
                )
                .into_owned();
            let delete = Act::new(said.clone(), "DELETE", [&api, "/slides/", &segment(&slide.id)].concat())
                .done("")
                .failed(t.s("slide-delete-failed", "Failed to delete slide."))
                .then("remove")
                .view();
            let video =
                (slide.kind == "video").then(|| view! { <span class="pb-play">{icon(Icon::Play, "size-3")}</span> });
            view! {
                <li draggable="true" tabindex="0" data-slide=slide.id>
                    <img src=slide.thumb alt="" loading="lazy" decoding="async" draggable="false" />
                    {video}
                    <span class="pb-gone" title=said>{delete}</span>
                </li>
            }
        })
        .collect_view();
    let order = (count > 0).then(|| {
        let said = t.count(
            "slides-count-reorder",
            "{{count}} item · drag to reorder",
            "{{count}} items · drag to reorder",
            count,
        );
        view! { <p class="dk-note">{said}</p> }
    });
    let grid = view! {
        <div data-slides="">
            {order}
            <ol class="pb-slides" data-reorder=album.id.clone() data-failed=t.s("order-save-failed", "Failed to save order.")>
                {slides}
            </ol>
        </div>
    };
    let delete = Act::new(t.s("delete-album", "Delete album"), "DELETE", api)
        .ask(
            t.with("album-delete-confirm", "Delete album \"{{title}}\"?", &[("title", &album.title)]),
            t.count(
                "album-delete-desc",
                "The 1 item will be removed. This cannot be undone.",
                "All {{count}} items will be removed. This cannot be undone.",
                count,
            ),
        )
        .danger()
        .done(t.s("album-deleted", "Album deleted."))
        .failed(t.s("album-delete-failed", "Failed to delete album."))
        .then(["go:", &localized("/admin/albums")].concat())
        .view();
    let frame = Frame::of("/admin/albums").title(album.title).actions(back);
    desk::page(address, answers, frame, view! { {details} {uploader} {grid} <p class="pb-end">{delete}</p> })
}
