//! The files a scene is made of: each read once, and with what its `#base` lines bring in.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::cond::Env;
use crate::js::same;
use crate::kv::{Doc, Node};
use crate::props::{Props, Reading};

/// The text of a file of the project by its path, None when there is none.
pub type Read<'a> = &'a dyn Fn(&str) -> Option<Cow<'a, str>>;

/// More than one page has files.
const MOST_KEPT: usize = 96;
/// `#base` in `#base`, as deep as it is followed.
const DEEPEST: usize = 6;
/// Files put together for one panel file. Each may name all others, and a HUD may be anybody's.
const MOST_BASES: usize = 256;

thread_local! {
    static KEPT: RefCell<Vec<Rc<Doc>>> = const { RefCell::new(Vec::new()) };
}

/// The text read. The last ones asked for are kept: a scene is made again for every change, and most files stay.
pub fn read_cached(text: Cow<str>) -> Rc<Doc> {
    KEPT.with_borrow_mut(|kept| {
        let doc = match kept.iter().rposition(|doc| doc.text == text) {
            Some(at) => kept.remove(at),
            None => Rc::new(Doc::read(text)),
        };
        kept.push(doc.clone());
        if kept.len() > MOST_KEPT {
            kept.remove(0);
        }
        doc
    })
}

/// `path` as a `#base` line of the file `from` means it.
fn beside(from: &str, path: &str) -> String {
    let mut out: Vec<&str> = from.split('/').collect();
    out.pop();
    let path = path.replace('\\', "/").to_lowercase();
    for part in path.split('/') {
        match part {
            ".." => _ = out.pop(),
            "" | "." => {}
            part => out.push(part),
        }
    }
    out.join("/")
}

/// The files that `doc`, which is at `file`, brings in itself.
pub fn base_files(file: &str, doc: &Doc) -> Vec<String> {
    let is_base = |node: &Node| same(node.key(), "#base") || same(node.key(), "#include");
    doc.roots().filter(is_base).filter_map(|node| node.value()).map(|path| beside(file, path)).collect()
}

/// Every file that `files` bring in, however deep, as far as their texts are there.
pub fn base_closure(files: &[&str], read: Read) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut todo: Vec<String> = files.iter().map(|file| (*file).to_owned()).collect();
    while let Some(file) = todo.pop() {
        let Some(text) = read(&file) else { continue };
        for base in base_files(&file, &read_cached(text)) {
            if seen.insert(base.clone()) {
                out.push(base.clone());
                todo.push(base);
            }
        }
    }
    let own: HashSet<&str> = files.iter().copied().collect();
    out.retain(|file| !own.contains(file.as_str()));
    out
}

/// The files of one scene. Each stays where it is as long as the scene is made, so that panels can point into it.
pub(super) struct Files<'r> {
    read: Read<'r>,
    first: OnceCell<Box<Loaded>>,
}

struct Loaded {
    path: String,
    doc: Option<Rc<Doc>>,
    next: OnceCell<Box<Loaded>>,
}

impl<'r> Files<'r> {
    pub fn new(read: Read<'r>) -> Self {
        Self { read, first: OnceCell::new() }
    }

    pub fn get(&self, path: &str) -> Option<&Doc> {
        let mut at = &self.first;
        loop {
            let loaded = at.get_or_init(|| {
                let doc = (self.read)(path).map(read_cached);
                Box::new(Loaded { path: path.to_owned(), doc, next: OnceCell::new() })
            });
            if loaded.path == path {
                return loaded.doc.as_deref();
            }
            at = &loaded.next;
        }
    }

    /// The block with a file's panels, and under it those of its `#base` files.
    pub fn panels<'a>(&'a self, path: &str) -> Option<Block<'a>> {
        self.merged(path, 0, &Cell::new(MOST_BASES))
    }

    fn merged<'a>(&'a self, path: &str, deep: usize, left: &Cell<usize>) -> Option<Block<'a>> {
        let doc = self.get(path)?;
        let mut top = doc.block().map(Block::from);
        if deep == DEEPEST {
            return top;
        }
        for file in base_files(path, doc).iter().filter(|file| *file != path) {
            if left.get() == 0 {
                break;
            }
            left.set(left.get() - 1);
            let Some(base) = self.merged(file, deep + 1, left) else { continue };
            let file: Rc<str> = file.as_str().into();
            let path = vec![base.node.key()];
            top = Some(match top {
                Some(top) => top.merge(base, &file, &path),
                None => {
                    let children = base.children().into_iter().map(|child| child.adopt(&file, &path)).collect();
                    Block { own: Some(children), ..base }
                }
            });
        }
        top
    }
}

impl Drop for Files<'_> {
    /// One after the other: dropped as they hang, many files would be as many calls deep.
    fn drop(&mut self) {
        let mut next = self.first.take();
        while let Some(mut loaded) = next {
            next = loaded.next.take();
        }
    }
}

/// Where an entry is written that came with a `#base` file.
#[derive(Debug)]
pub(super) struct Origin<'a> {
    pub file: Rc<str>,
    pub path: Vec<&'a str>,
}

/// An entry of a panel file, with what `#base` files add to it.
#[derive(Clone)]
pub(super) struct Block<'a> {
    pub node: Node<'a>,
    /// Those of the node when None.
    own: Option<Rc<[Block<'a>]>>,
    /// None for one of the file itself. What is in a block is where the block is, unless it says otherwise.
    pub origin: Option<Rc<Origin<'a>>>,
}

impl<'a> From<Node<'a>> for Block<'a> {
    fn from(node: Node<'a>) -> Self {
        Self { node, own: None, origin: None }
    }
}

fn joined<'a>(path: &[&'a str], key: &'a str) -> Vec<&'a str> {
    [path, &[key]].concat()
}

impl<'a> Block<'a> {
    fn filtered(&self, keep: impl Fn(Node<'a>) -> bool) -> Vec<Self> {
        let Some(own) = &self.own else {
            let below = |node: Node<'a>| Self {
                node,
                own: None,
                origin: self
                    .origin
                    .as_ref()
                    .filter(|_| node.is_block())
                    .map(|at| Rc::new(Origin { file: at.file.clone(), path: joined(&at.path, node.key()) })),
            };
            return self.node.children().filter(|node| keep(*node)).map(below).collect();
        };
        own.iter().filter(|child| keep(child.node)).cloned().collect()
    }

    pub fn children(&self) -> Vec<Self> {
        self.filtered(|_| true)
    }
    /// The entries that are there on this platform.
    pub fn live(&self, env: Env) -> Vec<Self> {
        self.filtered(|node| env.allows(node.cond()))
    }
    /// Those of them that are blocks.
    pub fn blocks(&self, env: Env) -> Vec<Self> {
        self.filtered(|node| node.is_block() && env.allows(node.cond()))
    }

    pub fn props(&self, reading: Reading) -> Props {
        match &self.own {
            Some(own) => Props::of_all(own.iter().map(|child| child.node), reading),
            None => Props::of(self.node, reading),
        }
    }

    /// Says where it is written, and what is in it stays where that was.
    pub fn moved_to(self, origin: Origin<'a>) -> Self {
        let own = if self.origin.is_some() { Some(self.children().into()) } else { self.own };
        Self { node: self.node, own, origin: Some(Rc::new(origin)) }
    }

    /// As it came with `file`, from the block at `above` there. One that has an origin has it from a file below that.
    fn adopt(mut self, file: &Rc<str>, above: &[&'a str]) -> Self {
        if self.origin.is_none() && self.node.is_block() {
            let path = joined(above, self.node.key());
            if let Some(own) = &self.own {
                self.own = Some(own.iter().map(|child| child.clone().adopt(file, &path)).collect());
            }
            self.origin = Some(Rc::new(Origin { file: file.clone(), path }));
        }
        self
    }

    /// With what `under` has besides: blocks that both have are merged, and of a value its own stays
    /// (`KeyValues::RecursiveMergeKeyValues`).
    fn merge(self, under: Self, file: &Rc<str>, path: &[&'a str]) -> Self {
        let mut children = self.children();
        let name = |node: Node<'a>| (node.key().to_lowercase(), node.cond());
        let mut places = HashMap::new();
        for (at, child) in children.iter().enumerate() {
            places.entry(name(child.node)).or_insert(at);
        }
        for child in under.children() {
            let at = *places.entry(name(child.node)).or_insert(children.len());
            match children.get_mut(at) {
                None => children.push(child.adopt(file, path)),
                Some(had) if had.node.is_block() && child.node.is_block() => {
                    let path = joined(path, child.node.key());
                    *had = had.clone().merge(child, file, &path);
                }
                Some(_) => {}
            }
        }
        Self { own: Some(children.into()), ..self }
    }
}
