//! The home feed's composer as the server draws it (`components/feed/compose/ComposerRow.tsx`): the avatar, the
//! one-line field, the quick actions and Post. `browser/compose/row.rs` makes it work.

#[cfg(feature = "ssr")]
use leptos::prelude::*;

use super::button;
use super::markdown::escape as esc;
use crate::icons::{Icon, markup};

/// A ghost icon button of the tool row (`ComposerTool`), named by its label.
pub fn tool_button(act: &str, icon: Icon, label: &str, attrs: &str) -> String {
    let base = button::GHOST_ICON_SM.strip_suffix("size-9 pointer-coarse:size-11").unwrap_or_default();
    [
        r#"<button data-slot="button" data-variant="ghost" data-size="icon-compact" class=""#,
        base,
        "hit-slop size-8 pointer-coarse:mx-1.5",
        r#"" type="button" data-act=""#,
        act,
        r#"" aria-label=""#,
        &esc(label),
        r#"" title=""#,
        &esc(label),
        "\"",
        attrs,
        ">",
        &markup(icon, ""),
        "</button>",
    ]
    .concat()
}

/// The classes of Post, the primary button at the `compact` size.
pub const COMPACT_PRIMARY: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap \
    rounded-site border border-transparent text-sm font-medium \
    transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] \
    disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none \
    [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger bg-site-accent \
    text-site-accent-fg hover:opacity-88 hit-slop h-8 gap-1.5 px-4 has-[>svg]:px-3";

/// The signed-in reader's composer. `image` is their picture.
#[cfg(feature = "ssr")]
#[component]
pub fn ComposerRow(
    image: Option<String>,
    /// JSON sent along with whatever is posted here (a community, a challenge entry). Such a row keeps no draft.
    #[prop(optional, into)]
    fields: Option<String>,
) -> impl IntoView {
    let t = crate::i18n::use_t("feed");
    let prompt = esc(t.s("compose-prompt-home", "What are you making today?"));
    let image = image.filter(|i| !i.is_empty()).unwrap_or_else(|| "/images/social/default_avatar.png".into());
    let slots = |names: &[&str]| -> String {
        names.iter().flat_map(|slot| [r#"<div data-slot-of=""#, slot, r#"" class="contents"></div>"#]).collect()
    };
    let html = [
        r#"<div class="home-composer__body relative flex flex-col gap-1"><div class="home-composer__row home-composer__row--field"><img alt="" width="40" height="40" data-slot="avatar" class="rounded-full shrink-0 object-cover " src=""#,
        &esc(&image),
        r#"" style="width:40px;height:40px"><div class="min-w-0 flex-1"><div class="relative"><textarea dir="auto" id="home-composer-input" rows="1" placeholder=""#,
        &prompt,
        r#"" aria-label=""#,
        &prompt,
        r#"" autocomplete="off" class="home-composer__field field-bare block w-full border-0 bg-transparent px-0 py-1.5 text-base leading-6 text-site-text placeholder:text-site-text-muted sm:text-sm"></textarea></div></div></div><div class="home-composer__extras min-w-0">"#,
        &slots(&["tags", "thread", "chips", "extra", "poll", "gif", "pictures", "notice", "error", "schedule"]),
        r#"</div><div class="home-composer__tools"><div class="flex min-w-0 flex-1 items-center gap-0.5"><input aria-label=""#,
        &esc(t.s("field-attach-images", "Attach images")),
        r#"" accept=""#,
        "image/png,image/jpeg,image/gif,image/webp",
        r#"" multiple class="hidden" type="file">"#,
        &tool_button("image", Icon::ImagePlus, t.s("menu-add-image", "Add Image"), ""),
        &tool_button(
            "more",
            Icon::Ellipsis,
            t.s("compose-post-options", "Post options"),
            r#" aria-haspopup="menu" aria-expanded="false""#,
        ),
        r#"</div><span data-count hidden></span><button data-slot="button" data-variant="primary" data-size="compact" class=""#,
        COMPACT_PRIMARY,
        r#"" type="button" data-act="send" data-send disabled><span data-slot="button-label" class="contents">"#,
        &esc(t.s("post-button", "Post")),
        "</span></button></div>",
        &slots(&["saved", "draft", "drop"]),
        "</div>",
    ]
    .concat();
    view! {
        <div class="spine-item home-composer" data-dot="false" data-slot="home-composer" data-composer="" data-fields=fields inner_html=html></div>
    }
}
