//! A member's picture (`components/ui/UserAvatar.tsx`, `OptimizedImage.tsx`), on a page or in an island. A picture that
//! fails to load is replaced by `browser::avatar`, so no island is needed per face.

use leptos::prelude::*;

pub const DEFAULT_AVATAR: &str = "/images/social/default_avatar.png";

/// The widths the image optimiser is asked for.
pub(crate) const WIDTHS: [u32; 8] = [160, 320, 480, 640, 800, 1024, 1280, 1600];

/// The first letter of the first two words, upper-cased. A letter and the marks on it count as one.
pub fn initials_of(name: &str) -> String {
    let trimmed = name.trim();
    let words = trimmed.strip_prefix('@').unwrap_or(trimmed).split_whitespace().take(2);
    words
        .filter_map(|word| {
            let mut chars = word.chars();
            let first = chars.next()?;
            Some(std::iter::once(first).chain(chars.take_while(|c| is_mark(*c))).collect::<String>())
        })
        .collect::<String>()
        .to_uppercase()
}

/// Combining marks and joiners, enough of them for names.
fn is_mark(c: char) -> bool {
    matches!(u32::from(c), 0x300..=0x36F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F)
}

/// `value` as `URLSearchParams` writes it.
pub(crate) fn form_encode(out: &mut String, value: &str) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in value.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(char::from(byte)),
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(char::from(HEX[usize::from(byte >> 4)]));
                out.push(char::from(HEX[usize::from(byte & 15)]));
            }
        }
    }
}

/// `src`, from another site, through the image proxy at `width`.
pub fn proxied(src: &str, width: u32) -> String {
    let mut url = String::from("/api/image-proxy?url=");
    form_encode(&mut url, src);
    url.push_str("&w=");
    url.push_str(&width.to_string());
    url.push_str("&q=75");
    url
}

fn srcset(src: &str) -> String {
    let mut set = String::new();
    for width in WIDTHS {
        if !set.is_empty() {
            set.push_str(", ");
        }
        set.push_str(&proxied(src, width));
        set.push(' ');
        set.push_str(&width.to_string());
        set.push('w');
    }
    set
}

/// A round picture `size` px across: the member's, or with none the default avatar, or their initials if `initials`.
#[component]
pub fn UserAvatar(
    #[prop(into)] src: Option<String>,
    #[prop(into, optional)] alt: String,
    #[prop(default = 32)] size: u32,
    #[prop(optional)] class: &'static str,
    #[prop(into, optional)] fallback_name: Option<String>,
    /// With no picture, the name's initials on a pool: for lists of people.
    #[prop(optional)]
    initials: bool,
) -> impl IntoView {
    let src = src.filter(|src| !src.is_empty());
    let letters = fallback_name.filter(|_| initials).map(|name| initials_of(&name)).filter(|i| !i.is_empty());
    let box_style = ["width:", &size.to_string(), "px;height:", &size.to_string(), "px"].concat();
    if src.is_none()
        && let Some(letters) = letters
    {
        let style = [&box_style, ";font-size:", &((size * 38 + 50) / 100).to_string(), "px"].concat();
        let named = !alt.is_empty();
        return view! {
            <span
                data-slot="avatar"
                role=named.then_some("img")
                aria-label=named.then_some(alt)
                aria-hidden=(!named).then_some("true")
                class=["lq-initials ", class].concat()
                style=style
            >
                {letters}
            </span>
        }
        .into_any();
    }
    let src = src.unwrap_or_else(|| DEFAULT_AVATAR.to_owned());
    if src.starts_with('/') {
        return view! {
            <img
                src=src
                alt=alt
                width=size
                height=size
                data-slot="avatar"
                data-initials=letters
                class=["rounded-full shrink-0 object-cover ", class].concat()
                style=box_style
            />
        }
        .into_any();
    }
    view! {
        <img
            src=proxied(&src, size * 2)
            srcset=srcset(&src)
            sizes=[&size.to_string(), "px"].concat()
            alt=alt
            width=size * 2
            height=size * 2
            // Low priority keeps the faces behind the stylesheet and the text.
            fetchpriority="low"
            loading="eager"
            decoding="sync"
            data-slot="avatar"
            data-initials=letters
            class=["rounded-full shrink-0 object-cover bg-site-bg-subtle ", class].concat()
            style=box_style
        />
    }
    .into_any()
}

/// [`UserAvatar`] as html, for what the browser builds itself.
#[cfg(feature = "hydrate")]
pub fn html(src: Option<&str>, alt: &str, size: u32, class: &str) -> String {
    use crate::browser::dom::esc;
    let src = src.filter(|src| !src.is_empty()).unwrap_or(DEFAULT_AVATAR);
    let own = src.starts_with('/');
    let side = if own { size } else { size * 2 }.to_string();
    let mut html = ["<img src=\"", &esc(&if own { src.to_owned() } else { proxied(src, size * 2) }), "\""].concat();
    if !own {
        html += &[" srcset=\"", &esc(&srcset(src)), "\" sizes=\"", &size.to_string(), "px\" fetchpriority=\"low\""]
            .concat();
    }
    let ground = if own { "" } else { "bg-site-bg-subtle " };
    let box_side = size.to_string();
    html += &[
        " alt=\"",
        &esc(alt),
        "\" width=\"",
        &side,
        "\" height=\"",
        &side,
        "\" data-slot=\"avatar\" class=\"rounded-full shrink-0 object-cover ",
        ground,
        class,
        "\" style=\"width:",
        &box_side,
        "px;height:",
        &box_side,
        "px\">",
    ]
    .concat();
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_are_the_first_letters_of_two_words() {
        assert_eq!(initials_of("Marta Ruiz"), "MR");
        assert_eq!(initials_of("  @dele "), "D");
        assert_eq!(initials_of("e\u{301}mile zola jr"), "E\u{301}Z");
        assert_eq!(initials_of("   "), "");
    }

    #[test]
    fn the_proxy_address_is_written_as_urlsearchparams_writes_it() {
        assert_eq!(
            proxied("https://a.example/p q.png?s=1&t=é", 64),
            "/api/image-proxy?url=https%3A%2F%2Fa.example%2Fp+q.png%3Fs%3D1%26t%3D%C3%A9&w=64&q=75"
        );
        assert!(srcset("https://a.example/a.png").ends_with("&w=1600&q=75 1600w"));
    }
}
