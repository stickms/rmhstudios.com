//! The pieces the screens repeat: words, icons, the site's button, tabs and field as the React page draws them, a
//! player's picture, and the marks of the washes.

use std::borrow::Cow;

use kit::{Html, T, html, use_t};

use crate::engine::data::{ART, Difficulty, RULES};

/// The game's words.
pub fn t() -> T {
    use_t("c-laundry-sort")
}

/// A lucide icon. One with a label is read out; one without is decoration.
pub fn icon(name: &str, class: &str, label: Option<&str>) -> Html {
    let inside = ART.icons.get(name).map_or("", |svg| svg.0);
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            role=[label.map(|_| "img")] aria-label=[label] aria-hidden=[label.is_none().then_some("true")] {
            (Html::from_already_escaped(inside.to_owned()))
        }
    }
}

const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 ";

/// `components/ui/button.tsx`, in the looks and sizes the game has.
#[derive(Clone, Copy)]
pub struct Button<'a> {
    ghost: bool,
    size: &'static str,
    class: &'a str,
    label: Option<&'a str>,
    off: bool,
}

pub const PLAIN: Button = Button { ghost: false, size: "default", class: "", label: None, off: false };
pub const GHOST: Button = Button { ghost: true, ..PLAIN };

impl<'a> Button<'a> {
    pub const fn size(self, size: &'static str) -> Self {
        Self { size, ..self }
    }
    pub const fn class(self, class: &'a str) -> Self {
        Self { class, ..self }
    }
    pub const fn label(self, label: &'a str) -> Self {
        Self { label: Some(label), ..self }
    }
    pub const fn off(self, off: bool) -> Self {
        Self { off, ..self }
    }

    fn classes(self) -> String {
        let look = if self.ghost {
            "border-transparent text-site-text hover:bg-site-bg-subtle "
        } else {
            "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle "
        };
        let size = match self.size {
            "xs" => "h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3 ",
            "sm" => "h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3 ",
            "icon" => "size-9 gap-2 pointer-coarse:size-11 ",
            _ => "h-9 gap-2 px-4 pointer-coarse:h-11 has-[>svg]:px-3 ",
        };
        [BUTTON, look, size, self.class].concat()
    }

    /// Does `msg` when it is pressed.
    pub fn does(self, msg: String, inside: Html) -> Html {
        html! {
            button type="button" data-slot="button" data-variant=(if self.ghost { "ghost" } else { "default" })
                data-size=(self.size) class=(self.classes()) data-do=(msg) aria-label=[self.label] disabled[self.off] {
                (inside)
            }
        }
    }

    /// Sends the form it is in.
    pub fn submits(self, inside: Html) -> Html {
        html! {
            button type="submit" data-slot="button" data-variant="default" data-size=(self.size) class=(self.classes())
                disabled[self.off] { (inside) }
        }
    }

    pub fn goes(self, href: &str, inside: Html) -> Html {
        html! {
            a href=(href) data-slot="button" data-variant=(if self.ghost { "ghost" } else { "default" })
                data-size=(self.size) class=(self.classes()) { (inside) }
        }
    }
}

/// One of `components/ui/tabs.tsx`'s: what it says, what it does, and whether it is the one that is on.
pub struct Tab {
    pub label: Cow<'static, str>,
    pub msg: String,
    pub on: bool,
}

/// The Tab key reaches the one that is on; the kit's arrows go to the others.
pub fn tabs(label: &str, all: impl IntoIterator<Item = Tab>, off: bool) -> Html {
    html! {
        div data-slot="liquid-tabs-sheet" class="surface-field w-full min-w-0 max-w-full rounded-[var(--site-control-radius)]" {
            div role="tablist" aria-label=(label) data-slot="liquid-tabs" class="relative w-full min-w-0 p-1" {
                @for tab in all {
                    button type="button" role="tab" aria-selected=(tab.on) tabindex=(if tab.on { "0" } else { "-1" }) data-do=(tab.msg) disabled[off]
                        class={ "relative flex min-w-max shrink-0 items-center justify-center gap-1.5 rounded-[var(--tab-radius)] font-medium whitespace-nowrap transition-colors duration-site-fast disabled:cursor-not-allowed disabled:opacity-40 min-h-10 pointer-coarse:min-h-11 px-4.5 py-2.5 text-sm "
                            (if tab.on { "text-site-text" } else { "text-site-text-muted hover:text-site-text" }) } {
                        @if tab.on {
                            span aria-hidden="true" data-tab-thumb="" class="absolute inset-0 rounded-[var(--tab-radius)]" {}
                        }
                        span class="relative z-1" { (tab.label) }
                    }
                }
            }
        }
    }
}

pub fn difficulty(of: Difficulty) -> &'static str {
    match of {
        Difficulty::Relaxed => t().s("difficulty-relaxed", "Relaxed"),
        Difficulty::Standard => t().s("difficulty-standard", "Standard"),
        Difficulty::Frantic => t().s("difficulty-frantic", "Frantic"),
    }
}

/// A round's length and pace, on the menu and in a lobby. `duration` and `pace` give what a press of one does.
pub fn rules(
    now: (i32, Difficulty),
    off: bool,
    duration: impl Fn(i32) -> String,
    pace: impl Fn(Difficulty) -> String,
) -> Html {
    let length = t().s("round-length", "Round length");
    let how = t().s("difficulty", "Difficulty");
    let lengths = RULES.durations.iter().map(|&seconds| Tab {
        label: t().count("seconds-short", "{{count}}s", "{{count}}s", seconds.into()),
        msg: duration(seconds),
        on: seconds == now.0,
    });
    let paces = RULES.difficulties.iter().map(|tuning| Tab {
        label: difficulty(tuning.id).into(),
        msg: pace(tuning.id),
        on: tuning.id == now.1,
    });
    html! {
        div class="space-y-3" {
            div class="space-y-1.5" {
                p class="ls-muted text-[11px] font-semibold uppercase tracking-widest" { (length) }
                (tabs(length, lengths, off))
            }
            div class="space-y-1.5" {
                p class="ls-muted text-[11px] font-semibold uppercase tracking-widest" { (how) }
                (tabs(how, paces, off))
            }
        }
    }
}

/// `URLSearchParams`' way to write a value.
pub fn encoded(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(byte.into()),
            b' ' => out.push('+'),
            _ => out.extend(['%', HEX[usize::from(byte >> 4)].into(), HEX[usize::from(byte & 15)].into()]),
        }
    }
    out
}

/// A player's picture, 24 pixels wide. One from elsewhere comes through the site. Under it lies the site's own, for one
/// that does not come.
pub fn avatar(url: Option<&str>) -> Html {
    const DEFAULT: &str = "/images/social/default_avatar.png";
    let src = match url.filter(|url| !url.is_empty()) {
        Some(own) if own.starts_with('/') => own.to_owned(),
        Some(other) => ["/api/image-proxy?url=", &encoded(other), "&w=160&q=75"].concat(),
        None => DEFAULT.to_owned(),
    };
    html! {
        img src=(src) alt="" width="24" height="24" data-slot="avatar"
            class="ls-avatar size-6 shrink-0 rounded-full object-cover bg-site-bg-subtle";
    }
}

/// The four washes in the bins' order, each with its mark: no sort needs its colour.
pub fn legend(compact: bool) -> Html {
    let names = names();
    let size = if compact { 13 } else { 16 };
    html! {
        ul class=(if compact {
            "flex flex-wrap items-center justify-center gap-x-3 gap-y-1"
        } else {
            "grid grid-cols-2 gap-2 sm:grid-cols-4"
        }) {
            @for ((wash, mark), name) in RULES.washes.iter().zip(&ART.marks).zip(names) {
                li class=(if compact {
                    "flex items-center gap-1.5 text-[11px] font-semibold"
                } else {
                    "ls-panel flex items-center gap-2 px-2.5 py-1.5 text-xs font-semibold"
                }) {
                    svg width=(size) height=(size) viewBox="0 0 16 16" aria-hidden="true" focusable="false" {
                        (Html::from_already_escaped(mark.0.to_owned()))
                    }
                    span style={ "color:" (wash.hex) } { (name) }
                }
            }
        }
    }
}

/// What the washes are called.
pub fn names() -> [&'static str; 4] {
    let t = t();
    [t.s("wash-reds", "Reds"), t.s("wash-blues", "Blues"), t.s("wash-golds", "Golds"), t.s("wash-greens", "Greens")]
}

/// The site's one loading mark.
pub fn spinner() -> Html {
    let label = use_t("c-ui").s("loading", "Loading…");
    html! {
        span class="inline-block size-6 shrink-0 animate-spin rounded-full border-2 border-current border-t-transparent align-middle text-site-accent opacity-80"
            role="status" aria-label=(label) {}
    }
}

/// A full screen of controls over the room.
pub fn overlay(key: &str, class: &str, inside: Html) -> Html {
    html! { div class={ "ls-overlay z-40 backdrop-blur-[2px] " (class) } data-key=(key) { (inside) } }
}
