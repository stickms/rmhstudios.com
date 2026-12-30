//! /admin/blog, /admin/blog/new and /admin/blog/:slug/edit (`blog/index.tsx`, `MDXEditor.tsx`, `BlogRevisions.tsx`,
//! `BlogStatusControls.tsx`): every Log in every state, and the desk one is written at, with its proof beside it.
//! `browser/admin_blog.rs` saves, previews, uploads and compares.

use leptos::prelude::*;
use serde::Deserialize;

use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::pages::{Answers, Drawn};

/// `ANNOUNCEMENT_DEFAULT_LIFETIME_DAYS` of `lib/sitewide-announcement.ts`.
const ANNOUNCED_DAYS: &str = "30";

#[derive(Deserialize, Default)]
struct Publishing {
    businesses: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct Logs {
    posts: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    slug: String,
    title: String,
    date: String,
    status: String,
    publish_at: Option<String>,
    announcement: bool,
    business: String,
    newsroom_only: bool,
}

#[derive(Deserialize)]
struct One {
    post: Post,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Post {
    title: String,
    slug: String,
    date: String,
    description: String,
    image: Option<String>,
    tags: Option<Vec<String>>,
    content: String,
    announcement: bool,
    business: String,
    announcement_expires_at: Option<String>,
    newsroom_only: bool,
    status: Option<String>,
    publish_at: Option<String>,
}

#[derive(Deserialize)]
struct Revisions {
    revisions: Vec<Revision>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    id: String,
    created_at: String,
    author_name: Option<String>,
    word_delta: i64,
}

const PUBLISHING: &str = "/api/admin/publishing";

/// `2026-12-01 09:30`, in UTC (`formatUtcMinute`).
fn utc_minute(at: &str) -> String {
    at.get(..16).map_or_else(String::new, |s| s.replace('T', " "))
}

pub(crate) fn list_asks(_: &Address) -> Vec<String> {
    desk::asks([PUBLISHING.to_owned(), "/api/admin/blog".to_owned()])
}

pub(crate) fn list(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let ts = use_t("log-drafts");
    let c = use_t("c-admin");
    let posts = answers.found::<Logs>(2).map(|of| of.posts);
    let names = answers.found::<Publishing>(1).unwrap_or_default().businesses;
    let filter = address.query("status").filter(|s| ["draft", "scheduled", "published"].contains(s)).unwrap_or("all");
    let new = localized("/admin/blog/new");
    let actions = view! { <a class="dk-btn dk-btn--primary" href=new.clone()>{icon(Icon::Plus, "size-4")} {t.s("new-post", "New Post")}</a> };
    let frame = Frame::of("/admin/blog").title(t.s("manage-blog-posts", "Manage Blog Posts")).actions(actions);
    let Some(posts) = posts else { return desk::page(address, answers, frame, desk::trouble()) };
    let count = |status: &str| posts.iter().filter(|p| status == "all" || p.status == status).count() as u64;
    let tabs = desk::tabs(
        ts.s("filter-label", "Filter Logs by status"),
        "/admin/blog",
        "status",
        filter,
        vec![
            ("all", ts.s("filter-all", "All").to_owned(), Some(count("all"))),
            ("draft", ts.s("filter-drafts", "Drafts").to_owned(), Some(count("draft"))),
            ("scheduled", ts.s("filter-scheduled", "Scheduled").to_owned(), Some(count("scheduled"))),
            ("published", ts.s("filter-published", "Published").to_owned(), Some(count("published"))),
        ],
    );
    let total = posts.len();
    let shown: Vec<Row> = posts.into_iter().filter(|p| filter == "all" || p.status == filter).collect();
    let body = if shown.is_empty() {
        let said = if total == 0 {
            t.s("no-blog-posts-found", "No blog posts found.")
        } else {
            ts.s("filter-empty", "No Logs with this status.")
        };
        view! {
            <div class="pb-blank pb-blank--page">
                <p class="pb-giant" aria-hidden="true">"Aa"</p>
                <p class="pb-shout">{said}</p>
                <a class="dk-btn dk-btn--primary" href=new>{icon(Icon::Plus, "size-4")} {t.s("new-post", "New Post")}</a>
            </div>
        }
        .into_any()
    } else {
        let rows = shown
            .into_iter()
            .map(|p| {
                let business =
                    names.iter().find(|b| b.0 == p.business).map_or("RMH Studios", |b| b.1.as_str()).to_owned();
                let mut meta = Vec::new();
                if p.announcement {
                    meta.push(format!("{business} · {}", t.s("blog-announcement-label", "Announcement")));
                }
                if p.newsroom_only {
                    meta.push(format!("{business} · {}", t.s("blog-newsroom-only-label", "Newsroom only")));
                }
                let (word, tone) = match p.status.as_str() {
                    "draft" => (ts.s("status-draft", "Draft"), Tone::Plain),
                    "scheduled" => (ts.s("status-scheduled", "Scheduled"), Tone::Warn),
                    _ => (ts.s("status-published", "Published"), Tone::Good),
                };
                let due = p.publish_at.filter(|_| p.status == "scheduled").map(|at| {
                    ts.with("status-scheduled-for", "for {{time}} UTC", &[("time", &utc_minute(&at))]).into_owned()
                });
                meta.extend(due);
                meta.push(p.date);
                meta.push(format!("/{}", p.slug));
                let edit = localized(&["/admin/blog/", &segment(&p.slug), "/edit"].concat());
                let delete = Act::new(
                    c.s("delete-post", "Delete Post"),
                    "DELETE",
                    href("/api/admin/blog", &[("slug", Some(&p.slug))]),
                )
                .ask(
                    c.s("delete-title", "Delete this post?"),
                    c.with("delete-confirm", "Deleting \"{{title}}\" cannot be undone.", &[("title", &p.title)]),
                )
                .danger()
                .done(c.with("delete-success", "Deleted blog post: {{slug}}.", &[("slug", &p.slug)]))
                .failed(c.s("delete-failed", "Failed to delete post"))
                .view();
                view! {
                    <li class="pb-log">
                        <div class="dk-rows__what">
                            <h2 class="pb-head" dir="auto"><a href=edit.clone()>{p.title}</a></h2>
                            <p class="dk-line dk-note">{desk::badge(word, tone)}<span>{meta.join(" · ")}</span></p>
                        </div>
                        <span class="dk-rows__do">
                            <a class="dk-btn" href=edit>{t.s("edit-post", "Edit Post")}</a>
                            {delete}
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

pub(crate) fn new_asks(_: &Address) -> Vec<String> {
    desk::asks([PUBLISHING.to_owned()])
}

pub(crate) fn edit_asks(address: &Address) -> Vec<String> {
    let slug = address.param("slug");
    desk::asks([
        PUBLISHING.to_owned(),
        href("/api/admin/blog", &[("slug", Some(slug))]),
        ["/api/admin/blog/", &segment(slug), "/revisions"].concat(),
    ])
}

pub(crate) fn new(address: &Address, answers: &Answers) -> Option<Drawn> {
    editor(address, answers, None)
}

pub(crate) fn edit(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A Log that is not there is React's, which says so.
    let post = answers.found::<One>(2)?.post;
    editor(address, answers, Some(post))
}

fn button(act: &'static str, words: &'static str, class: &'static str) -> impl IntoView {
    view! { <button type="button" class=class data-blog=act>{words}</button> }
}

fn editor(address: &Address, answers: &Answers, post: Option<Post>) -> Option<Drawn> {
    let t = use_t("c-admin");
    let ts = use_t("log-drafts");
    let names = answers.found::<Publishing>(1)?.businesses;
    let is_edit = post.is_some();
    let post = post.unwrap_or_default();
    // The saved state: none until it is first saved.
    let status =
        is_edit.then(|| post.status.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "published".to_owned()));
    let live = status.as_deref() == Some("published");
    let publish_at = post.publish_at.clone().unwrap_or_default();
    let said_status = match status.as_deref() {
        Some("scheduled") if !publish_at.is_empty() => ts
            .with("status-scheduled-for-long", "Scheduled for {{time}} UTC", &[("time", &utc_minute(&publish_at))])
            .into_owned(),
        Some("published") => ts.s("status-published", "Published").to_owned(),
        Some(_) => ts.s("status-draft", "Draft").to_owned(),
        None => ts.s("status-unsaved", "Not saved yet").to_owned(),
    };
    let controls = if live {
        view! {
            {button("unpublish", ts.s("unpublish", "Unpublish"), "dk-btn")}
            {button("published", ts.s("update", "Update"), "dk-btn dk-btn--primary")}
        }
        .into_any()
    } else {
        let reschedule = status.as_deref() == Some("scheduled");
        view! {
            {button("draft", ts.s("save-draft", "Save draft"), "dk-btn")}
            <button type="button" class="dk-btn" data-blog="schedule-open" aria-expanded="false" aria-controls="log-schedule">
                {icon(Icon::CalendarClock, "size-4")}
                {if reschedule { ts.s("reschedule", "Reschedule") } else { ts.s("schedule", "Schedule") }}
            </button>
            {button("published", ts.s("publish", "Publish"), "dk-btn dk-btn--primary")}
        }
        .into_any()
    };
    let back = view! { <a class="dk-btn dk-btn--quiet" href=localized("/admin/blog")>{t.s("back-to-admin-label", "Back to Admin")}</a> };
    let actions = view! {
        {back}
        <button type="button" class="dk-btn pb-preview-toggle" data-blog="preview-toggle" data-show=t.s("show-preview", "Show Preview") data-hide=t.s("hide-preview", "Hide Preview")>
            {t.s("show-preview", "Show Preview")}
        </button>
        <span class="dk-note" role="status">{said_status}</span>
        {controls}
    };
    let title = if is_edit {
        let name = [&post.title, &post.slug]
            .into_iter()
            .find(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| t.s("untitled", "Untitled").to_owned());
        t.with("editing-title", "Editing: {{title}}", &[("title", &name)]).into_owned()
    } else {
        t.s("new-blog-post", "New Blog Post").to_owned()
    };
    let today = || crate::dates::Moment::from_ms(crate::pages::create::now_ms()).iso()[..10].to_owned();
    let date = if post.date.is_empty() && !is_edit { today() } else { post.date.clone() };
    let required = || view! { <span class="pb-req" aria-hidden="true">" *"</span> };
    let text_field = |name: &'static str, label: &'static str, value: String, placeholder: String, needed: bool| {
        view! {
            <label class="dk-field">
                <span>{label} {needed.then(required)}</span>
                <input name=name required=needed dir="auto" value=value placeholder=placeholder />
            </label>
        }
    };
    let options = names
        .into_iter()
        .map(|(id, name)| {
            let on = id == post.business;
            view! { <option value=id selected=on>{name}</option> }
        })
        .collect_view();
    let description = post.description.clone();
    let content = post.content.clone();
    let schedule = (!live).then(|| {
        view! {
            <form class="dk-form" id="log-schedule" data-schedule="" hidden>
                <label class="dk-field">
                    <span>{ts.s("schedule-label", "Publish at (your time)")}</span>
                    <input type="datetime-local" name="publishAt" data-at=publish_at.clone() required />
                </label>
                <span class="dk-rows__do">
                    <button type="submit" class="dk-btn dk-btn--primary">{ts.s("schedule-confirm", "Schedule it")}</button>
                    {button("schedule-close", ts.s("schedule-cancel", "Cancel"), "dk-btn dk-btn--quiet")}
                </span>
            </form>
        }
    });
    let expires = post.announcement_expires_at.clone().unwrap_or_default();
    let again = post.announcement.then(|| {
        view! {
            <p class="dk-note" data-when="announcement">
                {t.s("announcement-reannounce-note", "Already announced. Switching this off and on again re-announces it to everyone.")}
            </p>
        }
    });
    let form = view! {
        <form class="dk-form" data-log="" novalidate="">
            <h2>{t.s("metadata", "Metadata")}</h2>
            <div class="dk-form__row">
                {text_field("title", t.s("title-label", "Title"), post.title.clone(), t.s("title-placeholder", "My Awesome Post").to_owned(), true)}
                <label class="dk-field">
                    <span>{t.s("slug-label", "Slug")} {required()}</span>
                    <input
                        name="slug"
                        required
                        dir="ltr"
                        pattern=r"[a-z0-9\-]+"
                        title=t.s("slug-title", "Only lowercase letters, numbers, and hyphens")
                        value=post.slug.clone()
                        placeholder="my-awesome-post"
                    />
                </label>
            </div>
            <div class="dk-form__row">
                <label class="dk-field">
                    <span>{t.s("date-label", "Date")}</span>
                    <input type="date" name="date" value=date />
                </label>
                {text_field("image", t.s("image-url-label", "Image URL"), post.image.clone().unwrap_or_default(), "/images/blog/cover.jpg".to_owned(), false)}
            </div>
            {text_field("tags", t.s("tags-label", "Tags (comma-separated)"), post.tags.clone().unwrap_or_default().join(", "), t.s("tags-placeholder", "devlog, gamedev, nextjs").to_owned(), false)}
            <label class="dk-field">
                <span>{t.s("description-label", "Description")} {required()}</span>
                <textarea name="description" required rows="3" dir="auto" placeholder=t.s("description-placeholder", "A short summary of the post...") prop:value=description.clone()>{description.clone()}</textarea>
            </label>
            <fieldset class="pb-set">
                <legend>{t.s("sitewide-announcement-legend", "Sitewide announcement")}</legend>
                <label class="dk-check">
                    <input type="checkbox" name="announcement" checked=post.announcement disabled=post.newsroom_only />
                    <span>
                        <b>{t.s("sitewide-announcement-label", "Announce this post")}</b>
                        <span class="dk-note">{t.s("sitewide-announcement-help", "Pops up once for every visitor and is pinned at the top of the feed.")}</span>
                    </span>
                </label>
                <div class="dk-form__row" data-when="announcement" hidden=!post.announcement>
                    <label class="dk-field">
                        <span>{t.s("announcement-business-label", "From business")}</span>
                        <select name="business">{options}</select>
                    </label>
                    <label class="dk-field">
                        <span>{t.s("announcement-expires-label", "Stop showing after")}</span>
                        <input type="datetime-local" name="expires" data-at=expires />
                        <span class="dk-note">
                            {t.with("announcement-expires-help", "Optional. When empty, it stops showing {{days}} days after it is announced.", &[("days", &ANNOUNCED_DAYS)])}
                        </span>
                    </label>
                </div>
                {again}
            </fieldset>
            <label class="dk-check">
                <input type="checkbox" name="newsroomOnly" checked=post.newsroom_only />
                <span>
                    <b>{t.s("newsroom-only-label", "RMH PMC newsroom only")}</b>
                    <span class="dk-note">
                        {t.s("newsroom-only-help", "Published only at /rmh-pmc/newsroom. It stays off the blog, library, RSS, sitemap, search and feed, and cannot be announced.")}
                    </span>
                </span>
            </label>
        </form>
    };
    let media = t.s("upload-media", "Upload image or video");
    let writing = view! {
        <div class="dk-form">
            <div class="dk-head">
                <label for="log-content"><b>{t.s("content-label", "Content")}</b> {required()}</label>
                <span class="dk-actions">
                    <label class="dk-btn pb-file">
                        {icon(Icon::Upload, "size-4")}
                        {t.s("upload-markdown", "Upload .md")}
                        <input type="file" class="sr-only" accept=".md,.markdown,.mdx,.txt,text/markdown,text/plain" data-blog-file="" aria-label=t.s("field-content-file", "Content file") />
                    </label>
                    <label class="dk-btn pb-file">
                        {icon(Icon::ImagePlus, "size-4")}
                        <span data-media-label="">{media}</span>
                        <input type="file" class="sr-only" accept="image/*,video/mp4,video/webm,video/quicktime" data-blog-media="" aria-label=media />
                    </label>
                </span>
            </div>
            <textarea id="log-content" class="pb-write" data-content="" rows="22" dir="auto" placeholder=t.s("content-placeholder", "Write your post in Markdown…") prop:value=content.clone()>{content.clone()}</textarea>
            <p class="dk-note">{t.s("media-hint", "A YouTube link also works: ![caption](https://youtu.be/…)")}</p>
            <div class="dk-note pb-meter" data-meter="" hidden>
                <label class="dk-check">
                    <span>{use_t("f-reading").s("draft-language", "Draft language")}</span>
                    <select>
                        <option value="en">{use_t("f-reading").s("lang-english", "English")}</option>
                        <option value="other">{use_t("f-reading").s("lang-other", "Other")}</option>
                    </select>
                </label>
                <div data-meter-said=""></div>
            </div>
        </div>
    };
    let revisions = is_edit.then(|| {
        let body = match answers.found::<Revisions>(3) {
            None => view! { <p class="dk-empty" role="alert">{ts.s("revisions-error", "Could not load the revisions.")}</p> }.into_any(),
            Some(of) if of.revisions.is_empty() => desk::empty(ts.s("revisions-empty", "No saved versions yet.")),
            Some(of) => {
                let rows = of
                    .revisions
                    .into_iter()
                    .map(|r| {
                        let author = r.author_name.unwrap_or_else(|| ts.s("revisions-unknown-author", "Unknown editor").to_owned());
                        let delta = if r.word_delta > 0 { format!("+{}", r.word_delta) } else { r.word_delta.to_string() };
                        view! {
                            <li>
                                <button type="button" class="pb-revision" data-revision=r.id aria-expanded="false">
                                    <span>{desk::when(&r.created_at)} " · " {author}</span>
                                    <span class="dk-note">{ts.with("revisions-word-delta", "{{delta}} words", &[("delta", &delta)])}</span>
                                </button>
                            </li>
                        }
                    })
                    .collect_view();
                view! { <ul class="dk-rows">{rows}</ul> }.into_any()
            }
        };
        desk::section(
            ts.s("revisions-heading", "Revisions"),
            view! {
                <p class="dk-note">{ts.s("revisions-help", "Every save that changes the text keeps a version. The latest 50 are kept.")}</p>
                {body}
            },
        )
    });
    let proof = view! {
        <aside class="pb-proof dk-sheet" data-proof="">
            <div class="dk-head">
                <h2>{t.s("live-preview", "Live Preview")}</h2>
                <button type="button" class="dk-btn" data-blog="refresh">{t.s("refresh", "Refresh")}</button>
            </div>
            <div data-proof-body="" data-untitled=t.s("untitled-post", "Untitled Post")>
                <p class="dk-note">{t.s("preview-hint", "Start typing to see the preview or click Refresh.")}</p>
                <button type="button" class="dk-btn" data-blog="refresh">{t.s("generate-initial-preview", "Generate Initial Preview")}</button>
            </div>
        </aside>
    };
    // Everything the script says.
    let desk_words = view! {
        <span
            hidden
            data-log-words=""
            data-edit=is_edit.then_some("")
            data-status=status.clone().unwrap_or_default()
            data-publish-at=publish_at.clone()
            data-back=localized("/admin/blog")
            data-imported=t.s("markdown-imported", "Imported {{name}}")
            data-import-failed=t.s("markdown-import-failed", "Could not read that file")
            data-media-failed=t.s("media-upload-failed", "Could not upload that file")
            data-uploading=t.s("uploading-media", "Uploading...")
            data-failed=t.s("failed-to-create-post", "Failed to create post")
            data-saved-unpublished=ts.s("saved-unpublished", "Unpublished. The Log is a draft again.")
            data-saved-scheduled=ts.s("saved-scheduled", "Scheduled. It goes out at the time you set.")
            data-saved-draft=ts.s("saved-draft", "Draft saved. Only admins can see it.")
            data-saved-published=ts.s("saved-published", "Saved. The Log is live.")
            data-too-soon=ts.s("schedule-too-soon", "Schedule at least 5 minutes ahead.")
            data-invalid=ts.s("schedule-invalid", "Pick a date and time within the next year.")
            data-restored=t.s("revision-restored", "Version restored in the editor. Save to make it current.")
            data-rev-error=ts.s("revision-error", "Could not load this version.")
            data-summary=ts.s("revision-summary", "Against the editor: lines added {{added}}, lines removed {{removed}}.")
            data-meta-differs=ts.s("revision-meta-differs", "The title, description or tags also differ from this version.")
            data-same=ts.s("revision-same-text", "The text is the same as in the editor.")
            data-diff-label=ts.s("revision-diff-label", "Line changes")
            data-diff-more=ts.s("revision-diff-more", "More changed lines not shown: {{more}}")
            data-restore=ts.s("revision-restore", "Restore this version")
            data-words=use_t("f-reading").s("word-count_other", "{{count}} words")
            data-minutes=use_t("f-reading").s("reading-time_other", "{{count}} min read")
            data-grade=use_t("f-reading").s("grade-level", "Grade {{grade}}")
            data-grade-hidden=use_t("f-reading").s("grade-hidden", "The grade level is only calculated for English, so it is hidden rather than shown wrong.")
            data-long=use_t("f-reading").s("long-sentences_other", "{{count}} sentences have {{n}} or more words")
            data-n-words=use_t("f-reading").s("n-words_other", "{{n}} words")
        ></span>
    };
    let frame = Frame::of("/admin/blog").title(title).actions(actions);
    let body = view! {
        <div class="pb-editor" data-blog-editor="">
            <div class="pb-editor__write">{schedule} {form} {writing} {revisions}</div>
            {proof}
            {desk_words}
        </div>
    };
    desk::page(address, answers, frame, body)
}
