//! What /wallet, /progress and its comparison share: a press that writes, told by attributes (`browser/ledger.rs`), and
//! the words for a number.

use leptos::prelude::*;

use crate::calc::store::coins;
use crate::i18n::Locale;
use crate::ui::{Size, Variant};

pub(super) const FIELD: &str = "lg-field";

pub(super) fn number(n: i64) -> String {
    coins(Locale::current().code, n)
}

pub(super) fn button(variant: Variant) -> &'static str {
    variant.class(Size::Sm)
}

/// The submit of a form that names its cost: disabled until what it needs is there.
pub(super) fn submit(label: &'static str, priced: Option<&'static str>) -> impl IntoView {
    view! {
        <button type="submit" data-slot="button" class=button(Variant::Primary) disabled=true data-priced=priced>
            {label}
        </button>
    }
}

/// `<nav>` of tabs that are pages of their own.
pub(super) fn tabs(
    label: &'static str,
    base: &'static str,
    at: &'static str,
    tabs: Vec<(&'static str, &'static str)>,
) -> impl IntoView {
    view! {
        <nav class="lg-tabs" aria-label=label>
            {tabs
                .into_iter()
                .map(|(id, label)| {
                    let to = crate::link::localized(&[base, "?tab=", id].concat());
                    view! { <a href=to aria-current=(id == at).then_some("page")>{label}</a> }
                })
                .collect_view()}
        </nav>
    }
}

/// What a visitor without an account sees.
pub(super) fn sign_in(words: &'static str, back: &str) -> impl IntoView + use<> {
    let t = crate::i18n::use_t("feed");
    let to = ["/login?callbackURL=", &back.replace('/', "%2F")].concat();
    view! {
        <p class="lg-signin">
            <span>{words}</span>
            " "
            <a class=button(Variant::Primary) href=crate::link::localized(&to)>
                {t.s("settings-sign-in", "Sign in")}
            </a>
        </p>
    }
}
