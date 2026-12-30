//! /settings and the frame every settings page shares (`app/routes/_site/settings/`, `lib/settings-nav.ts`), drawn as a
//! mixing desk: each destination is a channel strip, the groups are its buses, and on a setting's own page the bank of
//! channels stands beside it. What a control does is in `browser/settings.rs`.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::calc::html::esc;
use crate::i18n::{LOCALES, T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::{User, use_user};

/// One channel of the desk. `id` is React's (`SETTINGS_DESTINATIONS`), in React's order.
struct Channel {
    id: &'static str,
    to: &'static str,
    /// 0 look, 1 content, 2 account.
    bus: u8,
    icon: Icon,
    label: (&'static str, &'static str),
    hint: (&'static str, &'static str),
    /// Words people type that are on neither line.
    keywords: &'static str,
    member: bool,
}

macro_rules! channel {
    ($id:literal, $to:literal, $bus:literal, $icon:expr, $member:literal, $label:expr, $hint:expr, $words:literal) => {
        Channel {
            id: $id,
            to: $to,
            bus: $bus,
            icon: $icon,
            member: $member,
            label: $label,
            hint: $hint,
            keywords: $words,
        }
    };
}

#[rustfmt::skip]
const CHANNELS: &[Channel] = &[
    channel!("appearance", "/settings/appearance", 0, Icon::Palette, false, ("settings-nav-appearance", "Appearance & accessibility"),
        ("settings-nav-appearance-hint-motion", "Theme, text, colour vision, motion, data saver and captions"),
        "dark mode light night day dyslexia font readable text size spacing colorblind motion still data saver captions subtitles week numbers"),
    channel!("themes", "/settings/themes", 0, Icon::Paintbrush, false, ("settings-nav-themes", "Theme studio"),
        ("settings-nav-themes-hint", "Author your own theme, or browse ones people made"),
        "custom theme create palette accent marketplace publish"),
    channel!("layout", "/settings/layout", 0, Icon::SlidersHorizontal, false, ("settings-nav-layout", "Sidebar"),
        ("settings-nav-layout-hint", "Move places and groups in the sidebar, or take out the ones you do not use"),
        "layout nav navigation rail arrange customize reorder hide tabs order places desktop"),
    channel!("notifications", "/settings/notifications", 0, Icon::Bell, true, ("settings-nav-notifications", "Notifications"),
        ("settings-nav-notifications-hint", "What notifies you and how, quiet hours, bedtime and your calendar feed"),
        "push email mute silence dnd schedule likes follows mentions bedtime ics google calendar apple outlook subscribe feed office hours availability poll find a time"),
    channel!("keyboard", "/settings/keyboard", 0, Icon::Keyboard, false, ("settings-nav-keyboard", "Keyboard"),
        ("settings-nav-keyboard-hint", "The keyboard shortcuts, changing them and turning the single-key ones off"),
        "shortcuts hotkeys keys remap rebind accessibility speech voice switch single character alt option turn off change"),
    channel!("content", "/settings/content", 1, Icon::LayoutDashboard, true, ("settings-nav-content", "Content preferences"),
        ("settings-nav-content-hint", "What your feed shows, and when old posts move to your recycle bin"),
        "what the feed shows you and why algorithm ranking sensitive muted tags interests"),
    channel!("trash", "/trash", 1, Icon::Trash2, true, ("settings-nav-trash", "Trash"),
        ("settings-nav-trash-hint", "Posts you deleted, to restore or remove for good"),
        "deleted recycle bin restore undelete bulk cleanup purge clear out"),
    channel!("profile", "/settings/profile", 2, Icon::User, true, ("settings-nav-profile", "Edit profile"),
        ("settings-nav-profile-hint", "Name, bio and avatar, cosmetics, profile links and birthday"),
        "bio avatar banner handle username display cosmetics badge frame rel me verify website link"),
    channel!("security", "/settings/security", 2, Icon::KeyRound, true, ("settings-nav-security", "Security"),
        ("settings-nav-security-hint", "Sign-in methods, passkeys, sessions and account standing"),
        "password login 2fa sign in devices logout revoke forgot reset strike ban suspended appeal moderation warning status"),
    channel!("cloud-saves", "/settings/cloud-saves", 2, Icon::CloudUpload, true, ("settings-nav-cloud-saves", "Cloud saves"),
        ("settings-nav-cloud-saves-hint", "Game saves kept with your account, to back up or restore"),
        "game save backup restore download snapshot history progress void breaker neon driftway balatro back up earlier versions"),
    channel!("replays", "/settings/replays", 2, Icon::Clapperboard, true, ("settings-nav-replays", "Replays"),
        ("settings-nav-replays-hint", "Your saved game runs, and who can watch them"),
        "replay run recording ghost speedrun proof lights out slice it visibility public unlisted delete saved make public"),
    channel!("blocked", "/settings/blocked", 2, Icon::UserX, true, ("settings-nav-blocked", "Blocked and muted"),
        ("settings-nav-blocked-hint", "The people you blocked or muted, and undoing either"),
        "block unblock mute unmute blocked muted people accounts safety hide everyone date"),
    channel!("feedback", "/settings/feedback", 2, Icon::MessageSquareText, true, ("settings-nav-feedback", "Your feedback"),
        ("settings-nav-feedback-hint", "What you sent us about the site, and the answers"),
        "feedback report bug problem accessibility send reply sent status answer"),
    channel!("game-assists", "/settings/game-assists", 2, Icon::Accessibility, true, ("settings-nav-game-assists", "Game assists"),
        ("settings-nav-game-assists-hint", "Calmer visuals, a slower clock and no timed input for the games that support them"),
        "game assists accessibility epilepsy flashing photosensitive slow speed colorblind color blind hold motor timer unranked"),
    channel!("device", "/settings/device", 2, Icon::HardDrive, false, ("settings-nav-device", "This device"),
        ("settings-nav-device-hint", "What this site keeps in this browser, and clearing it"),
        "device storage browser cache indexeddb local clear sign out shared computer samples drafts offline"),
    channel!("lists", "/settings/lists", 2, Icon::ListChecks, true, ("settings-nav-lists", "Lists you are on"),
        ("settings-nav-lists-hint", "Public lists that include you, and leaving one"),
        "lists on added member leave remove me curated public unlisted include leaving"),
    channel!("preview", "/settings/preview", 2, Icon::ShieldUser, true, ("settings-nav-preview", "Preview your profile"),
        ("settings-nav-preview-hint", "Your profile as someone who does not follow you sees it"),
        "preview profile someone not following you sees view as visitor stranger signed out privacy followers audience who can see check"),
    channel!("privacy", "/settings/privacy", 2, Icon::ShieldUser, true, ("settings-nav-privacy", "Privacy & data"),
        ("settings-nav-privacy-hint", "Who sees you, close friends, calls, muted words, and your data"),
        "block mute export download delete gdpr visibility private close friends circle audience list presence calls playtime"),
    channel!("wallet", "/wallet", 2, Icon::Wallet, true, ("settings-nav-wallet", "Wallet"),
        ("settings-nav-wallet-hint", "Your coins, transactions and membership"),
        "coins transactions memberships balance payment subscription billing stripe membership"),
    channel!("progress", "/progress", 2, Icon::Zap, true, ("settings-nav-progress", "Progress"),
        ("settings-nav-progress-hint", "Your level, streaks, quests and achievements"),
        "xp level streaks quests achievements battlepass season"),
];

fn title_of(channel: &Channel) -> (&'static str, &'static str) {
    // One hint is in the profile preview's own words.
    let t = use_t(if channel.id == "preview" { "profile-preview" } else { "feed" });
    let hint = t.s(channel.hint.0, channel.hint.1);
    (t.s(channel.label.0, channel.label.1), hint)
}

fn number(at: usize) -> String {
    let n = at + 1;
    if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() }
}

/// How many strips stand in a row of a wide desk.
fn columns(member: bool) -> usize {
    CHANNELS.iter().filter(|c| member || !c.member).count().min(7)
}

/// The channels a reader can open, one bus after another, as strips. `current` is the page that is open.
fn desk(user: Option<&User>, current: &'static str) -> impl IntoView + use<> {
    let t = use_t("feed");
    let buses = [
        t.s("settings-look", "Look"),
        t.s("settings-group-content", "Content & audience"),
        t.s("settings-group-account", "Account"),
    ];
    let member = user.is_some();
    let cols = columns(member);
    buses
        .into_iter()
        .enumerate()
        .filter_map(|(bus, name)| {
            let strips: Vec<_> = CHANNELS
                .iter()
                .enumerate()
                .filter(|(_, c)| usize::from(c.bus) == bus && (member || !c.member))
                .map(|(at, c)| strip(at, c, c.id == current))
                .collect();
            let id = ["desk-bus-", c_bus(bus)].concat();
            let labelled = id.clone();
            // How many strips wide the bus stands on a wide desk, and the desk itself.
            let span = ["--span:", &strips.len().min(cols).to_string()].concat();
            (!strips.is_empty()).then(|| {
                view! {
                    <section class="desk-bus" style=span data-bus=c_bus(bus) aria-labelledby=labelled data-desk-group="">
                        <h2 id=id class="desk-bus__name">{name}</h2>
                        <ul>{strips}</ul>
                    </section>
                }
            })
        })
        .collect_view()
}

fn c_bus(bus: usize) -> &'static str {
    ["look", "content", "account"].get(bus).copied().unwrap_or("account")
}

fn strip(at: usize, channel: &Channel, current: bool) -> impl IntoView + use<> {
    let (label, hint) = title_of(channel);
    // What the search reads: the lines as they are shown, their English and the words that are on neither.
    let words = [label, hint, channel.label.1, channel.hint.1, channel.keywords].join(" ").to_lowercase();
    view! {
        <li data-desk-words=words>
            <a class="desk-strip" href=localized(channel.to) aria-current=current.then_some("page")>
                <span class="desk-strip__no" aria-hidden="true">{number(at)}</span>
                <span class="desk-strip__icon" aria-hidden="true">{icon(channel.icon, "")}</span>
                <span class="desk-strip__name">{label}</span>
                <span class="desk-strip__hint">{hint}</span>
            </a>
        </li>
    }
}

fn search() -> impl IntoView {
    let t = use_t("feed");
    let label = t.s("settings-search-label", "Search settings");
    view! {
        <div class="desk-search relative min-w-0" data-slot="search-field">
            {icon(Icon::Search, "desk-search__mark")}
            <input data-slot="input" class="desk-input" type="search" autocomplete="off" aria-label=label placeholder=label data-desk-find="" />
        </div>
    }
}

/// What the search says when nothing is left; the browser puts the query in.
fn nothing() -> impl IntoView {
    let t = use_t("feed");
    // The browser fills in the words.
    let words = t.with("settings-search-empty", "Nothing in settings matches \"{{query}}\".", &[("query", &"%s")]);
    view! { <p class="desk-empty" role="status" data-desk-empty="" data-words=words hidden=""></p> }
}

/// The longest word of a title, in letters, so that it is set as large as it fits.
fn longest(title: &str) -> usize {
    let wide = |word: &str| word.chars().map(|c| if c >= '\u{900}' { 2 } else { 1 }).sum();
    title.split_whitespace().map(wide).max().unwrap_or(0).max(6)
}

fn heading(title: &'static str) -> impl IntoView {
    view! { <h1 class="desk-title" style=["--n:", &longest(title).to_string()].concat()>{title}</h1> }
}

/// The frame of a setting's own page: the way back, its name at size beside its channel number, the bank of channels.
pub(super) fn page(id: &'static str, title: &'static str, body: impl IntoView + 'static) -> impl IntoView {
    let t = use_t("feed");
    let user = use_user();
    let at = CHANNELS.iter().position(|c| c.id == id).unwrap_or(0);
    let settings = t.s("settings-title", "Settings");
    // Sent ahead of its answers, a section of lists holds still blocks: drawn from nothing it would say it had failed.
    // Appearance and the theme studio hold their own places.
    let body = if early() && user.is_some() && !matches!(id, "appearance" | "themes") {
        view! { <Waiting count=3 height="9rem" /> }.into_any()
    } else {
        body.into_any()
    };
    view! {
        <div data-slot="site-main-column" class="desk-page w-full min-w-0 pb-dock" data-desk="">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <a class="desk-back" href=localized("/settings")>{icon(Icon::ArrowLeft, "rtl:-scale-x-100")}<span>{settings}</span></a>
            <header class="desk-head">
                <span class="desk-head__no" aria-hidden="true">{number(at)}</span>
                {heading(title)}
            </header>
            <div class="desk-cols">
                <nav class="desk-rail" aria-label=settings>
                    {search()}
                    {nothing()}
                    {desk(user.as_ref(), id)}
                </nav>
                <div class="desk-body">{body}</div>
            </div>
        </div>
    }
}

/// What the browser says after a change, in the page's language.
pub(super) fn said() -> impl IntoView {
    let t = use_t("feed");
    let sync = use_t("settings-appearance");
    view! {
        <span
            hidden=""
            data-desk-said=""
            data-saved=t.s("settings-saved", "Saved")
            data-failed=t.with("settings-save-failed", "Not saved, so it was put back. {{reason}}", &[("reason", &"%s")])
            data-lost=t.s("settings-no-answer", "The server did not answer.")
            data-unkept=t.s("settings-not-kept", "This browser is not keeping it. It holds until you close the page.")
            data-sync-failed=sync.s("appearance-sync-failed", "Could not turn sync on. Try again.")
        ></span>
    }
}

/* ── Rows and their controls ─────────────────────────────────────────────── */

pub(super) fn module(id: &'static str, title: &'static str, body: impl IntoView) -> impl IntoView {
    let labelled = ["desk-m-", id].concat();
    let at = labelled.clone();
    view! {
        <section class="desk-module" aria-labelledby=at data-module=id>
            <h2 id=labelled class="desk-module__name">{title}</h2>
            <div class="desk-rows">{body}</div>
        </section>
    }
}

/// A setting: its name, what it means, and the control, together. `key` names the control's words for the browser.
pub(super) fn row(
    key: &'static str,
    name: &'static str,
    hint: Option<AnyView>,
    control: impl IntoView,
) -> impl IntoView {
    let said = ["desk-n-", key].concat();
    let told = hint.as_ref().map(|_| ["desk-h-", key].concat());
    view! {
        <div class="desk-row" data-row=key>
            <div class="desk-row__text">
                <span class="desk-row__name" id=said>{name}</span>
                {hint.map(|hint| view! { <span class="desk-row__hint" id=told>{hint}</span> })}
                <span class="desk-row__said" role="status" data-said=""></span>
            </div>
            <div class="desk-row__control">{control}</div>
        </div>
    }
}

pub(super) fn words(text: &'static str) -> Option<AnyView> {
    Some(view! { {text} }.into_any())
}

/// A switch, off until the browser has read what it is.
pub(super) fn switch(key: &'static str) -> impl IntoView {
    let t = use_t("feed");
    let labelled = ["desk-n-", key].concat();
    let off = t.s("settings-switch-off", "Off");
    view! {
        <span class="desk-switch">
            <span class="desk-state" aria-hidden="true" data-state-word="" data-on=t.s("settings-switch-on", "On") data-off=off>{off}</span>
            <button type="button" role="switch" aria-checked="false" aria-labelledby=labelled data-pref=key disabled="" data-slot="switch" class=switch_class(false)>
                <span aria-hidden="true" class=thumb_class(false)></span>
            </button>
        </span>
    }
}

/// A few choices all in sight, the chosen one marked.
pub(super) fn choices(key: &'static str, options: &[(&'static str, &'static str)]) -> impl IntoView + use<> {
    let labelled = ["desk-n-", key].concat();
    let options = options
        .iter()
        .map(|&(value, label)| {
            view! {
                <label class="desk-choice">
                    <input type="radio" name=key value=value data-pref=key disabled="" />
                    <span>{label}</span>
                </label>
            }
        })
        .collect_view();
    view! { <div class="desk-choices" role="radiogroup" aria-labelledby=labelled>{options}</div> }
}

pub(super) fn select<V: AsRef<str>>(key: &'static str, options: &[(V, &str)]) -> impl IntoView + use<V> {
    let labelled = ["desk-n-", key].concat();
    let options = options
        .iter()
        .map(|(value, label)| ["<option value=\"", &esc(value.as_ref()), "\">", &esc(label), "</option>"].concat())
        .collect::<String>();
    view! { <select data-slot="select" class="desk-select" data-pref=key disabled="" aria-labelledby=labelled inner_html=options></select> }
}

/* ── The theme and the language ──────────────────────────────────────────── */

#[derive(serde::Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Tokens {
    canvas_base: String,
    text: String,
    accent: String,
    tint: String,
    tint_alpha: f64,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub(super) struct Owned {
    id: String,
    name: String,
    tokens: Tokens,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub(super) struct OwnedThemes {
    themes: Vec<Owned>,
}

pub fn owned_asks(_: &Address) -> Vec<String> {
    vec!["/api/themes/owned".to_owned()]
}

/// The themes a member owns. An app that cannot say leaves Day and Night.
pub(super) fn owned(answers: &Answers) -> Vec<Owned> {
    answers.found::<OwnedThemes>(0).map(|o| o.themes).unwrap_or_default()
}

/// The colours a theme's small picture is drawn in; the site's own where a stored one is not a colour.
fn colour(value: &str) -> Option<&str> {
    let hex = value.strip_prefix('#')?;
    ((hex.len() == 6 || hex.len() == 3) && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(value)
}

fn theme_card(
    value: &str,
    name: &str,
    scheme: &'static str,
    class: &'static str,
    style: String,
) -> impl IntoView + use<> {
    view! {
        <label class="desk-theme">
            <input type="radio" name="theme" value=value.to_owned() data-pref="theme" disabled="" />
            <span class=["desk-theme__picture ", class].concat() style=style aria-hidden="true"><i></i><i></i><i></i></span>
            <span class="desk-theme__name">{name.to_owned()}</span>
            <span class="desk-theme__scheme">{scheme}</span>
        </label>
    }
}

pub(super) fn theme_picker(owned: &[Owned]) -> impl IntoView + use<> {
    let t = use_t("feed");
    let dark = t.s("settings-theme-scheme-dark", "Dark");
    let light = t.s("settings-theme-scheme-light", "Light");
    let mine = owned
        .iter()
        .map(|theme| {
            let k = &theme.tokens;
            let style = match (colour(&k.canvas_base), colour(&k.text), colour(&k.accent)) {
                (Some(bg), Some(ink), Some(accent)) => {
                    ["--site-bg:", bg, ";--site-surface:", bg, ";--site-text:", ink, ";--site-accent:", accent].concat()
                }
                _ => String::new(),
            };
            let shade = if luminous(&k.canvas_base) { light } else { dark };
            theme_card(&theme.id, &theme.name, shade, "", style)
        })
        .collect_view();
    view! {
        <div class="desk-theme-row" data-row="theme">
            <span class="desk-row__name" id="desk-n-theme">{t.s("settings-theme-label", "Theme")}</span>
            <span class="desk-row__said" role="status" data-said=""></span>
            <div class="desk-themes" role="radiogroup" aria-labelledby="desk-n-theme">
                {theme_card("default", t.s("settings-edition-day", "Day"), light, "style-default", String::new())}
                {theme_card("graphite", t.s("settings-edition-night", "Night"), dark, "style-graphite", String::new())}
                {mine}
                {early().then(|| view! { <span class="wait desk-theme" data-slot="skeleton" aria-hidden="true"></span> })}
            </div>
            <a class="desk-more" href=localized("/store?tab=shop&kind=SITE_THEME")>
                {t.s("settings-owned-themes-browse", "Browse themes")}
                {icon(Icon::ChevronRight, "rtl:-scale-x-100")}
            </a>
        </div>
    }
}

/// Lighter than half: the eye's weights on the channels as they are stored, which is near enough for a word.
fn luminous(hex: &str) -> bool {
    let part = |at| hex.get(at..at + 2).and_then(|p| u8::from_str_radix(p, 16).ok()).map(u32::from);
    match (part(1), part(3), part(5)) {
        (Some(r), Some(g), Some(b)) => 2126 * r + 7152 * g + 722 * b > 180 * 10_000,
        _ => false,
    }
}

pub(super) fn language() -> impl IntoView {
    let t = use_t("feed");
    let code = crate::i18n::Locale::current().code;
    let options: Vec<(&str, &str)> = LOCALES.to_vec();
    let listed = options
        .iter()
        .map(|(value, name)| {
            let chosen = if *value == code { "\" selected" } else { "\"" };
            ["<option value=\"", value, chosen, " lang=\"", value, "\">", name, "</option>"].concat()
        })
        .collect::<String>();
    row(
        "language",
        t.s("settings-language", "Language"),
        None,
        view! { <select data-slot="select" class="desk-select" data-pref="language" aria-labelledby="desk-n-language" inner_html=listed></select> },
    )
}

/* ── The hub ─────────────────────────────────────────────────────────────── */

fn sign_in(t: T) -> impl IntoView {
    view! {
        <p class="desk-signin" data-desk-signin="">
            <a href=localized("/login?callbackURL=%2Fsettings")>{t.s("settings-sign-in", "Sign in")}</a>
            " "
            {t.s("settings-sign-in-rest", "to manage this section.")}
        </p>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let inbox = use_t("feedback-inbox");
    let user = use_user();
    let themes = if early() { Vec::new() } else { owned(answers) };
    let title = t.s("settings-title", "Settings");
    let handle = user.as_ref().and_then(|u| u.handle.clone()).filter(|h| !h.is_empty());
    let extras = user.is_some().then(|| {
        view! {
            <div class="desk-extras" data-desk-extras="">
                <button type="button" class="desk-extra" data-desk-feedback="">
                    {icon(Icon::MessageSquareText, "")}
                    <span>
                        <b>{inbox.s("settings-send-feedback", "Send feedback")}</b>
                        <small>{inbox.s("settings-send-feedback-hint", "Report a bug or an accessibility barrier, with the page attached")}</small>
                    </span>
                </button>
                {handle
                    .map(|handle| {
                        view! {
                            <a class="desk-extra" href=localized(&["/u/", &handle].concat())>
                                {icon(Icon::User, "")}
                                <span><b>{t.s("settings-account-profile", "View your profile")}</b></span>
                            </a>
                        }
                    })}
            </div>
        }
    });
    let words = [
        "theme language ",
        &title.to_lowercase(),
        " ",
        &t.s("settings-language", "Language").to_lowercase(),
        " ",
        &t.s("settings-theme-label", "Theme").to_lowercase(),
        " day night dark light mode",
    ]
    .concat();
    let view = view! {
        <div data-slot="site-main-column" class="desk-page desk-page--hub w-full min-w-0 pb-dock" data-desk="">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="desk-head">{heading(title)}{search()}</header>
            {nothing()}
            {said()}
            <section class="desk-master" aria-label=t.s("settings-look", "Look") data-desk-words=words data-desk-group="">
                {theme_picker(&themes)}
                <p class="desk-note">{t.s("settings-look-hint", "Your theme applies at once and follows you across devices when you're signed in.")}</p>
                <div class="desk-rows">{language()}</div>
            </section>
            <nav style=["--cols:", &columns(user.is_some()).to_string()].concat() class="desk-desk" aria-label=title>{desk(user.as_ref(), "")}</nav>
            {user.is_none().then(|| sign_in(t))}
            {extras}
        </div>
    };
    let drawn = drawn(view)?;
    let (page, ..) = super::find("/settings", None)?;
    Some(drawn.with_head(Head {
        title: page.title.to_owned(),
        description: page.description.to_owned(),
        path: "/settings".to_owned(),
        ..Head::default()
    }))
}

/// A setting page's head: React's title and words, and `noindex`.
pub(super) fn private(path: &str, view: impl IntoView + 'static) -> Option<Drawn> {
    let drawn = drawn(view)?;
    let (page, ..) = super::find(path, None)?;
    Some(drawn.with_head(Head {
        title: page.title.to_owned(),
        description: page.description.to_owned(),
        path: path.to_owned(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    }))
}
