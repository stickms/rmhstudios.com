//! The two walls of packs (`app/routes/_site/emoji-packs.tsx`, `components/party/PacksPage.tsx`): emoji and sticker
//! packs, and RMH Box prompt packs. `browser/packs.rs` installs, makes and removes, and asks for the body again after.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Size, Variant};
use crate::viewer::use_user;

const FIELD: &str = "pk-field";
const MAX_ITEMS: usize = 100;

fn frame(title: &'static str, about: &'static str, body: impl IntoView + 'static) -> impl IntoView {
    let ems = crate::layout::poster(title);
    view! {
        <div data-slot="site-main-column" class="pk w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="pk-head">
                <h1 style=ems>{title}</h1>
                <p>{about}</p>
            </header>
            {body}
        </div>
    }
}

/// A hue of a pack's own, from its name.
fn hue(name: &str) -> u32 {
    name.chars().fold(17u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c))) % 360
}

// ---- emoji and sticker packs ----------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Emoji {
    id: String,
    slug: String,
    name: String,
    description: Option<String>,
    cover_url: Option<String>,
    #[serde(default)]
    kind: String,
    item_count: usize,
    subscriber_count: usize,
    owner: Owner,
    #[serde(default)]
    subscribed: Option<bool>,
}

#[derive(Deserialize)]
struct Owner {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Browse {
    packs: Vec<Emoji>,
}

#[derive(Deserialize, Default)]
struct Mine {
    #[serde(default)]
    owned: Vec<Emoji>,
    #[serde(default)]
    installed: Vec<Emoji>,
}

pub fn emoji_asks(_: &Address) -> Vec<String> {
    vec!["/api/emoji-packs".into()]
}

pub fn emoji_member_asks(_: &Address) -> Vec<String> {
    vec!["/api/emoji-packs/installed".into()]
}

/// The part is only asked for by a member.
pub fn emoji_part_asks(address: &Address) -> Vec<String> {
    let mut asks = emoji_asks(address);
    asks.extend(emoji_member_asks(address));
    asks
}

fn owned(pack: &Emoji) -> impl IntoView + use<> {
    let t = use_t("feed");
    let shortcode = t.s("pack-shortcode-placeholder", "shortcode");
    let full = pack.item_count >= MAX_ITEMS;
    let count =
        t.with("pack-item-count", "{{count}} / {{max}} items", &[("count", &pack.item_count), ("max", &MAX_ITEMS)]);
    view! {
        <li class="pk-own" data-slug=pack.slug.clone() data-kind=pack.kind.clone()>
            <h3><bdi>{pack.name.clone()}</bdi></h3>
            <p class="pk-quiet">{count.into_owned()}</p>
            <div class="pk-add">
                <input class=FIELD data-slot="input" name="shortcode" maxlength="32" placeholder=shortcode aria-label=shortcode autocomplete="off" />
                <label class=format!("{} pk-file", Variant::Default.class(Size::Default)) data-slot="button" data-off=full.then_some("")>
                    {icon(Icon::Upload, "")}
                    <span>{t.s("pack-add-item", "Add image")}</span>
                    <input type="file" class="sr-only" accept="image/png,image/webp,image/gif,image/jpeg" disabled=full />
                </label>
            </div>
            <p class="pk-quiet">{t.s("pack-pending-note", "New and edited packs are reviewed before other people can install them.")}</p>
        </li>
    }
}

fn tile(pack: &Emoji, installed: bool) -> impl IntoView + use<> {
    let t = use_t("feed");
    let owner = pack.owner.name.clone().unwrap_or_else(|| "someone".into());
    let counts = t
        .count(
            "pack-counts",
            "{{items}} item \u{b7} {{subs}} installs",
            "{{items}} items \u{b7} {{subs}} installs",
            pack.item_count,
        )
        .replace("{{items}}", &pack.item_count.to_string())
        .replace("{{subs}}", &pack.subscriber_count.to_string());
    let letter = pack.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    view! {
        <li class="pk-tile" style=format!("--h:{}", hue(&pack.name)) data-slug=pack.slug.clone()>
            <span class="pk-cover" aria-hidden="true">
                {match &pack.cover_url {
                    Some(url) => view! { <img src=url.clone() alt="" loading="lazy" decoding="async" /> }.into_any(),
                    None => view! { <b>{format!(":{letter}:")}</b> }.into_any(),
                }}
            </span>
            <div class="pk-words">
                <h3><bdi>{pack.name.clone()}</bdi></h3>
                <p class="pk-quiet">{t.with("pack-by", "by {{name}}", &[("name", &owner)]).into_owned()}</p>
                {pack.description.clone().filter(|d| !d.is_empty()).map(|d| view! { <p class="pk-about" dir="auto">{d}</p> })}
                <p class="pk-quiet">{counts}</p>
            </div>
            <button
                type="button"
                data-slot="button"
                data-variant=if installed { "default" } else { "primary" }
                class=if installed { Variant::Default } else { Variant::Primary }.class(Size::Default)
                data-act="install"
                aria-pressed=installed.to_string()
            >
                {installed.then(|| icon(Icon::Check, ""))}
                <span>{if installed { t.s("pack-installed", "Installed") } else { t.s("pack-install", "Install") }}</span>
            </button>
        </li>
    }
}

/// A place on the wall that no pack holds yet.
fn open_tile() -> impl IntoView {
    view! {
        <li class="pk-tile pk-tile--open" aria-hidden="true">
            <span class="pk-cover"><b>":?:"</b></span>
            <p class="pk-quiet">{use_t("feed").s("pack-open-slot", "Open place")}</p>
        </li>
    }
}

/// The first place of an empty wall, with the way to fill it.
fn first_tile(signed_in: bool) -> impl IntoView {
    let t = use_t("feed");
    let (hint, to, label) = if signed_in {
        (
            t.s("no-packs-hint-2", "Be the first to publish one. Members can build packs above."),
            "#pk-name".to_owned(),
            t.s("pack-name-first", "Name the first pack"),
        )
    } else {
        (
            t.s("no-packs-hint-out", "Members build packs. Sign in to make the first one."),
            localized("/login?callbackURL=%2Femoji-packs"),
            use_t("common").s("sign-in", "Sign in"),
        )
    };
    view! {
        <li class="pk-tile pk-first">
            <span class="pk-cover" aria-hidden="true"><b>":?:"</b></span>
            <p class="pk-title">{t.s("no-packs-title", "No packs yet")}</p>
            <p>{hint}</p>
            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=to>{label}</a>
        </li>
    }
}

fn emoji_body(browse: &Browse, mine: &Mine) -> impl IntoView + use<> {
    let t = use_t("feed");
    let name = t.s("pack-name-placeholder", "New pack name");
    let tiles = browse
        .packs
        .iter()
        .map(|p| tile(p, p.subscribed.unwrap_or_else(|| mine.installed.iter().any(|i| i.id == p.id))))
        .collect_view();
    let own = mine.owned.iter().map(owned).collect_view();
    let signed_in = use_user().is_some();
    let none = browse.packs.is_empty();
    // The wall is never less than two rows: the first place of an empty one is four places large.
    let open = if none { 5 } else { 6usize.saturating_sub(browse.packs.len()) };
    let yours = signed_in.then(|| view! {
        <section class="pk-yours">
            <h2>{t.s("your-packs", "Your packs")}</h2>
            <form class="pk-new" data-new="" novalidate="">
                <input id="pk-name" class=FIELD data-slot="input" name="name" maxlength="60" placeholder=name aria-label=name />
                <button type="submit" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) disabled="">
                    {icon(Icon::Plus, "")}
                    {t.s("pack-create", "Create pack")}
                </button>
            </form>
            <a class="pk-upsell" hidden="" href=localized("/store?tab=membership&feature=sticker-packs")>
                {icon(Icon::Sparkles, "")}
                <span>{t.s("pack-upsell-2", "Building packs is a membership feature. See what else a membership unlocks.")}</span>
            </a>
            {(!mine.owned.is_empty()).then(|| view! { <ul class="pk-owned">{own}</ul> })}
        </section>
    });
    view! {
        {yours}
        <section>
            <h2>{t.s("browse-packs", "Browse packs")}</h2>
            <ul class="pk-wall">
                {none.then(|| first_tile(signed_in))}
                {tiles}
                {(0..open).map(|_| open_tile()).collect_view()}
            </ul>
        </section>
    }
}

pub fn emoji(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let browse: Browse = answers.found(0)?;
    let mine: Mine = if use_user().is_some() { answers.found(1)? } else { Mine::default() };
    let view = frame(
        t.s("emoji-packs-title", "Emoji & sticker packs"),
        t.s("emoji-packs-intro-2", "Install a pack and its emoji work everywhere, in posts, comments, messages and reactions. Installing is free for everyone; building a pack needs a membership."),
        view! { <div class="pk-body" data-packs="emoji" data-part="/api/rs/packs-emoji">{emoji_body(&browse, &mine)}</div> },
    );
    Some(
        drawn(view)?.with_head(Head {
            title: "Emoji & sticker packs".into(),
            description:
                "Browse emoji and sticker packs made by the community, install the ones you like, and build your own."
                    .into(),
            path: address.path.to_string(),
            ..Head::default()
        }),
    )
}

pub fn emoji_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(emoji_body(&answers.found(0)?, &answers.found(1)?))
}

// ---- prompt packs ----------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prompts {
    id: String,
    code: String,
    name: String,
    game: String,
    prompt_count: usize,
    featured: bool,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    moderated: bool,
    mine: bool,
    author: Option<Author>,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct Shelves {
    featured: Vec<Prompts>,
    recent: Vec<Prompts>,
    mine: Vec<Prompts>,
}

pub fn box_asks(_: &Address) -> Vec<String> {
    vec!["/api/rmhbox/packs".into()]
}

fn game_word(game: &str) -> &'static str {
    let t = use_t("more-packs");
    match game {
        "identity-crisis" => t.s("game-identity-crisis", "Identity Crisis"),
        "human-keyboard" => t.s("game-human-keyboard", "Human Keyboard"),
        _ => t.s("game-wit-war", "Wit War"),
    }
}

fn entries(pack: &Prompts) -> String {
    let author =
        pack.author.as_ref().and_then(|a| a.name.clone().or_else(|| a.handle.clone())).unwrap_or_else(|| "?".into());
    let n = pack.prompt_count;
    let said = match pack.game.as_str() {
        "identity-crisis" => use_t("more-packs").count(
            "entries-identity-crisis",
            "{{count}} identity by {{author}}",
            "{{count}} identities by {{author}}",
            n,
        ),
        "human-keyboard" => use_t("more-packs").count(
            "entries-human-keyboard",
            "{{count}} sentence by {{author}}",
            "{{count}} sentences by {{author}}",
            n,
        ),
        _ => {
            use_t("f-party").count("pack-meta", "{{count}} prompt by {{author}}", "{{count}} prompts by {{author}}", n)
        }
    };
    said.replace("{{author}}", &author)
}

fn ticket(pack: &Prompts, signed_in: bool, admin: bool) -> impl IntoView + use<> {
    let t = use_t("f-party");
    let act = |act: &'static str, mark: Icon, label: &'static str| {
        view! {
            <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) data-act=act>
                {icon(mark, "")}
                {label}
            </button>
        }
    };
    let known = ["wit-war", "identity-crisis", "human-keyboard"].contains(&pack.game.as_str());
    view! {
        <li class="pk-ticket" style=format!("--h:{}", hue(&pack.name)) data-id=pack.id.clone() data-featured=pack.featured.to_string() data-hidden=pack.hidden.to_string()>
            <div class="pk-stub">
                <code dir="ltr">{pack.code.clone()}</code>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="copy"
                    data-copy=pack.code.clone()
                >
                    {icon(Icon::Copy, "")}
                    {t.s("copy-code", "Copy code")}
                </button>
            </div>
            <div class="pk-words">
                <h3 dir="auto">{pack.name.clone()}</h3>
                <p class="pk-quiet">
                    {if known { game_word(&pack.game).to_owned() } else { pack.game.clone() }} " \u{b7} " <bdi>{entries(pack)}</bdi>
                </p>
                <p class="pk-flags">
                    {pack.featured.then(|| view! { <span>{icon(Icon::Star, "")} {t.s("featured", "Featured")}</span> })}
                    {pack.hidden.then(|| view! { <span class="pk-bad">{icon(Icon::EyeOff, "")} {t.s("hidden", "Hidden")}</span> })}
                    {pack.moderated.then(|| view! { <span class="pk-bad">{use_t("pack-reports").s("removed-line", "Removed by a moderator")}</span> })}
                </p>
                <div class="pk-acts">
                    {(signed_in && !pack.mine).then(|| act("report", Icon::Flag, t.s("report", "Report")))}
                    {(pack.mine || admin).then(|| act("delete", Icon::Trash2, t.s("delete", "Delete")))}
                    {(admin && !pack.moderated)
                        .then(|| {
                            view! {
                                {act("feature", Icon::Star, if pack.featured { t.s("unfeature", "Unfeature") } else { t.s("feature", "Feature") })}
                                {act("hide", Icon::EyeOff, if pack.hidden { t.s("unhide", "Unhide") } else { t.s("hide", "Hide") })}
                            }
                        })}
                </div>
            </div>
        </li>
    }
}

fn shelves(found: &Shelves) -> impl IntoView + use<> {
    let t = use_t("f-party");
    let user = use_user();
    let signed_in = user.is_some();
    let admin = user.is_some_and(|u| u.is_admin);
    let shelf = |title: &'static str, packs: &[Prompts], empty: &'static str, class: &'static str| {
        let rows = packs.iter().map(|p| ticket(p, signed_in, admin)).collect_view();
        view! {
            <section class=class>
                <h2>{title}</h2>
                {if packs.is_empty() {
                    view! { <p class="pk-quiet">{empty}</p> }.into_any()
                } else {
                    view! { <ul class="pk-tickets">{rows}</ul> }.into_any()
                }}
            </section>
        }
    };
    view! {
        {signed_in.then(|| shelf(t.s("mine", "Your packs"), &found.mine, t.s("mine-empty", "You have not made a pack yet."), "pk-shelf"))}
        {shelf(t.s("featured-shelf", "Featured packs"), &found.featured, t.s("featured-empty", "Nothing featured yet."), "pk-shelf pk-shelf--featured")}
        {shelf(t.s("community", "Community packs"), &found.recent, t.s("community-empty", "No community packs yet."), "pk-shelf")}
    }
}

fn desk() -> impl IntoView {
    let t = use_t("f-party");
    let more = use_t("more-packs");
    let name = t.s("name-ph", "Pack name");
    let lines = more.s("lines-label", "Lines, one per line");
    view! {
        <form class="pk-desk" data-pk-desk="" novalidate="">
            <h2>{icon(Icon::Sparkles, "")} {t.s("new-pack", "Make a pack")}</h2>
            <input class=FIELD data-slot="input" name="name" dir="auto" maxlength="60" placeholder=name aria-label=name />
            <label>
                <span>{more.s("game-label", "Game")}</span>
                <select class=FIELD data-slot="select" name="game">
                    <option value="wit-war">{game_word("wit-war")}</option>
                    <option value="identity-crisis">{game_word("identity-crisis")}</option>
                    <option value="human-keyboard">{game_word("human-keyboard")}</option>
                </select>
            </label>
            <p class="pk-quiet" data-help="">{more.s("help-wit-war", "One prompt per line, 8 to 120 characters. Players write funny answers to them.")}</p>
            <textarea class=FIELD data-slot="textarea" name="lines" rows="8" dir="auto" aria-label=lines placeholder=t.s("prompts-ph", "One prompt per line, e.g. The worst thing to say at a job interview")></textarea>
            <p class="pk-count" aria-live="polite">
                <b data-usable="">"0"</b>
                <span data-need="">
                    {more
                        .count("usable-count", "{{count}} usable line (need {{min}} to {{max}})", "{{count}} usable lines (need {{min}} to {{max}})", 0)
                        .replace("{{min}}", "12")
                        .replace("{{max}}", "60")}
                </span>
            </p>
            <div data-checks=""></div>
            <button type="submit" data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) disabled="">
                {t.s("publish", "Publish pack")}
            </button>
            <p class="pk-quiet">{t.s("report-desc", "Packs with several reports are hidden until a moderator reviews them.")}</p>
        </form>
    }
}

pub fn boxes(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-party");
    let found: Shelves = answers.found(0)?;
    let signed_in = use_user().is_some();
    let title = t.s("packs-title-v2", "RMH Box prompt packs");
    let about = use_t("more-packs").s("page-desc", "Write prompts, identities or sentences for Wit War, Identity Crisis or Human Keyboard, share the code, and the host picks it in the lobby game settings.");
    let back = ["/login?callbackURL=", &segment("/rmhbox-packs")].concat();
    let view = frame(
        title,
        about,
        view! {
            <div class="pk-body pk-box" data-packs="box">
                {if signed_in {
                    desk().into_any()
                } else {
                    view! { <p class="pk-desk pk-desk--shut"><a href=localized(&back)>{t.s("sign-in", "Sign in to make and report packs.")}</a></p> }.into_any()
                }}
                <div class="pk-shelves" data-shelves="" data-part="/api/rs/packs-box">{shelves(&found)}</div>
            </div>
        },
    );
    Some(
        drawn(view)?.with_head(Head {
            title: "RMH Box Prompt Packs | RMH Studios".into(),
            description:
                "Community-made Wit-War prompt packs. Write your own, share the code and play it in an RMH Box lobby."
                    .into(),
            path: address.path.to_string(),
            ..Head::default()
        }),
    )
}

pub fn box_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(shelves(&answers.found(0)?))
}
