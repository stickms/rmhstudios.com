//! Brings a page from one markup to the next by touching only what differs.
//!
//! Both are the game's own output, so the old one says what is on the page and nothing has to be read back from it.
//! What is equal is passed over as text. New elements are made by the browser's own parser from their piece of the
//! markup, SVG included.
//!
//! An element keeps its place in the page (its focus, its scroll, its running animation) when it is the same one as
//! before: the one with the same `data-key` among its siblings, or else the next one with the same tag and first class.
//!
//! In `maud::html!` write an SVG element with a body, `path d="…" {}`: without one it has no end tag, which only
//! HTML's own empty elements may lack.

/// The page as the walk needs it. `browser` has the real one, the tests one of their own.
pub trait Page {
    type Node: Clone;
    fn children(&self, of: &Self::Node) -> Vec<Self::Node>;
    fn set(&self, on: &Self::Node, name: &str, value: &str);
    fn unset(&self, on: &Self::Node, name: &str);
    fn text(&self, on: &Self::Node, text: &str);
    /// Makes `html`, one element or one text, and puts it before `before` or last.
    fn insert(&self, parent: &Self::Node, html: &str, before: Option<&Self::Node>) -> Option<Self::Node>;
    fn place(&self, parent: &Self::Node, node: &Self::Node, before: Option<&Self::Node>);
    fn remove(&self, parent: &Self::Node, node: &Self::Node);
    /// The page is not what the old markup says (an extension changed it): all of it is made anew.
    fn replace(&self, root: &Self::Node, html: &str);
}

const EMPTY: [&str; 13] =
    ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

#[derive(Debug)]
struct Node<'a> {
    /// All of it, as written.
    html: &'a str,
    /// Empty for text.
    tag: &'a str,
    attrs: &'a str,
    children: Vec<Node<'a>>,
}

impl<'a> Node<'a> {
    /// What makes two elements the same one, besides their order.
    fn name(&self) -> (&'a str, &'a str) {
        let class = value(self.attrs, "class").unwrap_or_default();
        (self.tag, class.split(' ').next().unwrap_or_default())
    }
}

/// `name="value"` pairs. The value is as written, still escaped.
fn attrs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        rest = rest.trim_start();
        let end = rest.find(['=', ' ']).unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        if name.is_empty() {
            return None;
        }
        match after.strip_prefix("=\"").and_then(|v| v.split_once('"')) {
            Some((value, after)) => {
                rest = after;
                Some((name, value))
            }
            None => {
                rest = after;
                Some((name, ""))
            }
        }
    })
}

fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    attrs(text).find(|(n, _)| *n == name).map(|(_, v)| v)
}

/// Reads markup that `maud` or React's server wrote. The error says where it is not that.
fn parse(html: &str) -> Result<Vec<Node<'_>>, String> {
    let mut at = 0;
    let nodes = siblings(html, &mut at)?;
    if at < html.len() { Err(format!("an end tag too many at {}", near(html, at))) } else { Ok(nodes) }
}

fn near(html: &str, at: usize) -> String {
    html[at..].chars().take(60).collect()
}

fn siblings<'a>(html: &'a str, at: &mut usize) -> Result<Vec<Node<'a>>, String> {
    let mut nodes = Vec::new();
    while *at < html.len() {
        let start = *at;
        let rest = &html[start..];
        if !rest.starts_with('<') {
            *at += rest.find('<').unwrap_or(rest.len());
            nodes.push(Node { html: &html[start..*at], tag: "", attrs: "", children: Vec::new() });
            continue;
        }
        if rest.starts_with("</") {
            break;
        }
        // `>` inside a value is written `&gt;`.
        let end = rest.find('>').ok_or_else(|| format!("no end to {}", near(html, start)))?;
        let (inside, closed) = match rest[1..end].strip_suffix('/') {
            Some(inside) => (inside, true),
            None => (&rest[1..end], false),
        };
        let (tag, attrs) = inside.split_at(inside.find(' ').unwrap_or(inside.len()));
        *at += end + 1;
        let mut children = Vec::new();
        if !closed && !EMPTY.contains(&tag) {
            children = siblings(html, at)?;
            let close = html[*at..].strip_prefix("</").and_then(|r| r.split_once('>')).map(|(name, _)| name);
            if close != Some(tag) {
                return Err(format!("<{tag}> has no end tag (an SVG element needs a body: `{tag} {{}}`), at {}", {
                    near(html, start)
                }));
            }
            *at += tag.len() + 3;
        }
        nodes.push(Node { html: &html[start..*at], tag, attrs, children });
    }
    Ok(nodes)
}

/// The five escapes the two writers use.
pub fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&amp;", "&")
}

/// Whether markup can be walked, and says nothing twice. For a game's tests: the browser falls back to writing all of
/// it, and takes the first of two attributes.
pub fn check(html: &str) -> Result<(), String> {
    fn twice(nodes: &[Node]) -> Result<(), String> {
        for node in nodes {
            let names: Vec<_> = attrs(node.attrs).map(|(name, _)| name).collect();
            if let Some(name) = names.iter().enumerate().find_map(|(i, name)| names[..i].contains(name).then_some(name))
            {
                return Err(format!(
                    "{name} twice (with `.a[b]` write every class as `.a`), at {}",
                    near(node.html, 0)
                ));
            }
            twice(&node.children)?;
        }
        Ok(())
    }
    twice(&parse(html)?)
}

/// Brings `root`, which holds `old`, to `new`.
pub fn update<P: Page>(page: &P, root: &P::Node, old: &str, new: &str) {
    if old == new {
        return;
    }
    let same = match (parse(old), parse(new)) {
        (Ok(old), Ok(new)) => children(page, root, &old, &new),
        _ => None,
    };
    if same.is_none() {
        page.replace(root, new);
    }
}

/// None when the page does not hold what `old` says.
fn children<P: Page>(page: &P, parent: &P::Node, old: &[Node], new: &[Node]) -> Option<()> {
    let nodes = page.children(parent);
    if nodes.len() != old.len() {
        return None;
    }
    // Which old one each new one is.
    let key = |node: &Node| value(node.attrs, "data-key").map(str::to_owned);
    let mut free: Vec<bool> = vec![true; old.len()];
    let old_keys: Vec<_> = old.iter().map(key).collect();
    let mut from = 0;
    let of: Vec<Option<usize>> = new
        .iter()
        .map(|node| {
            let key = key(node);
            let found = match &key {
                Some(_) => (0..old.len()).find(|&i| free[i] && old_keys[i] == key && old[i].tag == node.tag),
                None => {
                    let name = node.name();
                    let same = |i: &usize| free[*i] && old_keys[*i].is_none() && old[*i].name() == name;
                    (from..old.len()).find(same)
                }
            };
            if let Some(i) = found {
                free[i] = false;
                if key.is_none() {
                    from = i + 1;
                }
            }
            found
        })
        .collect();
    for (i, node) in nodes.iter().enumerate() {
        if free[i] {
            page.remove(parent, node);
        }
    }
    // From the end, so that what a new one goes before is in its place already.
    let mut before: Option<P::Node> = None;
    let mut first = old.len();
    for (node, of) in new.iter().zip(&of).rev() {
        let placed = match *of {
            Some(i) => {
                let here = &nodes[i];
                if i > first {
                    page.place(parent, here, before.as_ref());
                } else {
                    first = i;
                }
                one(page, here, &old[i], node)?;
                here.clone()
            }
            None => page.insert(parent, node.html, before.as_ref())?,
        };
        before = Some(placed);
    }
    Some(())
}

fn one<P: Page>(page: &P, here: &P::Node, old: &Node, new: &Node) -> Option<()> {
    if old.html == new.html {
        return Some(());
    }
    if new.tag.is_empty() {
        page.text(here, &unescape(new.html));
        return Some(());
    }
    if old.attrs != new.attrs {
        for (name, now) in attrs(new.attrs) {
            if value(old.attrs, name) != Some(now) {
                page.set(here, name, &unescape(now));
            }
        }
        for (name, _) in attrs(old.attrs) {
            if value(new.attrs, name).is_none() {
                page.unset(here, name);
            }
        }
    }
    children(page, here, &old.children, &new.children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    /// A page in memory. Each node has a number, so a test sees which ones stayed.
    #[derive(Clone)]
    struct Fake(Rc<Inner>);
    struct Inner {
        id: usize,
        tag: String,
        attrs: RefCell<Vec<(String, String)>>,
        text: RefCell<String>,
        children: RefCell<Vec<Fake>>,
    }
    #[derive(Default)]
    struct Pages {
        made: Cell<usize>,
        replaced: Cell<bool>,
        moved: Cell<usize>,
    }

    impl Pages {
        fn make(&self, node: &Node) -> Fake {
            self.made.set(self.made.get() + 1);
            Fake(Rc::new(Inner {
                id: self.made.get(),
                tag: node.tag.into(),
                attrs: RefCell::new(attrs(node.attrs).map(|(n, v)| (n.into(), unescape(v))).collect()),
                text: RefCell::new(if node.tag.is_empty() { unescape(node.html) } else { String::new() }),
                children: RefCell::new(node.children.iter().map(|c| self.make(c)).collect()),
            }))
        }
    }

    fn at(parent: &Fake, before: Option<&Fake>) -> usize {
        let all = parent.0.children.borrow();
        before.map_or(all.len(), |b| all.iter().position(|c| c.0.id == b.0.id).unwrap())
    }

    impl Page for Pages {
        type Node = Fake;
        fn children(&self, of: &Fake) -> Vec<Fake> {
            of.0.children.borrow().clone()
        }
        fn set(&self, on: &Fake, name: &str, value: &str) {
            self.unset(on, name);
            on.0.attrs.borrow_mut().push((name.into(), value.into()));
        }
        fn unset(&self, on: &Fake, name: &str) {
            on.0.attrs.borrow_mut().retain(|(n, _)| n != name);
        }
        fn text(&self, on: &Fake, text: &str) {
            *on.0.text.borrow_mut() = text.into();
        }
        fn insert(&self, parent: &Fake, html: &str, before: Option<&Fake>) -> Option<Fake> {
            let node = self.make(&parse(html).unwrap()[0]);
            let at = at(parent, before);
            parent.0.children.borrow_mut().insert(at, node.clone());
            Some(node)
        }
        fn place(&self, parent: &Fake, node: &Fake, before: Option<&Fake>) {
            self.moved.set(self.moved.get() + 1);
            self.remove(parent, node);
            let at = at(parent, before);
            parent.0.children.borrow_mut().insert(at, node.clone());
        }
        fn remove(&self, parent: &Fake, node: &Fake) {
            parent.0.children.borrow_mut().retain(|c| c.0.id != node.0.id);
        }
        fn replace(&self, root: &Fake, html: &str) {
            self.replaced.set(true);
            *root.0.children.borrow_mut() = parse(html).unwrap().iter().map(|n| self.make(n)).collect();
        }
    }

    fn write(node: &Fake) -> String {
        let inside: String = node.0.children.borrow().iter().map(write).collect();
        if node.0.tag.is_empty() {
            return node.0.text.borrow().clone();
        }
        let mut attrs = node.0.attrs.borrow().clone();
        attrs.sort();
        let attrs: String = attrs.iter().map(|(n, v)| format!(" {n}={v}")).collect();
        format!("<{}{attrs}>{inside}</{}>", node.0.tag, node.0.tag)
    }

    fn page(pages: &Pages, html: &str) -> Fake {
        pages.make(&Node { html, tag: "main", attrs: "", children: parse(html).unwrap() })
    }

    /// What a page is after going from `old` to `new`, held to the page `new` makes from nothing.
    fn go(old: &str, new: &str) -> (Pages, Fake, Vec<usize>) {
        let pages = Pages::default();
        let root = page(&pages, old);
        let before = root.0.children.borrow().iter().map(|c| c.0.id).collect();
        update(&pages, &root, old, new);
        assert_eq!(write(&root), write(&page(&Pages::default(), new)), "{old} -> {new}");
        (pages, root, before)
    }

    #[test]
    fn only_what_differs_is_touched() {
        let (pages, root, before) =
            go(r#"<b class="a">1</b><i title="x">2 &amp; 3</i>"#, r#"<b class="a">1</b><i id="y">3 &lt; 4</i>"#);
        let after: Vec<_> = root.0.children.borrow().iter().map(|c| c.0.id).collect();
        assert_eq!(after, before);
        assert!(!pages.replaced.get());
    }

    #[test]
    fn a_keyed_one_moves_and_stays_itself() {
        let li = |keys: &str| keys.chars().map(|k| format!(r#"<li data-key="{k}">{k}</li>"#)).collect::<String>();
        let (pages, root, before) = go(&li("abcd"), &li("dabxc"));
        let ids: Vec<_> = root.0.children.borrow().iter().map(|c| c.0.id).collect();
        assert_eq!([ids[0], ids[1], ids[2], ids[4]], [before[3], before[0], before[1], before[2]]);
        assert_eq!(pages.moved.get(), 1, "only d");
    }

    #[test]
    fn what_comes_between_leaves_its_neighbours_alone() {
        let (_, root, before) =
            go(r#"<p class="a">1</p><p class="c">3</p>"#, r#"<p class="a">1</p><p class="b">2</p><p class="c">3</p>"#);
        let ids: Vec<_> = root.0.children.borrow().iter().map(|c| c.0.id).collect();
        assert_eq!([ids[0], ids[2]], [before[0], before[1]]);
    }

    #[test]
    fn any_page_becomes_any_other() {
        // Markup from a seed: nested, with keys, texts and attributes.
        fn make(s: &mut i32, deep: u32) -> String {
            let r = |s: &mut i32, n: f64| (crate::js::mulberry32(s) * n) as u32;
            let count = r(s, 5.0);
            let mut out = String::new();
            let mut text = false;
            for i in 0..count {
                let (kind, class, key, value) = (r(s, 6.0), r(s, 3.0), r(s, 3.0), r(s, 4.0));
                if kind == 0 && !text {
                    out += &format!("t{value}&amp;");
                    text = true;
                    continue;
                }
                text = false;
                let key = if key == 0 { format!(r#" data-key="{}""#, (i * 7 + value) % 11) } else { String::new() };
                let inside = if deep > 0 { make(s, deep - 1) } else { String::new() };
                out += &format!(r#"<p class="c{class} v{value}"{key} disabled>{inside}</p>"#);
            }
            out
        }
        let mut s = 7;
        let mut last = String::new();
        for _ in 0..3000 {
            let next = make(&mut s, 3);
            let (pages, ..) = go(&last, &next);
            assert!(!pages.replaced.get());
            last = next;
        }
    }

    #[test]
    fn a_page_somebody_changed_is_written_anew() {
        let pages = Pages::default();
        let root = page(&pages, "<b>1</b><i>2</i>");
        root.0.children.borrow_mut().pop();
        update(&pages, &root, "<b>1</b><i>2</i>", "<b>1</b><i>3</i>");
        assert!(pages.replaced.get());
        assert_eq!(write(&root), "<main><b>1</b><i>3</i></main>");
    }

    #[test]
    fn an_svg_element_without_an_end_is_named() {
        assert!(check("<svg><path d=\"M0 0\"></svg>").unwrap_err().contains("path {}"));
        assert!(check("<svg><path d=\"M0 0\"/></svg><br><input value=\"a\">").is_ok());
        assert!(check("<p><b class=\"a\" id=\"b\" class=\"c\"></b></p>").unwrap_err().starts_with("class twice"));
    }
}
