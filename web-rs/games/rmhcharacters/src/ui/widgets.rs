//! The shared controls as the React page has them (`components/ui/*`, `ui/controls.tsx`), written out: the same classes,
//! so the same Tailwind rules draw them.

use kit::{T, act, use_t};
use maud::{Html, html};

use super::{Msg, icons};

pub fn tc() -> T {
    use_t("c-rmhcharacters")
}

/// Classes merged as `cn()` does for the few that conflict: one of `extra` takes the place of one of `base` in the same
/// group and with the same prefix.
pub fn cn(base: &str, extra: &str) -> String {
    fn group(class: &str) -> Option<(&str, &str)> {
        let (prefix, name) = class.rsplit_once(':').unwrap_or(("", class));
        let group = ["justify-", "items-", "min-h-", "max-w-", "h-", "w-", "whitespace-", "py-", "px-", "gap-"]
            .into_iter()
            .find(|start| name.starts_with(start))
            .or_else(|| {
                ["text-xs", "text-sm", "text-base", "text-lg", "text-xl", "text-2xl"].contains(&name).then_some("size")
            })
            .or_else(|| ["text-left", "text-center", "text-right", "text-start"].contains(&name).then_some("align"))?;
        Some((prefix, group))
    }
    let taken: Vec<_> = extra.split_whitespace().filter_map(group).collect();
    let mut out: String = base
        .split_whitespace()
        .filter(|class| group(class).is_none_or(|g| !taken.contains(&g)))
        .collect::<Vec<_>>()
        .join(" ");
    for class in extra.split_whitespace() {
        out.push(' ');
        out.push_str(class);
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum V {
    Default,
    Primary,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, PartialEq)]
pub enum S {
    Default,
    Xs,
    Sm,
    Icon,
}

/// `buttonVariants`.
pub fn btn(variant: V, size: S) -> String {
    let base = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger";
    let variant = match variant {
        V::Default => "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle",
        V::Primary => "bg-site-accent text-site-accent-fg hover:opacity-88",
        V::Ghost => "text-site-text hover:bg-site-bg-subtle",
        V::Danger => "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle",
    };
    let size = match size {
        S::Default | S::Sm => "h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3",
        S::Xs => "h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3",
        S::Icon => "size-9 pointer-coarse:size-11",
    };
    cn(&[base, " ", variant].concat(), size)
}

/// A button that sends `msg`.
pub fn button(variant: V, size: S, msg: &Msg, body: Html) -> Html {
    html! { button type="button" data-slot="button" class=(btn(variant, size)) data-do=(act(msg)) { (body) } }
}

pub fn button_off(variant: V, size: S, msg: &Msg, off: bool, body: Html) -> Html {
    html! { button type="button" data-slot="button" class=(btn(variant, size)) disabled[off] data-do=(act(msg)) { (body) } }
}

/// The way out, a link so that it works before and without the script.
pub fn exit() -> Html {
    html! {
        a data-slot="button" class=(btn(V::Ghost, S::Default)) href="/games" {
            (icons::log_out("")) " " (tc().s("roster.exit", "Exit"))
        }
    }
}

/// The button a `form` sends itself with.
pub fn submit(variant: V, msg: &Msg, off: bool, body: Html) -> Html {
    html! { button type="submit" data-slot="button" class=(btn(variant, S::Default)) disabled[off] data-do=(act(msg)) { (body) } }
}

pub const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

pub const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

/// The `Select`'s trigger, on the browser's own control. `app`: the app tier, else the site tier.
pub fn select_class(app: bool) -> &'static str {
    if app {
        "w-full min-w-0 cursor-pointer h-10 px-3 py-2 rounded-app-sm border border-app-border bg-app-surface text-app-text text-sm hover:border-app-border-bright focus-visible:border-app-accent focus-visible:ring-2 focus-visible:ring-app-accent disabled:cursor-not-allowed disabled:opacity-50"
    } else {
        "w-full min-w-0 cursor-pointer h-10 px-3 py-2 rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50"
    }
}

/// `nativeSelectClass`.
pub const NATIVE_SELECT: &str = "h-9 w-full min-w-0 rounded-app-sm border border-app-border bg-app-surface px-2 text-sm text-app-text pointer-coarse:h-11";

/// Classes for a field that still needs a choice.
pub fn warn_if(on: bool) -> &'static str {
    if on { " rmhc-needs" } else { "" }
}

/// An `option`, selected when `value` is the one shown.
pub fn option(value: &str, current: &str, label: impl maud::ToHtml) -> Html {
    html! { option value=(value) selected[value == current] { (label) } }
}

pub struct Choose<'a> {
    pub class: &'a str,
    pub value: &'a str,
    pub label: &'a str,
    pub invalid: bool,
    /// The message, with `"$value"` where the choice goes.
    pub msg: Msg,
    pub options: Html,
}

pub fn select(of: Choose) -> Html {
    let Choose { class, value, label, invalid, msg, options } = of;
    html! {
        select class=(class) data-value=(value) aria-label=[(!label.is_empty()).then_some(label)]
            aria-invalid=[invalid.then_some("true")] data-change=(act(&msg)) { (options) }
    }
}

pub fn checkbox(on: bool, label: Option<&str>, msg: &Msg) -> Html {
    html! {
        input type="checkbox" data-slot="checkbox"
            class="size-4 shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5 rounded-site-sm"
            aria-label=[label] checked[on] data-change=(act(msg));
    }
}

pub fn switch(on: bool, label: &str, describedby: Option<&str>, msg: &Msg) -> Html {
    let track = if on { "bg-site-accent" } else { "bg-site-border" };
    let knob = if on { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" };
    html! {
        span class="inline-flex shrink-0" {
            button type="button" role="switch" aria-checked=(if on { "true" } else { "false" }) data-slot="switch"
                class={ "relative block h-5 w-11 shrink-0 rounded-full cursor-pointer transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] " (track) }
                aria-label=(label) aria-describedby=[describedby] data-do=(act(msg)) {
                span aria-hidden="true" class={ "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none " (knob) } {}
            }
        }
    }
}

/// `Skeleton`.
pub fn skeleton(class: &str) -> Html {
    let radius =
        if class.split(' ').any(|c| c == "rounded" || c.starts_with("rounded-")) { "" } else { "rounded-site-sm " };
    html! { div data-slot="skeleton" aria-hidden="true" class={ (radius) "bg-site-bg-subtle " (class) } {} }
}

pub fn section(title: &str, needs: usize, class: &str, action: Html, body: Html) -> Html {
    let needs_class = if needs > 0 { " rmhc-needs-section" } else { "" };
    html! {
        section class={ "border-b border-app-border py-4" (needs_class) " " (class) } {
            div class="mb-3 flex items-center justify-between gap-3" {
                h2 class="flex items-center gap-2 text-base font-semibold text-app-text" {
                    (title)
                    (needs_count(needs))
                }
                (action)
            }
            (body)
        }
    }
}

pub fn field(label: &str, body: Html) -> Html {
    html! {
        label class="flex min-w-0 flex-col gap-1 text-sm" {
            span class="font-medium text-app-text-muted" { (label) }
            (body)
        }
    }
}

pub fn muted(class: &str, body: impl maud::ToHtml) -> Html {
    html! { p class={ "text-sm text-app-text-muted " (class) } { (body) } }
}

/// A toggle drawn as a bordered chip.
pub fn chip(on: bool, off: bool, title: Option<&str>, msg: &Msg, body: Html) -> Html {
    let state = if on {
        "border-app-accent bg-app-surface-active font-medium text-app-text"
    } else {
        "border-app-border bg-app-surface text-app-text-muted hover:bg-app-surface-hover"
    };
    html! {
        button type="button" aria-pressed=(if on { "true" } else { "false" }) disabled[off] title=[title] data-do=(act(msg))
            class={ "inline-flex min-h-9 items-center gap-1.5 rounded-app-sm border px-3 text-sm transition-[background-color,border-color,color] duration-100 pointer-coarse:min-h-11 disabled:opacity-45 " (state) } {
            @if on { (icons::check("size-3.5")) }
            (body)
        }
    }
}

/// `msg(n)` sets the value to `n`.
pub fn stepper(label: &str, value: i32, min: i32, max: i32, msg: impl Fn(i32) -> Msg) -> Html {
    let t = tc();
    let class = "inline-flex size-8 items-center justify-center rounded-app-sm border border-app-border bg-app-surface text-app-text hover:bg-app-surface-hover disabled:opacity-45 pointer-coarse:size-11";
    html! {
        div class="inline-flex items-center gap-1" role="group" aria-label=(label) {
            button type="button" class=(class) disabled[value <= min] data-do=(act(&msg((value - 1).max(min))))
                aria-label=(t.with("stepper.less", "Decrease {{label}}", &[("label", &label)])) {
                (icons::minus("size-3.5"))
            }
            span class="min-w-8 text-center font-mono text-sm tabular-nums" { (value) }
            button type="button" class=(class) disabled[value >= max] data-do=(act(&msg((value + 1).min(max))))
                aria-label=(t.with("stepper.more", "Increase {{label}}", &[("label", &label)])) {
                (icons::plus("size-3.5"))
            }
        }
    }
}

pub fn stat_row(label: &str, value: Html, note: &str) -> Html {
    html! {
        div class="flex items-baseline justify-between gap-3 border-b border-app-border py-1.5 last:border-b-0" {
            span class="text-sm text-app-text-muted" { (label) }
            span class="text-right" {
                span class="font-mono text-sm tabular-nums text-app-text" { (value) }
                @if !note.is_empty() { span class="block text-xs text-app-text-muted" { (note) } }
            }
        }
    }
}

pub fn issues(all: &[String]) -> Html {
    if all.is_empty() {
        return muted("", tc().s("issues.none", "No rules problems found."));
    }
    html! {
        ul class="flex flex-col gap-1 text-sm" {
            @for issue in all { li class="border-l-2 border-app-warning pl-2 text-app-text" { (issue) } }
        }
    }
}

/// "3 to choose", beside a section's title.
pub fn needs_count(n: usize) -> Html {
    if n == 0 {
        return html! {};
    }
    html! {
        span class="inline-flex items-center gap-1 rounded-app-sm border border-app-warning px-1.5 py-0.5 text-xs font-medium text-app-warning" {
            (icons::alert_triangle("size-3"))
            (tc().count("needs.count", "{{count}} to choose", "{{count}} to choose", n as i64))
        }
    }
}

/// A "Choose" marker beside one unfilled field.
pub fn needs(show: bool) -> Html {
    if !show {
        return html! {};
    }
    html! {
        span class="inline-flex items-center gap-1 text-xs font-medium text-app-warning" {
            (icons::alert_triangle("size-3.5"))
            (tc().s("needs.choose", "Choose"))
        }
    }
}

pub struct PickerItem {
    pub id: String,
    pub name: String,
    pub meta: String,
    pub text: String,
}

/// A searchable list for choices that run to hundreds of entries: the chosen first, each row opening to its rules.
/// `key` names this picker on the page; `state` is what was typed and which row is open.
pub fn picker(
    key: &str,
    items: &[PickerItem],
    selected: &[String],
    state: (&str, &str),
    placeholder: &str,
    empty: &str,
    toggle: impl Fn(&str) -> Msg,
) -> Html {
    let t = tc();
    let (query, open) = state;
    let q = query.trim().to_lowercase();
    let found =
        |i: &&PickerItem| q.is_empty() || i.name.to_lowercase().contains(&q) || i.meta.to_lowercase().contains(&q);
    let on = |i: &&PickerItem| selected.contains(&i.id);
    let shown: Vec<&PickerItem> =
        items.iter().filter(found).filter(on).chain(items.iter().filter(found).filter(|i| !on(i))).take(250).collect();
    html! {
        div class="flex flex-col gap-2" data-key=(key) {
            input data-slot="input" class=(INPUT) value=(query) placeholder=(placeholder) aria-label=(placeholder)
                data-input=(act(&Msg::PickerQuery(key.into(), "$value".into())));
            ul class="rmhc-list rounded-app-sm border border-app-border" {
                @if shown.is_empty() { li class="p-3 text-sm text-app-text-muted" { (empty) } }
                @for item in shown {
                    @let chosen = selected.contains(&item.id);
                    @let state = if chosen { "border-app-accent bg-app-accent text-app-accent-fg" } else { "border-app-border bg-app-surface" };
                    @let expanded = open == item.id;
                    li class="border-b border-app-border last:border-b-0" data-key=(item.id) {
                        div class="flex items-center gap-2 px-2 py-1.5" {
                            button type="button" aria-pressed=(if chosen { "true" } else { "false" }) data-do=(act(&toggle(&item.id)))
                                class={ "inline-flex size-8 shrink-0 items-center justify-center rounded-app-sm border pointer-coarse:size-11 disabled:opacity-45 " (state) }
                                aria-label=(if chosen { t.with("picker.remove", "Remove {{name}}", &[("name", &item.name)]) }
                                    else { t.with("picker.add", "Add {{name}}", &[("name", &item.name)]) }) {
                                @if chosen { (icons::check("size-4")) } @else { (icons::plus("size-4")) }
                            }
                            button type="button" class="flex min-w-0 flex-1 flex-col items-start gap-0.5 rounded-app-sm px-2.5 py-1.5 text-left transition-[background-color] duration-100 hover:bg-app-surface-hover"
                                aria-expanded=(if expanded { "true" } else { "false" })
                                data-do=(act(&Msg::PickerOpen(key.into(), if expanded { String::new() } else { item.id.clone() }))) {
                                span class="text-sm font-medium text-app-text" { (item.name) }
                                @if !item.meta.is_empty() { span class="font-mono text-xs text-app-text-muted" { (item.meta) } }
                            }
                        }
                        @if expanded && !item.text.is_empty() {
                            p class="rmhc-prose px-12 pb-3 text-sm text-app-text-muted" { (item.text) }
                        }
                    }
                }
            }
        }
    }
}
