//! Player-supplied text made safe for the game's subset fonts (`mp/identity.ts`): controls and whitespace runs collapse
//! to one space and what the font cannot draw becomes `?`.

use super::schema::js_space;

pub struct GlyphTable {
    pub fonts: Vec<(String, Vec<u8>)>,
    /// `G.LANGUAGES` key to an index into `fonts`, in file order.
    pub langs: Vec<(String, usize)>,
}

pub const NAME_MAX_CHARS: usize = 32;

/// Parses `glyphs.bin`; None when the bytes are not a version-1 table.
pub fn parse_glyphs(bytes: &[u8]) -> Option<GlyphTable> {
    if bytes.get(..4)? != b"RMHG" || *bytes.get(4)? != 1 {
        return None;
    }
    let (fonts_n, langs_n) = (*bytes.get(5)?, *bytes.get(6)?);
    let mut at = 8_usize;
    let mut take = |n: usize| {
        let out = bytes.get(at..at.checked_add(n)?)?;
        at += n;
        Some(out)
    };
    let mut fonts = Vec::new();
    for _ in 0..fonts_n {
        let n = take(1)?[0];
        let name = String::from_utf8_lossy(take(n.into())?).into_owned();
        let len = take(4)?;
        let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]);
        fonts.push((name, take(len as usize)?.to_vec()));
    }
    let mut langs: Vec<(String, usize)> = Vec::new();
    for _ in 0..langs_n {
        let n = take(1)?[0];
        let key = String::from_utf8_lossy(take(n.into())?).into_owned();
        let idx = usize::from(take(1)?[0]);
        if idx >= fonts.len() {
            return None;
        }
        match langs.iter_mut().find(|l| l.0 == key) {
            Some(l) => l.1 = idx,
            None => langs.push((key, idx)),
        }
    }
    Some(GlyphTable { fonts, langs })
}

fn folded(s: &str) -> String {
    s.to_lowercase().replacen('-', "_", 1)
}

impl GlyphTable {
    /// The font index a language key names exactly.
    pub fn index_of(&self, lang: &str) -> Option<usize> {
        self.langs.iter().find(|l| l.0 == lang).map(|l| l.1)
    }
}

/// The bitmap for a language: exact key, then the same base language, then en-us, then the first font.
pub fn glyphs_for<'a>(table: Option<&'a GlyphTable>, lang: &str) -> Option<&'a [u8]> {
    let table = table.filter(|t| !t.fonts.is_empty())?;
    let want = folded(lang);
    let mut idx = table.langs.iter().rev().find(|l| folded(&l.0) == want).map(|l| l.1);
    if idx.is_none() {
        let base = want.split('_').next().unwrap_or_default();
        idx = table.langs.iter().find(|l| l.0.to_lowercase().split(['-', '_']).next() == Some(base)).map(|l| l.1);
    }
    let idx = idx.or_else(|| table.index_of("en-us")).unwrap_or(0);
    table.fonts.get(idx).map(|f| f.1.as_slice())
}

/// Which code points survive.
#[derive(Clone, Copy, Debug)]
pub enum GlyphBits<'a> {
    /// Every printable one (cleaning for transport, not for a font).
    All,
    /// Printable ASCII (no table yet).
    Ascii,
    Table(&'a [u8]),
}

impl<'a> From<Option<&'a [u8]>> for GlyphBits<'a> {
    fn from(bits: Option<&'a [u8]>) -> Self {
        bits.map_or(Self::Ascii, Self::Table)
    }
}

fn has_glyph(bits: GlyphBits, cp: u32) -> bool {
    if cp == 0x20 {
        return true;
    }
    match bits {
        GlyphBits::All => true,
        GlyphBits::Ascii => cp > 0x20 && cp < 0x7f,
        GlyphBits::Table(t) => t.get((cp >> 3) as usize).is_some_and(|b| b & (1 << (cp & 7)) != 0),
    }
}

fn blank(ch: char) -> bool {
    matches!(u32::from(ch),
        0..=0x1f | 0x7f..=0x9f | 0x2028 | 0x2029 | 0x200b..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfeff)
        || js_space(ch)
}

/// NFC as the platform does it; natively the text is taken as composed.
fn nfc(text: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        String::from(js_sys::JsString::from(text).normalize("NFC"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        text.to_owned()
    }
}

/// Controls and whitespace runs to one space, trimmed, undrawable code points to `?`, at most `max_chars` code points.
pub fn sanitize_text(text: &str, bits: GlyphBits, max_chars: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    let mut space = false;
    for ch in nfc(text).chars() {
        if blank(ch) {
            space = !out.is_empty();
            continue;
        }
        if space {
            if n >= max_chars {
                break;
            }
            out.push(' ');
            n += 1;
            space = false;
        }
        if n >= max_chars {
            break;
        }
        out.push(if has_glyph(bits, ch.into()) { ch } else { '?' });
        n += 1;
    }
    out
}

/// A display name: sanitised, at most 32 characters, never empty.
pub fn sanitize_name(name: &str, bits: GlyphBits) -> String {
    let out = sanitize_text(name, bits, NAME_MAX_CHARS);
    if out.is_empty() { "Player".to_owned() } else { out }
}

/// The page's language as a `G.LANGUAGES` key guess.
pub fn guess_lang(language: Option<&str>) -> String {
    let l = language.unwrap_or("en-US").to_lowercase();
    let key = if l.starts_with("en") {
        "en-us"
    } else if l == "zh-tw" || l == "zh-hk" || l.starts_with("zh-hant") {
        "zh_TW"
    } else if l.starts_with("zh") {
        "zh_CN"
    } else if l.starts_with("pt") {
        "pt_BR"
    } else if l == "es-es" {
        "es_ES"
    } else if l.starts_with("es") {
        "es_419"
    } else {
        l.split('-').next().unwrap_or("en-us")
    };
    key.to_owned()
}
