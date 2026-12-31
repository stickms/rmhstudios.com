//! What an author does to blocks. Each takes the project as it is and gives a [`Change`]: the block file and the panel
//! files it changes, to be written in one step, so that one undo takes all of it back.

use super::apply::{Drift, Texts, apply, common, drift, key_to_write};
use super::arrange::{self, Align, Axis, Moves};
use super::suggest::Suggestion;
use super::{Block, FILE, Member, Read, Rule, SHARABLE, preset};
use crate::js::{Named, trim};
use crate::kv;
use crate::props::Reading;
use crate::scene::{Panel, Scene};
use crate::view::BlockScope;

/// The project as it is now.
#[derive(Clone, Copy)]
pub struct Desk<'a> {
    pub read: Read<'a>,
    pub reading: Reading,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// For the history.
    pub label: String,
    /// The new texts, by path.
    pub files: Named<String>,
    /// Changes with one key that follow each other soon are one step.
    pub key: Option<String>,
    /// The block to go on with. `Some(None)` is none, and None leaves it as it is.
    pub focus: Option<Option<String>>,
}

impl Desk<'_> {
    pub fn blocks(&self) -> Vec<Block> {
        super::read((self.read)(FILE).as_deref())
    }
    fn block(&self, id: &str) -> Option<(Vec<Block>, Block)> {
        let blocks = self.blocks();
        let block = blocks.iter().find(|block| block.id == id)?.clone();
        Some((blocks, block))
    }
    /// The values of the block in its panels, all or one.
    fn apply(&self, block: &Block, key: Option<&str>) -> Named<String> {
        apply(block, self.read, self.reading, key.as_ref().map(std::slice::from_ref))
    }
}

fn save(blocks: &[Block], label: String, mut files: Named<String>) -> Change {
    files.set(FILE, super::write(blocks));
    Change { label, files, key: None, focus: None }
}

fn replace(mut blocks: Vec<Block>, with: Block) -> Vec<Block> {
    for block in blocks.iter_mut().filter(|block| block.id == with.id) {
        block.clone_from(&with);
    }
    blocks
}

fn without(mut blocks: Vec<Block>, id: &str) -> Vec<Block> {
    blocks.retain(|block| block.id != id);
    blocks
}

/// The block a panel is in, and the panel as the block has it.
pub fn block_of<'a>(blocks: &'a [Block], panel: &Member) -> Option<(&'a Block, &'a Member)> {
    let key = panel.key();
    blocks.iter().find_map(|block| Some((block, block.members.iter().find(|member| member.key() == key)?)))
}

/// The panels of a scene that are in a block.
pub fn panels_of<'a>(block: &Block, scene: &'a Scene) -> Vec<&'a Panel> {
    let keys: std::collections::BTreeSet<_> = block.members.iter().map(Member::key).collect();
    scene.nodes.iter().filter(|panel| keys.contains(&Member::new(&panel.file, &panel.key_path).key())).collect()
}

/// Those that are in no block but `except`: a panel follows one at most.
fn free(blocks: &[Block], members: &[Member], except: Option<&str>) -> Vec<Member> {
    let others = blocks.iter().filter(|block| Some(block.id.as_str()) != except);
    let taken: std::collections::BTreeSet<_> = others.flat_map(|block| &block.members).map(Member::key).collect();
    members.iter().filter(|member| !taken.contains(&member.key())).cloned().collect()
}

/// A block that was made, unless no panel was left for it, and how many panels are in another one already.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub change: Option<Change>,
    pub skipped: usize,
}

/// Makes a block with the new id `id`.
pub fn create(desk: Desk, id: &str, name: &str, members: &[Member], rule: Option<Rule>, preset: Option<&str>) -> Made {
    let mut blocks = desk.blocks();
    let own = free(&blocks, members, None);
    let skipped = members.len() - own.len();
    if own.is_empty() {
        return Made { change: None, skipped };
    }
    // Whether it shows and what is above it surprise more than they help.
    let keys: Vec<_> = SHARABLE.into_iter().filter(|key| !matches!(*key, "visible" | "zpos")).collect();
    let shared = common(&own, desk.read, desk.reading, &keys).0;
    let preset = preset.map(str::to_owned);
    blocks.push(Block { id: id.to_owned(), name: name.to_owned(), members: own, shared, rule, preset });
    let mut change = save(&blocks, format!("New block \"{name}\""), Named::default());
    change.focus = Some(Some(id.to_owned()));
    Made { change: Some(change), skipped }
}

pub fn create_suggested(desk: Desk, id: &str, suggestion: &Suggestion) -> Made {
    // Without how many there are.
    let name = &suggestion.name;
    let count = name.strip_suffix(')').and_then(|rest| rest.rsplit_once('('));
    let count = count.filter(|(_, count)| !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit()));
    create(desk, id, count.map_or(name.as_str(), |(name, _)| name.trim_end()), &suggestion.members, None, None)
}

/// The files of its rule must have come before ([`Rule::files`]).
pub fn create_preset<S: AsRef<str>>(desk: Desk, id: &str, name: &str, paths: &[S]) -> Made {
    let Some(preset) = preset(name) else { return Made { change: None, skipped: 0 } };
    let rule = preset.rule();
    let members = rule.find(paths, desk.read, desk.reading.env);
    create(desk, id, preset.name, &members, Some(rule), Some(preset.id))
}

/// Puts panels in a block. They take on its values at once.
pub fn add(desk: Desk, id: &str, members: &[Member]) -> Option<Change> {
    let (blocks, block) = desk.block(id)?;
    let next = block.with(&free(&blocks, members, Some(id)));
    if next.members.len() == block.members.len() {
        return None;
    }
    let files = desk.apply(&next, None);
    Some(save(&replace(blocks, next), format!("Add to block \"{}\"", block.name), files))
}

/// Puts in what the block's rule finds now. Its files must have come before.
pub fn refresh<S: AsRef<str>>(desk: Desk, id: &str, paths: &[S]) -> Option<Change> {
    let rule = desk.block(id)?.1.rule?;
    add(desk, id, &rule.find(paths, desk.read, desk.reading.env))
}

/// Takes a panel out. A block without panels goes too.
pub fn remove(desk: Desk, id: &str, member: &Member) -> Option<Change> {
    let (blocks, block) = desk.block(id)?;
    let next = block.without(member);
    if next.members.is_empty() {
        let label = format!("Remove block \"{}\"", block.name);
        return Some(Change { focus: Some(None), ..save(&without(blocks, id), label, Named::default()) });
    }
    Some(save(&replace(blocks, next), format!("Remove from block \"{}\"", block.name), Named::default()))
}

pub fn rename(desk: Desk, id: &str, name: &str) -> Option<Change> {
    let (blocks, mut block) = desk.block(id)?;
    let name = Some(trim(name)).filter(|name| !name.is_empty())?;
    block.name = name.to_owned();
    let key = Some(["block-name:", id].concat());
    Some(Change { key, ..save(&replace(blocks, block), "Rename block".into(), Named::default()) })
}

/// Deletes the block alone: its panels keep the values they have. `focus` is the block that is gone on with now.
pub fn delete(desk: Desk, id: &str, focus: Option<&str>) -> Option<Change> {
    let (blocks, block) = desk.block(id)?;
    let change = save(&without(blocks, id), format!("Delete block \"{}\"", block.name), Named::default());
    Some(Change { focus: (focus == Some(id)).then_some(None), ..change })
}

/// Sets a value of the block, and writes it into every panel that follows it.
pub fn set_value(desk: Desk, id: &str, key: &str, value: &str) -> Option<Change> {
    let (blocks, mut block) = desk.block(id)?;
    block.shared.set(key, value.to_owned());
    let files = desk.apply(&block, Some(key));
    let label = format!("Block \"{}\": {key}", block.name);
    let together = Some(["block:", id, ":", key].concat());
    Some(Change { key: together, ..save(&replace(blocks, block), label, files) })
}

/// Shares a key no more. The panels keep what they have.
pub fn unshare(desk: Desk, id: &str, key: &str) -> Option<Change> {
    let (blocks, mut block) = desk.block(id)?;
    block.shared.remove(key);
    let label = format!("Block \"{}\": stop sharing {key}", block.name);
    Some(save(&replace(blocks, block), label, Named::default()))
}

/// Begins to share a key, with what `from` or else the first panel has. Nothing is written into the panels: those that
/// differ are shown, and the author writes the value when it is right.
pub fn share(desk: Desk, id: &str, key: &str, from: Option<&Member>) -> Option<Change> {
    let (blocks, mut block) = desk.block(id)?;
    let props = from
        .or(block.members.first())
        .and_then(|from| Texts::new(desk.read).props(&from.file, &from.path, desk.reading));
    let value = props.as_ref().and_then(|props| props.get(key)).unwrap_or_default().to_owned();
    block.shared.set(key, value);
    let label = format!("Block \"{}\": share {key}", block.name);
    Some(save(&replace(blocks, block), label, Named::default()))
}

/// Writes one value of the block into its panels, or all of them again.
pub fn reapply(desk: Desk, id: &str, key: Option<&str>) -> Option<Change> {
    let (blocks, block) = desk.block(id)?;
    let label = match key {
        Some(key) => format!("Block \"{}\": apply {key}", block.name),
        None => format!("Apply block \"{}\"", block.name),
    };
    Some(save(&blocks, label, desk.apply(&block, key)))
}

/// An edit of a panel that is in a block: of the block, and so of all that follow it, or of this panel, which from
/// then on has its own value.
pub fn edit(desk: Desk, id: &str, member: &Member, key: &str, value: &str, scope: BlockScope) -> Option<Change> {
    if scope == BlockScope::Block {
        return set_value(desk, id, key, value);
    }
    let (blocks, block) = desk.block(id)?;
    let text = (desk.read)(&member.file)?;
    let props = Texts::new(desk.read).props(&member.file, &member.path, desk.reading)?;
    let own = key_to_write(&props, key, desk.reading.minmode);
    let path: Vec<_> = member.path.iter().chain([&own]).collect();
    let mut files = Named::default();
    files.set(&*member.file, kv::set(&text, &path, value, Some(desk.reading.env)));
    let label = format!("Override {key} on {}", member.path.last()?);
    let together = Some(["block-override:", id, ":", &member.id(), ":", key].concat());
    Some(Change { key: together, ..save(&replace(blocks, block.pin(member, key)), label, files) })
}

/// A panel follows the block again in `key`, and has its value.
pub fn follow(desk: Desk, id: &str, member: &Member, key: &str) -> Option<Change> {
    let (blocks, block) = desk.block(id)?;
    let next = block.unpin(member, key);
    let files = desk.apply(&next.only(member), Some(key));
    Some(save(&replace(blocks, next), format!("Reset {key} to block"), files))
}

/// What to do with a panel that has not what its block says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settle {
    /// The panel is right, and all others are made like it.
    Block,
    /// It has its own value from now on.
    Override,
    /// The block is right.
    Revert,
}

pub fn settle(desk: Desk, id: &str, drift: &Drift, how: Settle) -> Option<Change> {
    let (blocks, block) = desk.block(id)?;
    let key = &*drift.key;
    match (how, &drift.actual) {
        (Settle::Override, _) => {
            let label = format!("Keep {key} as an override");
            Some(save(&replace(blocks, block.pin(&drift.member, key)), label, Named::default()))
        }
        (Settle::Block, Some(actual)) => set_value(desk, id, key, actual),
        _ => {
            let files = desk.apply(&block.only(&drift.member), Some(key));
            Some(save(&blocks, format!("Restore {key} from block"), files))
        }
    }
}

pub fn drift_of(desk: Desk, id: &str) -> Vec<Drift> {
    desk.block(id).map(|(_, block)| drift(&block, desk.read, desk.reading)).unwrap_or_default()
}

/// Moves panels as far as `wanted` says. While something is dragged, `desk` reads the texts from before the drag, and
/// `key` makes one step of it. None when no file changes.
pub fn shift(
    desk: Desk,
    panels: &[&Panel],
    scene: &Scene,
    wanted: &Moves,
    label: &str,
    key: Option<&str>,
) -> Option<Change> {
    let moves = arrange::plan(panels, &scene.nodes, wanted, desk.read, desk.reading);
    let files = arrange::write(panels, &moves, scene.screen.scale(), desk.read, desk.reading);
    let key = key.map(str::to_owned);
    (!files.is_empty()).then(|| Change { label: label.to_owned(), files, key, focus: None })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arrange {
    Align(Align),
    Distribute(Axis),
    /// With so much between them, in units of the files.
    Stack(Axis, f64),
}

pub fn arrange(desk: Desk, panels: &[&Panel], scene: &Scene, how: Arrange) -> Option<Change> {
    let (moves, label) = match how {
        Arrange::Align(mode) => (arrange::align(panels, mode), "Align panels"),
        Arrange::Distribute(axis) => (arrange::distribute(panels, axis), "Distribute panels"),
        Arrange::Stack(axis, gap) => (arrange::stack(panels, axis, gap * scene.screen.scale()), "Stack panels"),
    };
    shift(desk, panels, scene, &moves, label, None)
}
