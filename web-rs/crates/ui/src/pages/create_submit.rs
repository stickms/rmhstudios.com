//! /create/builds/submit, and `?edit=` (`create_.builds.submit.tsx`, `BuildForm.tsx`, `ScreenshotEditor.tsx`): the
//! shooting script. The form is four numbered scenes with a list of them beside it, and the press that saves stays at
//! the foot of the window.

use leptos::prelude::*;
use serde::Deserialize;

use super::office::{door, frame, signed_in};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::astray::{Kind, astray};
use crate::ui::button::{Size, Variant};

const TECHNOLOGIES: [&str; 23] = [
    "TypeScript",
    "JavaScript",
    "Python",
    "Rust",
    "Go",
    "Java",
    "React",
    "Next.js",
    "Vue",
    "Svelte",
    "Node.js",
    "Express",
    "PostgreSQL",
    "MongoDB",
    "Redis",
    "Prisma",
    "GraphQL",
    "Docker",
    "AWS",
    "Vercel",
    "Tailwind CSS",
    "Claude",
    "OpenAI",
];

#[derive(Deserialize)]
struct Categories {
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct Category {
    id: String,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Build {
    id: String,
    is_owner: bool,
    title: String,
    description: Option<String>,
    readme: Option<String>,
    repo_url: Option<String>,
    demo_url: Option<String>,
    thumbnail_url: Option<String>,
    thumbnail_alt: Option<String>,
    category: Option<Chosen>,
    game_id: Option<String>,
    technologies: Vec<String>,
    tags: Vec<String>,
    price: Option<i64>,
    visibility: String,
    screenshots: Vec<Shot>,
}

#[derive(Default, Deserialize)]
struct Chosen {
    id: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Shot {
    url: String,
    width: u32,
    height: u32,
    description: String,
}

fn editing(address: &Address) -> Option<&str> {
    address.query("edit")
}

pub(super) fn asks(_: &Address) -> Vec<String> {
    vec!["/api/user-builds/categories".to_owned()]
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    editing(address).map(|id| ["/api/user-builds/", &segment(id)].concat()).into_iter().collect()
}

fn scene(n: usize, id: &'static str, title: &'static str, inside: impl IntoView + 'static) -> impl IntoView {
    view! {
        <fieldset class="ss-scene" id=id>
            <legend>
                <span aria-hidden="true">{n}</span>
                <h2>{title}</h2>
            </legend>
            {inside}
        </fieldset>
    }
}

/// A removable word: a tag, sent with the form.
fn tag(name: String) -> impl IntoView + use<> {
    let remove = use_t("c-user-builds").with("remove-item", "Remove {{name}}", &[("name", &name)]).into_owned();
    view! {
        <li data-tag=name.clone()>
            <bdi data-word>{name.clone()}</bdi>
            <button type="button" data-untag aria-label=remove>{icon(Icon::X, "")}</button>
        </li>
    }
}

fn technology(name: String, on: bool) -> impl IntoView + use<> {
    view! {
        <label class="ss-chip">
            <input type="checkbox" name="tech" value=name.clone() checked=on/>
            <span><bdi data-word>{name}</bdi></span>
        </label>
    }
}

fn shot(at: usize, of: Shot) -> impl IntoView + use<> {
    let t = use_t("build-screenshots");
    let id = ["ss-shot-", &at.to_string()].concat();
    // The number is written by the browser, which moves them about.
    let label = t.s("description-label", "Description of screenshot {{position}}");
    let press = |attr: &'static str, mark: Icon, words: &'static str| {
        view! {
            <button type="button" class="ss-icon" data-shot-act=attr aria-label=words title=words>
                {icon(mark, "")}
            </button>
        }
    };
    view! {
        <li class="ss-shot" data-url=of.url.clone() data-width=of.width data-height=of.height>
            <img src=of.url.clone() alt="" width=of.width height=of.height loading="lazy" decoding="async"/>
            <label>
                <span data-position=label>{label.replace("{{position}}", &(at + 1).to_string())}</span>
                <textarea
                    name="shot"
                    id=id
                    rows="2"
                    maxlength="500"
                    dir="auto"
                    placeholder=t.s("description-placeholder", "What this screenshot shows")
                    inner_html=esc(&of.description)
                ></textarea>
                <small hidden data-missing>{t.s("description-required", "Describe this screenshot to save it.")}</small>
            </label>
            <span class="ss-shot__do">
                {press("up", Icon::ArrowUp, t.s("move-up", "Move up"))}
                {press("down", Icon::ArrowDown, t.s("move-down", "Move down"))}
                {press("delete", Icon::Trash2, t.s("delete-screenshot", "Delete screenshot"))}
            </span>
        </li>
    }
}

fn pictures(build: &Build, shots: Vec<Shot>, edit: bool) -> impl IntoView + use<> {
    let t = use_t("build-screenshots");
    let c = use_t("c-user-builds");
    let cover = build.thumbnail_url.clone().unwrap_or_default();
    let file = |name: &'static str, words: &'static str, label: &'static str| {
        view! {
            <label class="ss-file" data-slot="button" data-variant="default">
                {icon(Icon::ImagePlus, "")}
                <span>{words}</span>
                <input
                    type="file"
                    data-upload=name
                    accept="image/png,image/jpeg,image/webp,image/avif"
                    aria-label=label
                />
            </label>
        }
    };
    let count = shots.len();
    view! {
        <label class="ss-field">
            <span>{c.s("label-thumbnail-url", "Thumbnail URL")}</span>
            <input data-slot="input" name="thumbnailUrl" maxlength="500" value=cover.clone() placeholder="https://..."/>
        </label>
        <img
            class="ss-cover"
            src=(!cover.is_empty()).then(|| cover.clone())
            alt=c.s("thumbnail-preview", "Thumbnail preview")
            hidden=cover.is_empty()
        />
        {edit
            .then(|| {
                let words = if cover.is_empty() {
                    t.s("upload-cover", "Upload cover")
                } else {
                    t.s("replace-cover", "Replace cover")
                };
                view! {
                    <p class="ss-run">
                        {file("cover", words, t.s("cover-file", "Cover image file"))}
                        <small>{t.s("upload-limit", "Still images up to 5 MB.")}</small>
                    </p>
                }
            })}
        {(!edit)
            .then(|| {
                view! { <p class="of-note">{t.s("save-first", "Save the build first, then edit it to upload pictures.")}</p> }
            })}
        <label class="ss-field">
            <span>{t.s("cover-alt-label", "Cover description (optional)")}</span>
            <input
                data-slot="input"
                name="thumbnailAlt"
                maxlength="500"
                dir="auto"
                value=build.thumbnail_alt.clone().unwrap_or_default()
                placeholder=t.s("cover-alt-placeholder", "What the cover shows")
            />
            <small>
                {t.s(
                    "cover-alt-hint",
                    "Read aloud by screen readers wherever the cover appears. The title is used when empty.",
                )}
            </small>
        </label>
        {edit
            .then(|| {
                view! {
                    <section
                        class="ss-shots"
                        aria-labelledby="ss-shots"
                        data-ask=t.s("delete-title", "Delete this screenshot?")
                        data-ask-said=t.s("delete-body", "It leaves the build page when you save the list.")
                        data-ask-yes=t.s("delete", "Delete")
                    >
                        <h3 id="ss-shots">
                            {t.s("screenshots-heading", "Screenshots")} " "
                            <small data-shot-count=t.s("screenshots-count", "{{shown}} of {{max}}")>
                                <bdi>
                                    {t
                                        .s("screenshots-count", "{{shown}} of {{max}}")
                                        .replace("{{shown}}", &count.to_string())
                                        .replace("{{max}}", "8")}
                                </bdi>
                            </small>
                        </h3>
                        <p class="of-note" data-no-shots hidden={count > 0}>
                            {t.s("no-screenshots", "No screenshots yet. Add up to eight and describe each one.")}
                        </p>
                        <ol>
                            {shots.into_iter().enumerate().map(|(at, s)| shot(at, s)).collect_view()}
                        </ol>
                        <template data-blank-shot>{shot(0, Shot::default())}</template>
                        <p class="ss-run">
                            {file(
                                "shot",
                                t.s("add-screenshot", "Add screenshot"),
                                t.s("screenshot-file", "Screenshot image file"),
                            )}
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="primary"
                                class=Variant::Primary.class(Size::Default)
                                data-save-shots
                                hidden
                            >
                                {t.s("save", "Save screenshots")}
                            </button>
                        </p>
                        <p
                            class="of-said"
                            role="status"
                            data-shots-said
                            data-saved=t.s("saved", "Screenshots saved.")
                            data-describe=t.s("describe-all", "Describe every screenshot to save the list.")
                        ></p>
                    </section>
                }
            })}
    }
}

fn script(categories: Vec<Category>, mut build: Build, edit: bool, for_game: &str) -> AnyView {
    let t = use_t("c-user-builds");
    let shots = std::mem::take(&mut build.screenshots);
    let pictures = pictures(&build, shots, edit);
    let games = super::games::made_for();
    let game = build.game_id.clone().filter(|g| !g.is_empty()).unwrap_or_else(|| for_game.to_owned());
    let chosen = build.category.as_ref().map(|c| c.id.clone()).unwrap_or_default();
    let held = if edit { build.visibility.clone() } else { "PUBLIC".to_owned() };
    let custom = build.technologies.iter().filter(|t| !TECHNOLOGIES.contains(&t.as_str()));
    let technologies = TECHNOLOGIES
        .iter()
        .map(|name| ((*name).to_owned(), build.technologies.iter().any(|t| t == name)))
        .chain(custom.map(|name| (name.clone(), true)))
        .map(|(name, on)| technology(name, on))
        .collect_view();
    let seen = |value: &'static str| {
        let (mark, words) = super::create_manage::visibility(value);
        view! {
            <label class="ss-chip">
                <input type="radio" name="visibility" value=value checked={value == held}/>
                <span>{icon(mark, "")} {words}</span>
            </label>
        }
    };
    let price = build.price.filter(|p| *p > 0).map(|p| p.to_string()).unwrap_or_default();
    let tags = build.tags.clone();
    let count = t.count("tags-count", "{{count}}/10 tags", "{{count}}/10 tags", tags.len()).into_owned();
    let story = view! {
        <label class="ss-field">
            <span>{t.s("label-title", "Title")}</span>
            <input
                data-slot="input"
                name="title"
                required
                minlength="5"
                maxlength="100"
                dir="auto"
                value=build.title.clone()
                placeholder=t.s("placeholder-title", "My Awesome Project")
            />
        </label>
        <label class="ss-field">
            <span>{t.s("label-description", "Description")}</span>
            <textarea
                name="description"
                required
                minlength="10"
                maxlength="500"
                rows="3"
                dir="auto"
                placeholder=t.s("placeholder-description", "A brief description of your project...")
                inner_html=esc(build.description.as_deref().unwrap_or_default())
            ></textarea>
        </label>
        <label class="ss-field">
            <span>{t.s("label-readme", "README (Markdown)")}</span>
            <textarea
                name="readme"
                rows="8"
                maxlength="50000"
                dir="auto"
                inner_html=esc(build.readme.as_deref().unwrap_or_default())
            ></textarea>
        </label>
    };
    let kind = view! {
        <div class="ss-two">
            <label class="ss-field">
                <span>{t.s("label-category", "Category")}</span>
                <select data-slot="select" name="categoryId">
                    <option value="">{t.s("select-category", "Select a category...")}</option>
                    {categories
                        .into_iter()
                        .map(|c| {
                            let on = c.id == chosen;
                            view! { <option value=c.id selected=on>{c.name}</option> }
                        })
                        .collect_view()}
                </select>
            </label>
            <label class="ss-field">
                <span>{t.s("label-made-for", "Made for (optional)")}</span>
                <select data-slot="select" name="gameId">
                    <option value="">{t.s("made-for-none", "Not made for a particular game")}</option>
                    {games
                        .into_iter()
                        .map(|(id, title)| view! { <option value=id selected={id == game}>{title}</option> })
                        .collect_view()}
                </select>
                <small>{t.s("made-for-hint", "Public builds appear in that game’s Workshop.")}</small>
            </label>
        </div>
        <fieldset class="ss-set">
            <legend>{t.s("label-technologies", "Technologies")}</legend>
            <div class="ss-chips" data-techs>{technologies}</div>
            <template data-blank-tech>{technology(String::new(), true)}</template>
            <div class="ss-add">
                <input
                    data-slot="input"
                    data-new-tech
                    maxlength="50"
                    placeholder=t.s("placeholder-custom-tech", "Add custom technology...")
                    aria-label=t.s("placeholder-custom-tech", "Add custom technology...")
                />
                <button type="button" data-slot="button" class=Variant::Default.class(Size::Default) data-add-tech>
                    {t.s("add-technology", "Add technology")}
                </button>
            </div>
        </fieldset>
        <fieldset class="ss-set">
            <legend>{t.s("label-tags", "Tags")}</legend>
            <ul class="ss-tags" data-tags data-remove=t.s("remove-item", "Remove {{name}}")>
                {tags.into_iter().map(tag).collect_view()}
            </ul>
            <template data-blank-tag>{tag(String::new())}</template>
            <div class="ss-add">
                <input
                    data-slot="input"
                    data-new-tag
                    minlength="3"
                    maxlength="30"
                    placeholder=t.s("placeholder-tag", "Add a tag...")
                    aria-label=t.s("placeholder-tag", "Add a tag...")
                    aria-describedby="ss-tag-hint"
                />
                <button type="button" data-slot="button" class=Variant::Default.class(Size::Default) data-add-tag>
                    {t.s("add-tag", "Add tag")}
                </button>
            </div>
            <small id="ss-tag-hint">
                <span data-tag-count=t.s("tags-count_other", "{{count}}/10 tags") dir="auto">{count}</span>
                " · "
                {t.s("tag-min", "At least 3 characters each.")}
            </small>
        </fieldset>
        <div class="ss-two">
            <label class="ss-field">
                <span>{t.s("label-repo-url", "Repository URL")}</span>
                <input
                    data-slot="input"
                    type="url"
                    name="repoUrl"
                    maxlength="500"
                    value=build.repo_url.clone().unwrap_or_default()
                    placeholder="https://github.com/..."
                />
            </label>
            <label class="ss-field">
                <span>{t.s("label-demo-url", "Demo URL")}</span>
                <input
                    data-slot="input"
                    type="url"
                    name="demoUrl"
                    maxlength="500"
                    value=build.demo_url.clone().unwrap_or_default()
                    placeholder="https://..."
                />
            </label>
        </div>
    };
    let release = view! {
        <label class="ss-field">
            <span>{t.s("label-price", "Price (coins)")}</span>
            <input
                data-slot="input"
                type="number"
                name="price"
                min="0"
                max="1000000"
                step="1"
                inputmode="numeric"
                value=price
                placeholder=t.s("placeholder-price", "0 (free)")
            />
            <small>
                {t.s(
                    "price-description",
                    "Charge coins to unlock the README, source, and demo. Leave 0 to keep it free. A 10% platform fee applies to sales.",
                )}
            </small>
        </label>
        <fieldset class="ss-set">
            <legend>{t.s("label-visibility", "Visibility")}</legend>
            <div class="ss-chips">{seen("PUBLIC")} {seen("UNLISTED")} {seen("PRIVATE")}</div>
        </fieldset>
    };
    let names = [
        ("ss-story", t.s("scene-story", "The story")),
        ("ss-details", t.s("scene-details", "The details")),
        ("ss-pictures", t.s("scene-pictures", "The pictures")),
        ("ss-release", t.s("scene-release", "The release")),
    ];
    let save = if edit { t.s("update-build", "Update Build") } else { t.s("save-build", "Save Build") };
    view! {
        <div class="ss-floor">
            <nav class="ss-rail" aria-label=t.s("scenes", "Sections of the form")>
                <ol>
                    {names
                        .map(|(id, words)| view! { <li><a href=["#", id].concat()>{words}</a></li> })}
                </ol>
                {(!edit)
                    .then(|| {
                        let u = use_t("user-builds");
                        view! {
                            <div class="ss-cli">
                                <h2>{u.s("prefer-the-cli", "Prefer the CLI?")}</h2>
                                <p>
                                    {u.s("cli-description-v2", "You can also publish builds directly from the terminal with RMH Code.")}
                                </p>
                                <code dir="ltr">"rmhcode push-build"</code>
                            </div>
                        }
                    })}
            </nav>
            <form
                class="ss-script"
                data-build=build.id.clone()
                data-upload-failed=use_t("build-screenshots").s("upload-failed", "The picture could not be uploaded.")
                data-failed=t.s("failed-to-save", "Failed to save build")
            >
                {scene(1, "ss-story", names[0].1, story)}
                {scene(2, "ss-details", names[1].1, kind)}
                {scene(3, "ss-pictures", names[2].1, pictures)}
                {scene(4, "ss-release", names[3].1, release)}
                <div class="ss-save">
                    <p class="of-said" role="alert" data-said></p>
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="primary"
                        class=Variant::Primary.class(Size::Default)
                    >
                        {save}
                    </button>
                </div>
            </form>
        </div>
    }
    .into_any()
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("user-builds");
    let edit = editing(address);
    let title = match edit {
        Some(_) => t.s("edit-build", "Edit Build"),
        None => t.s("submit-a-build", "Submit a Build"),
    };
    let back = match edit {
        Some(_) => ("/create/builds/manage", t.s("back-to-my-builds", "Back to My Builds")),
        None => ("/create/builds", t.s("back-to-builds", "Back to Builds")),
    };
    let refused = |kind: Kind, title: &'static str, said: &'static str| {
        let back = (localized("/create/builds/manage"), t.s("back-to-my-builds", "Back to My Builds").to_owned());
        astray(kind, title, said, Some(back))
    };
    let mut status = 200;
    let body = if !signed_in() {
        door("/create/builds/submit", t.s("sign-in-required", "Sign In Required"), None, t.s("sign-in", "Sign In"))
    } else if early() {
        view! { <Waiting count=4 class="ss-script" height="9rem"/> }.into_any()
    } else {
        let categories: Categories = answers.found(0)?;
        let for_game = address.query("forGame").unwrap_or_default();
        match edit {
            None => script(categories.categories, Build::default(), false, for_game),
            Some(_) => match answers.said::<Build>(1)? {
                Said::Found(build) if build.is_owner => script(categories.categories, build, true, for_game),
                Said::Found(_) => {
                    status = 403;
                    let closed = use_t("c-ui").s("astray-closed-title", "Closed to you");
                    let said = use_t("c-user-builds").s("not-yours", "You do not have permission to edit this build.");
                    refused(Kind::Closed, closed, said)
                }
                Said::Missing => {
                    status = 404;
                    let said = use_t("c-ui").s("astray-missing-body", "It may have moved or been removed.");
                    refused(Kind::Missing, use_t("build-insights").s("not-found-title", "Build not found"), said)
                }
            },
        }
    };
    let head = Head {
        title: "Submit a build | RMH Studios".to_owned(),
        description: "Publish a build on RMH Studios with its title, link and pictures, for anyone to open.".to_owned(),
        path: "/create/builds/submit".to_owned(),
        noindex: true,
        ..Head::default()
    };
    Some(drawn(frame("ss-page", title, Some(back), None, body))?.with_head(head).with_status(status))
}
