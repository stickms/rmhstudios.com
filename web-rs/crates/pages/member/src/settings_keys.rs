//! /settings/keyboard (`components/settings/KeyboardSettings.tsx`). Rows are drawn with the member's keys;
//! `browser/keys_editor.rs` draws this browser's, records new ones and saves.

use leptos::prelude::*;
use serde_json::{Value, json};

use super::settings::{self, module};
use super::settings_acts::gaps;
use super::{Answers, Drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::ui::keys::{self, SHORTCUTS};
use crate::viewer::use_user;

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/preferences/keyboard".to_owned()]
}

fn caps(steps: &[String], then: &str) -> impl IntoView {
    steps
        .iter()
        .enumerate()
        .map(|(i, step)| {
            let caps = keys::caps(step, false).into_iter().map(|cap| view! { <kbd class="desk-cap">{cap}</kbd> });
            view! {
                {(i > 0).then(|| view! { <span class="desk-item__meta">{then.to_owned()}</span> })}
                {caps.collect_view()}
            }
        })
        .collect_view()
}

fn editor(prefs: Option<Value>) -> impl IntoView {
    let t = use_t("keyboard");
    let member = use_user().is_some();
    let loaded = prefs.is_some();
    let prefs = prefs.map(|p| json!({ "singleKeys": p["singleKeys"], "overrides": p["overrides"] }));
    let kept = prefs.clone().unwrap_or(json!({}));
    let mode = kept["singleKeys"].as_str().unwrap_or("on").to_owned();
    let bound = keys::bindings(&kept);
    let then = t.s("then", "then");
    let names = keys::names();
    let changed = mode != "on" || kept["overrides"].as_object().is_some_and(|o| !o.is_empty());
    let hints = [
        ("on", t.s("mode-on-hint", "Single keys such as C, and sequences such as G then H, work on their own.")),
        (
            "off",
            t.s(
                "mode-off-hint",
                "Shortcuts made of plain keys are turned off. Shortcuts with Ctrl or Command still work.",
            ),
        ),
        ("alt", t.s("mode-alt-hint", "Hold {{modifier}} first: {{modifier}}+C, or {{modifier}}+G then H.")),
    ];
    let hint = hints.iter().find(|h| h.0 == mode).map_or(hints[0].1, |h| h.1).replace("{{modifier}}", "Alt");
    let with = t.s("mode-alt", "With {{modifier}}");
    let option = |value: &'static str, label: String| {
        view! { <option value=value selected=mode == value>{label}</option> }
    };
    let single = view! {
        <p class="desk-note">
            {if member {
                t.s("single-saved-account", "Saved to your account and used on every device.")
            } else {
                t.s("single-saved-device", "Saved on this device; sign in to use them everywhere.")
            }}
        </p>
        <div class="desk-row">
            <div class="desk-row__text">
                <label class="desk-row__name" for="desk-k-mode">{t.s("single-label", "Character-key shortcuts")}</label>
                <span
                    class="desk-row__hint"
                    data-mode-hint=""
                    data-on=hints[0].1
                    data-off=hints[1].1
                    data-alt=gaps(hints[2].1)
                >
                    {hint}
                </span>
                <span class="desk-row__said" role="status" data-said=""></span>
            </div>
            <div class="desk-row__control">
                <select class="desk-select" id="desk-k-mode" data-mode="">
                    {option("on", t.s("mode-on", "On").to_owned())}
                    {option("off", t.s("mode-off", "Off").to_owned())}
                    <option value="alt" selected=mode == "alt" data-modifier=gaps(with)>{with.replace("{{modifier}}", "Alt")}</option>
                </select>
            </div>
        </div>
        {(member && !loaded)
            .then(|| view! { <p class="desk-note" role="alert">{t.s("load-failed", "Could not load the shortcuts saved to your account. Showing this device.")}</p> })}
    };
    let default_keys = t.s("default-keys", "Default: {{keys}}");
    let rows = SHORTCUTS
        .iter()
        .map(|(id, defaults)| {
            let name = names.iter().find(|n| n.0 == *id).map_or(*id, |n| n.1);
            let steps: Vec<String> = defaults.iter().map(|k| (*k).to_owned()).collect();
            let text = steps.iter().map(|s| keys::caps(s, false).join("+")).collect::<Vec<_>>().join(&[" ", then, " "].concat());
            let current = bound.iter().find(|b| b.0 == *id).map(|b| b.1.clone());
            let own = !kept["overrides"][*id].is_null();
            view! {
                <li class="desk-item" data-shortcut=*id data-name=name>
                    <span class="desk-row__text">
                        <span class="desk-row__name">{name}</span>
                        <span class="desk-item__meta" data-default="">{default_keys.replace("{{keys}}", &text)}</span>
                        <span class="desk-row__said" role="status" data-said=""></span>
                    </span>
                    <span class="desk-item__do">
                        <span class="desk-caps" data-caps="" dir="ltr">
                            {match current {
                                Some(steps) => caps(&steps, then).into_any(),
                                None => view! { <span class="desk-item__meta">{t.s("turned-off", "Off")}</span> }.into_any(),
                            }}
                        </span>
                        <button
                            type="button"
                            class=crate::ui::button::DEFAULT_SM
                            data-change=""
                            aria-label=t.with("change-named", "Change {{name}}", &[("name", &name)]).into_owned()
                        >
                            {t.s("change", "Change")}
                        </button>
                        <button
                            type="button"
                            class=crate::ui::button::GHOST_SM
                            data-reset=""
                            disabled={!own}
                            aria-label=t.with("reset-named", "Reset {{name}}", &[("name", &name)]).into_owned()
                        >
                            {t.s("reset", "Reset")}
                        </button>
                    </span>
                </li>
            }
        })
        .collect_view();
    let capture = view! {
        <li class="desk-item desk-capture" data-capture="">
            <input
                class="desk-input desk-input--plain"
                readonly=""
                data-record=""
                data-label=gaps(t.s("capture-label", "New keys for {{name}}"))
                placeholder=t.s("capture-placeholder", "Press the new keys")
                aria-describedby="desk-k-said"
                dir="ltr"
            />
            <button type="button" class=crate::ui::button::PRIMARY_SM data-keep-keys="" disabled=true>
                {t.s("save", "Save")}
            </button>
            <button type="button" class=crate::ui::button::DEFAULT_SM data-drop-keys="">
                {t.s("cancel", "Cancel")}
            </button>
            <p class="desk-row__said" id="desk-k-said" role="status" data-record-said="">
                {t.s("capture-help", "Press one key, or two for a sequence. Enter saves, Escape cancels.")}
            </p>
        </li>
    };
    view! {
        <div
            data-keys=""
            data-member=member.then_some("")
            data-prefs=prefs.map(|p| p.to_string())
            data-then=then
            data-default=gaps(default_keys)
            data-off=t.s("turned-off", "Off")
            data-saved=t.s("saved", "Saved.")
            data-failed=t.s("save-failed", "Could not save your shortcuts to your account. They still apply on this device.")
            data-help=t.s("capture-help", "Press one key, or two for a sequence. Enter saves, Escape cancels.")
            data-recorded=gaps(t.s("capture-recorded", "Recorded {{keys}}. Press Enter to save."))
            data-reserved=gaps(t.s("error-reserved", "{{keys}} is used by the browser and cannot be a shortcut."))
            data-conflict=gaps(t.s("error-conflict", "Already used by {{name}}. Change that one first."))
            data-invalid=t.s("error-invalid", "That is not a key this shortcut can use.")
        >
            {module("single", t.s("single-title", "Single-key shortcuts"), single)}
            {module(
                "shortcuts",
                t.s("shortcuts-title", "Shortcuts"),
                view! {
                    <p class="desk-add">
                        <button type="button" class=crate::ui::button::DEFAULT_SM data-reset-all="" disabled={!changed}>
                            {t.s("reset-all", "Reset all")}
                        </button>
                    </p>
                    <ul class="desk-list">{rows}</ul>
                },
            )}
            <template data-capture-row="">{capture}</template>
        </div>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let title = use_t("keyboard").s("title", "Keyboard");
    let body = view! {
        {settings::said()}
        {editor(answers.found::<Value>(0))}
    };
    settings::private("/settings/keyboard", settings::page("keyboard", title, body))
}
