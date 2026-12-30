//! The editor's state and every edit made to it (`lib/toolbox/metadata/session.ts`). The page keeps one `Doc` and a
//! history of them, so undo is putting an earlier one back. The files as they were read live outside it, in a map that
//! edits never touch.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::batch::{DEFAULT_NUMBERING, Item, Numbering, SortBy, compare_files, join_part, number_list, start_part};
use super::fields::{Family, layout};

/// Named fields, all text, so a half-typed value is never rewritten. A field that is absent is not there.
pub type Fields = BTreeMap<String, String>;
pub type Id = u32;
const FRONT_COVER: u8 = 3;

/// A picture; its bytes stay with the widget, under `data`.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub data: u32,
    #[serde(rename = "type")]
    pub kind: u8,
    pub mime: String,
    pub description: String,
    pub size: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Custom {
    pub key: String,
    pub value: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tags {
    pub fields: Fields,
    pub pictures: Vec<Picture>,
    pub custom: Vec<Custom>,
}

/// Facts about a file that are shown and never written.
#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Info {
    pub format: String,
    pub seconds: Option<f64>,
    pub bitrate: Option<f64>,
    #[serde(rename = "sampleRate")]
    pub sample_rate: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub exposure: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Format {
    pub id: String,
    pub fields: Vec<String>,
    /// `types` for front, back and the rest, `one` for a cover alone, or `none`.
    pub pictures: String,
    /// Holds tags by any name.
    pub custom: bool,
    /// Every tag can be removed at once.
    pub strip: bool,
    pub required: Vec<String>,
}

impl Format {
    pub fn has(&self, field: &str) -> bool {
        self.fields.iter().any(|f| f == field)
    }

    pub fn covers(&self) -> bool {
        self.pictures != "none" && !self.pictures.is_empty()
    }
}

/// The archive a file was unpacked from, and its place there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct From {
    pub archive: Id,
    pub entry: usize,
}

/// A file as it was read.
#[derive(Clone, PartialEq, Debug)]
pub struct Loaded {
    pub id: Id,
    pub name: String,
    /// The folder it was dropped or opened from, when that is known.
    pub folder: String,
    pub size: u64,
    pub format: Format,
    pub family: Family,
    pub info: Info,
    pub tags: Tags,
    pub preview: Option<Picture>,
    pub from: Option<From>,
    /// The browser can write over it.
    pub in_place: bool,
    /// What one question of permission covers: the opened folder, or the file.
    pub target: Id,
}

pub type Files = HashMap<Id, Loaded>;

/// What a file should become: all of its tags, not only the changed ones.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Draft {
    pub tags: Tags,
    /// Every tag in the file goes first, known here or not.
    pub strip: bool,
    /// A new name, with folders if it has any.
    pub name: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Group {
    pub id: Id,
    pub family: Family,
    /// In list order.
    pub files: Vec<Id>,
    /// Numbers follow the list order while this is set.
    pub numbering: Option<Numbering>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Doc {
    pub groups: Vec<Group>,
    pub drafts: BTreeMap<Id, Rc<Draft>>,
}

impl Doc {
    pub fn group(&self, id: Id) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn value(&self, id: Id, field: &str) -> &str {
        self.drafts.get(&id).and_then(|d| d.tags.fields.get(field)).map_or("", String::as_str)
    }
}

/// What to write to turn a file into its draft.
#[derive(Clone, PartialEq, Debug)]
pub struct Edit {
    pub fields: Fields,
    pub pictures: Option<Vec<Picture>>,
    pub custom: Option<Vec<Custom>>,
    pub strip: bool,
}

fn same_pictures(a: &[Picture], b: &[Picture]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| a.data == b.data && a.kind == b.kind && a.description == b.description)
}

/// Tags with a name and a value. One still being typed is not written, and does not make a file changed.
fn filled(tags: &[Custom]) -> Vec<Custom> {
    tags.iter().filter(|t| !t.key.trim().is_empty() && !t.value.is_empty()).cloned().collect()
}

/// None when nothing would change.
pub fn edit_of(file: &Loaded, draft: &Draft) -> Option<Edit> {
    let mut fields = Fields::new();
    for f in &file.format.fields {
        let next = draft.tags.fields.get(f).map_or("", String::as_str);
        let was = file.tags.fields.get(f).map_or("", String::as_str);
        if if draft.strip { !next.is_empty() } else { next != was } {
            fields.insert(f.clone(), next.to_owned());
        }
    }
    if draft.strip {
        let pictures = Some(draft.tags.pictures.clone());
        return Some(Edit { fields, pictures, custom: Some(filled(&draft.tags.custom)), strip: true });
    }
    let pictures = !same_pictures(&file.tags.pictures, &draft.tags.pictures);
    let custom = file.tags.custom != filled(&draft.tags.custom);
    (pictures || custom || !fields.is_empty()).then(|| Edit {
        fields,
        pictures: pictures.then(|| draft.tags.pictures.clone()),
        custom: custom.then(|| filled(&draft.tags.custom)),
        strip: false,
    })
}

pub fn is_changed(file: &Loaded, draft: &Draft) -> bool {
    draft.name.is_some() || edit_of(file, draft).is_some()
}

/// The fields that no longer say what the file does, to mark them.
pub fn changed_fields(file: &Loaded, draft: &Draft) -> HashSet<String> {
    let of = |t: &Tags, f: &String| t.fields.get(f).cloned().unwrap_or_default();
    file.format.fields.iter().filter(|f| of(&draft.tags, f) != of(&file.tags, f)).cloned().collect()
}

pub fn draft_from(file: &Loaded) -> Draft {
    Draft { tags: file.tags.clone(), strip: false, name: None }
}

/// `change` gives the new draft, or None to leave one as it is.
fn map_drafts(doc: &Doc, ids: &[Id], mut change: impl FnMut(&Rc<Draft>, Id) -> Option<Rc<Draft>>) -> Doc {
    let mut next = doc.clone();
    for &id in ids {
        if let Some(draft) = next.drafts.get(&id)
            && let Some(new) = change(draft, id)
        {
            next.drafts.insert(id, new);
        }
    }
    next
}

/// Set fields on each file by its id, leaving out what its format cannot hold. An empty value removes a field.
pub fn apply_fields(doc: &Doc, files: &Files, changes: &[(Id, Fields)]) -> Doc {
    let by: HashMap<Id, &Fields> = changes.iter().map(|(id, f)| (*id, f)).collect();
    let ids: Vec<Id> = changes.iter().map(|(id, _)| *id).collect();
    map_drafts(doc, &ids, |draft, id| {
        let format = &files.get(&id)?.format;
        let mut new: Option<Draft> = None;
        for (key, value) in by.get(&id)?.iter() {
            let now = draft.tags.fields.get(key).map_or("", String::as_str);
            if !format.has(key) || now == value {
                continue;
            }
            let fields = &mut new.get_or_insert_with(|| (**draft).clone()).tags.fields;
            if value.is_empty() {
                fields.remove(key);
            } else {
                fields.insert(key.clone(), value.clone());
            }
        }
        new.map(Rc::new)
    })
}

pub fn one_field(field: &str, value: &str) -> Fields {
    Fields::from([(field.to_owned(), value.to_owned())])
}

pub fn set_fields(doc: &Doc, files: &Files, ids: &[Id], fields: &Fields) -> Doc {
    let changes: Vec<(Id, Fields)> = ids.iter().map(|id| (*id, fields.clone())).collect();
    apply_fields(doc, files, &changes)
}

/// Change the text of `fields` in every file that has it.
pub fn map_text(doc: &Doc, files: &Files, ids: &[Id], fields: &[&str], change: impl Fn(&str) -> String) -> Doc {
    let changes: Vec<(Id, Fields)> = ids
        .iter()
        .map(|&id| {
            let changed = fields
                .iter()
                .filter(|f| !doc.value(id, f).is_empty())
                .map(|f| ((*f).to_owned(), change(doc.value(id, f))))
                .collect();
            (id, changed)
        })
        .collect();
    apply_fields(doc, files, &changes)
}

pub fn set_custom(doc: &Doc, id: Id, custom: Vec<Custom>) -> Doc {
    map_drafts(doc, &[id], |d, _| {
        let mut new = (**d).clone();
        new.tags.custom = custom.clone();
        Some(Rc::new(new))
    })
}

pub fn set_pictures(doc: &Doc, id: Id, pictures: Vec<Picture>) -> Doc {
    map_drafts(doc, &[id], |d, _| {
        let mut new = (**d).clone();
        new.tags.pictures = pictures.clone();
        Some(Rc::new(new))
    })
}

pub fn set_name(doc: &Doc, file: &Loaded, name: Option<&str>) -> Doc {
    let name = name.filter(|n| !n.is_empty() && *n != file.name).map(str::to_owned);
    map_drafts(doc, &[file.id], |d, _| (d.name != name).then(|| Rc::new(Draft { name: name.clone(), ..(**d).clone() })))
}

/// The picture that stands for a file: its front cover, or the only picture it has.
pub fn cover_of(pictures: &[Picture]) -> Option<&Picture> {
    pictures.iter().find(|p| p.kind == FRONT_COVER).or_else(|| pictures.first())
}

/// Put `cover` in place of the cover each file has, or take that away. Its other pictures stay.
pub fn set_cover(doc: &Doc, files: &Files, ids: &[Id], cover: Option<&Picture>) -> Doc {
    map_drafts(doc, ids, |d, id| {
        let format = &files.get(&id)?.format;
        if !format.covers() {
            return None;
        }
        let old = cover_of(&d.tags.pictures).map(|p| std::ptr::from_ref::<Picture>(p));
        if cover.is_none() && old.is_none() {
            return None;
        }
        let mut pictures: Vec<Picture> =
            cover.map(|c| Picture { kind: FRONT_COVER, ..c.clone() }).into_iter().collect();
        if format.pictures != "one" {
            pictures.extend(d.tags.pictures.iter().filter(|p| Some(std::ptr::from_ref(*p)) != old).cloned());
        }
        let mut new = (**d).clone();
        new.tags.pictures = pictures;
        Some(Rc::new(new))
    })
}

/// Take every tag out of the files that allow it.
pub fn strip_files(doc: &Doc, files: &Files, ids: &[Id]) -> Doc {
    map_drafts(doc, ids, |d, id| {
        files
            .get(&id)?
            .format
            .strip
            .then(|| Rc::new(Draft { tags: Tags::default(), strip: true, name: d.name.clone() }))
    })
}

/// Back to what the files say.
pub fn reset_files(doc: &Doc, files: &Files, ids: &[Id]) -> Doc {
    map_drafts(doc, ids, |d, id| {
        let file = files.get(&id)?;
        is_changed(file, d).then(|| Rc::new(draft_from(file)))
    })
}

/// After files were written over: a draft that was saved is what its file now says, and nothing is left to strip.
pub fn settle(doc: &Doc, files: &Files, ids: &[Id], saved: &Doc) -> Doc {
    map_drafts(doc, ids, |d, id| {
        if saved.drafts.get(&id).is_some_and(|s| Rc::ptr_eq(s, d)) {
            let file = files.get(&id)?;
            Some(Rc::new(Draft { name: d.name.clone(), ..draft_from(file) }))
        } else {
            d.strip.then(|| Rc::new(Draft { strip: false, ..(**d).clone() }))
        }
    })
}

/// A field's value across `ids`, or None where it differs. Files that cannot hold it do not count.
pub fn shared_value(doc: &Doc, files: &Files, ids: &[Id], field: &str) -> Option<String> {
    let mut value: Option<&str> = None;
    for &id in ids {
        if !files.get(&id).is_some_and(|f| f.format.has(field)) {
            continue;
        }
        let next = doc.value(id, field);
        match value {
            Some(value) if value != next => return None,
            _ => value = Some(next),
        }
    }
    Some(value.unwrap_or_default().to_owned())
}

/// The covers across `ids`, each once, with how many files have none.
pub fn shared_covers(doc: &Doc, ids: &[Id]) -> (Vec<Picture>, usize) {
    let mut covers: Vec<Picture> = Vec::new();
    let mut seen = HashSet::new();
    let mut without = 0;
    for id in ids {
        match doc.drafts.get(id).and_then(|d| cover_of(&d.tags.pictures)) {
            None => without += 1,
            Some(cover) => {
                if seen.insert(cover.data) {
                    covers.push(cover.clone());
                }
            }
        }
    }
    (covers, without)
}

pub fn supported<'a>(files: &'a Files, ids: &[Id]) -> HashSet<&'a str> {
    ids.iter().filter_map(|id| files.get(id)).flat_map(|f| f.format.fields.iter().map(String::as_str)).collect()
}

/// A leading number of up to nine digits.
pub fn to_int<S: AsRef<str>>(s: Option<S>) -> Option<u32> {
    let text = s?;
    let text = text.as_ref().trim_start();
    let digits: String = text.chars().take(9).take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn part_field(g: &Group) -> Option<&'static str> {
    layout(g.family).part
}

pub fn parts_of(doc: &Doc, g: &Group) -> Vec<u32> {
    let part = part_field(g);
    g.files
        .iter()
        .map(|&id| part.and_then(|p| to_int(Some(doc.value(id, p)))).filter(|n| *n > 0).unwrap_or(1))
        .collect()
}

/// How a group should be numbered when that is first turned on: from 1 with totals, unless its own numbers say that only
/// part of the album is here.
pub fn suggest_numbering(doc: &Doc, g: &Group) -> Numbering {
    let l = layout(g.family);
    let at = |id: Id, f: Option<&str>| f.and_then(|f| to_int(Some(doc.value(id, f))));
    let parts: HashSet<u32> = parts_of(doc, g).into_iter().collect();
    let several = parts.len() > 1;
    let now: Vec<u32> = g.files.iter().filter_map(|&id| at(id, l.order)).collect();
    let least = now.iter().copied().min();
    let run = !several
        && now.len() == g.files.len()
        && now.iter().collect::<HashSet<_>>().len() == now.len()
        && now.iter().max().zip(least).is_some_and(|(max, least)| (max - least) as usize == now.len() - 1);
    let more = g.files.iter().any(|&id| at(id, l.total).unwrap_or(0) as usize > g.files.len());
    let start = least.filter(|n| run && *n > 0).unwrap_or(1);
    Numbering { start, totals: !(more && !several), ..DEFAULT_NUMBERING }
}

/// Write the numbers a group's order gives, when they follow it.
fn renumber(doc: Doc, files: &Files, group: Id) -> Doc {
    let Some(g) = doc.group(group) else { return doc };
    let l = layout(g.family);
    let (Some(numbering), Some(_)) = (g.numbering, l.order) else { return doc };
    let none = Fields::new();
    let list: Vec<&Fields> = g.files.iter().map(|id| doc.drafts.get(id).map_or(&none, |d| &d.tags.fields)).collect();
    let numbers = number_list(&list, l, numbering);
    let changes: Vec<(Id, Fields)> = g.files.iter().copied().zip(numbers).collect();
    apply_fields(&doc, files, &changes)
}

fn map_group(doc: &Doc, id: Id, change: impl FnOnce(&mut Group)) -> Doc {
    let mut next = doc.clone();
    if let Some(g) = next.groups.iter_mut().find(|g| g.id == id) {
        change(g);
    }
    next
}

pub fn set_numbering(doc: &Doc, files: &Files, group: Id, numbering: Option<Numbering>) -> Doc {
    let was = doc.group(group);
    let mut next = map_group(doc, group, |g| g.numbering = numbering);
    if let (Some(g), Some(_)) = (was, numbering)
        && g.numbering.is_none()
    {
        // The first numbers a group gets take its discs from their folders, where the tags do not say.
        let discs: Vec<(Id, Fields)> = g
            .files
            .iter()
            .filter_map(|&id| {
                let fields = &doc.drafts.get(&id)?.tags.fields;
                let disc = place_fields(files.get(&id)?, fields).remove("disc").filter(|d| !d.is_empty())?;
                Some((id, one_field("disc", &disc)))
            })
            .collect();
        next = apply_fields(&next, files, &discs);
    }
    renumber(next, files, group)
}

/// A new order for a group, with nothing else changed but the numbers, if they follow it.
pub fn set_order(doc: &Doc, files: &Files, group: Id, order: Vec<Id>) -> Doc {
    renumber(map_group(doc, group, |g| g.files = order), files, group)
}

/// `id` moved to `to`. It joins the disc of the file it passed last.
pub fn move_file(doc: &Doc, files: &Files, group: Id, id: Id, to: usize) -> Doc {
    let Some(g) = doc.group(group) else { return doc.clone() };
    let from = g.files.iter().position(|x| *x == id);
    if from.is_none() || from == Some(to) || to >= g.files.len() {
        return doc.clone();
    }
    let passed = g.files[to];
    let mut order: Vec<Id> = g.files.iter().copied().filter(|x| *x != id).collect();
    order.insert(to, id);
    let moved = match part_field(g) {
        Some(part) if !doc.value(passed, part).is_empty() && doc.value(passed, part) != doc.value(id, part) => {
            set_fields(doc, files, &[id], &one_field(part, doc.value(passed, part)))
        }
        _ => doc.clone(),
    };
    set_order(&moved, files, group, order)
}

fn set_parts(doc: &Doc, files: &Files, g: &Group, parts: &[u32]) -> Doc {
    let Some(part) = part_field(g) else { return doc.clone() };
    let changes: Vec<(Id, Fields)> =
        g.files.iter().zip(parts).map(|(&id, p)| (id, one_field(part, &p.to_string()))).collect();
    renumber(apply_fields(doc, files, &changes), files, g.id)
}

/// The disc from `index` on becomes the next disc, and every later one moves up.
pub fn start_disc(doc: &Doc, files: &Files, g: &Group, index: usize) -> Doc {
    set_parts(doc, files, g, &start_part(&parts_of(doc, g), index))
}

pub fn join_disc(doc: &Doc, files: &Files, g: &Group, index: usize) -> Doc {
    set_parts(doc, files, g, &join_part(&parts_of(doc, g), index))
}

/// Where a folder's last part is a disc's ("CD1", "Disc 2 (Live)"): the disc, and where that part begins.
fn disc_folder(folder: &str) -> Option<(&str, usize)> {
    let start = folder.rfind('/').map_or(0, |at| at);
    let part = folder[start..].strip_prefix('/').unwrap_or(&folder[start..]);
    let lower = part.to_ascii_lowercase();
    let word = ["cd", "disc", "disk", "dvd"].into_iter().find(|w| lower.starts_with(w))?;
    let rest = part[word.len()..].trim_start_matches([' ', '_', '.', '-']);
    let all = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let digits = &rest[..all];
    let after = &rest[all..];
    let kept = digits.trim_start_matches('0');
    let kept = if kept.is_empty() && !digits.is_empty() { &digits[all - 1..] } else { kept };
    let bounded = !after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    ((1..=3).contains(&kept.len()) && bounded).then_some((kept, start))
}

/// The disc that a folder called "CD1" or "Disc 2 (Live)" holds.
pub fn disc_of(folder: &str) -> Option<&str> {
    disc_folder(folder).map(|(disc, _)| disc)
}

/// The folder of the whole album: the one above, when each disc has a folder of its own.
pub fn album_folder(folder: &str) -> &str {
    disc_folder(folder).map_or(folder, |(_, at)| &folder[..at])
}

/// A file's fields as its place in an album goes by them: a disc its tags leave out is read from its folder.
pub fn place_fields(file: &Loaded, fields: &Fields) -> Fields {
    let mut out = fields.clone();
    if layout(file.family).part == Some("disc")
        && fields.get("disc").is_none_or(String::is_empty)
        && let Some(disc) = disc_of(&file.folder)
    {
        out.insert("disc".to_owned(), disc.to_owned());
    }
    out
}

/// What puts files in one group: the album for sound, the show and season for video, and only the kind for the rest.
fn group_key(family: Family, fields: &Fields, folder: &str) -> (Family, String) {
    let clean = |f: &str| fields.get(f).map(|s| s.trim().to_lowercase()).unwrap_or_default();
    let has = |f: &str| fields.get(f).is_some_and(|v| !v.is_empty());
    let key = match family {
        Family::Audio if has("album") => {
            let artist = clean("albumArtist");
            let by = if artist.is_empty() { folder.to_owned() } else { artist };
            format!("album {} {by}", clean("album"))
        }
        Family::Audio => format!("folder {folder}"),
        Family::Video if has("show") => format!("show {} {}", clean("show"), clean("season")),
        _ => String::new(),
    };
    (family, key)
}

/// Sorts a group's files.
pub fn sorted(
    doc: &Doc,
    files: &Files,
    ids: &[Id],
    family: Family,
    by: SortBy,
    collate: &dyn Fn(&str, &str) -> Ordering,
) -> Vec<Id> {
    let item = |id: Id| {
        let file = files.get(&id);
        let fields = doc.drafts.get(&id).map(|d| &d.tags.fields);
        Item {
            name: file.map_or("", |f| f.name.as_str()),
            fields: file.zip(fields).map(|(f, fields)| place_fields(f, fields)).unwrap_or_default(),
        }
    };
    let mut items: Vec<(Id, Item)> = ids.iter().map(|&id| (id, item(id))).collect();
    items.sort_by(|a, b| compare_files(&a.1, &b.1, by, layout(family), collate));
    items.into_iter().map(|(id, _)| id).collect()
}

/// Add files, each to the group it belongs with. Tracks of one album land together, and in their own order. A new group
/// is named for its first file, so the same files added to an earlier document make the same groups.
pub fn add_files(doc: &Doc, files: &Files, added: &[Id], collate: &dyn Fn(&str, &str) -> Ordering) -> Doc {
    let mut next = doc.clone();
    for id in added {
        if let Some(file) = files.get(id) {
            next.drafts.insert(*id, Rc::new(draft_from(file)));
        }
    }
    let key_of = |doc: &Doc, id: Id| {
        let file = files.get(&id)?;
        let fields = &doc.drafts.get(&id)?.tags.fields;
        // A cover file's folder is a `/` path: the name of a whole album above its discs.
        Some(group_key(file.family, fields, album_folder(&file.folder)))
    };
    let mut by_key: HashMap<(Family, String), usize> = HashMap::new();
    for (i, g) in next.groups.iter().enumerate() {
        if let Some(key) = g.files.first().and_then(|&id| key_of(&next, id)) {
            by_key.insert(key, i);
        }
    }
    let mut arriving: Vec<((Family, String), Vec<Id>)> = Vec::new();
    let mut at: HashMap<(Family, String), usize> = HashMap::new();
    for &id in added {
        let Some(key) = key_of(&next, id) else { continue };
        let i = *at.entry(key.clone()).or_insert_with(|| {
            arriving.push((key, Vec::new()));
            arriving.len() - 1
        });
        arriving[i].1.push(id);
    }
    for (key, ids) in arriving {
        let family = key.0;
        // As read, before any edit: the order the files' own tags give.
        let ids = sorted(&next, files, &ids, family, SortBy::Number, collate);
        match by_key.get(&key) {
            Some(&i) => next.groups[i].files.extend(ids),
            None => next.groups.push(Group { id: ids[0], family, files: ids, numbering: None }),
        }
    }
    let renumbered: Vec<Id> = next
        .groups
        .iter()
        .filter(|g| g.numbering.is_some() && g.files.iter().any(|id| added.contains(id)))
        .map(|g| g.id)
        .collect();
    renumbered.into_iter().fold(next, |doc, g| renumber(doc, files, g))
}

pub fn remove_files(doc: &Doc, files: &Files, ids: &HashSet<Id>) -> Doc {
    let mut next = doc.clone();
    next.drafts.retain(|id, _| !ids.contains(id));
    let mut touched = Vec::new();
    for g in &mut next.groups {
        if g.files.iter().any(|f| ids.contains(f)) {
            g.files.retain(|f| !ids.contains(f));
            touched.push(g.id);
        }
    }
    next.groups.retain(|g| !g.files.is_empty());
    touched.into_iter().fold(next, |doc, g| renumber(doc, files, g))
}

/// Move files out of a group into one of their own, right after it.
pub fn split_off(doc: &Doc, files: &Files, group: Id, ids: &HashSet<Id>, new: Id) -> Doc {
    let Some(at) = doc.groups.iter().position(|g| g.id == group) else { return doc.clone() };
    let g = &doc.groups[at];
    if ids.is_empty() || g.files.iter().all(|f| ids.contains(f)) {
        return doc.clone();
    }
    let stay = Group { files: g.files.iter().copied().filter(|f| !ids.contains(f)).collect(), ..g.clone() };
    let go = Group { id: new, files: g.files.iter().copied().filter(|f| ids.contains(f)).collect(), ..g.clone() };
    let mut next = doc.clone();
    next.groups.splice(at..=at, [stay, go]);
    renumber(renumber(next, files, group), files, new)
}

/// Put all of one group's files at the end of another, and give them the fields that make it one album.
pub fn merge_into(doc: &Doc, files: &Files, from: Id, to: Id) -> Doc {
    let (Some(a), Some(b)) = (doc.group(from), doc.group(to)) else { return doc.clone() };
    if from == to || a.family != b.family {
        return doc.clone();
    }
    let same: &[&str] = match b.family {
        Family::Audio => &["album", "albumArtist"],
        Family::Video => &["show", "season"],
        _ => &[],
    };
    let fields: Fields = same
        .iter()
        .filter_map(|f| {
            let value = shared_value(doc, files, &b.files, f).filter(|v| !v.is_empty())?;
            Some(((*f).to_owned(), value))
        })
        .collect();
    let moved = a.files.clone();
    let mut next = doc.clone();
    next.groups.retain(|g| g.id != from);
    if let Some(g) = next.groups.iter_mut().find(|g| g.id == to) {
        g.files.extend(&moved);
    }
    renumber(set_fields(&next, files, &moved, &fields), files, to)
}

/// Edits with the same key, close together, are one step: typing a word is not five.
#[derive(Default)]
pub struct History {
    pub past: Vec<Doc>,
    pub doc: Doc,
    pub future: Vec<Doc>,
    key: Option<String>,
    at: f64,
}

const STEPS: usize = 100;
const PAUSE: f64 = 1200.0;

impl History {
    pub fn record(&mut self, doc: Doc, key: Option<String>, now: f64) {
        if doc == self.doc {
            return;
        }
        let joins = key.is_some() && key == self.key && now - self.at < PAUSE;
        let old = std::mem::replace(&mut self.doc, doc);
        if !joins {
            self.past.push(old);
            if self.past.len() > STEPS {
                self.past.remove(0);
            }
        }
        self.future.clear();
        (self.key, self.at) = (key, now);
    }

    pub fn undo(&mut self) {
        if let Some(doc) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.doc, doc));
            self.key = None;
        }
    }

    pub fn redo(&mut self) {
        if let Some(doc) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.doc, doc));
            self.key = None;
        }
    }

    /// The same change to every step: files that were added join them all, so undoing never takes a file away.
    pub fn place(&mut self, change: impl Fn(&Doc) -> Doc) {
        for doc in self.past.iter_mut().chain(std::iter::once(&mut self.doc)).chain(self.future.iter_mut()) {
            *doc = change(doc);
        }
        self.key = None;
    }
}
