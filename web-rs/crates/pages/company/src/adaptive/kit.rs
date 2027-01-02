//! The page kit (`components/rmhtech/kit.tsx`, styles `kit.css`): the parts every page is composed from.

use leptos::prelude::*;

/// The wrapper every page renders inside `<main>` (`AiPage`, Shell.tsx).
pub fn ai_page(id: &'static str, class: &'static str, children: impl IntoView) -> impl IntoView {
    let class = format!("ai-page ai-p-{id} {class}").trim().to_owned();
    view! { <div class=class data-ai-page=id data-ground="paper">{children}</div> }
}

#[component]
pub fn Band(
    ground: &'static str,
    #[prop(default = "base")] width: &'static str,
    #[prop(default = "")] class: &'static str,
    #[prop(optional)] labelled_by: Option<&'static str>,
    #[prop(optional)] tight: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <section
            aria-labelledby=labelled_by
            class=format!("ai-band {class}").trim().to_owned()
            data-ground=ground
            data-tight=tight.then_some("")
        >
            <div class="ai-band-in" data-width=width>
                {children()}
            </div>
        </section>
    }
}

/// The second tone of a title, set after it.
fn turned(turn: Option<&'static str>) -> Option<impl IntoView> {
    turn.map(|turn| view! { " " <span class="ai-turn">{turn}</span> })
}

#[component]
pub fn Hero(
    title: &'static str,
    #[prop(optional)] turn: Option<&'static str>,
    #[prop(optional)] lede: Option<&'static str>,
    #[prop(optional, into)] actions: Option<AnyView>,
    #[prop(optional, into)] media: Option<AnyView>,
    #[prop(default = "center")] align: &'static str,
) -> impl IntoView {
    view! {
        <header class="ai-hero2" data-align=align>
            <div class="ai-hero2-text">
                <h1 id="ai-h1" class="ai-hero2-title ai-hero2-in" style="--i:1">
                    {title}
                    {turned(turn)}
                </h1>
                {lede.map(|lede| view! { <p class="ai-hero2-lede ai-hero2-in" style="--i:2">{lede}</p> })}
                {actions.map(|a| view! { <div class="ai-actions ai-hero2-in" style="--i:3">{a}</div> })}
            </div>
            {media.map(|m| view! { <div class="ai-hero2-media ai-hero2-in" style="--i:4">{m}</div> })}
        </header>
    }
}

#[component]
pub fn SectionHead(
    id: &'static str,
    title: &'static str,
    #[prop(optional)] turn: Option<&'static str>,
    #[prop(optional)] lede: Option<&'static str>,
    #[prop(default = "start")] align: &'static str,
    #[prop(default = 2)] level: u8,
) -> impl IntoView {
    let heading = if level == 2 {
        view! { <h2 id=id class="ai-head-title">{title}{turned(turn)}</h2> }.into_any()
    } else {
        view! { <h3 id=id class="ai-head-title">{title}{turned(turn)}</h3> }.into_any()
    };
    view! {
        <div class="ai-head" data-align=align data-rise="">
            {heading}
            {lede.map(|lede| view! { <p class="ai-head-lede">{lede}</p> })}
        </div>
    }
}

/// The closing call: a centred line, a sentence and two actions.
pub fn cta(
    id: &'static str,
    title: &'static str,
    body: Option<&'static str>,
    actions: impl IntoView + 'static,
) -> impl IntoView {
    view! {
        <div class="ai-cta" data-rise="">
            <h2 id=id class="ai-cta-title">
                {title}
            </h2>
            {body.map(|body| view! { <p class="ai-cta-body">{body}</p> })}
            <div class="ai-actions">{actions}</div>
        </div>
    }
}

/// The arrow after a text link.
pub fn chevron() -> impl IntoView {
    view! {
        <span class="ai-chev" aria-hidden="true">
            {" ›"}
        </span>
    }
}

/// The inner layout of one row link.
pub fn row_inner(title: &'static str, meta: impl IntoView + 'static) -> impl IntoView {
    view! {
        <span class="ai-row-title">{title}</span>
        <span class="ai-row-meta">{meta}</span>
        <span class="ai-row-arrow" aria-hidden="true">
            "→"
        </span>
    }
}
