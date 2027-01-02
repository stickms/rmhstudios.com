//! `/ref/:code`: stores the invite code in `localStorage` and sends the visitor to sign in (or home if signed in)
//! (`app/routes/ref.$code.tsx`). `browser/ref_code.rs` performs the storage write and redirect.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::viewer::Viewer;

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    let code = address.param("code").to_owned();
    let signed_in = use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()));
    let t = use_t("site");
    let page = drawn(view! {
        <div
            class="grid min-h-dvh place-items-center bg-site-bg"
            data-ref-code=code
            data-ref-signed-in=signed_in.then_some("")
        >
            <p role="status" class="t-meta text-site-text-muted">
                {t.s("ref-redirecting", "Taking you to RMH Studios…")}
            </p>
        </div>
    })?;
    Some(page.with_head(Head {
        title: "Join RMH Studios".to_owned(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    }))
}
