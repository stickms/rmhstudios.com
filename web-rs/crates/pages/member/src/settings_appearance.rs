//! /settings/appearance (`components/settings/AppearancePanel.tsx`, `components/access/AccessPrefsPanel.tsx`). The
//! server draws every control with nothing chosen: what is chosen is this device's to say (`browser/settings.rs`).

use leptos::prelude::*;

use super::settings::{self, choices, module, row, select, switch, words};
use super::{Answers, Drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::layout::early;
use crate::viewer::use_user;

/// `FONT_CATALOGUE` (`lib/appearance/fonts.ts`); `scripts/web-rs/__tests__` holds the two together.
pub const TEXT_FACES: [(&str, &str); 13] = [
    ("neue-montreal", "Neue Montreal"),
    ("dm-sans", "DM Sans"),
    ("inter", "Inter"),
    ("geist", "Geist"),
    ("ibm-plex-sans", "IBM Plex Sans"),
    ("public-sans", "Public Sans"),
    ("charter", "Charter"),
    ("source-serif-4", "Source Serif 4"),
    ("literata", "Literata"),
    ("newsreader", "Newsreader"),
    ("lora", "Lora"),
    ("merriweather", "Merriweather"),
    ("spectral", "Spectral"),
];
const MONO_FACES: [(&str, &str); 4] = [
    ("dm-mono", "DM Mono"),
    ("jetbrains-mono", "JetBrains Mono"),
    ("geist-mono", "Geist Mono"),
    ("ibm-plex-mono", "IBM Plex Mono"),
];

fn sync_module() -> impl IntoView {
    let t = use_t("settings-appearance");
    let hint = words(t.s("appearance-sync-hint", "Off: this device keeps its own theme and fonts."));
    module(
        "sync",
        t.s("sync", "Sync"),
        row("sync", t.s("appearance-sync", "Sync appearance across devices"), hint, switch("sync")),
    )
}

fn display_module(themes: &[settings::Owned]) -> impl IntoView + use<> {
    let t = use_t("settings-appearance");
    let color = [
        ("none", t.s("color-vision-none", "Standard")),
        ("deuteranopia", t.s("color-vision-deuteranopia", "Deuteranopia")),
        ("protanopia", t.s("color-vision-protanopia", "Protanopia")),
        ("tritanopia", t.s("color-vision-tritanopia", "Tritanopia")),
    ];
    // Each mode's own line; the browser shows the chosen one's.
    let hints = view! {
        <span data-hint-for="none">{t.s("color-vision-none-hint", "The default palette.")}</span>
        <span data-hint-for="deuteranopia" hidden="">{t.s("color-vision-deuteranopia-hint", "Red–green (most common). Success turns blue.")}</span>
        <span data-hint-for="protanopia" hidden="">{t.s("color-vision-protanopia-hint", "Red–green, reduced red sensitivity. Success turns blue.")}</span>
        <span data-hint-for="tritanopia" hidden="">{t.s("color-vision-tritanopia-hint", "Blue–yellow. Warnings turn magenta.")}</span>
    }
    .into_any();
    let samples = view! {
        <span class="desk-samples" aria-hidden="true">
            <i class="desk-sample--success">{t.s("color-vision-sample-success", "Success")}</i>
            <i class="desk-sample--warning">{t.s("color-vision-sample-warning", "Warning")}</i>
            <i class="desk-sample--danger">{t.s("color-vision-sample-danger", "Danger")}</i>
        </span>
    };
    module(
        "display",
        t.s("display", "Display"),
        view! {
            {settings::theme_picker(themes)}
            {row("color", t.s("color-vision", "Colour vision"), Some(hints), view! { {choices("color", &color)}{samples} })}
            {row("readable", t.s("readable-font", "Readable font"), None, switch("readable"))}
        },
    )
}

fn fonts_module() -> impl IntoView {
    let t = use_t("settings-appearance");
    let sample = t.s("font-sample", "The quick brown fox jumps over the lazy dog.");
    let line = |face: &'static str| Some(view! { <span style=face>{sample}</span> }.into_any());
    let same = [("same", t.s("font-same-as-main", "Same as main font"))];
    let reading: Vec<(&str, &str)> = same.into_iter().chain(TEXT_FACES).collect();
    module(
        "fonts",
        t.s("fonts", "Fonts"),
        view! {
            {row("main", t.s("font-main", "Main font"), line("font-family:var(--site-font-body)"), select("main", &TEXT_FACES))}
            {row("reading", t.s("font-reading", "Reading font"), line("font-family:var(--site-font-reading)"), select("reading", &reading))}
            {row("mono", t.s("font-mono", "Mono font"), line("font-family:var(--site-font-mono)"), select("mono", &MONO_FACES))}
        },
    )
}

fn motion_module() -> impl IntoView {
    let t = use_t("settings-appearance");
    let motion = [("lively", t.s("globe-motion-on", "On")), ("still", t.s("globe-motion-still", "Still"))];
    let hint = words(t.s(
        "site-motion-desc",
        "Still stops what moves by itself or slides into place: the navigation, page openings and effects.",
    ));
    let tilt = words(t.s("tilt-effects-desc-games", "Let games react when you tilt your device."));
    module(
        "motion",
        t.s("motion", "Motion"),
        view! {
            {row("motion", t.s("site-motion", "Motion"), hint, choices("motion", &motion))}
            <div hidden="" data-only="tilt" data-denied=t.s("tilt-denied", "Motion access was declined. You can enable it in Safari settings.") data-enabled=t.s("tilt-enabled", "Tilt effects on")>
                {row("tilt", t.s("tilt-effects", "Tilt effects"), tilt, switch("tilt"))}
            </div>
        },
    )
}

fn data_module() -> impl IntoView {
    let t = use_t("settings-appearance");
    let saver = [
        ("auto", t.s("data-saver-auto", "Auto")),
        ("on", t.s("data-saver-on", "On")),
        ("off", t.s("data-saver-off", "Off")),
    ];
    let hint = words(t.s(
        "data-saver-desc",
        "Load smaller images and skip preloading pages. Auto follows your browser and connection.",
    ));
    module("data", t.s("data", "Data"), row("saver", t.s("data-saver", "Data saver"), hint, choices("saver", &saver)))
}

fn access_modules() -> impl IntoView {
    let t = use_t("f-access");
    let auto = t.s("opt-auto", "Auto");
    let spacing = [
        ("off", t.s("spacing-off", "Default")),
        ("relaxed", t.s("spacing-relaxed", "Relaxed")),
        ("wide", t.s("spacing-wide", "Wide")),
    ];
    let week = [
        ("auto", auto),
        ("0", t.s("week-sun", "Sunday")),
        ("1", t.s("week-mon", "Monday")),
        ("6", t.s("week-sat", "Saturday")),
    ];
    let numbers =
        [("auto", auto), ("en-US", "1,234.5"), ("de-DE", "1.234,5"), ("fr-FR", "1 234,5"), ("en-IN", "12,34,567.8")];
    let size = [
        ("sm", t.s("size-sm", "Small")),
        ("md", t.s("size-md", "Medium")),
        ("lg", t.s("size-lg", "Large")),
        ("xl", t.s("size-xl", "Huge")),
    ];
    let back = [("none", t.s("bg-none", "None")), ("dim", t.s("bg-dim", "Dim")), ("solid", t.s("bg-solid", "Solid"))];
    let preview = t.with("formats-preview-number", "Preview: {{number}}", &[("number", &"%s")]).into_owned();
    view! {
        {module("spacing", t.s("spacing-title", "Text spacing"), row("spacing", t.s("spacing-label", "Spacing"), None, choices("spacing", &spacing)))}
        {module(
            "formats",
            t.s("formats-title", "Formats"),
            view! {
                {row("weekStart", t.s("week-label", "Week starts on"), None, choices("weekStart", &week))}
                {row("numberFormat", t.s("number-label", "Numbers"), None, select("numberFormat", &numbers))}
                <p class="desk-preview" data-number-preview=preview></p>
            },
        )}
        {module(
            "captions",
            t.s("captions-title", "Captions"),
            view! {
                {row("captionSize", t.s("caption-size", "Size"), None, choices("captionSize", &size))}
                {row("captionBg", t.s("caption-bg", "Background"), None, choices("captionBg", &back))}
                <div class="desk-video">
                    <span>{t.s("caption-sample", "This is how captions will look.")}</span>
                </div>
            },
        )}
        <div hidden="" data-only="comfort">
            {module(
                "comfort",
                t.s("more-title", "Comfort & reminders"),
                view! {
                    <div hidden="" data-only="shake" data-denied=t.s("shake-denied", "Motion access was not allowed.")>
                        {row("shake", t.s("shake-label", "Shake to report a problem"), words(t.s("shake-desc", "Shake your phone to open the feedback sheet. Off inside games.")), switch("shake"))}
                    </div>
                    <div hidden="" data-only="activity" data-denied=t.s("activity-denied", "Notifications are blocked for this site.")>
                        {row("activity", t.s("activity-label", "Show my study timer in notifications"), None, switch("activity"))}
                    </div>
                },
            )}
        </div>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let feed = use_t("feed");
    let themes = if early() { Vec::new() } else { settings::owned(answers) };
    let member = use_user().is_some();
    let body = view! {
        <div class="desk-form">
            {settings::said()}
            {member.then(sync_module)}
            {display_module(&themes)}
            {fonts_module()}
            {motion_module()}
            {data_module()}
            {access_modules()}
            <div class="desk-module" data-module="language"><div class="desk-rows">{settings::language()}</div></div>
        </div>
    };
    settings::private(
        "/settings/appearance",
        settings::page("appearance", feed.s("settings-appearance", "Appearance"), body),
    )
}
