//! What React takes from `components/shared` and `components/ui`: the shell, the bar, the toasts and the dialogs, in
//! their own markup and classes.

use kit::{Html, act, html, use_t};

use super::icons::icon;
use super::{Msg, Status};

pub const BUTTON_BASE: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger";

/// `components/ui/button`: `variant` and `size` as there.
pub fn button_class(variant: &str, size: &str) -> String {
    let variant = match variant {
        "primary" => "border-transparent bg-site-accent text-site-accent-fg hover:opacity-88",
        "ghost" => "border-transparent text-site-text hover:bg-site-bg-subtle",
        "danger" => "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle",
        _ => "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle",
    };
    let size = match size {
        "xs" => "h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3",
        "sm" => "h-9 gap-1.5 px-4 text-sm pointer-coarse:h-11 has-[>svg]:px-3",
        _ => "h-9 px-4 text-sm pointer-coarse:h-11 has-[>svg]:px-3",
    };
    // `cn` drops the base's icon size where the size has its own.
    let base = if size.contains("]:size-3") {
        BUTTON_BASE.replace("[&_svg:not([class*='size-'])]:size-4 ", "")
    } else {
        BUTTON_BASE.to_owned()
    };
    [&base, variant, size].join(" ")
}

pub fn skeleton(class: &str) -> Html {
    let radius = if class.contains("rounded") { "" } else { "rounded-site-sm " };
    html! { div data-slot="skeleton" class={ (radius) "bg-site-bg-subtle " (class) } {} }
}

/// The dot of a connection, and what it says.
fn dot(status: Status) -> (&'static str, &'static str) {
    let t = use_t("shared");
    match status {
        Status::Idle => ("text-app-text-dim", t.s("not-connected", "Not connected")),
        Status::Connecting => ("text-app-warning", t.s("connecting", "Connecting…")),
        Status::Connected => ("text-app-success", t.s("connected", "Connected")),
        Status::Reconnecting => ("text-app-warning", t.s("reconnecting", "Reconnecting…")),
    }
}

/// `AppShell`: the palette's root, the toasts and the reconnect strip above the app, dialogs inside it.
pub fn shell(theme: &str, status: Status, toasts: &[Toast], app: Html) -> Html {
    let (appearance, class) = match theme {
        "light" => ("light", "app-light"),
        "high-contrast" => ("high-contrast", "app-high-contrast"),
        _ => ("dark", ""),
    };
    let t = use_t("shared");
    html! {
        div class={ "app-theme app-wash rmhtube-theme " (class) } data-app-theme=(appearance) data-tier="app"
            data-fluid-press-scope="true" {
            (toaster(toasts))
            @if matches!(status, Status::Connecting | Status::Reconnecting) {
                @let tone = if status == Status::Reconnecting { "var(--app-warning, #d9c36e)" } else { "var(--app-info, #7cacd4)" };
                div role="status" aria-live="polite" class="flex items-center justify-center gap-2 px-3 py-1.5 text-xs font-medium"
                    style={ "color:" (tone) ";background-color:color-mix(in srgb, currentColor 12%, transparent);border-bottom:1px solid color-mix(in srgb, currentColor 28%, transparent)" } {
                    (icon("loader-circle", "h-3.5 w-3.5 shrink-0 app-spin"))
                    span { (if status == Status::Reconnecting { t.s("reconnecting", "Reconnecting…") } else { t.s("connecting", "Connecting…") }) }
                }
            }
            (app)
        }
    }
}

/// `AppHeader` as the landing uses it: the way back, the name, the connection's dot.
pub fn header(back_label: &str, back_href: &str, status: Status) -> Html {
    let (tone, label) = dot(status);
    html! {
        header data-liquid-surface="true" class="grid h-16 shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 px-3 sm:px-4 " {
            div class="flex min-w-0 items-center gap-2" {
                a href=(back_href) class="flex items-center gap-1.5 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text" {
                    (icon("arrow-left", "h-4 w-4 shrink-0 rtl-flip"))
                    span class="hidden truncate xs:inline" { (back_label) }
                    span class="sr-only xs:hidden" { (back_label) }
                }
            }
            h1 class="hidden truncate px-2 text-lg font-bold tracking-tight sm:block" style="font-family:var(--app-font-display)" { "RMH Tube" }
            div class="flex min-w-0 items-center justify-end gap-2" {
                span class={ "shrink-0 " (tone) } title=(label) role="img" aria-label=(label) {
                    (icon("circle", "h-3 w-3 fill-current"))
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u32,
    /// `success`, `error`, `warning` or `info`.
    pub kind: &'static str,
    pub message: String,
    pub exiting: bool,
    /// A link on the toast: its words and address.
    pub action: Option<(&'static str, &'static str)>,
}

fn toaster(toasts: &[Toast]) -> Html {
    let t = use_t("shared");
    html! {
        div class="pointer-events-none fixed inset-x-0 top-0 z-100 flex flex-col items-center gap-2 px-3 pt-[calc(var(--app-safe-top)+1rem)]"
            role="region" aria-label=(t.s("notifications", "Notifications")) {
            @for toast in toasts {
                @let (name, tone, stripe) = match toast.kind {
                    "success" => ("circle-check", "text-app-success", "var(--app-success)"),
                    "error" => ("circle-alert", "text-app-danger", "var(--app-danger)"),
                    "warning" => ("triangle-alert", "text-app-warning", "var(--app-warning)"),
                    _ => ("info", "text-app-info", "var(--app-info)"),
                };
                @let urgent = matches!(toast.kind, "error" | "warning");
                div data-key={ "toast-" (toast.id) } role=(if urgent { "alert" } else { "status" })
                    aria-live=(if urgent { "assertive" } else { "polite" })
                    class={ "app-glass pointer-events-auto relative flex w-full max-w-[420px] items-center gap-3 rounded-app-sm px-4 py-3 " (if toast.exiting { "app-toast-exit " } else { "app-toast-enter " }) (tone) }
                    style={ "background-color:var(--app-toast-bg);border-inline-start-width:4px;border-inline-start-color:" (stripe) } {
                    (icon(name, "h-4 w-4 shrink-0"))
                    span class="min-w-0 flex-1 text-sm font-medium break-words text-app-text" { (toast.message) }
                    @if let Some((label, href)) = toast.action {
                        a href=(href) class="shrink-0 text-sm font-medium text-app-text underline" { (label) }
                    }
                    button type="button" data-do=(act(&Msg::Dismiss(toast.id))) aria-label=(t.s("dismiss", "Dismiss"))
                        class={ (button_class("ghost", "")) " size-9 pointer-coarse:size-11 shrink-0 rounded-full !px-0" } {
                        (icon("x", "size-4"))
                    }
                }
            }
        }
    }
}

/// `components/ui/dialog`: the scrim, the sheet and its corner button.
pub fn dialog(width: &str, title_id: &str, body: Html) -> Html {
    let t = use_t("c-ui");
    html! {
        div data-slot="dialog-overlay" class="glass-scrim fixed inset-0 z-50" data-do=(act(&Msg::Close)) {}
        div role="dialog" aria-modal="true" aria-labelledby=(title_id) data-slot="dialog-content"
            class={ "surface-overlay fixed left-1/2 top-1/2 z-50 grid max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 " (width) } {
            (body)
            button type="button" data-do=(act(&Msg::Close))
                class="absolute right-3 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle hover:text-site-text disabled:pointer-events-none top-2.5 sm:top-3" {
                (icon("x", "h-4 w-4"))
                span class="sr-only" { (t.s("close", "Close")) }
            }
        }
    }
}
