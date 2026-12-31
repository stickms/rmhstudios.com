//! Valve KeyValues text and the BSP entity lump (formats/keyvalues.ts). Keys are compared case-insensitively and
//! repeats are kept in file order. `#base` and `#include` are surfaced, not resolved. Conditionals are kept on the
//! node and, by default, evaluated for a PC build. Also here: JavaScript's ways of reading numbers out of text,
//! which the Source formats lean on.

use crate::math::{QAngle, Vec3, vec3};

/// What `String.prototype.trim` and `\s` count as space.
pub fn is_js_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// The length of the unsigned decimal number (or "Infinity") at the start of `s`.
fn decimal_len(s: &[u8]) -> usize {
    if s.starts_with(b"Infinity") {
        return 8;
    }
    let digits = |from: usize| s[from.min(s.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    let int = digits(0);
    let mut n = int;
    let mut frac = 0;
    if s.get(n) == Some(&b'.') {
        frac = digits(n + 1);
        n += 1 + frac;
    }
    if int + frac == 0 {
        return 0;
    }
    if matches!(s.get(n), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(s.get(n + 1), Some(b'+' | b'-')));
        let exp = digits(n + 1 + sign);
        if exp > 0 {
            n += 1 + sign + exp;
        }
    }
    n
}

fn signed_len(s: &str) -> usize {
    let b = s.as_bytes();
    let sign = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    match decimal_len(&b[sign..]) {
        0 => 0,
        n => sign + n,
    }
}

/// `parseFloat`: the number the text starts with, or NaN.
pub fn js_parse_float(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_space);
    s[..signed_len(s)].parse().unwrap_or(f64::NAN)
}

/// `Number(s)`: the whole text as a number; "" is 0.
pub fn js_number(s: &str) -> f64 {
    let s = js_trim(s);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if s.len() > 2 && s.get(..2).is_some_and(|p| p.eq_ignore_ascii_case(prefix)) {
            let digits = s[2..].chars().try_fold(0.0, |v, c| Some(v * radix as f64 + c.to_digit(radix)? as f64));
            return digits.unwrap_or(f64::NAN);
        }
    }
    if signed_len(s) == s.len() { s.parse().unwrap_or(f64::NAN) } else { f64::NAN }
}

/// `parseInt(s, 10)`.
pub fn js_parse_int(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_space);
    let sign = usize::from(matches!(s.as_bytes().first(), Some(b'+' | b'-')));
    let digits = s.as_bytes()[sign..].iter().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return f64::NAN;
    }
    s[..sign + digits].parse().unwrap_or(f64::NAN)
}

/// `parseFloat(s)` where it is finite.
fn finite_prefix(s: &str) -> Option<f64> {
    Some(js_parse_float(s)).filter(|n| n.is_finite())
}

/// One entity of the lump: its keys in order, repeats kept (outputs repeat).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BspEntity {
    pub props: Vec<(String, String)>,
}

fn same_key(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || (!a.is_ascii() && a.to_lowercase() == b.to_lowercase())
}

impl BspEntity {
    pub fn classname(&self) -> &str {
        self.get("classname").unwrap_or("")
    }
    /// The first value of `key`, whatever its case.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.props.iter().find(|(k, _)| same_key(k, key)).map(|(_, v)| v.as_str())
    }
    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.props.iter().filter(move |(k, _)| same_key(k, key)).map(|(_, v)| v.as_str())
    }
    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    pub fn get_number(&self, key: &str, fallback: f64) -> f64 {
        self.get(key).and_then(finite_prefix).unwrap_or(fallback)
    }
    /// An "x y z" key; missing components read 0.
    pub fn get_vec3(&self, key: &str) -> Option<Vec3> {
        let v = self.get(key)?;
        let mut p = js_trim(v).split(is_js_space).filter(|s| !s.is_empty()).map(|s| {
            let n = js_number(s);
            if n.is_nan() || n == 0.0 { 0.0 } else { n }
        });
        let mut next = || p.next().unwrap_or(0.0);
        Some(vec3(next(), next(), next()))
    }
    /// The entity's origin (0 0 0 when absent).
    pub fn origin(&self) -> Vec3 {
        self.get_vec3("origin").unwrap_or_default()
    }
    /// The entity's angles, folding in the legacy "angle" yaw key.
    pub fn angles(&self) -> QAngle {
        if let Some(a) = self.get_vec3("angles") {
            return a;
        }
        let Some(yaw) = self.get("angle") else { return QAngle::default() };
        let y = js_parse_float(yaw);
        // ANGLE_UP (-1) and ANGLE_DOWN (-2) of bspfile.h.
        if y == -1.0 {
            vec3(-90.0, 0.0, 0.0)
        } else if y == -2.0 {
            vec3(90.0, 0.0, 0.0)
        } else {
            vec3(0.0, if y.is_finite() { y } else { 0.0 }, 0.0)
        }
    }
    /// Brush model index for a "*N" model key, else -1.
    pub fn brush_model_index(&self) -> i32 {
        match self.get("model").and_then(|m| m.strip_prefix('*')) {
            Some(n) => {
                let n = js_parse_int(n);
                if n.is_finite() { n as i32 } else { -1 }
            }
            None => -1,
        }
    }
}

/// One output of an entity ("target,input,param,delay,times").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntityOutput {
    pub target: String,
    pub input: String,
    pub parameter: String,
    pub delay: f64,
    /// -1 is for ever. NaN for text that is no number, as the TypeScript has it.
    pub times_to_fire: f64,
}

/// Outputs use ESC (0x1b) or ',' as separators.
pub fn parse_entity_output(value: &str) -> EntityOutput {
    let sep = if value.contains('\x1b') { '\x1b' } else { ',' };
    let mut p = value.split(sep);
    let mut next = || p.next().unwrap_or("").to_string();
    let (target, input, parameter) = (next(), next(), next());
    let delay = js_parse_float(&next());
    let times = next();
    EntityOutput {
        target,
        input,
        parameter,
        delay: if delay.is_nan() { 0.0 } else { delay },
        times_to_fire: if times.is_empty() { -1.0 } else { js_parse_int(&times) },
    }
}

/// Parses the entity lump: a flat list of `{ "key" "value" ... }` blocks. Malformed trailing data is ignored.
pub fn parse_entity_lump(text: &str) -> Vec<BspEntity> {
    let s = text.as_bytes();
    let n = s.len();
    let mut i = 0;
    let skip_ws = |i: &mut usize| loop {
        while *i < n && s[*i] <= 32 {
            *i += 1;
        }
        if s[(*i).min(n)..].starts_with(b"//") {
            while *i < n && s[*i] != b'\n' {
                *i += 1;
            }
            continue;
        }
        return;
    };
    let read_token = |i: &mut usize| -> Option<&str> {
        skip_ws(i);
        if *i >= n {
            return None;
        }
        if s[*i] == b'"' {
            let start = *i + 1;
            let stop = s[start..].iter().position(|&c| c == b'"').map_or(n, |p| start + p);
            *i = stop + 1;
            return Some(&text[start..stop]);
        }
        let start = *i;
        while *i < n && s[*i] > 32 && !matches!(s[*i], b'"' | b'{' | b'}') {
            *i += 1;
        }
        Some(&text[start..*i])
    };

    let mut out = Vec::new();
    loop {
        skip_ws(&mut i);
        if i >= n {
            break;
        }
        if s[i] != b'{' {
            i += 1;
            continue;
        }
        i += 1;
        let mut props = Vec::new();
        loop {
            skip_ws(&mut i);
            if i >= n {
                break;
            }
            if s[i] == b'}' {
                i += 1;
                break;
            }
            let before = i;
            let Some(k) = read_token(&mut i) else { break };
            skip_ws(&mut i);
            if i < n && s[i] == b'}' {
                props.push((k.to_string(), String::new()));
                continue;
            }
            let v = read_token(&mut i).unwrap_or("");
            // A `{` where a key should be reads as nothing for ever (the TypeScript does not end on it).
            if i == before {
                i += 1;
                continue;
            }
            props.push((k.to_string(), v.to_string()));
        }
        out.push(BspEntity { props });
    }
    out
}

/// Every entity with this classname (case-insensitive).
pub fn find_entities<'a>(entities: &'a [BspEntity], classname: &str) -> Vec<&'a BspEntity> {
    let c = classname.to_lowercase();
    entities.iter().filter(|e| e.classname().to_lowercase() == c).collect()
}

/// Entities by targetname (case-insensitive; a `*` at the end is a wildcard, as in the SDK).
pub fn find_entities_by_name<'a>(entities: &'a [BspEntity], name: &str) -> Vec<&'a BspEntity> {
    let n = name.to_lowercase();
    let prefix = n.strip_suffix('*');
    entities
        .iter()
        .filter(|e| {
            let t = e.get("targetname").unwrap_or("").to_lowercase();
            match prefix {
                Some(p) => t.starts_with(p),
                None => t == n,
            }
        })
        .collect()
}

/// A block or a key with a value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KvNode {
    /// As written.
    pub key: String,
    /// `None` for a block.
    pub value: Option<String>,
    pub children: Vec<KvNode>,
    /// The conditional that followed the pair ("$WIN32", "!$X360"), if any.
    pub condition: Option<String>,
}

impl KvNode {
    pub fn is_block(&self) -> bool {
        self.value.is_none()
    }
    /// The first child with this key.
    pub fn get(&self, key: &str) -> Option<&KvNode> {
        self.children.iter().find(|c| same_key(&c.key, key))
    }
    /// Every child with this key, in file order.
    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a KvNode> + 'a {
        self.children.iter().filter(move |c| same_key(&c.key, key))
    }
    /// The first such child's value, or `fallback`.
    pub fn get_string<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.get(key).and_then(|c| c.value.as_deref()).unwrap_or(fallback)
    }
    pub fn get_number(&self, key: &str, fallback: f64) -> f64 {
        self.get(key).and_then(|c| c.value.as_deref()).and_then(finite_prefix).unwrap_or(fallback)
    }
    /// Walks "a/b/c".
    pub fn find(&self, path: &str) -> Option<&KvNode> {
        path.split('/').try_fold(self, |node, part| node.get(part))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct KvDirective {
    /// `#base`, else `#include`.
    pub base: bool,
    pub path: String,
}

#[derive(Clone, Debug, Default)]
pub struct KvParseResult {
    /// A made-up root whose children are the file's top-level pairs.
    pub root: KvNode,
    pub directives: Vec<KvDirective>,
}

/// Which conditions hold, by name without `$` or `!`.
pub type KvCondition<'a> = &'a dyn Fn(&str) -> bool;

#[derive(Clone, Copy)]
pub struct KvParseOptions<'a> {
    /// Read `\n \t \\ \"` inside quoted strings.
    pub escapes: bool,
    /// Drops pairs whose condition is false; `None` keeps every pair.
    pub evaluate: Option<KvCondition<'a>>,
}

impl Default for KvParseOptions<'_> {
    fn default() -> Self {
        KvParseOptions { escapes: false, evaluate: Some(&default_kv_condition) }
    }
}

/// A PC build.
pub fn default_kv_condition(name: &str) -> bool {
    ["WIN32", "WINDOWS", "POSIX", "LINUX", "OSX", "DECKARD"].iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// "$WIN32", "!$X360", "$WIN32||$POSIX": `||` over `&&` over `!`.
pub fn evaluate_kv_condition(expr: &str, is_true: KvCondition) -> bool {
    expr.split("||").any(|or| {
        or.split("&&").all(|term| {
            let mut t = js_trim(term);
            let mut neg = false;
            while let Some(rest) = t.strip_prefix('!') {
                neg = !neg;
                t = js_trim(rest);
            }
            is_true(t.strip_prefix('$').unwrap_or(t)) != neg
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    End,
    String,
    Open,
    Close,
    Condition,
}

struct Tokenizer<'a> {
    src: &'a str,
    pos: usize,
    escapes: bool,
    text: String,
    quoted: bool,
}

impl Tokenizer<'_> {
    fn peek(&self, at: usize) -> Option<u8> {
        self.src.as_bytes().get(at).copied()
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            while self.peek(self.pos).is_some_and(|c| c <= 32) {
                self.pos += 1;
            }
            match (self.peek(self.pos), self.peek(self.pos + 1)) {
                (Some(b'/'), Some(b'/')) => {
                    while self.peek(self.pos).is_some_and(|c| c != b'\n') {
                        self.pos += 1;
                    }
                }
                (Some(b'/'), Some(b'*')) => {
                    let end = self.src.get(self.pos + 2..).and_then(|s| s.find("*/"));
                    self.pos = end.map_or(self.src.len(), |e| self.pos + 2 + e + 2);
                }
                _ => return,
            }
        }
    }

    fn next(&mut self) -> Tok {
        self.skip_whitespace_and_comments();
        self.quoted = false;
        self.text.clear();
        let Some(c) = self.peek(self.pos) else { return Tok::End };
        match c {
            b'{' => {
                self.pos += 1;
                Tok::Open
            }
            b'}' => {
                self.pos += 1;
                Tok::Close
            }
            b'"' => {
                self.pos += 1;
                self.quoted = true;
                let mut start = self.pos;
                while let Some(c) = self.peek(self.pos) {
                    if c == b'"' {
                        break;
                    }
                    if self.escapes && c == b'\\' && self.pos + 1 < self.src.len() {
                        self.text.push_str(&self.src[start..self.pos]);
                        // `\` is one byte, so a character starts after it.
                        let e = self.src[self.pos + 1..].chars().next().unwrap_or('\\');
                        self.text.push(match e {
                            'n' => '\n',
                            't' => '\t',
                            e => e,
                        });
                        self.pos += 1 + e.len_utf8();
                        start = self.pos;
                        continue;
                    }
                    self.pos += 1;
                }
                self.text.push_str(&self.src[start..self.pos]);
                self.pos += 1; // closing quote (or the end)
                Tok::String
            }
            b'[' => {
                let end = self.src[self.pos..].find(']').map_or(self.src.len(), |e| self.pos + e);
                self.text.push_str(js_trim(&self.src[self.pos + 1..end]));
                self.pos = end + 1;
                Tok::Condition
            }
            _ => {
                // Unquoted: up to whitespace, a quote or a brace.
                let start = self.pos;
                while self.peek(self.pos).is_some_and(|c| c > 32 && !matches!(c, b'"' | b'{' | b'}')) {
                    self.pos += 1;
                }
                self.text.push_str(&self.src[start..self.pos]);
                Tok::String
            }
        }
    }

    /// Takes a `[...]` if one is next.
    fn maybe_condition(&mut self) -> Option<String> {
        let save = self.pos;
        self.skip_whitespace_and_comments();
        if self.peek(self.pos) == Some(b'[') {
            self.next();
            return Some(self.text.clone());
        }
        self.pos = save;
        None
    }
}

/// The deepest a block may nest. No game file comes near it; past it the blocks are skipped, so that a hostile
/// file cannot run the stack out.
const MAX_DEPTH: usize = 128;

struct Parser<'a, 'b> {
    tz: Tokenizer<'a>,
    evaluate: Option<KvCondition<'b>>,
    directives: Vec<KvDirective>,
}

impl Parser<'_, '_> {
    fn keep(&self, cond: &Option<String>) -> bool {
        match (cond, self.evaluate) {
            (Some(c), Some(e)) if !c.is_empty() => evaluate_kv_condition(c, e),
            _ => true,
        }
    }

    fn skip_block(&mut self) {
        let mut open = 1usize;
        while open > 0 {
            match self.tz.next() {
                Tok::End => return,
                Tok::Open => open += 1,
                Tok::Close => open -= 1,
                _ => {}
            }
        }
    }

    fn block(&mut self, parent: &mut KvNode, depth: usize) {
        let top = depth == 0;
        loop {
            match self.tz.next() {
                Tok::End => return,
                Tok::Close => {
                    if top {
                        continue; // stray brace
                    }
                    return;
                }
                Tok::Condition => continue, // dangling conditional
                Tok::Open => {
                    // `{ ... }` with no key.
                    if depth >= MAX_DEPTH {
                        self.skip_block();
                        continue;
                    }
                    let mut node = KvNode::default();
                    self.block(&mut node, depth + 1);
                    parent.children.push(node);
                    continue;
                }
                Tok::String => {}
            }
            let key = std::mem::take(&mut self.tz.text);
            if top && !self.tz.quoted && (key == "#base" || key == "#include") {
                if self.tz.next() == Tok::String {
                    self.directives.push(KvDirective { base: key == "#base", path: self.tz.text.clone() });
                }
                continue;
            }
            let mut node = KvNode { key, condition: self.tz.maybe_condition(), ..KvNode::default() };
            match self.tz.next() {
                Tok::Open => {
                    if depth >= MAX_DEPTH {
                        self.skip_block();
                        continue;
                    }
                    self.block(&mut node, depth + 1);
                }
                Tok::String => node.value = Some(std::mem::take(&mut self.tz.text)),
                Tok::Close => {
                    // `key }`: an empty value, and the block closes.
                    parent.children.push(KvNode { key: node.key, value: Some(String::new()), ..KvNode::default() });
                    if !top {
                        return;
                    }
                    continue;
                }
                _ => {
                    parent.children.push(KvNode { key: node.key, value: Some(String::new()), ..KvNode::default() });
                    return;
                }
            }
            if let Some(after) = self.tz.maybe_condition()
                && !after.is_empty()
            {
                node.condition = Some(after);
            }
            if self.keep(&node.condition) {
                parent.children.push(node);
            }
        }
    }
}

/// Parses KeyValues text into a tree. Never fails: it stops at what it can read.
pub fn parse_key_values(text: &str, options: &KvParseOptions) -> KvParseResult {
    let tz = Tokenizer { src: text, pos: 0, escapes: options.escapes, text: String::new(), quoted: false };
    let mut parser = Parser { tz, evaluate: options.evaluate, directives: Vec::new() };
    let mut root = KvNode::default();
    parser.block(&mut root, 0);
    KvParseResult { root, directives: parser.directives }
}

/// The first top-level block (VMTs, gameinfo.txt, most scripts).
pub fn parse_key_values_block(text: &str, options: &KvParseOptions) -> Option<KvNode> {
    parse_key_values(text, options).root.children.into_iter().find(KvNode::is_block)
}
