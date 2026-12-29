//! `components/feed/ShareModal.tsx`, for a browser with no share sheet of its own.

use std::time::Duration;

use leptos::prelude::{set_timeout, window};
use leptos::task::spawn_local;
use web_sys::Element;

use super::more::{Art, art};
use super::{Post, dom, esc, find, set_attr};
use crate::browser::field;
use crate::calc::qr;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::ui::button::DEFAULT;

const CODE: Art = (
    "lucide lucide-code-xml lucide-code-2",
    r#"<path d="m18 16 4-4-4-4"></path><path d="m6 8-4 4 4 4"></path><path d="m14.5 4-5 16"></path>"#,
);
const QR: Art = (
    "lucide lucide-qr-code",
    r#"<rect width="5" height="5" x="3" y="3" rx="1"></rect><rect width="5" height="5" x="16" y="3" rx="1"></rect><rect width="5" height="5" x="3" y="16" rx="1"></rect><path d="M21 16h-3a2 2 0 0 0-2 2v3"></path><path d="M21 21v.01"></path><path d="M12 7v3a2 2 0 0 1-2 2H7"></path><path d="M3 12h.01"></path><path d="M12 3h.01"></path><path d="M12 16v.01"></path><path d="M16 12h1"></path><path d="M21 12v.01"></path><path d="M12 21v-1"></path>"#,
);
const DOWNLOAD: Art = (
    "lucide lucide-image-down",
    r#"<path d="M10.3 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10l-3.1-3.1a2 2 0 0 0-2.814.014L6 21"></path><path d="m14 19 3 3v-5.5"></path><path d="m17 22 3-3"></path><circle cx="9" cy="9" r="2"></circle>"#,
);

const INK: &str = "w-5 h-5 text-site-text-muted";

fn brand(body: &str, paint: &str) -> String {
    [r#"<svg class="w-5 h-5 text-site-text-muted" viewBox="0 0 24 24" "#, paint, ">", body, "</svg>"].concat()
}

fn button_class() -> String {
    DEFAULT.replacen("justify-center", "justify-start", 1) + " w-full"
}

fn button(act: &str, icon: &str, label: &str, more: &str) -> String {
    [
        r#"<button data-slot="button" data-variant="default" data-size="default" type="button" class=""#,
        &button_class(),
        r#"" data-act=""#,
        act,
        "\"",
        more,
        ">",
        icon,
        &esc(label),
        "</button>",
    ]
    .concat()
}

/// The code as a picture of its own, six pixels a module inside a margin of two, as React's.
fn picture(url: &str) -> String {
    let Some(code) = qr::encode(url) else { return String::new() };
    let side = (code.size * 6 + 4).to_string();
    let mut path = String::new();
    for row in 0..code.size {
        for col in 0..code.size {
            if code.dark(row, col) {
                path += &["M", &(col * 6 + 2).to_string(), " ", &(row * 6 + 2).to_string(), "h6v6h-6z"].concat();
            }
        }
    }
    let svg = [
        r#"<svg xmlns="http://www.w3.org/2000/svg" width=""#,
        &side,
        r#"" height=""#,
        &side,
        r##""><rect width="100%" height="100%" fill="#fff"/><path d=""##,
        &path,
        r#""/></svg>"#,
    ]
    .concat();
    [
        r#"<div class="rounded-site border border-site-border bg-site-bg-subtle p-2"><img alt="" width="168" height="168" style="image-rendering:pixelated;width:168px;height:168px" src="data:image/svg+xml,"#,
        &String::from(js_sys::encode_uri_component(&svg)),
        "\"></div>",
    ]
    .concat()
}

/// `navigator.clipboard`, and the button says it was done for two seconds.
fn copy(button: Element, text: &str, done: &str, before: String) {
    let navigator: wasm_bindgen::JsValue = window().navigator().into();
    let clipboard = field(&navigator, "clipboard");
    let Ok(write) = wasm_bindgen::JsCast::dyn_into::<js_sys::Function>(field(&clipboard, "writeText")) else { return };
    let Ok(promise) = write.call1(&clipboard, &text.into()) else { return };
    let done = [&markup(Icon::Check, "w-5 h-5 text-site-success"), &*esc(done)].concat();
    spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(promise)).await.is_err() {
            return;
        }
        button.set_inner_html(&done);
        set_timeout(move || button.set_inner_html(&before), Duration::from_secs(2));
    });
}

pub fn open(post: &Post, link: &str) {
    let t = use_t("feed");
    let name = if post.name.is_empty() { "someone" } else { &post.name };
    let text = ["Check out what ", name, " RMHark'd on RMH Studios!"].concat();
    let copy_face = [&markup(Icon::Link2, INK), &*esc(t.s("copy-link", "Copy link"))].concat();
    let embed_face = [&art(CODE, INK), &*esc(t.s("copy-embed-code", "Copy embed code"))].concat();
    let embed = [
        r#"<iframe src="https://rmhstudios.com/embed/post/"#,
        &post.id,
        r#"" width="100%" height="320" frameborder="0" style="border:1px solid #2a2a2a;border-radius:16px;max-width:560px" title="RMH Studios post"></iframe>"#,
    ]
    .concat();
    let story = [
        r#"<a data-slot="button" data-variant="default" data-size="default" class=""#,
        &button_class(),
        r#"" href="/api/og/post/"#,
        &esc(&post.id),
        r#"/story" download="rmh-story-"#,
        &esc(&post.id),
        r#".png" target="_blank" rel="noopener noreferrer">"#,
        &art(DOWNLOAD, "text-site-text-muted"),
        &esc(t.s("share-to-stories", "Download story image")),
        "</a>",
    ]
    .concat();
    let body = [
        r#"<div class="flex items-center justify-between px-5 py-4 border-b border-site-border"><h2 data-dialog-title class="t-heading font-semibold text-site-text">"#,
        &esc(t.s("share-title", "Share")),
        r#"</h2></div><div class="px-2 py-3 space-y-1">"#,
        &button("copy", &copy_face, "", ""),
        &button(
            "x",
            &brand(
                r#"<path d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z"></path>"#,
                r#"fill="currentColor""#,
            ),
            t.s("share-on-x", "Share on X"),
            "",
        ),
        &button(
            "facebook",
            &brand(
                r#"<path d="M9.101 23.691v-7.98H6.627v-3.667h2.474v-1.58c0-4.085 1.848-5.978 5.858-5.978.401 0 1.09.044 1.613.115V7.78c-.344-.036-.94-.054-1.684-.054-2.39 0-3.316.905-3.316 3.26v1.058h4.612l-.683 3.667h-3.929v8.08c5.013-.838 8.828-5.12 8.828-10.311C20.4 7.216 16.472 3 12 3S3.6 7.216 3.6 13.48c0 4.785 3.274 8.778 7.694 9.954z"></path>"#,
                r#"fill="currentColor""#,
            ),
            t.s("share-on-facebook", "Share on Facebook"),
            "",
        ),
        &button(
            "email",
            &brand(
                r#"<rect width="20" height="16" x="2" y="4" rx="2"></rect><path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"></path>"#,
                r#"fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round""#,
            ),
            t.s("share-via-email", "Share via Email"),
            "",
        ),
        &story,
        &button("qr", &art(QR, INK), t.s("show-qr-code", "Show QR code"), r#" aria-expanded="false""#),
        r#"</div><div class="px-2 pb-1">"#,
        &button("embed", &embed_face, "", ""),
        r#"</div><div class="px-5 pb-5"><div class="flex items-center gap-2 surface-field rounded-site-sm px-3 py-2 text-xs text-site-text-muted font-mono truncate">"#,
        &markup(Icon::Link2, "w-3.5 h-3.5 shrink-0"),
        r#"<span class="truncate">"#,
        &esc(link),
        "</span></div></div>",
    ]
    .concat();
    let look = Look { described: false, ..Look::new(dialog::SHARE) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else { return };
    let link = link.to_owned();
    dialog.on("click", move |content, event| {
        let Some(act) = dom::act(&event) else { return };
        let Some(button) = find::<Element>(content, &["[data-act='", &act, "']"].concat()) else { return };
        let encode = |text: &str| String::from(js_sys::encode_uri_component(text));
        let visit = |to: String| {
            let _ = window().open_with_url_and_target_and_features(&to, "_blank", "noopener");
        };
        let t = use_t("feed");
        match act.as_str() {
            "copy" => copy(button, &link, t.s("copied", "Copied!"), copy_face.clone()),
            "embed" => copy(button, &embed, t.s("embed-code-copied", "Embed code copied!"), embed_face.clone()),
            "x" => visit(["https://x.com/intent/tweet?url=", &encode(&link), "&text=", &encode(&text)].concat()),
            "facebook" => visit(["https://www.facebook.com/sharer/sharer.php?u=", &encode(&link)].concat()),
            "email" => {
                let body = encode(&[&text, "\n\n", &link].concat());
                let to = ["mailto:?subject=", &encode(&text), "&body=", &body].concat();
                let _ = window().location().set_href(&to);
            }
            "qr" => {
                let shown = button.get_attribute("aria-expanded").as_deref() == Some("true");
                set_attr(&button, "aria-expanded", Some(if shown { "false" } else { "true" }));
                let words =
                    if shown { t.s("show-qr-code", "Show QR code") } else { t.s("hide-qr-code", "Hide QR code") };
                button.set_inner_html(&[&art(QR, INK), &*esc(words)].concat());
                match button.next_element_sibling() {
                    Some(old) if shown => old.remove(),
                    _ => {
                        let drawn = [r#"<div class="flex justify-center py-2">"#, &picture(&link), "</div>"].concat();
                        let _ = button.insert_adjacent_html("afterend", &drawn);
                    }
                }
            }
            _ => {}
        }
    });
}
