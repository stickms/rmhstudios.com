//! `components/ui/button.tsx`: each constant is the class string React computes for one variant and size.
//! `scripts/web-rs/__tests__/web-rs-ui.test.ts` holds them to `buttonVariants`; a new pair is added the same way.

#[cfg(feature = "ssr")]
use leptos::prelude::*;

#[cfg(feature = "ssr")]
use crate::link::{link_state, localized};

macro_rules! base {
    ($border:literal, $gap:literal) => {
        concat!(
            "relative inline-flex shrink-0 items-center justify-center ",
            $gap,
            "whitespace-nowrap rounded-site border ",
            $border,
            "text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] ",
            "disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none ",
            "[&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger "
        )
    };
}

pub const DEFAULT: &str = concat!(
    base!("", "gap-2 "),
    "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
pub const DEFAULT_SM: &str = concat!(
    base!("", ""),
    "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
pub const DEFAULT_ICON_SM: &str = concat!(
    base!("", "gap-2 "),
    "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle size-9 pointer-coarse:size-11"
);
pub const PRIMARY: &str = concat!(
    base!("border-transparent ", "gap-2 "),
    "bg-site-accent text-site-accent-fg hover:opacity-88 h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
pub const PRIMARY_SM: &str = concat!(
    base!("border-transparent ", ""),
    "bg-site-accent text-site-accent-fg hover:opacity-88 h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
pub const PRIMARY_ICON_SM: &str = concat!(
    base!("border-transparent ", "gap-2 "),
    "bg-site-accent text-site-accent-fg hover:opacity-88 size-9 pointer-coarse:size-11"
);
pub const DANGER: &str = concat!(
    base!("", "gap-2 "),
    "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
pub const DANGER_SM: &str = concat!(
    base!("", ""),
    "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
pub const DANGER_ICON_SM: &str = concat!(
    base!("", "gap-2 "),
    "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle size-9 pointer-coarse:size-11"
);
pub const GHOST: &str = concat!(
    base!("border-transparent ", "gap-2 "),
    "text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
/// The xs size overrides the base's text and icon sizes, so it is written out whole.
#[cfg(feature = "hydrate")]
pub const GHOST_XS: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border \
    border-transparent font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] \
    disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 \
    aria-invalid:border-site-danger text-site-text hover:bg-site-bg-subtle h-7 gap-1 px-3 text-xs pointer-coarse:h-11 \
    has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3";
pub const GHOST_SM: &str = concat!(
    base!("border-transparent ", ""),
    "text-site-text hover:bg-site-bg-subtle h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3"
);
pub const GHOST_ICON_SM: &str = concat!(
    base!("border-transparent ", "gap-2 "),
    "text-site-text hover:bg-site-bg-subtle size-9 pointer-coarse:size-11"
);

/// How much a button stands out. One `Primary` in a view.
#[derive(Clone, Copy, Default)]
pub enum Variant {
    #[default]
    Default,
    Primary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, Default)]
pub enum Size {
    #[default]
    Default,
    Sm,
    IconSm,
}

impl Variant {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Primary => "primary",
            Self::Ghost => "ghost",
            Self::Danger => "danger",
        }
    }

    /// The classes of a button, for a link or a label that looks like one.
    pub const fn class(self, size: Size) -> &'static str {
        match (self, size) {
            (Self::Default, Size::Default) => DEFAULT,
            (Self::Default, Size::Sm) => DEFAULT_SM,
            (Self::Default, Size::IconSm) => DEFAULT_ICON_SM,
            (Self::Primary, Size::Default) => PRIMARY,
            (Self::Primary, Size::Sm) => PRIMARY_SM,
            (Self::Primary, Size::IconSm) => PRIMARY_ICON_SM,
            (Self::Danger, Size::Default) => DANGER,
            (Self::Danger, Size::Sm) => DANGER_SM,
            (Self::Danger, Size::IconSm) => DANGER_ICON_SM,
            (Self::Ghost, Size::Default) => GHOST,
            (Self::Ghost, Size::Sm) => GHOST_SM,
            (Self::Ghost, Size::IconSm) => GHOST_ICON_SM,
        }
    }
}

impl Size {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Sm => "sm",
            Self::IconSm => "icon-sm",
        }
    }
}

/// A `<button>` with a text label, as html for the browser. `act` is the `data-act` a click is told by.
#[cfg(feature = "hydrate")]
pub fn html(variant: &str, size: &str, class: &str, act: &str, label: &str) -> String {
    [
        r#"<button data-slot="button" data-variant=""#,
        variant,
        r#"" data-size=""#,
        size,
        r#"" class=""#,
        class,
        r#"" data-act=""#,
        act,
        r#""><span data-slot="button-label" class="contents">"#,
        &crate::browser::dom::esc(label),
        "</span></button>",
    ]
    .concat()
}

/// A button the server draws; a behaviour finds it by `act`.
#[cfg(feature = "ssr")]
#[component]
pub fn Button(
    #[prop(optional)] variant: Variant,
    #[prop(optional)] size: Size,
    act: &'static str,
    label: &'static str,
) -> impl IntoView {
    view! {
        <button
            data-slot="button"
            data-variant=variant.name()
            data-size=size.name()
            class=variant.class(size)
            data-act=act
        >
            <span data-slot="button-label" class="contents">
                {label}
            </span>
        </button>
    }
}

/// A link that looks like a button.
#[cfg(feature = "ssr")]
#[component]
pub fn ButtonLink(
    #[prop(into)] to: String,
    #[prop(optional)] variant: Variant,
    #[prop(optional)] size: Size,
    children: Children,
) -> impl IntoView {
    let (active, status) = link_state(&to, "");
    let class = format!("{} {active}", variant.class(size));
    view! {
        <a
            href=localized(&to)
            data-status=status
            aria-current=status.map(|_| "page")
            data-slot="button"
            data-variant=variant.name()
            data-size=size.name()
            class=class.trim_end().to_owned()
        >
            {children()}
        </a>
    }
}
