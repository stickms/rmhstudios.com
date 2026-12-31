//! KeyValues, the text of every file of a HUD, read so that nothing of it is lost.
//!
//! [`Doc`] is a view over the text: its tokens say where they stand, and what lies between them (spaces, comments) is
//! never touched. An edit takes the text and gives the text with only the bytes changed that had to be. Reading never
//! fails: a file that is half typed gives what can be read, and what is wrong with it.

use crate::cond::Env;
use crate::js::{same, units};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Open,
    Close,
    Cond,
}

/// Where a token stands in the text, in bytes, its quotes or brackets included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    /// What it says, without quotes or brackets.
    says: (usize, usize),
    pub quoted: bool,
}

/// A key with its value, or with the block it begins.
#[derive(Clone, Debug)]
struct Entry {
    key: Token,
    value: Option<Token>,
    cond: Option<Token>,
    cond_after: Option<Token>,
    open: Option<Token>,
    close: Option<Token>,
    /// None for one that is no block.
    children: Option<Vec<usize>>,
    parent: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// A warning is something the game passes over.
    pub warning: bool,
    pub message: String,
    /// From 1.
    pub line: usize,
    /// From 1, in UTF-16 units.
    pub column: usize,
    /// In bytes.
    pub at: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub text: String,
    pub tokens: Vec<Token>,
    entries: Vec<Entry>,
    roots: Vec<usize>,
    pub problems: Vec<Problem>,
}

/// Blocks in blocks past this are read as one: no HUD has them, and a file may be anybody's.
const DEEPEST: usize = 200;
/// Nobody mends more than so many at once, and each costs a look along its line.
const MOST_PROBLEMS: usize = 500;

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x0b)
}

struct Reader {
    doc: Doc,
    at: usize,
    lines: Vec<usize>,
}

impl Reader {
    fn report(&mut self, warning: bool, message: String, at: usize) {
        if self.doc.problems.len() == MOST_PROBLEMS {
            return;
        }
        let line = self.lines.partition_point(|start| *start <= at);
        let start = self.lines[line - 1];
        let column = units(&self.doc.text[start..at]) + 1;
        self.doc.problems.push(Problem { warning, message, line, column, at });
    }

    fn tokens(&mut self) {
        let text = std::mem::take(&mut self.doc.text);
        let bytes = text.as_bytes();
        let mut open_ended = Vec::new();
        let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
        while at < bytes.len() {
            let start = at;
            let next = |at: usize| bytes.get(at + 1).copied();
            let line_end = |at: usize| bytes[at..].iter().position(|b| *b == b'\n').map_or(bytes.len(), |n| at + n);
            let mut push = |kind, end, says, quoted| {
                self.doc.tokens.push(Token { kind, start, end, says, quoted });
                end
            };
            at = match bytes[at] {
                c if is_space(c) => at + 1,
                b'/' if next(at) == Some(b'/') => line_end(at),
                b'{' => push(Kind::Open, at + 1, (at, at + 1), false),
                b'}' => push(Kind::Close, at + 1, (at, at + 1), false),
                b'"' => {
                    let mut end = at + 1;
                    while end < bytes.len() && !matches!(bytes[end], b'"' | b'\n') {
                        // A backslash takes the character after it along.
                        end += if bytes[end] == b'\\' && next(end).is_some_and(|c| c != b'\n') {
                            1 + text[end + 1..].chars().next().map_or(1, char::len_utf8)
                        } else {
                            1
                        };
                    }
                    let closed = bytes.get(end) == Some(&b'"');
                    if !closed {
                        open_ended.push(start);
                    }
                    push(Kind::Text, end + usize::from(closed), (start + 1, end), true)
                }
                _ => match condition(&text, at) {
                    Some(end) => push(Kind::Cond, end, (at + 1, end - 1), false),
                    None => {
                        let mut end = at + 1;
                        while end < bytes.len() && !is_space(bytes[end]) && !matches!(bytes[end], b'{' | b'}' | b'"') {
                            if bytes[end] == b'/' && next(end) == Some(b'/') {
                                break;
                            }
                            end += 1;
                        }
                        push(Kind::Text, end, (start, end), false)
                    }
                },
            };
        }
        self.doc.text = text;
        for start in open_ended {
            self.report(false, "Unterminated string".into(), start);
        }
    }

    fn peek(&self, kind: Kind) -> Option<Token> {
        self.doc.tokens.get(self.at).copied().filter(|token| token.kind == kind)
    }
    fn take(&mut self, kind: Kind) -> Option<Token> {
        let token = self.peek(kind);
        self.at += usize::from(token.is_some());
        token
    }

    fn entries(&mut self, parent: Option<usize>, inside: bool, deep: usize) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        while let Some(&token) = self.doc.tokens.get(self.at) {
            match token.kind {
                Kind::Close if inside => break,
                Kind::Close => {
                    self.report(false, "Unexpected \"}\"".into(), token.start);
                    self.at += 1;
                }
                Kind::Cond => {
                    match out.last().map(|last| &mut self.doc.entries[*last]) {
                        Some(last) if last.cond_after.is_none() => last.cond_after = Some(token),
                        _ => self.report(true, "Unexpected conditional".into(), token.start),
                    }
                    self.at += 1;
                }
                Kind::Open => {
                    self.report(false, "Block has no key".into(), token.start);
                    self.at += 1;
                    if deep < DEEPEST {
                        self.entries(parent, true, deep + 1);
                        self.take(Kind::Close);
                    }
                }
                Kind::Text => {
                    self.at += 1;
                    let entry = self.entry(token, parent, deep);
                    out.push(entry);
                }
            }
        }
        out
    }

    fn entry(&mut self, key: Token, parent: Option<usize>, deep: usize) -> usize {
        let at = self.doc.entries.len();
        let mut entry =
            Entry { key, value: None, cond: None, cond_after: None, open: None, close: None, children: None, parent };
        entry.value = self.take(Kind::Text);
        entry.cond = self.take(Kind::Cond);
        if entry.value.is_none() {
            entry.open = self.take(Kind::Open);
        }
        let (value, open) = (entry.value, entry.open);
        self.doc.entries.push(entry);
        let name = || key.says;
        if let Some(open) = open {
            let children = if deep < DEEPEST { self.entries(Some(at), true, deep + 1) } else { Vec::new() };
            let close = self.take(Kind::Close);
            let entry = &mut self.doc.entries[at];
            (entry.children, entry.close) = (Some(children), close);
            if close.is_none() {
                let message = format!("Missing \"}}\" for \"{}\"", &self.doc.text[name().0..name().1]);
                self.report(false, message, open.start);
            }
        } else if value.is_none() {
            let message = format!("Missing value for \"{}\"", &self.doc.text[name().0..name().1]);
            self.report(true, message, key.start);
        }
        at
    }
}

/// Where a condition that begins at `at` ends: `[$…]` or `[!…]`, on one line.
fn condition(text: &str, at: usize) -> Option<usize> {
    let inside = text[at..].strip_prefix('[')?;
    let end = inside.find([']', '\n']).filter(|end| inside.as_bytes()[*end] == b']')?;
    inside.starts_with(['$', '!']).then_some(at + end + 2)
}

impl Doc {
    pub fn read(text: impl Into<String>) -> Self {
        let text = text.into();
        let lines = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect();
        let mut reader = Reader { doc: Self { text, ..Self::default() }, at: 0, lines };
        reader.tokens();
        reader.doc.roots = reader.entries(None, false, 0);
        reader.doc
    }

    /// The file as the block all others are in.
    pub fn top(&self) -> Scope<'_> {
        Scope::File(self)
    }
    pub fn roots(&self) -> impl Iterator<Item = Node<'_>> + Clone {
        self.top().children()
    }
    /// The first block of the file: a panel file has one, with all the panels in it.
    pub fn block(&self) -> Option<Node<'_>> {
        self.roots().find(Node::is_block)
    }
    pub fn at<S: AsRef<str>>(&self, path: &[S]) -> Option<Node<'_>> {
        self.top().at(path)
    }
    /// What a token says.
    pub fn says(&self, token: Token) -> &str {
        &self.text[token.says.0..token.says.1]
    }
}

/// An entry of a file.
#[derive(Clone, Copy)]
pub struct Node<'a> {
    pub doc: &'a Doc,
    at: usize,
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.doc, other.doc) && self.at == other.at
    }
}

impl std::fmt::Debug for Node<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.path().join("/"))
    }
}

impl<'a> Node<'a> {
    fn entry(self) -> &'a Entry {
        &self.doc.entries[self.at]
    }
    pub fn key(self) -> &'a str {
        self.doc.says(self.entry().key)
    }
    pub fn key_token(self) -> Token {
        self.entry().key
    }
    pub fn value(self) -> Option<&'a str> {
        self.entry().value.map(|token| self.doc.says(token))
    }
    pub fn value_token(self) -> Option<Token> {
        self.entry().value
    }
    pub fn cond(self) -> Option<&'a str> {
        self.entry().cond.map(|token| self.doc.says(token))
    }
    pub fn is_block(&self) -> bool {
        self.entry().children.is_some()
    }
    pub fn has_open(self) -> bool {
        self.entry().open.is_some()
    }
    /// From its opening brace to its closing one, both included.
    pub fn braces(self) -> Option<(usize, usize)> {
        Some((self.entry().open?.start, self.entry().close?.end))
    }
    pub fn parent(self) -> Option<Node<'a>> {
        self.entry().parent.map(|at| Node { doc: self.doc, at })
    }
    pub fn scope(self) -> Scope<'a> {
        Scope::Block(self)
    }
    pub fn children(self) -> impl Iterator<Item = Node<'a>> + Clone {
        self.scope().children()
    }
    pub fn child(self, key: &str) -> Option<Node<'a>> {
        self.scope().child(key)
    }
    /// The value of the child of that name.
    pub fn text(self, key: &str) -> Option<&'a str> {
        self.child(key)?.value()
    }
    /// The children that are there on this platform.
    pub fn live(self, env: Env) -> impl Iterator<Item = Node<'a>> + Clone {
        self.children().filter(move |child| env.allows(child.cond()))
    }
    /// The keys from the file down to this one.
    pub fn path(self) -> Vec<&'a str> {
        let mut path = vec![self.key()];
        let mut up = self.parent();
        while let Some(node) = up {
            path.push(node.key());
            up = node.parent();
        }
        path.reverse();
        path
    }
    /// From the first byte of its key to its last.
    pub fn range(self) -> (usize, usize) {
        let e = self.entry();
        let all = [e.value, e.cond, e.open, e.close, e.cond_after];
        (e.key.start, all.into_iter().flatten().map(|token| token.end).fold(e.key.end, usize::max))
    }
    /// The entry and all in it, the outer first. `visit` answers whether to go into the block.
    pub fn walk(self, visit: &mut dyn FnMut(Node<'a>, usize) -> bool) {
        self.scope().walk(visit, 0);
    }
}

/// What entries are looked for in: a file, or a block of one.
#[derive(Clone, Copy, Debug)]
pub enum Scope<'a> {
    File(&'a Doc),
    Block(Node<'a>),
}

impl<'a> Scope<'a> {
    pub fn children(self) -> impl Iterator<Item = Node<'a>> + Clone {
        let (doc, all): (&'a Doc, &'a [usize]) = match self {
            Self::File(doc) => (doc, &doc.roots),
            Self::Block(node) => (node.doc, node.entry().children.as_deref().unwrap_or_default()),
        };
        all.iter().map(move |&at| Node { doc, at })
    }
    /// The first of that name. The engine does not mind capitals.
    pub fn child(self, key: &str) -> Option<Node<'a>> {
        self.children().find(|child| same(child.key(), key))
    }
    pub fn named(self, key: &str) -> impl Iterator<Item = Node<'a>> {
        self.children().filter(move |child| same(child.key(), key))
    }
    /// The entry at the end of a path of keys.
    pub fn at<S: AsRef<str>>(self, path: &[S]) -> Option<Node<'a>> {
        let mut scope = self;
        let mut found = None;
        for key in path {
            let node = scope.child(key.as_ref())?;
            (scope, found) = (node.scope(), Some(node));
        }
        found
    }
    /// The first of that name, or rather the first that is there on this platform.
    fn pick(self, key: &str, env: Option<Env>) -> Option<Node<'a>> {
        let live = env.and_then(|env| self.named(key).find(|node| env.allows(node.cond())));
        live.or_else(|| self.child(key))
    }
    fn resolve<S: AsRef<str>>(self, path: &[S], env: Option<Env>) -> Option<Node<'a>> {
        let mut scope = self;
        let mut found = None;
        for key in path {
            let node = scope.pick(key.as_ref(), env)?;
            (scope, found) = (node.scope(), Some(node));
        }
        found
    }
    pub fn walk(self, visit: &mut dyn FnMut(Node<'a>, usize) -> bool, depth: usize) {
        for child in self.children() {
            if visit(child, depth) {
                child.scope().walk(visit, depth + 1);
            }
        }
    }
}

// Edits. Each takes the text of a file and gives the new one.

fn line_end(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// A value as it is written: in quotes, unless it was a plain word without them before.
pub fn quote(value: &str, keep_bare: bool) -> String {
    let plain = |c: char| !c.is_whitespace() && c != '\u{feff}' && !matches!(c, '"' | '{' | '}');
    if keep_bare && !value.is_empty() && value.chars().all(plain) && !value.starts_with('[') {
        return value.to_owned();
    }
    ["\"", &value.replace('\\', "\\\\").replace('"', "\\\""), "\""].concat()
}

/// The blanks its line begins with.
fn indent(text: &str, at: usize) -> &str {
    let line = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let end = text[line..at].find(|c| c != ' ' && c != '\t').map_or(at, |end| line + end);
    &text[line..end]
}

fn splice(text: &str, (start, end): (usize, usize), with: &str) -> String {
    [&text[..start], with, &text[end..]].concat()
}

/// Puts an entry last in a block or a file.
fn append(doc: &Doc, scope: Scope, entry: &str) -> String {
    let text = &doc.text;
    let eol = line_end(text);
    let last = scope.children().last();
    let node = match scope {
        Scope::File(_) => {
            let at = last.map_or(text.len(), |last| last.range().1);
            return splice(text, (at, at), &[eol, &entry.replace('\n', eol)].concat());
        }
        Scope::Block(node) => node,
    };
    let (Some(open), Some(_)) = (node.entry().open, node.entry().close) else { return text.clone() };
    let margin = match last {
        Some(last) => indent(text, last.key_token().start).to_owned(),
        None => [indent(text, node.key_token().start), "\t"].concat(),
    };
    let lines: Vec<_> =
        entry.split('\n').map(|line| if line.is_empty() { String::new() } else { [&margin, line].concat() }).collect();
    let at = last.map_or(open.end, |last| last.range().1);
    splice(text, (at, at), &[eol, &lines.join(eol)].concat())
}

/// Sets the value at the end of `path`, and makes the blocks and the key that are missing. Of a key that is there for
/// several platforms, the one `env` reads is changed. A path that names a block is left alone.
pub fn set<S: AsRef<str>>(text: &str, path: &[S], value: &str, env: Option<Env>) -> String {
    let doc = Doc::read(text);
    let Some((leaf, blocks)) = path.split_last() else { return doc.text };
    if let Some(node) = doc.top().resolve(path, env) {
        return match node.value_token() {
            Some(had) => splice(text, (had.start, had.end), &quote(value, !had.quoted)),
            None => doc.text,
        };
    }
    // The deepest block there is, and in it what is missing.
    let mut scope = doc.top();
    let mut missing = blocks;
    while let Some((key, rest)) = missing.split_first() {
        let Some(next) = scope.pick(key.as_ref(), env).filter(|next| next.has_open()) else { break };
        (scope, missing) = (next.scope(), rest);
    }
    let mut entry = [&quote(leaf.as_ref(), false), "\t\t", &quote(value, false)].concat();
    for key in missing.iter().rev() {
        let inside: Vec<_> = entry.split('\n').map(|line| ["\t", line].concat()).collect();
        entry = [&quote(key.as_ref(), false), "\n{\n", &inside.join("\n"), "\n}"].concat();
    }
    append(&doc, scope, &entry)
}

/// Takes the entry out, and its line.
pub fn remove<S: AsRef<str>>(text: &str, path: &[S], env: Option<Env>) -> String {
    let doc = Doc::read(text);
    let Some((start, end)) = doc.top().resolve(path, env).map(Node::range) else { return doc.text };
    let mut from = text[..start].trim_end_matches([' ', '\t']).len();
    if text[..from].ends_with('\n') {
        from -= 1;
        from -= usize::from(text[..from].ends_with('\r'));
    }
    splice(text, (from, end), "")
}

/// Puts a block last in the one at `parent`, or in the file.
pub fn add_block<S: AsRef<str>>(text: &str, parent: &[S], key: &str, props: &[(&str, &str)]) -> String {
    let doc = Doc::read(text);
    let scope = match parent {
        [] => doc.top(),
        path => match doc.at(path) {
            Some(node) => node.scope(),
            None => return doc.text,
        },
    };
    let mut entry = [&quote(key, false), "\n{\n"].concat();
    for (key, value) in props {
        entry.extend(["\t", &quote(key, false), "\t\t", &quote(value, false), "\n"]);
    }
    entry.push('}');
    append(&doc, scope, &entry)
}

pub fn rename<S: AsRef<str>>(text: &str, path: &[S], key: &str) -> String {
    let doc = Doc::read(text);
    let Some(had) = doc.at(path).map(Node::key_token) else { return doc.text };
    splice(text, (had.start, had.end), &quote(key, !had.quoted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cond::{PC, X360};

    const FILE: &str = "\u{feff}// a panel\r\n\"Resource/A.res\"\r\n{\r\n\t\"Bar\"\r\n\t{\r\n\t\t\"xpos\"\t\"0\" [$WIN32]\r\n\t\t\"xpos\"\t32 [$X360]\r\n\t}\r\n}\r\n";

    #[test]
    fn a_file_is_read_and_its_places_known() {
        let doc = Doc::read(FILE);
        assert!(doc.problems.is_empty());
        let bar = doc.at(&["resource/a.RES", "bar"]).unwrap();
        assert_eq!(bar.path(), ["Resource/A.res", "Bar"]);
        assert_eq!(
            bar.children().map(|c| (c.value(), c.cond())).collect::<Vec<_>>(),
            [(Some("0"), Some("$WIN32")), (Some("32"), Some("$X360"))]
        );
        let (start, end) = bar.range();
        assert!(FILE[start..end].starts_with("\"Bar\"") && FILE[start..end].ends_with('}'));
    }

    #[test]
    fn what_is_wrong_is_said_and_the_rest_is_read() {
        let doc = Doc::read("a { b \"1 \n } } [$X] { c d } é e\n f");
        let said: Vec<_> = doc.problems.iter().map(|p| (p.message.as_str(), p.line, p.column)).collect();
        assert_eq!(
            said,
            [
                ("Unterminated string", 1, 7),
                ("Unexpected \"}\"", 2, 4),
                ("Block has no key", 2, 11),
                ("Missing value for \"f\"", 3, 2),
            ]
        );
        assert_eq!(doc.roots().map(Node::key).collect::<Vec<_>>(), ["a", "é", "f"]);
        assert!(Doc::read("a{".repeat(100_000)).problems.len() > 100);
    }

    #[test]
    fn an_edit_changes_what_it_must() {
        let path = ["Resource/A.res", "Bar", "xpos"];
        assert_eq!(set(FILE, &path, "7", Some(PC)), FILE.replace("\"0\"", "\"7\""));
        assert_eq!(set(FILE, &path, "7", Some(X360)), FILE.replace("\t32", "\t7"));
        assert_eq!(set(FILE, &path, "a b", Some(X360)), FILE.replace("\t32", "\t\"a b\""));
        assert_eq!(set(FILE, &path[..2], "7", None), FILE, "a block is no value");
        let more = set(FILE, &["Resource/A.res", "Bar", "Deep", "font"], "x\"y", None);
        assert!(
            more.contains("[$X360]\r\n\t\t\"Deep\"\r\n\t\t{\r\n\t\t\t\"font\"\t\t\"x\\\"y\"\r\n\t\t}\r\n\t}"),
            "{more}"
        );
        assert_eq!(remove(&more, &["Resource/A.res", "Bar", "Deep"], None), FILE);
        assert_eq!(rename(FILE, &["Resource/A.res", "bar"], "Baz"), FILE.replace("Bar", "Baz"));
        let added = add_block("a\n{\n}\n", &["a"], "b", &[("c", "1")]);
        assert_eq!(added, "a\n{\n\t\"b\"\n\t{\n\t\t\"c\"\t\t\"1\"\n\t}\n}\n");
        assert_eq!(set("", &["a"], "1", None), "\n\"a\"\t\t\"1\"");
    }
}
