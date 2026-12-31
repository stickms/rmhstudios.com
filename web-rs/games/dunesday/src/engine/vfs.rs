//! The sandboxed file system (`lib/dunesday/vfs.ts`): a tree of folders, files and shortcuts that lives in the save.
//! Nothing in it is ever run or read as markup.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub const ROOT: &str = "computer";
pub const DRIVE: &str = "c";
pub const HOME: &str = "home";
pub const DESKTOP: &str = "desktop";
pub const DOCUMENTS: &str = "documents";
pub const PICTURES: &str = "pictures";
pub const MUSIC: &str = "music";
pub const VIDEOS: &str = "videos";
pub const DOWNLOADS: &str = "downloads";
pub const RECYCLE: &str = "recycle";
pub const PROGRAM_FILES: &str = "programfiles";

/// All the sandbox may keep in storage, in bytes.
pub const QUOTA_BYTES: usize = 3 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Folder,
    #[default]
    File,
    Shortcut,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Node {
    pub id: String,
    pub parent: Option<String>,
    pub name: String,
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// `app:<id>` or an address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub created: f64,
    pub modified: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_from: Option<String>,
    /// `watchlist`: a folder whose listing is made from the plan.
    #[serde(rename = "virtual", skip_serializing_if = "Option::is_none")]
    pub made: Option<String>,
}

impl Node {
    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }
    pub fn is_system(&self) -> bool {
        self.system == Some(true)
    }
}

pub type Vfs = BTreeMap<String, Node>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    InvalidName,
    Exists,
    NotFound,
    System,
    IntoSelf,
    Quota,
    NotFolder,
}

/// What Windows would say. The words are English in the TypeScript too.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub code: Code,
    pub message: String,
}

fn no<T>(code: Code, message: &str) -> Result<T, Error> {
    Err(Error { code, message: message.to_owned() })
}

/// The time, and where new names come from.
#[derive(Clone, Copy, Debug)]
pub struct Ids {
    pub now: f64,
    pub counter: u32,
    pub seed: i32,
}

impl Ids {
    pub fn make(&mut self) -> String {
        self.counter = (self.counter + 1) % 1_000_000;
        let mut tail = String::new();
        for _ in 0..4 {
            let at = (kit::js::mulberry32(&mut self.seed) * 36.0) as u64;
            tail.push_str(&super::base36(at));
        }
        ["n", &super::base36(self.now as u64), &super::base36(u64::from(self.counter)), &tail].concat()
    }
}

pub fn validate(name: &str) -> Result<String, Error> {
    let n = name.trim().trim_end_matches(['.', ' ']);
    if n.is_empty() {
        return no(Code::InvalidName, "A file name can’t be empty.");
    }
    if n.encode_utf16().count() > 120 {
        return no(Code::InvalidName, "That file name is too long.");
    }
    if n.chars().any(|c| "\\/:*?\"<>|".contains(c) || c < ' ') {
        return no(Code::InvalidName, "A file name can’t contain any of the following characters: \\ / : * ? \" < > |");
    }
    let stem = n.split('.').next().unwrap_or_default().to_ascii_lowercase();
    let numbered = stem.len() == 4
        && (stem.starts_with("com") || stem.starts_with("lpt"))
        && stem.ends_with(|c: char| c.is_ascii_digit());
    if ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || numbered {
        return no(Code::InvalidName, "That name is reserved by the system.");
    }
    Ok(n.to_owned())
}

pub fn ext(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => name[i + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// A small letter of Latin without its accent.
fn plain(c: char) -> char {
    match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

/// `localeCompare` with `numeric` and no heed of case, for the names a tree here has.
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    let number = |from: &mut std::iter::Peekable<std::str::Chars>| {
        let mut n = 0_u64;
        while let Some(d) = from.peek().and_then(|c| c.to_digit(10)) {
            n = n.saturating_mul(10).saturating_add(u64::from(d));
            from.next();
        }
        n
    };
    // As the browser's collation has them: space and punctuation in its own order, then digits, then letters, whose
    // accents count for nothing.
    const MARKS: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let rank = |c: char| {
        if c.is_alphabetic() {
            (2, u32::from(plain(c.to_lowercase().next().unwrap_or(c))))
        } else if c.is_numeric() {
            (1, u32::from(c))
        } else {
            (0, MARKS.find(c).map_or(u32::from(c) + 64, |i| i as u32))
        }
    };
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let here = if x.is_ascii_digit() && y.is_ascii_digit() {
                    number(&mut a).cmp(&number(&mut b))
                } else {
                    a.next();
                    b.next();
                    rank(x).cmp(&rank(y))
                };
                if here != Ordering::Equal {
                    return here;
                }
            }
        }
    }
}

/// Folders first, then by name.
pub fn children<'a>(vfs: &'a Vfs, parent: &str) -> Vec<&'a Node> {
    let mut all: Vec<&Node> = vfs.values().filter(|n| n.parent.as_deref() == Some(parent)).collect();
    all.sort_by(|a, b| b.is_folder().cmp(&a.is_folder()).then_with(|| by_name(&a.name, &b.name)));
    all
}

fn parent_of<'a>(vfs: &'a Vfs, id: &str) -> Option<&'a str> {
    vfs.get(id)?.parent.as_deref()
}

/// Ancestors from Computer down to `id`, itself included.
pub fn trail<'a>(vfs: &'a Vfs, id: &str) -> Vec<&'a Node> {
    let mut out = Vec::new();
    let mut at = vfs.get(id);
    // A tree from storage may go round; no real one is this deep.
    while let Some(node) = at.filter(|_| out.len() < 256) {
        out.push(node);
        at = node.parent.as_deref().and_then(|p| vfs.get(p));
    }
    out.reverse();
    out
}

pub fn is_ancestor(vfs: &Vfs, above: &str, id: &str) -> bool {
    id == above || trail(vfs, id).iter().any(|n| n.id == above || n.parent.as_deref() == Some(above))
}

pub fn path_of(vfs: &Vfs, id: &str) -> String {
    if id == ROOT {
        return "Computer".to_owned();
    }
    let parts: Vec<&str> = trail(vfs, id)
        .into_iter()
        .filter(|n| n.id != ROOT)
        .map(|n| if n.id == DRIVE { "C:" } else { &n.name })
        .collect();
    match parts.as_slice() {
        [one] => [one, "\\"].concat(),
        all => all.join("\\"),
    }
}

fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    }
}

/// A name not yet taken in `parent`: `New folder`, `New folder (2)`.
pub fn unique_name(vfs: &Vfs, parent: &str, wanted: &str, except: Option<&str>) -> String {
    let taken: BTreeSet<String> =
        children(vfs, parent).iter().filter(|n| Some(n.id.as_str()) != except).map(|n| n.name.to_lowercase()).collect();
    if !taken.contains(&wanted.to_lowercase()) {
        return wanted.to_owned();
    }
    let (base, end) = split_ext(wanted);
    (2..).map(|i| format!("{base} ({i}){end}")).find(|name| !taken.contains(&name.to_lowercase())).unwrap_or_default()
}

/// The size of the tree as it is stored.
pub fn byte_size(vfs: &Vfs) -> usize {
    kit::json::write(vfs).map_or(0, |text| text.len())
}

fn within_quota(vfs: &Vfs) -> Result<(), Error> {
    if byte_size(vfs) > QUOTA_BYTES {
        return no(Code::Quota, "There is not enough space on Local Disk (C:). Delete some files and try again.");
    }
    Ok(())
}

/// What a new node is.
#[derive(Clone, Debug, Default)]
pub struct New {
    pub name: String,
    pub kind: Kind,
    pub content: Option<String>,
    pub target: Option<String>,
}

// Each of these leaves the tree as it was when it refuses.

pub fn create(vfs: &mut Vfs, parent: &str, new: New, ids: &mut Ids) -> Result<String, Error> {
    let Some(p) = vfs.get(parent).filter(|p| p.is_folder()) else {
        return no(Code::NotFolder, "The destination is not a folder.");
    };
    if p.made.is_some() {
        return no(Code::System, "You can’t add files to this library here.");
    }
    let name = unique_name(vfs, parent, &validate(&new.name)?, None);
    let id = ids.make();
    let node = Node {
        id: id.clone(),
        parent: Some(parent.to_owned()),
        name,
        kind: new.kind,
        content: new.content,
        target: new.target,
        created: ids.now,
        modified: ids.now,
        ..Node::default()
    };
    vfs.insert(id.clone(), node);
    if let Err(error) = within_quota(vfs) {
        vfs.remove(&id);
        return Err(error);
    }
    Ok(id)
}

pub fn rename(vfs: &mut Vfs, id: &str, name: &str, now: f64) -> Result<(), Error> {
    let Some(node) = vfs.get(id) else { return no(Code::NotFound, "The item could not be found.") };
    if node.is_system() {
        return no(Code::System, "This system folder can’t be renamed.");
    }
    let clean = validate(name)?;
    let lower = clean.to_lowercase();
    let parent = node.parent.clone().unwrap_or_else(|| ROOT.to_owned());
    if children(vfs, &parent).iter().any(|n| n.id != id && n.name.to_lowercase() == lower) {
        return no(Code::Exists, &format!("There is already a file with the name “{clean}” in this location."));
    }
    if let Some(node) = vfs.get_mut(id) {
        (node.name, node.modified) = (clean, now);
    }
    Ok(())
}

pub fn write(vfs: &mut Vfs, id: &str, content: String, now: f64) -> Result<(), Error> {
    let Some(node) = vfs.get_mut(id).filter(|n| n.kind == Kind::File) else {
        return no(Code::NotFound, "The file could not be found.");
    };
    let before = (node.content.replace(content), std::mem::replace(&mut node.modified, now));
    if let Err(error) = within_quota(vfs) {
        if let Some(node) = vfs.get_mut(id) {
            (node.content, node.modified) = before;
        }
        return Err(error);
    }
    Ok(())
}

pub fn move_to(vfs: &mut Vfs, id: &str, parent: &str, now: f64) -> Result<(), Error> {
    let (Some(node), Some(dest)) = (vfs.get(id), vfs.get(parent)) else {
        return no(Code::NotFound, "The item could not be found.");
    };
    if node.is_system() {
        return no(Code::System, "This system folder can’t be moved.");
    }
    if !dest.is_folder() || dest.made.is_some() {
        return no(Code::NotFolder, "You can’t move items there.");
    }
    if is_ancestor(vfs, id, parent) {
        return no(Code::IntoSelf, "The destination folder is a subfolder of the source folder.");
    }
    if node.parent.as_deref() == Some(parent) {
        return Ok(());
    }
    let name = unique_name(vfs, parent, &node.name, None);
    if let Some(node) = vfs.get_mut(id) {
        (node.parent, node.name, node.modified) = (Some(parent.to_owned()), name, now);
    }
    Ok(())
}

fn subtree(vfs: &Vfs, id: &str) -> Vec<String> {
    let mut out = vec![id.to_owned()];
    let mut at = 0;
    while at < out.len() {
        let here = out[at].clone();
        for n in vfs.values() {
            if n.parent.as_deref() == Some(&here) && !out.contains(&n.id) {
                out.push(n.id.clone());
            }
        }
        at += 1;
    }
    out
}

pub fn copy(vfs: &mut Vfs, id: &str, parent: &str, ids: &mut Ids) -> Result<String, Error> {
    let Some(top) = vfs.get(id) else { return no(Code::NotFound, "The item could not be found.") };
    if is_ancestor(vfs, id, parent) {
        return no(Code::IntoSelf, "The destination folder is a subfolder of the source folder.");
    }
    // Windows 7 appends " - Copy" only when copying within the same folder.
    let wanted = if parent_of(vfs, id) == Some(parent) {
        let (base, end) = split_ext(&top.name);
        format!("{base} - Copy{end}")
    } else {
        top.name.clone()
    };
    let top_name = unique_name(vfs, parent, &wanted, None);
    let mapping: Vec<(String, String)> = subtree(vfs, id).into_iter().map(|old| (old, ids.make())).collect();
    let mut made = Vec::new();
    for (old, fresh) in &mapping {
        let Some(mut node) = vfs.get(old).cloned() else { continue };
        let under = node.parent.as_ref().and_then(|p| mapping.iter().find(|(o, _)| o == p));
        node.parent = Some(match under {
            Some((_, new)) if old != id => new.clone(),
            _ => parent.to_owned(),
        });
        if old == id {
            node.name = top_name.clone();
        }
        (node.id, node.system, node.made, node.created, node.modified) = (fresh.clone(), None, None, ids.now, ids.now);
        made.push(node);
    }
    let first = made.first().map(|n| n.id.clone()).unwrap_or_default();
    let new: Vec<String> = made.iter().map(|n| n.id.clone()).collect();
    vfs.extend(made.into_iter().map(|n| (n.id.clone(), n)));
    if let Err(error) = within_quota(vfs) {
        new.iter().for_each(|id| drop(vfs.remove(id)));
        return Err(error);
    }
    Ok(first)
}

/// To the Recycle Bin.
pub fn recycle(vfs: &mut Vfs, id: &str) -> Result<(), Error> {
    let Some(node) = vfs.get(id) else { return Ok(()) };
    if node.is_system() {
        return no(Code::System, "This system folder can’t be deleted.");
    }
    if node.parent.as_deref() == Some(RECYCLE) {
        return Ok(());
    }
    let name = unique_name(vfs, RECYCLE, &node.name, None);
    if let Some(node) = vfs.get_mut(id) {
        node.deleted_from = Some(node.parent.replace(RECYCLE.to_owned()).unwrap_or_else(|| DESKTOP.to_owned()));
        node.name = name;
    }
    Ok(())
}

pub fn restore(vfs: &mut Vfs, id: &str) {
    let Some(node) = vfs.get(id).filter(|n| n.parent.as_deref() == Some(RECYCLE)) else { return };
    let home = node
        .deleted_from
        .clone()
        .filter(|from| vfs.get(from).is_some_and(|f| f.parent.as_deref() != Some(RECYCLE)))
        .unwrap_or_else(|| DESKTOP.to_owned());
    let name = unique_name(vfs, &home, &node.name, None);
    if let Some(node) = vfs.get_mut(id) {
        (node.parent, node.name, node.deleted_from) = (Some(home), name, None);
    }
}

/// For good.
pub fn purge(vfs: &mut Vfs, id: &str) {
    if vfs.get(id).is_none_or(Node::is_system) {
        return;
    }
    for doomed in subtree(vfs, id) {
        vfs.remove(&doomed);
    }
}

/// A path typed at the prompt, from the folder `cwd`: absolute, relative, `.`, `..`, whatever the case.
pub fn resolve(vfs: &Vfs, cwd: &str, input: &str) -> Option<String> {
    let raw = input.trim();
    let raw = raw.strip_prefix('"').unwrap_or(raw);
    let raw = raw.strip_suffix('"').unwrap_or(raw).replace('/', "\\");
    if raw.is_empty() {
        return Some(cwd.to_owned());
    }
    let mut at = cwd.to_owned();
    let mut rest = raw.as_str();
    let bytes = rest.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        at = DRIVE.to_owned();
        rest = rest[2..].strip_prefix('\\').unwrap_or(&rest[2..]);
    } else if let Some(after) = rest.strip_prefix('\\') {
        at = DRIVE.to_owned();
        rest = after;
    }
    for part in rest.split('\\').filter(|p| !p.is_empty()) {
        match part {
            "." => {}
            ".." => {
                if let Some(up) = parent_of(vfs, &at).filter(|&p| p != ROOT) {
                    at = up.to_owned();
                }
            }
            _ => {
                let lower = part.to_lowercase();
                at = children(vfs, &at).iter().find(|n| n.name.to_lowercase() == lower)?.id.clone();
            }
        }
    }
    Some(at)
}

fn art(sky: &str, low: &str, ground: &str) -> String {
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 260'><defs><linearGradient id='s' x1='0' x2='0' y1='0' y2='1'><stop offset='0' stop-color='{sky}'/><stop offset='1' stop-color='{low}'/></linearGradient></defs><rect width='400' height='260' fill='url(#s)'/><circle cx='310' cy='70' r='38' fill='#fff' opacity='.75'/><path d='M0 190 C 90 140 180 170 260 185 S 360 160 400 170 L400 260 L0 260Z' fill='{ground}'/><path d='M0 220 C 120 180 240 230 400 205 L400 260 L0 260Z' fill='{ground}' opacity='.7'/></svg>"
    );
    // `encodeURIComponent`.
    let mut out = String::from("data:image/svg+xml;utf8,");
    for b in svg.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

const READ_ME: &str = "Welcome to Dunesday 7!\r\n\r\nThis desktop is a sandbox that lives in your browser. Create folders, write notes, paint pictures, play Minesweeper, and plan your MCU + Dune marathon before Avengers: Doomsday and Dune: Part Three open on 18 December 2026.\r\n\r\n• Videos (in your user folder) is your watch list. Double-click a title for its properties.\r\n• Drag a title to the Recycle Bin to leave it out of the plan.\r\n• Dunesday Planner sets your pace; Calendar shows night by night.\r\n• Messenger can answer questions about the films (spoiler shield on).\r\n\r\nNothing here leaves your browser unless you turn on Sync Center.";

/// The first tree. `user` names the profile folder; `apps` are the shortcuts' ids and names.
pub fn seed(user: &str, apps: &[(&str, &str)], ids: &mut Ids) -> Vfs {
    let mut vfs = Vfs::new();
    let now = ids.now;
    let node = |id: &str, parent: Option<&str>, name: &str, kind: Kind| Node {
        id: id.to_owned(),
        parent: parent.map(str::to_owned),
        name: name.to_owned(),
        kind,
        created: now,
        modified: now,
        ..Node::default()
    };
    let folders: [(&str, Option<&str>, &str); 13] = [
        (ROOT, None, "Computer"),
        (DRIVE, Some(ROOT), "Local Disk (C:)"),
        ("users", Some(DRIVE), "Users"),
        (HOME, Some("users"), user),
        (DESKTOP, Some(HOME), "Desktop"),
        (DOCUMENTS, Some(HOME), "Documents"),
        (PICTURES, Some(HOME), "Pictures"),
        (MUSIC, Some(HOME), "Music"),
        (VIDEOS, Some(HOME), "Videos"),
        (DOWNLOADS, Some(HOME), "Downloads"),
        (PROGRAM_FILES, Some(DRIVE), "Program Files"),
        ("windows", Some(DRIVE), "Windows"),
        (RECYCLE, None, "Recycle Bin"),
    ];
    for (id, parent, name) in folders {
        let mut folder = node(id, parent, name, Kind::Folder);
        folder.system = Some(true);
        folder.made = (id == VIDEOS).then(|| "watchlist".to_owned());
        vfs.insert(folder.id.clone(), folder);
    }
    let mut add =
        |vfs: &mut Vfs, parent: &str, name: &str, kind: Kind, content: Option<String>, target: Option<String>| {
            let id = ids.make();
            let mut new = node(&id, Some(parent), name, kind);
            (new.content, new.target) = (content, target);
            vfs.insert(id.clone(), new);
            id
        };
    for (id, name) in apps {
        add(&mut vfs, DESKTOP, name, Kind::Shortcut, None, Some(["app:", id].concat()));
    }
    add(&mut vfs, DESKTOP, "Read Me.txt", Kind::File, Some(READ_ME.to_owned()), None);
    let notes = "Snacks:\r\n- popcorn\r\n- spice coffee\r\n\r\nFavourite so far:\r\n";
    add(&mut vfs, DOCUMENTS, "Marathon notes.txt", Kind::File, Some(notes.to_owned()), None);
    let samples = add(&mut vfs, PICTURES, "Sample Pictures", Kind::Folder, None, None);
    if let Some(samples) = vfs.get_mut(&samples) {
        samples.system = Some(false);
    }
    for (name, sky, low, ground) in [
        ("Aero Meadow.svg", "#2f8fe6", "#bfe6ff", "#4cbf33"),
        ("Arrakis.svg", "#f6b452", "#ffe6b0", "#c98b37"),
        ("Aurora.svg", "#030a24", "#1f5aa8", "#145a44"),
    ] {
        add(&mut vfs, &samples, name, Kind::File, Some(art(sky, low, ground)), None);
    }
    vfs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Ids {
        Ids { now: 1.0, counter: 0, seed: 1 }
    }

    #[test]
    fn a_tree_is_seeded_and_changed() {
        let mut ids = ids();
        let mut vfs = seed("Ada", &[("planner", "Dunesday Planner")], &mut ids);
        let folder = New { name: "New folder".into(), kind: Kind::Folder, ..New::default() };
        let a = create(&mut vfs, DESKTOP, folder.clone(), &mut ids).unwrap();
        let b = create(&mut vfs, DESKTOP, folder, &mut ids).unwrap();
        assert_eq!(vfs[&b].name, "New folder (2)");
        assert_eq!(move_to(&mut vfs, &a, &a, 2.0).unwrap_err().code, Code::IntoSelf);
        assert_eq!(rename(&mut vfs, DESKTOP, "x", 2.0).unwrap_err().code, Code::System);
        assert_eq!(rename(&mut vfs, &a, "a/b", 2.0).unwrap_err().code, Code::InvalidName);
        recycle(&mut vfs, &a).unwrap();
        assert_eq!(vfs[&a].deleted_from.as_deref(), Some(DESKTOP));
        restore(&mut vfs, &a);
        assert_eq!(vfs[&a].parent.as_deref(), Some(DESKTOP));
        let again = copy(&mut vfs, &a, DESKTOP, &mut ids).unwrap();
        assert_eq!(vfs[&again].name, "New folder - Copy");
        purge(&mut vfs, &again);
        assert!(!vfs.contains_key(&again));
        assert_eq!(resolve(&vfs, HOME, "desktop\\new folder").as_deref(), Some(a.as_str()));
        assert_eq!(path_of(&vfs, DESKTOP), "C:\\Users\\Ada\\Desktop");
        assert_eq!(validate("COM1.txt").unwrap_err().code, Code::InvalidName);
    }

    #[test]
    fn names_go_as_windows_has_them() {
        assert_eq!(by_name("a2", "A10"), Ordering::Less);
        assert_eq!(by_name("abc", "ABD"), Ordering::Less);
        assert_eq!(by_name("New folder", "New folder (2)"), Ordering::Less);
    }
}
