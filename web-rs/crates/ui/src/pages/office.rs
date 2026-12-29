//! The frame the studio's back rooms share: managing builds, their insights, the form and /drafts.

use leptos::prelude::*;

use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::viewer::Viewer;

pub(super) fn signed_in() -> bool {
    use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()))
}

/// A link drawn as a button.
pub(super) fn button(href: String, variant: Variant, words: &'static str) -> impl IntoView + use<> {
    let name = match variant {
        Variant::Primary => "primary",
        _ => "default",
    };
    view! {
        <a data-slot="button" data-variant=name class=variant.class(Size::Default) href=href>
            {words}
        </a>
    }
}

/// The frame: the way back, the page's name, what is beside it, and the page.
pub(super) fn frame(
    kind: &'static str,
    title: &'static str,
    back: Option<(&'static str, &'static str)>,
    beside: Option<AnyView>,
    body: AnyView,
) -> impl IntoView + use<> {
    view! {
        <div data-slot="site-main-column" class=["cr-page of-page ", kind, " w-full min-w-0 pb-dock"].concat()>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="cr-head of-head">
                {back
                    .map(|(to, words)| {
                        view! { <a class="of-back" href=localized(to)><span aria-hidden="true">"←"</span> " " {words}</a> }
                    })}
                <h1 class="cr-title">{title}</h1>
                {beside}
            </header>
            <div class="cr-body">{body}</div>
        </div>
    }
}

/// Signed out: what the page is for, and the way in that leads back to it.
pub(super) fn door(to: &str, title: &'static str, said: Option<&'static str>, words: &'static str) -> AnyView {
    let href = ["/login?callbackURL=", &crate::address::segment(to)].concat();
    view! {
        <section class="of-door">
            <h2>{title}</h2>
            {said.map(|said| view! { <p>{said}</p> })}
            {button(href, Variant::Primary, words)}
        </section>
    }
    .into_any()
}
