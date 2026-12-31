//! A HUD as a zip that is ready to be put in `tf/custom`: one folder, with `info.vdf`, the licence and a few words on
//! what to do with it.

use std::rc::Rc;

use super::read::ranges;
use crate::blocks::FILE as BLOCKS;
use crate::js::units;
use crate::project::{Base, File, Meta, Overlay, paths};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// With all the files of the base.
    Full,
    Changed,
}

pub struct Export<'a> {
    pub meta: &'a Meta,
    pub overlay: &'a Overlay,
    /// For [`Scope::Full`] every file must have come before: what is not here is left out.
    pub base: &'a Base,
    pub scope: Scope,
    pub info_vdf: bool,
    /// The blocks are the editor's own, and the game has no use for them.
    pub blocks: bool,
    pub license: Option<&'a str>,
    /// Of its files ([`dos_time`]).
    pub time: u32,
}

/// Letters without what is above and below them, in the browser as Unicode takes them apart. Outside it, those of
/// western Europe are, which is all that the tests ask for.
fn plain_letters(text: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    let apart = String::from(js_sys::JsString::from(text).normalize("NFKD"));
    #[cfg(not(target_arch = "wasm32"))]
    let apart = {
        const FROM: &str = "àáâãäåçèéêëìíîïñòóôõöùúûüýÿ";
        const TO: &str = "aaaaaaceeeeiiiinooooouuuuyy";
        let of = |c| FROM.chars().position(|from| from == c).and_then(|at| TO.chars().nth(at)).unwrap_or(c);
        text.chars().map(of).collect::<String>()
    };
    apart.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect()
}

/// The name of the HUD's folder.
pub fn slug(name: &str) -> String {
    let plain = plain_letters(&name.to_lowercase());
    let words: Vec<_> =
        plain.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|word| !word.is_empty()).collect();
    let mut slug = words.join("_");
    slug.truncate(48);
    if slug.is_empty() { "my_hud".into() } else { slug }
}

pub fn info_vdf(meta: &Meta) -> String {
    let quote = |text: &str| {
        let lines: Vec<_> = text.split(['\r', '\n']).collect();
        // Line ends that follow each other are one space.
        let mut out = String::from("\"");
        for (at, line) in lines.iter().enumerate() {
            if at > 0 && (at == 1 || !lines[at - 1].is_empty()) {
                out.push(' ');
            }
            out.push_str(&line.replace('\\', "\\\\").replace('"', "'"));
        }
        out.push('"');
        out
    };
    let mut lines = vec![
        "\"hud\"".into(),
        "{".into(),
        "\t\"ui_version\"\t\t\"3\"".into(),
        ["\t\"name\"\t\t\t", &quote(&meta.name)].concat(),
    ];
    if !meta.author.is_empty() {
        lines.push(["\t\"author\"\t\t", &quote(&meta.author)].concat());
    }
    if !meta.description.is_empty() {
        lines.push(["\t\"description\"\t", &quote(&meta.description)].concat());
    }
    lines.extend(["}".into(), String::new()]);
    lines.join("\r\n")
}

pub fn readme(meta: &Meta, scope: Scope, commit: Option<&str>) -> String {
    let commit = commit.filter(|commit| !commit.is_empty());
    let lines = [
        meta.name.clone(),
        "=".repeat(units(&meta.name).max(3)),
        String::new(),
        if meta.description.is_empty() { "(no description)".into() } else { meta.description.clone() },
        String::new(),
        "Installing".into(),
        "----------".into(),
        "1. Extract this folder into your Team Fortress 2 \"tf/custom\" directory,".into(),
        "   e.g. Steam/steamapps/common/Team Fortress 2/tf/custom/<this folder>.".into(),
        "2. Restart TF2 (or type \"hud_reloadscheme\" in the console).".into(),
        match scope {
            Scope::Changed => {
                "\nThis archive contains only the files changed from the TF2 Default base HUD.\n".to_owned()
            }
            Scope::Full => String::new(),
        },
        "Made with TF2 HUD Editor.".into(),
        commit.map_or_else(String::new, |commit| format!("Base HUD: TF2 Default ({commit}).")),
        "The base HUD files come with the licence in the LICENSE file; see it for the terms that apply to this HUD."
            .into(),
        String::new(),
    ];
    // Of empty lines that follow each other the first is kept.
    let keep = lines.iter().enumerate().filter(|(at, line)| !(line.is_empty() && *at > 0 && lines[at - 1].is_empty()));
    keep.map(|(_, line)| line.as_str()).collect::<Vec<_>>().join("\r\n")
}

fn files(of: &Export) -> Vec<(Rc<str>, File)> {
    let mut files: Vec<_> = of.overlay.iter().filter_map(|(path, file)| Some((path.clone(), file?.clone()))).collect();
    if of.scope == Scope::Full {
        let untouched = of.base.index().into_iter().flat_map(|index| index.paths());
        let untouched = untouched.filter(|path| of.overlay.get(path).is_none());
        files.extend(untouched.filter_map(|path| Some((path.clone(), File::copy(path, of.base.bytes(path)?)))));
    }
    files.retain(|(path, _)| of.blocks || &**path != BLOCKS);
    kit::js::sort_by(&mut files, |a, b| a.0.cmp(&b.0));
    files
}

pub fn export(of: &Export) -> Vec<u8> {
    let files = files(of);
    let info = of.info_vdf.then(|| info_vdf(of.meta));
    let readme = readme(of.meta, of.scope, of.base.index().map(|index| index.source.commit.as_str()));
    let own = [
        ("info.vdf", info.as_deref()),
        ("LICENSE", of.license.filter(|text| !text.is_empty())),
        ("README.txt", Some(readme.as_str())),
    ];
    let own: Vec<_> = own.into_iter().filter_map(|(name, text)| Some((name, text?.as_bytes()))).collect();
    // What is written here goes before a file of the project by that name.
    let kept = files.iter().map(|(path, file)| (&**path, file.bytes()));
    let kept = kept.filter(|(path, _)| !own.iter().any(|(name, _)| name == path));
    zip(&slug(&of.meta.name), kept.chain(own.iter().copied()), of.time)
}

/// A local time as a zip has it: from 1980, to two seconds.
pub fn dos_time([year, month, day, hour, minute, second]: [u32; 6]) -> u32 {
    let year = year.clamp(1980, 2099) - 1980;
    year << 25 | month << 21 | day << 16 | hour << 11 | minute << 5 | (second / 2)
}

/// A zip of these files, all in the folder `root`.
pub fn zip<'a>(root: &str, files: impl IntoIterator<Item = (&'a str, &'a [u8])>, time: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut list = Vec::new();
    let mut count = 0_u16;
    for (path, data) in files {
        let name = [root, "/", path].concat();
        let packed = Some(path).filter(|path| !paths::is_packed(path)).map(|_| deflate(data));
        let packed = packed.filter(|packed| packed.len() < data.len());
        let body = packed.as_deref().unwrap_or(data);
        // What the entry says at the file and in the list alike.
        let mut head = Vec::with_capacity(26);
        let flags = if name.is_ascii() { 0 } else { 1 << 11 };
        for value in [20_u16, flags, if packed.is_some() { 8 } else { 0 }] {
            head.extend(value.to_le_bytes());
        }
        for value in [time, crc(data), body.len() as u32, data.len() as u32, name.len() as u32] {
            head.extend(value.to_le_bytes());
        }
        let at = out.len() as u32;
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(body);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&head);
        // No comment, the first disk, nothing said of the file itself.
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
        count = count.saturating_add(1);
    }
    let at = out.len() as u32;
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([count, count].iter().flat_map(|count| count.to_le_bytes()));
    out.extend([list.len() as u32, at].iter().flat_map(|value| value.to_le_bytes()));
    out.extend([0; 2]);
    out
}

fn crc(data: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|byte| {
        (0..8).fold(byte as u32, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ c >> 1 } else { c >> 1 })
    });
    !data.iter().fold(!0, |c, byte| table[((c ^ u32::from(*byte)) & 255) as usize] ^ c >> 8)
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u32,
    count: u32,
}

impl Bits {
    /// At most 16 at once, the lowest first.
    fn put(&mut self, value: u32, count: u32) {
        self.held |= value << self.count;
        self.count += count;
        while self.count >= 8 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }
    /// A code of the fixed table, which goes from its highest bit.
    fn symbol(&mut self, symbol: u32) {
        let (code, len) = match symbol {
            0..144 => (0x30 + symbol, 8),
            144..256 => (0x190 + symbol - 144, 9),
            256..280 => (symbol - 256, 7),
            _ => (0xc0 + symbol - 280, 8),
        };
        self.put(code.reverse_bits() >> (32 - len), len);
    }
}

/// Deflate in one block with the fixed codes. Panel files are so much the same all through that finding what comes
/// again is most of the gain, and codes made for each file would add a tenth to it.
fn deflate(data: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 1 << 15;
    const LOOKS: usize = 48;
    const NONE: u32 = u32::MAX;
    let lengths: [_; 29] = ranges(3, |code| if (8..28).contains(&code) { (code / 4 - 1) as u8 } else { 0 });
    let distances: [_; 30] = ranges(1, |code| if code >= 4 { (code / 2 - 1) as u8 } else { 0 });
    let mut out = Bits::default();
    out.put(1, 1);
    out.put(1, 2);
    // Where the three bytes came last, by their hash, and where before that, by place.
    let mut last = vec![NONE; WINDOW];
    let mut before = vec![NONE; WINDOW.min(data.len().max(1))];
    let hash = |at: usize| {
        let three = u32::from(data[at]) | u32::from(data[at + 1]) << 8 | u32::from(data[at + 2]) << 16;
        (three.wrapping_mul(0x9e37_79b1) >> 17) as usize
    };
    let same = |from: usize, at: usize| {
        let most = (data.len() - at).min(258);
        data[from..].iter().zip(&data[at..at + most]).take_while(|(a, b)| a == b).count()
    };
    let mut at = 0;
    while at < data.len() {
        let mut found = (0, 0);
        if at + 3 <= data.len() {
            let mut from = last[hash(at)];
            for _ in 0..LOOKS {
                if from == NONE || at - from as usize > WINDOW - 1 {
                    break;
                }
                let place = from as usize;
                let len = same(place, at);
                if len > found.0 {
                    found = (len, at - place);
                }
                // There is no longer copy.
                if len == 258 {
                    break;
                }
                from = before[place % WINDOW];
            }
        }
        let (len, back) = found;
        let step = if len >= 3 {
            let code = if len == 258 {
                28
            } else {
                lengths[..28].partition_point(|(first, _)| usize::from(*first) <= len) - 1
            };
            let (first, more) = lengths[code];
            out.symbol(257 + code as u32);
            if more > 0 {
                out.put((len - usize::from(first)) as u32, more.into());
            }
            let code = distances.partition_point(|(first, _)| usize::from(*first) <= back) - 1;
            let (first, more) = distances[code];
            out.put((code as u32).reverse_bits() >> 27, 5);
            out.put((back - usize::from(first)) as u32, more.into());
            len
        } else {
            out.symbol(data[at].into());
            1
        };
        for at in (at..at + step).filter(|at| at + 3 <= data.len()) {
            let hash = hash(at);
            before[at % WINDOW] = last[hash];
            last[hash] = at as u32;
        }
        at += step;
    }
    out.symbol(256);
    out.put(0, 7);
    out.out
}
