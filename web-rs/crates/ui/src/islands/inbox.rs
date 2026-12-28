use leptos::prelude::*;

use crate::i18n::use_t;

/// How much the inbox holds unread, on the link that opens it. Nothing at zero.
#[island]
pub fn InboxBadge() -> impl IntoView {
    #[cfg(feature = "hydrate")]
    let unread = crate::browser::inbox::unread();
    #[cfg(not(feature = "hydrate"))]
    let unread = Signal::stored(0_usize);

    let t = use_t("feed");
    move || {
        let count = unread.get();
        (count > 0).then(|| {
            view! {
                <span class="lq-badge">
                    <span aria-hidden="true">{if count > 99 { "99+".to_owned() } else { count.to_string() }}</span>
                    <span class="sr-only">
                        {t.count("shell-unread-count", "{{count}} unread", "{{count}} unread", count)}
                    </span>
                </span>
            }
        })
    }
}
