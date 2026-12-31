//! What these screens share: a member's picture, the switch, and the dialog's frame (`components/ui/`).

use kit::{Html, act, html};

use crate::ui::Msg as App;
use crate::ui::shell::{Icon, icon};

/// `TEXT_BUTTON` of `learn/buttons.ts`.
pub const TEXT_BUTTON: &str = "inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover disabled:opacity-50";

const DEFAULT_AVATAR: &str = "/images/social/default_avatar.png";
const WIDTHS: [u32; 8] = [160, 320, 480, 640, 800, 1024, 1280, 1600];

/// `value` as `URLSearchParams` writes it.
fn proxied(src: &str, width: u32) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut url = String::from("/api/image-proxy?url=");
    for byte in src.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => url.push(char::from(byte)),
            b' ' => url.push('+'),
            _ => {
                url.push('%');
                url.push(char::from(HEX[usize::from(byte >> 4)]));
                url.push(char::from(HEX[usize::from(byte & 15)]));
            }
        }
    }
    url.push_str("&w=");
    url.push_str(&width.to_string());
    url.push_str("&q=75");
    url
}

/// `UserAvatar` with no name in `alt`: the name stands beside it.
pub fn avatar(src: Option<&str>, size: u32) -> Html {
    let src = src.filter(|s| !s.is_empty()).unwrap_or(DEFAULT_AVATAR);
    let style = format!("width:{size}px;height:{size}px");
    if src.starts_with('/') {
        return html! {
            img src=(src) alt="" width=(size) height=(size) data-slot="avatar" class="rounded-full shrink-0 object-cover"
                style=(style);
        };
    }
    let set: Vec<String> = WIDTHS.iter().map(|&w| format!("{} {w}w", proxied(src, w))).collect();
    html! {
        img src=(proxied(src, size * 2)) srcset=(set.join(", ")) sizes={ (size) "px" } alt="" width=(size * 2)
            height=(size * 2) fetchpriority="low" loading="eager" decoding="sync" data-slot="avatar"
            class="rounded-full shrink-0 object-cover bg-site-bg-subtle" style=(style);
    }
}

/// `components/ui/switch.tsx`.
pub fn switch(id: &str, checked: bool, disabled: bool, described_by: &str, press: &App) -> Html {
    let track = if checked {
        "relative block h-5 w-11 shrink-0 rounded-full bg-site-accent transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-['']"
    } else {
        "relative block h-5 w-11 shrink-0 rounded-full bg-site-border transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-['']"
    };
    let thumb = if checked {
        "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none translate-x-6 rtl:-translate-x-6"
    } else {
        "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] motion-reduce:transition-none translate-x-0"
    };
    html! {
        span class="inline-flex shrink-0" {
            button type="button" id=(id) role="switch" aria-checked=(if checked { "true" } else { "false" })
                disabled[disabled] data-slot="switch" aria-describedby=(described_by) data-do=(act(press))
                class={ (track) " " (if disabled { "cursor-not-allowed opacity-50" } else { "cursor-pointer" }) } {
                span aria-hidden="true" class=(thumb) {}
            }
        }
    }
}

/// `components/ui/dialog.tsx`: the scrim, the box and its close button. `body` begins with the header.
pub fn dialog(labelled_by: &str, described_by: Option<&str>, key: &str, close: &App, body: Html) -> Html {
    html! {
        div class="glass-scrim fixed inset-0 z-50" data-key={ (key) "-scrim" } data-do=(act(close)) {}
        div role="dialog" aria-modal="true" aria-labelledby=(labelled_by) aria-describedby=[described_by] data-key=(key)
            class="surface-overlay app-glass rmm-dialog fixed left-1/2 top-1/2 z-50 grid w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-md -translate-x-1/2 -translate-y-1/2 grid-cols-[minmax(0,1fr)] gap-4 overflow-y-auto p-5 text-app-text sm:w-full sm:p-6" {
            (body)
            button type="button" data-do=(act(close))
                class="absolute right-3 top-2.5 inline-flex size-11 items-center justify-center rounded-app-sm text-app-text-muted transition-colors hover:bg-app-surface-hover hover:text-app-text sm:top-3" {
                (icon(Icon::Close, "h-4 w-4"))
                span class="sr-only" { (kit::use_t("c-ui").s("close", "Close")) }
            }
        }
    }
}
