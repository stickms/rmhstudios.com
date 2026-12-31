//! The pieces the screens repeat (`ui.tsx`, `CardFace.tsx`, `Dice.tsx`): icons, a button, a panel, a seat's face, a
//! card and the dice.

use kit::{Html, html};

use super::words::{bots, effect_label, t};
use crate::engine::data::{ART, Color, Effect, RULES};
use crate::engine::deck::{Card, effect_of};

/// A lucide icon. One with a label is read out; one without is decoration.
pub fn icon(name: &str, class: &str, label: Option<&str>) -> Html {
    let inside = ART.icons.get(name).map_or("", |svg| svg.0);
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            aria-label=[label] aria-hidden=[label.is_none().then_some("true")] role=[label.map(|_| "img")] {
            (Html::from_already_escaped(inside.to_owned()))
        }
    }
}

/// `HornButton`.
pub struct Button<'a> {
    pub variant: &'static str,
    pub small: bool,
    pub class: &'a str,
    /// What a press sends.
    pub msg: Option<String>,
    pub off: bool,
    pub label: Option<&'a str>,
    /// Sends a form: Enter in its field presses it.
    pub submit: bool,
}

pub fn button(variant: &'static str, msg: String) -> Button<'static> {
    Button { variant, small: false, class: "", msg: Some(msg), off: false, label: None, submit: false }
}

impl<'a> Button<'a> {
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn class(mut self, class: &'a str) -> Self {
        self.class = class;
        self
    }
    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }
    pub fn submit(mut self) -> Self {
        self.submit = true;
        self
    }

    pub fn classes(&self) -> String {
        let size = match (self.small, self.class.contains("px-0")) {
            (true, _) => "min-h-9 px-2.5 py-1.5 text-xs pointer-coarse:min-h-11 pointer-coarse:min-w-11",
            (false, false) => "min-h-11 px-4 py-2.5 text-sm",
            (false, true) => "min-h-11 py-2.5 text-sm",
        };
        let look = match self.variant {
            "primary" => "bg-app-accent text-app-accent-fg hover:bg-app-accent-hover",
            "ghost" => "text-app-text-muted hover:bg-app-surface-hover hover:text-app-text",
            "danger" => "bg-transparent text-app-danger border border-app-danger hover:bg-app-danger-dim",
            _ => "bg-app-surface text-app-text border border-app-border hover:bg-app-surface-hover",
        };
        [
            "inline-flex items-center justify-center gap-2 rounded-app-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-45",
            size,
            look,
            self.class,
        ]
        .join(" ")
    }

    pub fn holding(&self, inside: Html) -> Html {
        html! {
            button type=(if self.submit { "submit" } else { "button" }) data-horn-variant=(self.variant)
                class=(self.classes()) data-do=[self.msg.as_deref()] aria-label=[self.label] disabled[self.off] {
                (inside)
            }
        }
    }
}

/// A seat's face, or its initial.
pub fn avatar(name: &str, url: Option<&str>, size: u32, extra: &str) -> Html {
    let side = ["width:", &size.to_string(), "px;height:", &size.to_string(), "px"].concat();
    match url.filter(|url| !url.is_empty()) {
        Some(url) => html! {
            img src=(url) alt="" width=(size) height=(size) class={ "shrink-0 rounded-full object-cover " (extra) }
                style=(side);
        },
        None => {
            let initial: String = name.trim().chars().next().unwrap_or('?').to_uppercase().collect();
            let style = [&side, ";font-size:", &kit::js::round(f64::from(size) * 0.42).to_string(), "px"].concat();
            html! {
                span aria-hidden="true" class={ "grid shrink-0 place-items-center rounded-full bg-app-surface-active font-semibold text-app-text-muted " (extra) }
                    style=(style) { (initial) }
            }
        }
    }
}

/// The mark beside a bot's name.
pub fn bot_mark(bot: bool) -> Html {
    html! { @if bot { (icon("bot", "me-1 inline size-3 align-baseline text-app-text-dim", None)) } }
}

pub fn practice_line() -> Html {
    html! {
        p class="text-center text-xs text-app-text-muted" role="note" {
            (bots().s("practice-line", "Practice table: not on the board"))
        }
    }
}

fn color_var(color: Color) -> &'static str {
    match color {
        Color::Azure => "var(--gh-azure)",
        Color::Crimson => "var(--gh-crimson)",
        Color::Verdant => "var(--gh-verdant)",
        Color::Amber => "var(--gh-amber)",
    }
}

fn effect_icon(effect: Effect) -> &'static str {
    match effect {
        Effect::Glimpse => "eye",
        Effect::Accuse => "flame",
        Effect::Ward => "shield",
        Effect::Scry => "scanEye",
        Effect::Swap => "repeat",
    }
}

/// A card. With a press it is a button (`chosen`, and whether it may be played); without, a picture of one.
pub fn card_face(card: &Card, class: &str, press: Option<(String, bool, bool)>) -> Html {
    let effect = effect_of(card);
    let swap = card.rank == RULES.swap_rank;
    let name = t().with(
        "card-aria",
        "{{effect}}, {{color}} {{rank}}",
        &[("effect", &effect_label(effect)), ("color", &card.color.word()), ("rank", &card.rank)],
    );
    let style = ["--gh-card:", color_var(card.color)].concat();
    let glyph = ["color:", color_var(card.color)].concat();
    let body = html! {
        span class="flex items-start justify-between" {
            span class="font-mono text-[0.625rem] leading-none text-app-text-dim" { (card.rank) }
            @if swap {
                span class="text-[0.5625rem] leading-none font-bold tracking-[0.08em] uppercase" style="color:var(--gh-swap)" {
                    (t().s("card-seven-flag", "VII"))
                }
            }
        }
        span class="mx-auto" style=(glyph) { (icon(effect_icon(effect), "size-6 shrink-0", None)) }
        span class="text-center text-[0.6875rem] leading-tight font-semibold" { (effect_label(effect)) }
    };
    match press {
        None => html! {
            span class={ "gh-card " (class) } data-key=(card.id) data-swap=(swap) data-selected="false" style=(style)
                aria-label=(name) role="img" { (body) }
        },
        Some((msg, chosen, off)) => html! {
            button type="button" data-key=(card.id) data-do=(msg) disabled[off] aria-pressed=(chosen) aria-label=(name)
                class={ "gh-card disabled:cursor-not-allowed disabled:opacity-50 " (class) } data-swap=(swap)
                data-selected=(chosen) style=(style) { (body) }
        },
    }
}

/// Which of the nine cells carry a pip.
fn pips(face: i32) -> &'static [u8] {
    match face {
        2 => &[0, 8],
        3 => &[0, 4, 8],
        4 => &[0, 2, 6, 8],
        5 => &[0, 2, 4, 6, 8],
        6 => &[0, 2, 3, 5, 6, 8],
        _ => &[4],
    }
}

fn die(face: Option<i32>) -> Html {
    let Some(face) = face else {
        return html! {
            span class="gh-die" data-hidden="true" aria-label=(t().s("die-hidden", "A die you cannot see")) role="img" { "?" }
        };
    };
    let lit = pips(face);
    html! {
        span class="gh-die" data-hidden="false" role="img" aria-label=(t().with("die-face", "A {{face}}", &[("face", &face)])) {
            @for cell in 0..9 {
                span class=(if lit.contains(&cell) { "gh-pip-dot" } else { "" }) aria-hidden="true" {}
            }
        }
    }
}

/// The dice as this seat was sent them: none for the one who rolled.
pub fn dice(faces: Option<&[i32]>, total: Option<i32>, glimpsed: bool) -> Html {
    let said = match faces {
        Some(faces) => {
            let list: Vec<String> = faces.iter().map(ToString::to_string).collect();
            t().with("dice-aria-visible", "The dice: {{faces}}", &[("faces", &list.join(", "))]).into_owned()
        }
        None => t().s("dice-aria-hidden", "The dice, hidden from you").to_owned(),
    };
    html! {
        div class="gh-orb" data-jelly-zone="playfield" {
            div class="flex items-center justify-center gap-2.5" role="group" aria-label=(said) {
                @match faces {
                    Some(faces) => { @for face in faces { (die(Some(*face))) } }
                    None => { @for _ in 0..RULES.dice_count { (die(None)) } }
                }
            }
            @if let Some(total) = total {
                p class="text-center text-sm text-app-text-muted" {
                    span class="font-semibold text-app-text" { (t().with("dice-total", "Total {{total}}", &[("total", &total)])) }
                    @if glimpsed {
                        span class="ms-2 inline-flex items-center gap-1 text-(--gh-azure)" {
                            (icon("eye", "size-3.5", None)) (t().s("dice-glimpsed", "bought with Azure"))
                        }
                    }
                }
            } @else {
                p class="text-center text-sm text-app-text-dim" { (t().s("dice-hidden-note", "You cannot see these. Ask the table.")) }
            }
        }
    }
}
