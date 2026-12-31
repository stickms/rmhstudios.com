//! Blocks: panels that are edited together (`BlocksPanel.tsx`), and what the inspector says of the one a panel is in
//! (`BlockBar.tsx`). A panel that differs from its block is shown as such, and nothing is written over it unasked.

use std::cell::RefCell;
use std::rc::Rc;

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::blocks::actions::{self, Arrange, Change, Made, Settle, drift_of, panels_of};
use tf2_hud::blocks::apply::{Drift, lost};
use tf2_hud::blocks::arrange::{Align, Axis};
use tf2_hud::blocks::suggest::{Suggestion, suggest};
use tf2_hud::blocks::{Block, Member, PRESETS, Preset, Rule, SHARABLE, preset};
use tf2_hud::js::trim;
use tf2_hud::project::Overlay;
use tf2_hud::scene::{Panel, Scene};
use tf2_hud::view::{BlockScope, Tab};
use tf2_ui::{
    Btn, Choice, FIELD, Hue, Icon, IconBtn, Number, Select, Size, Tone, empty_note, icon, icons, panel_head, pill, t,
};

use crate::core::Core;
use crate::inspector::{self, add, control};
use crate::picker::{self, For, Picker};
use crate::{Msg as All, io};

/// Differences that are listed one by one. The rest are counted.
const MOST_DRIFTS: usize = 6;
const MOST_GAP: f64 = 200.0;

const ARRANGE: [(Icon, &str, &str); 10] = [
    (icons::ALIGN_HORIZONTAL_JUSTIFY_START, "align-left", "Align left"),
    (icons::ALIGN_HORIZONTAL_JUSTIFY_CENTER, "align-center-h", "Centre horizontally"),
    (icons::ALIGN_HORIZONTAL_JUSTIFY_END, "align-right", "Align right"),
    (icons::ALIGN_VERTICAL_JUSTIFY_START, "align-top", "Align top"),
    (icons::ALIGN_VERTICAL_JUSTIFY_CENTER, "align-center-v", "Centre vertically"),
    (icons::ALIGN_VERTICAL_JUSTIFY_END, "align-bottom", "Align bottom"),
    (icons::ALIGN_HORIZONTAL_SPACE_BETWEEN, "distribute-h", "Space evenly across"),
    (icons::ALIGN_VERTICAL_SPACE_BETWEEN, "distribute-v", "Space evenly down"),
    (icons::COLUMNS_3, "stack-h", "Line up in a row with the gap"),
    (icons::ROWS_3, "stack-v", "Line up in a column with the gap"),
];

fn arrangement(at: usize, gap: f64) -> Option<Arrange> {
    Some(match at {
        0 => Arrange::Align(Align::Left),
        1 => Arrange::Align(Align::CenterX),
        2 => Arrange::Align(Align::Right),
        3 => Arrange::Align(Align::Top),
        4 => Arrange::Align(Align::CenterY),
        5 => Arrange::Align(Align::Bottom),
        6 => Arrange::Distribute(Axis::X),
        7 => Arrange::Distribute(Axis::Y),
        8 => Arrange::Stack(Axis::X, gap),
        9 => Arrange::Stack(Axis::Y, gap),
        _ => return None,
    })
}

/// What waits for files of the game.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum Job {
    /// Makes the block of a [`Preset`].
    Preset(String),
    /// Looks for more panels by the rule of a block.
    Find(String),
}

pub struct Blocks {
    name: String,
    gap: f64,
    adding: String,
    job: Option<Job>,
}

impl Default for Blocks {
    fn default() -> Self {
        Self { name: String::new(), gap: 4.0, adding: String::new(), job: None }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum How {
    Adopt,
    Keep,
    Restore,
}

/// A block is named by its id, a panel in it by [`Member::id`].
#[derive(Serialize, Deserialize)]
pub enum Msg {
    Name(String),
    /// Of the panels that are picked.
    Make,
    AddPicked(String),
    Arrange(usize),
    Gap(String),
    Suggested(String),
    Start(Job),
    /// Its files are here, or cannot be had.
    Finish(Job),
    /// Opens a block, or closes it.
    Focus(String),
    /// From the inspector: the block, in this panel.
    Show(String),
    Rename(String, String),
    Reapply(String),
    Delete(String),
    Adding(String),
    Share(String),
    Unshare(String, String),
    Apply(String, String),
    Settle(String, String, String, How),
    Pick(String),
    Follow(String, String, String),
    Leave(String, String),
}

fn on(msg: Msg) -> String {
    act(&All::Blocks(msg))
}

fn member_of(panel: &Panel) -> Member {
    Member::new(&panel.file, &panel.key_path)
}

struct Offered {
    scene: Rc<Scene>,
    overlay: Overlay,
    page: String,
    all: Rc<Vec<Suggestion>>,
}

thread_local! {
    static OFFERED: RefCell<Option<Offered>> = const { RefCell::new(None) };
}

/// Panels that look alike. Every pair of a page is looked at, so it is done once for a scene, and while something in it
/// moves not for each step.
fn suggestions(core: &Core) -> Rc<Vec<Suggestion>> {
    let Some(scene) = core.scene() else { return Rc::default() };
    OFFERED.with_borrow_mut(|had| {
        let same = had.as_ref().filter(|had| {
            Rc::ptr_eq(&had.scene, scene)
                || core.moving() && had.overlay.is(&core.project.overlay) && had.page == core.tour.page
        });
        if let Some(had) = same {
            return Rc::clone(&had.all);
        }
        let all = Rc::new(core.desk(|desk| suggest(scene, desk.read, desk.reading, &desk.blocks())));
        let (overlay, page) = (core.project.overlay.clone(), core.tour.page.clone());
        *had = Some(Offered { scene: Rc::clone(scene), overlay, page, all: Rc::clone(&all) });
        all
    })
}

/// The panels that are brought into order: those that are picked, or else those of the open block.
fn targets<'a>(core: &'a Core, blocks: &[Block]) -> Vec<&'a Panel> {
    let picked = core.all_picked();
    if picked.len() >= 2 {
        return picked;
    }
    let open = blocks.iter().find(|block| core.block.as_ref() == Some(&block.id));
    open.zip(core.scene()).map(|(block, scene)| panels_of(block, scene)).unwrap_or_default()
}

fn rule_of(job: &Job, core: &Core) -> Option<Rule> {
    match job {
        Job::Preset(id) => preset(id).map(Preset::rule),
        Job::Find(id) => core.blocks().into_iter().find(|block| block.id == *id)?.rule,
    }
}

fn report(core: &mut Core, cx: &mut Cx<All>, made: Made, label: &str) {
    let t = t();
    let skipped = made.skipped;
    if !core.apply(cx, made.change) {
        core.say(
            cx,
            Tone::Info,
            t.s("block-none", "Nothing to group: those panels are already in other blocks, or not found."),
        );
    } else if skipped > 0 {
        let said = t.count(
            "block-skipped",
            "{{label}}: {{count}} panel was already in another block and was left out.",
            "{{label}}: {{count}} panels were already in another block and were left out.",
            skipped as i64,
        );
        core.say(cx, Tone::Info, said.replace("{{label}}", label));
    }
}

impl Blocks {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        let t = t();
        let member = |core: &Core, block: &str, id: &str| {
            let block = core.blocks().into_iter().find(|one| one.id == block)?;
            block.members.into_iter().find(|member| member.id() == id)
        };
        // Those that are one change of the files.
        let change: Option<Change> = match msg {
            Msg::Rename(id, name) => core.desk(|desk| actions::rename(desk, &id, &name)),
            Msg::Reapply(id) => core.desk(|desk| actions::reapply(desk, &id, None)),
            Msg::Delete(id) => core.desk(|desk| actions::delete(desk, &id, core.block.as_deref())),
            Msg::Share(id) => {
                let key = std::mem::take(&mut self.adding);
                let key = Some(key).filter(|key| !key.is_empty());
                key.and_then(|key| core.desk(|desk| actions::share(desk, &id, &key, None)))
            }
            Msg::Unshare(id, key) => core.desk(|desk| actions::unshare(desk, &id, &key)),
            Msg::Apply(id, key) => core.desk(|desk| actions::reapply(desk, &id, Some(&key))),
            Msg::Settle(id, member, key, how) => core.desk(|desk| {
                let drifts = drift_of(desk, &id);
                let drift = drifts.iter().find(|drift| drift.key == key && drift.member.id() == member)?;
                let how = match how {
                    How::Adopt => Settle::Block,
                    How::Keep => Settle::Override,
                    How::Restore => Settle::Revert,
                };
                actions::settle(desk, &id, drift, how)
            }),
            Msg::Follow(id, one, key) => {
                member(core, &id, &one).and_then(|one| core.desk(|desk| actions::follow(desk, &id, &one, &key)))
            }
            Msg::Leave(id, one) => {
                member(core, &id, &one).and_then(|one| core.desk(|desk| actions::remove(desk, &id, &one)))
            }

            Msg::Name(name) => return self.name = name,
            Msg::Gap(gap) => return self.gap = tf2_ui::typed(&gap, 0.0, MOST_GAP).unwrap_or(self.gap),
            Msg::Adding(key) => {
                (self.adding, core.menu) = (key, None);
                return;
            }
            Msg::Make => {
                let name = std::mem::take(&mut self.name);
                let name =
                    Some(trim(&name)).filter(|name| !name.is_empty()).unwrap_or(t.s("block-default-name", "New block"));
                let members: Vec<_> = core.all_picked().into_iter().map(member_of).collect();
                let id = io::new_id(cx);
                let made = core.desk(|desk| actions::create(desk, &id, name, &members, None, None));
                return report(core, cx, made, name);
            }
            Msg::AddPicked(id) => return self.add_picked(&id, core, cx),
            Msg::Arrange(how) => {
                let blocks = core.blocks();
                let panels = targets(core, &blocks);
                let how = arrangement(how, self.gap).filter(|_| panels.len() >= 2);
                how.zip(core.scene())
                    .and_then(|(how, scene)| core.desk(|desk| actions::arrange(desk, &panels, scene, how)))
            }
            Msg::Suggested(id) => {
                let all = suggestions(core);
                let Some(one) = all.iter().find(|one| one.id == id) else { return };
                let id = io::new_id(cx);
                let made = core.desk(|desk| actions::create_suggested(desk, &id, one));
                return report(core, cx, made, &one.name);
            }
            Msg::Start(job) => {
                let paths = core.paths();
                let files = rule_of(&job, core)
                    .map(|rule| rule.files(&paths).into_iter().map(str::to_owned).collect::<Vec<_>>());
                if let Some(files) = files {
                    core.once(cx, files.iter().map(String::as_str), All::Blocks(Msg::Finish(job.clone())));
                    self.job = Some(job);
                }
                return;
            }
            Msg::Finish(job) => return self.finish(job, core, cx),
            Msg::Focus(id) => {
                self.adding = String::new();
                return core.block = Some(id).filter(|id| core.block.as_ref() != Some(id));
            }
            Msg::Show(id) => {
                core.block = Some(id);
                return core.prefer(cx, |prefs| (prefs.right_tab, prefs.right_open) = (Tab::Blocks, true));
            }
            Msg::Pick(panel) => return core.pick(Some(&panel)),
        };
        core.apply(cx, change);
    }

    fn add_picked(&self, id: &str, core: &mut Core, cx: &mut Cx<All>) {
        let members: Vec<_> = core.all_picked().into_iter().map(member_of).collect();
        let change = core.desk(|desk| actions::add(desk, id, &members));
        let (count, name) = Self::add(id, change, core, cx);
        if count > 0 {
            let said = t().count(
                "block-added",
                "Added {{count}} panel to \"{{name}}\". It took on the block’s look; undo reverts that.",
                "Added {{count}} panels to \"{{name}}\". They took on the block’s look; undo reverts that.",
                count as i64,
            );
            core.say(cx, Tone::Info, said.replace("{{name}}", &name));
        }
    }

    /// Gives how many panels came to the block, and its name.
    fn add(id: &str, change: Option<Change>, core: &mut Core, cx: &mut Cx<All>) -> (usize, String) {
        let now = |core: &Core| {
            let block = core.blocks().into_iter().find(|block| block.id == id);
            block.map(|block| (block.members.len(), block.name)).unwrap_or_default()
        };
        let before = now(core).0;
        core.apply(cx, change);
        let (after, name) = now(core);
        (after.saturating_sub(before), name)
    }

    fn finish(&mut self, job: Job, core: &mut Core, cx: &mut Cx<All>) {
        self.job = None;
        let paths = core.paths();
        match job {
            Job::Preset(name) => {
                let id = io::new_id(cx);
                let made = core.desk(|desk| actions::create_preset(desk, &id, &name, &paths));
                report(core, cx, made, preset(&name).map_or("", |preset| preset.name));
            }
            Job::Find(id) => {
                let change = core.desk(|desk| actions::refresh(desk, &id, &paths));
                let (count, _) = Self::add(&id, change, core, cx);
                let t = t();
                let said = match count {
                    0 => t.s("found-none", "No new panels found.").into(),
                    _ => t.count("found-more", "Added {{count}} panel.", "Added {{count}} panels.", count as i64),
                };
                core.say(cx, Tone::Info, said);
            }
        }
    }

    pub fn view(&self, core: &Core, picker: &Picker) -> Html {
        let t = t();
        let blocks = core.blocks();
        let picked = core.all_picked().len();
        let open = blocks.iter().find(|block| core.block.as_ref() == Some(&block.id));
        let targets = targets(core, &blocks).len();
        let alike = suggestions(core);
        let presets: Vec<_> =
            PRESETS.iter().filter(|one| !blocks.iter().any(|block| block.preset.as_deref() == Some(one.id))).collect();
        let block_name = t.s("block-name", "Block name");
        let small =
            |text: &str, press: String, off: bool| Btn { size: Size::Xs, text, off, press, ..Btn::default() }.html();
        html! {
            div class="flex h-full min-h-0 flex-col" {
                (panel_head(t.s("blocks", "Blocks"), html! {}))
                div class="min-h-0 flex-1 space-y-4 overflow-y-auto px-3 pb-6 pt-3" {
                    section data-key="picked" aria-label=(t.s("block-selection", "Selection")) class="space-y-2" {
                        p class="text-xs text-app-text-muted" {
                            @if picked > 0 {
                                (t.count("block-selected", "{{count}} selected. Shift-click or Shift-drag in the preview to add more.", "{{count}} selected. Shift-click or Shift-drag in the preview to add more.", picked as i64))
                            } @else {
                                (t.s("block-select-hint", "Shift-click panels in the preview, or Shift-drag a box round them, then make a block."))
                            }
                        }
                        div class="flex items-center gap-1.5" {
                            input value=(self.name) aria-label=(block_name) placeholder=(t.s("block-name-ph", "Block name")) data-input=(on(Msg::Name("$value".into()))) class={ (FIELD) "h-8 w-full" };
                            (Btn { icon: Some(icons::BOXES), text: t.s("make-block", "Make block"), off: picked == 0, press: on(Msg::Make), ..Btn::default() }.html())
                        }
                        @if let Some(open) = open.filter(|_| picked > 0) {
                            (Btn { size: Size::Xs, icon: Some(icons::PLUS), text: &t.with("add-to-block", "Add selection to \"{{name}}\"", &[("name", &open.name)]), press: on(Msg::AddPicked(open.id.clone())), class: "max-w-full", ..Btn::default() }.html())
                        }
                    }

                    section data-key="arrange" aria-label=(t.s("block-arrange", "Arrange")) class="space-y-1.5" {
                        h3 class="tf2hud-panel-head" { (t.s("block-arrange", "Arrange")) }
                        p class="text-[11px] text-app-text-dim" {
                            @if targets >= 2 { (t.count("arrange-target", "Acts on {{count}} panel on this page.", "Acts on {{count}} panels on this page.", targets as i64)) }
                            @else { (t.s("arrange-none", "Select two or more panels, or open a block that has panels on this page.")) }
                        }
                        div class="flex flex-wrap items-center gap-0.5" {
                            @for (at, (shape, key, english)) in ARRANGE.iter().enumerate() {
                                (IconBtn { icon: Some(*shape), label: t.s(key, english), small: true, off: targets < 2, press: on(Msg::Arrange(at)), ..IconBtn::default() }.html())
                            }
                            span class="ms-2 text-[11px] text-app-text-dim" { (t.s("arrange-gap", "Gap")) }
                            (Number { label: t.s("arrange-gap-label", "Gap between panels"), value: self.gap, least: 0.0, most: MOST_GAP, step: 1.0, input: &on(Msg::Gap("$value".into())), class: "ms-1 w-14" }.html())
                        }
                    }

                    @if !alike.is_empty() || !presets.is_empty() {
                        section data-key="offered" aria-label=(t.s("block-suggestions", "Suggestions")) class="space-y-1.5" {
                            h3 class="tf2hud-panel-head" { (t.s("block-suggestions", "Suggestions")) }
                            @for one in alike.iter() {
                                div data-key=(one.id) class="flex items-center justify-between gap-2" {
                                    span class="min-w-0 truncate text-xs" {
                                        (one.name)
                                        span class="text-app-text-dim" { " · " (t.s("looks-alike", "look alike, near each other")) }
                                    }
                                    (small(t.s("create", "Create"), on(Msg::Suggested(one.id.clone())), false))
                                }
                            }
                            @for one in presets {
                                @let job = Job::Preset(one.id.to_owned());
                                @let busy = self.job.as_ref() == Some(&job);
                                div data-key=(one.id) class="flex items-center justify-between gap-2" {
                                    span class="min-w-0 text-xs" title=(one.about) {
                                        span class="truncate" { (one.name) }
                                        span class="block truncate text-[11px] text-app-text-dim" { (one.about) }
                                    }
                                    (small(if busy { t.s("finding", "Finding…") } else { t.s("create", "Create") }, on(Msg::Start(job)), self.job.is_some()))
                                }
                            }
                        }
                    }

                    section data-key="yours" aria-label=(t.s("your-blocks", "Your blocks")) class="space-y-1.5" {
                        h3 class="tf2hud-panel-head" { (t.s("your-blocks", "Your blocks")) }
                        @if blocks.is_empty() { (empty_note(t.s("no-blocks", "No blocks yet. Group panels that should look the same, like all the charge bars."))) }
                        @for block in &blocks {
                            div data-key=(block.id) class="rounded-app-sm border border-app-border" {
                                (self.card(core, picker, block, open.is_some_and(|open| open.id == block.id)))
                            }
                        }
                    }
                }
                @if open.is_some() { (picker::name_list(core)) }
            }
        }
    }

    fn card(&self, core: &Core, picker: &Picker, block: &Block, open: bool) -> Html {
        let t = t();
        let id = &block.id;
        let drifts = if open { core.desk(|desk| drift_of(desk, id)) } else { Vec::new() };
        let shape = if open {
            icon(icons::CHEVRON_DOWN, "size-4 shrink-0")
        } else {
            icon(icons::CHEVRON_RIGHT, "size-4 shrink-0 rtl-flip")
        };
        html! {
            div class="flex items-center gap-1 p-1.5" {
                button type="button" aria-expanded=(if open { "true" } else { "false" }) data-do=(on(Msg::Focus(id.clone())))
                    class="flex min-w-0 flex-1 items-center gap-1.5 text-start pointer-coarse:min-h-11" {
                    (shape)
                    span class="truncate text-xs font-semibold" { (block.name) }
                    (pill(Hue::Neutral, &t.count("block-count", "{{count}} panel", "{{count}} panels", block.members.len() as i64)))
                    @if !drifts.is_empty() { (pill(Hue::Warning, &t.count("block-drift-short", "{{count}} differs", "{{count}} differ", drifts.len() as i64))) }
                }
                (IconBtn { icon: Some(icons::REFRESH_CW), label: t.s("block-apply", "Write the block into every panel again"), small: true, press: on(Msg::Reapply(id.clone())), ..IconBtn::default() }.html())
                (IconBtn { icon: Some(icons::TRASH_2), label: t.s("block-delete", "Delete block (panels keep their values)"), small: true, press: on(Msg::Delete(id.clone())), ..IconBtn::default() }.html())
            }
            @if open {
                div data-key="open" class="space-y-3 border-t border-app-border p-2" {
                    input value=(block.name) aria-label=(t.s("block-name", "Block name")) data-input=(on(Msg::Rename(id.clone(), "$value".into()))) class={ (FIELD) "h-8 w-full" };
                    (self.shared(core, picker, block, &drifts))
                    @if !drifts.is_empty() { (differs(block, &drifts)) }
                    (self.members(core, block))
                }
            }
        }
    }

    /// The values that all panels of the block have.
    fn shared(&self, core: &Core, picker: &Picker, block: &Block, drifts: &[Drift]) -> Html {
        let t = t();
        let id = &block.id;
        let values = SHARABLE.iter().filter_map(|key| Some((*key, block.shared.get(key)?)));
        let others = || SHARABLE.iter().copied().filter(|key| !block.shared.has(key)).collect();
        html! {
            div data-key="shared" class="space-y-1.5" {
                h4 class="text-[11px] font-semibold uppercase tracking-wider text-app-text-dim" { (t.s("shared-values", "Shared values")) }
                @if block.shared.is_empty() {
                    p class="text-[11px] text-app-text-dim" { (t.s("shared-none", "Nothing is shared yet. Add a property to set it on every panel at once.")) }
                }
                @for (key, value) in values {
                    @let differ = drifts.iter().filter(|drift| drift.key == key).count();
                    @let what = For::Shared(id.clone(), key.to_owned());
                    div data-key=(key) class="grid grid-cols-[6.5rem_minmax(0,1fr)_auto] items-center gap-2" {
                        span class="truncate text-xs text-app-text-muted" title=(key) { (key) }
                        (control(core, picker, &what, &["share-", key].concat(), key, value, None))
                        (IconBtn { icon: Some(icons::X), label: &t.with("stop-sharing", "Stop sharing {{key}}", &[("key", &key)]), small: true, press: on(Msg::Unshare(id.clone(), key.to_owned())), ..IconBtn::default() }.html())
                        @if differ > 0 {
                            div class="col-span-3 flex items-center justify-between gap-2 ps-[7rem] text-[11px] text-app-warning" {
                                span { (t.count("key-differs", "{{count}} panel has a different value", "{{count}} panels have a different value", differ as i64)) }
                                (Btn { size: Size::Xs, text: t.s("apply-to-all", "Apply to all"), press: on(Msg::Apply(id.clone(), key.to_owned())), ..Btn::default() }.html())
                            }
                        }
                    }
                }
                div class="flex items-center gap-1.5 pt-1" {
                    (add(core, "share-key", t.s("share-property-label", "Share a property"), t.s("share-property", "Share a property…"), &self.adding, |key| on(Msg::Adding(key.to_owned())), others))
                    (Btn { icon: Some(icons::PLUS), text: t.s("add", "Add"), off: self.adding.is_empty(), press: on(Msg::Share(id.clone())), ..Btn::default() }.html())
                }
            }
        }
    }

    fn members(&self, core: &Core, block: &Block) -> Html {
        let t = t();
        let id = &block.id;
        let here = core.scene().map(|scene| panels_of(block, scene)).unwrap_or_default();
        let gone =
            core.desk(|desk| lost(block, desk.read, desk.reading).into_iter().map(Member::id).collect::<Vec<_>>());
        let job = Job::Find(id.clone());
        html! {
            div data-key="members" class="space-y-1" {
                h4 class="text-[11px] font-semibold uppercase tracking-wider text-app-text-dim" {
                    (t.s("block-members", "Panels"))
                    span class="ms-1 font-normal normal-case" { (t.count("on-this-page", "({{count}} on this page)", "({{count}} on this page)", here.len() as i64)) }
                }
                @for member in &block.members {
                    @let panel = here.iter().find(|panel| member.is(&member_of(panel)));
                    @let name = member.id();
                    div data-key=(name) class="flex flex-wrap items-center gap-1" {
                        button type="button" title={ (member.file) " › " (member.path.join(" › ")) } disabled[panel.is_none()] data-do=[panel.map(|panel| on(Msg::Pick(panel.id.clone())))]
                            class={ "min-w-0 flex-1 truncate text-start text-xs pointer-coarse:min-h-11 " (if panel.is_some() { "hover:underline" } else { "text-app-text-dim" }) } {
                            (short_name(member))
                            span class="text-app-text-dim" { " · " (member.file.replacen("resource/ui/", "", 1)) }
                        }
                        @if gone.contains(&name) { (pill(Hue::Danger, t.s("member-missing", "missing"))) }
                        @for key in &member.pinned {
                            button type="button" title=(t.s("override-reset", "Overrides the block. Click to follow the block again."))
                                aria-label=(t.with("override-reset-label", "Follow the block again: {{key}}", &[("key", key)])) data-do=(on(Msg::Follow(id.clone(), name.clone(), key.clone())))
                                class="inline-flex items-center justify-center pointer-coarse:min-h-11 pointer-coarse:min-w-11" { (pill(Hue::Info, key)) }
                        }
                        (IconBtn { icon: Some(icons::X), label: t.s("remove-from-block", "Remove this panel from the block"), small: true, press: on(Msg::Leave(id.clone(), name.clone())), ..IconBtn::default() }.html())
                    }
                }
                @if block.rule.is_some() {
                    (Btn { size: Size::Xs, icon: Some(icons::SEARCH), text: t.s("find-more", "Find more panels"), off: self.job.is_some(), press: on(Msg::Start(job)), ..Btn::default() }.html())
                }
            }
        }
    }
}

fn short_name(member: &Member) -> &str {
    member.path.last().map_or("", String::as_str)
}

/// The panels that have not what the block says, and what can be done about each.
fn differs(block: &Block, drifts: &[Drift]) -> Html {
    let t = t();
    let button = |text: &str, drift: &Drift, how| {
        let press = on(Msg::Settle(block.id.clone(), drift.member.id(), drift.key.clone(), how));
        Btn { size: Size::Xs, text, press, ..Btn::default() }.html()
    };
    html! {
        div data-key="differs" class="space-y-1.5" {
            h4 class="text-[11px] font-semibold uppercase tracking-wider text-app-warning" { (t.s("block-differs", "Differs from the block")) }
            @for drift in drifts.iter().take(MOST_DRIFTS) {
                div data-key={ (drift.member.id()) ":" (drift.key) } class="space-y-1 text-xs" {
                    p class="truncate" {
                        strong { (short_name(&drift.member)) } " · " (drift.key) ": "
                        span class="text-app-text-muted" { (drift.actual.as_deref().unwrap_or(t.s("unset", "(not set)"))) " → " (drift.expected) }
                    }
                    div class="flex flex-wrap gap-1" {
                        @if drift.actual.is_some() { (button(t.s("drift-adopt", "Use for all"), drift, How::Adopt)) }
                        (button(t.s("drift-keep", "Keep as override"), drift, How::Keep))
                        (button(t.s("drift-restore", "Restore block value"), drift, How::Restore))
                    }
                }
            }
            @if drifts.len() > MOST_DRIFTS {
                p class="text-[11px] text-app-text-dim" { (t.count("drift-more", "…and {{count}} more", "…and {{count}} more", (drifts.len() - MOST_DRIFTS) as i64)) }
            }
        }
    }
}

/// In the inspector: the block a panel is in and what an edit of it changes, or an offer to make one of it and the
/// panels near it that look the same.
pub fn bar(core: &Core, panel: &Panel, block: Option<(&Block, &Member)>) -> Html {
    let t = t();
    let Some((block, member)) = block else {
        let all = suggestions(core);
        let Some(alike) = all.iter().find(|one| one.panels.contains(&panel.id)) else { return html! {} };
        return html! {
            div data-key="alike" class="mt-2 flex items-center justify-between gap-2 rounded-app-sm border border-app-border bg-app-surface-hover p-2" {
                p class="text-xs text-app-text-muted" {
                    (t.count("similar-nearby", "{{count}} look-alike panel here. Edit them together?", "{{count}} look-alike panels here. Edit them together?", alike.members.len() as i64))
                }
                (Btn { size: Size::Xs, icon: Some(icons::BOXES), text: t.s("make-block", "Make block"), press: on(Msg::Suggested(alike.id.clone())), ..Btn::default() }.html())
            }
        };
    };
    let differ = core.desk(|desk| drift_of(desk, &block.id)).iter().filter(|drift| drift.member.is(member)).count();
    let scope = |scope, label| Choice {
        label,
        pick: act(&All::Inspector(inspector::Msg::Scope(scope))),
        on: core.prefs.block_scope == scope,
        group: "",
    };
    html! {
        div data-key="block" class="mt-2 space-y-1.5 rounded-app-sm border border-app-border bg-app-surface-hover p-2" {
            div class="flex flex-wrap items-center gap-1.5" {
                (icon(icons::BOXES, "size-3.5 text-app-accent-text"))
                button type="button" data-do=(on(Msg::Show(block.id.clone()))) class="min-w-0 truncate text-xs font-semibold text-app-accent-text hover:underline pointer-coarse:min-h-11" { (block.name) }
                span class="text-[11px] text-app-text-dim" { (t.count("block-panels", "{{count}} panel", "{{count}} panels", block.members.len() as i64)) }
                @if !member.pinned.is_empty() { (pill(Hue::Info, &t.count("block-overrides", "{{count}} overridden", "{{count}} overridden", member.pinned.len() as i64))) }
                @if differ > 0 { (pill(Hue::Warning, &t.count("block-drift", "{{count}} differs", "{{count}} differ", differ as i64))) }
            }
            div class="flex items-center gap-1.5" {
                (Select {
                    id: "block-scope", label: t.s("block-scope", "Edits change"), open: core.menu.as_deref() == Some("block-scope"),
                    toggle: act(&All::Menu("block-scope".into())), close: act(&All::Close), class: "h-8 w-full", off: false,
                    choices: vec![scope(BlockScope::Block, t.s("scope-block", "Edits change the whole block")), scope(BlockScope::Panel, t.s("scope-panel", "Edits change only this panel"))],
                }.html())
                (Btn { size: Size::Xs, icon: Some(icons::UNLINK), text: t.s("leave-block", "Leave"), press: on(Msg::Leave(block.id.clone(), member.id())), ..Btn::default() }.html())
            }
        }
    }
}
