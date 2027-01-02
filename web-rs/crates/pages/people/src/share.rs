//! /share, the share sheet's way in (`app/routes/_site/share.tsx`): the composer, opened with what was shared, on an
//! otherwise empty page (`browser/share.rs`). Shutting it goes home.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::link::localized;
use crate::viewer::use_user;

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let user = use_user();
    // React draws nothing for a visitor, who cannot post: here they are told how.
    let signed_out = user.is_none().then(|| {
        let back = ["/login?callbackURL=", "%2Fshare"].concat();
        view! { <p class="t-body p-4"><a class="underline" href=localized(&back)>{t.s("settings-sign-in", "Sign in")}</a></p> }
    });
    let head = Head {
        title: "Share to RMH Studios".to_owned(),
        description: "Post what another app shared with you to RMH Studios.".to_owned(),
        path: address.path.to_string(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock" data-share=user.is_some().then_some("")>
            <h1 class="sr-only">"Share to RMH Studios"</h1>
            {signed_out}
        </div>
    })
    .map(|page| page.with_head(head))
}
