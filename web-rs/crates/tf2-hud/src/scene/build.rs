//! Panel files as a [`Scene`].
//!
//! The first block of a file is its frame, which stands on the screen, and every other block is a panel in it. That is
//! near enough to `LoadControlSettings` for all of it to stand where the game has it, on a screen of any size.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::draw::{Control, Draw, Images, armed, control_of, fitting_faces, image_path, is, label_text};
use super::files::{Block, Files, Origin, Read};
use super::{Face, Op, Panel, Scene, Source};
use crate::cond::{Env, PC};
use crate::gate::base_name;
use crate::js::{Named, round, same, units};
use crate::kv::{Doc, Node};
use crate::language::Tokens;
use crate::layout::{Pin, Rect, Screen, place};
use crate::props::{Props, Reading};
use crate::scheme::Scheme;
use crate::tables::{Class, Team};

/// Says something of the panel `name` of a file.
pub type Ask<'a, T> = &'a dyn Fn(&str, &str) -> T;
/// What is set on the panel at the end of some keys of a file.
pub type Set<'a> = &'a dyn Fn(&str, &[String]) -> Option<Props>;
pub type Style<'a> = &'a dyn Fn(&str, &str, Props) -> Props;

/// All that a scene is made from.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub read: Read<'a>,
    pub scheme: &'a Scheme,
    pub env: Env,
    pub screen: Screen,
    pub minmode: bool,
    /// Panels that say they are not visible are drawn too.
    pub show_hidden: bool,
    /// Ids of panels that are drawn whatever is said of them, and of those that are not.
    pub force_shown: &'a [String],
    pub force_hidden: &'a [String],
    /// What `%name%` stands for, by the name in small letters.
    pub vars: &'a Named<String>,
    pub strings: Option<&'a Tokens>,
    /// How full a bar is, to 1.
    pub progress: f64,
    /// That of one bar. None is `progress`.
    pub progress_for: Option<Ask<'a, Option<f64>>>,
    /// Whether the game has a panel on the screen now. None leaves it to the file.
    pub gate: Option<Ask<'a, Option<bool>>>,
    /// Who plays: pictures of a team and of a class.
    pub player: Option<(Class, Team)>,
    /// Changes a panel's settings before it is placed and drawn: animations, and a button under the pointer.
    pub style: Option<Style<'a>>,
    /// What the game's code sets on a panel as it runs, by its file and its keys there: words, a picture, how full
    /// it is ([`FILL_KEY`]). It goes before what the file says.
    pub set: Option<Set<'a>>,
    /// Names of blocks in a panel (`if_expected`) whose keys go before its own now, in small letters.
    pub conditions: &'a [String],
    /// Panel files that the game's code puts into a panel, besides those it always does ([`embedded_file`]).
    pub embeds: Option<Ask<'a, Vec<Embed>>>,
    /// The id of the one panel that is drawn as if the pointer were on it. A file that is there several times has
    /// several of the same name.
    pub armed: Option<&'a str>,
    /// How wide a line is, for what the game makes as wide as its words.
    pub measure: &'a dyn Fn(&str, &Face) -> f64,
}

static NO_VARS: Named<String> = Named(Vec::new());

impl<'a> Context<'a> {
    pub fn new(read: Read<'a>, scheme: &'a Scheme, screen: Screen) -> Self {
        Self {
            read,
            scheme,
            env: PC,
            screen,
            minmode: false,
            show_hidden: false,
            force_shown: &[],
            force_hidden: &[],
            vars: &NO_VARS,
            strings: None,
            progress: 0.0,
            progress_for: None,
            gate: None,
            player: None,
            style: None,
            set: None,
            conditions: &[],
            embeds: None,
            armed: None,
            measure: &guess_width,
        }
    }
}

/// How wide a line is where there is no canvas to ask.
pub fn guess_width(text: &str, face: &Face) -> f64 {
    round(units(text) as f64 * face.px * 0.55)
}

/// A panel file that the game's code puts into a panel.
#[derive(Clone, Debug, Default)]
pub struct Embed {
    pub file: String,
    /// Where in the panel, on the screen of 480 lines. None is all of it.
    pub at: Option<Rect>,
    /// Variables of this copy, over the scene's.
    pub vars: Named<String>,
    /// What the code sets on this copy's panels, by their names in small letters.
    pub panels: Named<Props>,
}

// Keys that no file has: what the game's code sets, and an animation.

/// How opaque, to 255.
pub const ALPHA_KEY: &str = "_rmh_alpha";
/// How much of a picture, to 1, from below: a cross that fills (`CTFHealthPanel`).
pub const FILL_KEY: &str = "_rmh_fill_y";
/// Where a compass points, in degrees.
pub const ANGLE_KEY: &str = "_rmh_angle";
/// How much is left of the clock's ring, to 1.
pub const RING_KEY: &str = "_rmh_ring";
/// What is written in a box, or chosen in a list.
pub const TEXT_KEY: &str = "_rmh_text";

/// How files in files go: one that has itself in it must end.
const DEEPEST_EMBED: usize = 4;
/// Four files that each have a hundred of the next in them are a hundred million panels. No page has a tenth of this.
const MOST_PANELS: usize = 50_000;
/// Panels in panels, over all files: each is a call in a call, and a browser has little room for them.
const DEEPEST: usize = 64;
/// Blocks for conditions in one panel.
const MOST_CONDITIONS: usize = 64;

/// What a panel is whose block does not say, because the game's code makes it: told by keys that only one kind reads.
fn made_by_code(name: &str, props: &Props) -> &'static str {
    if props.has("labeltext") {
        if props.has("command") { "CExButton" } else { "Label" }
    } else if name.get(..6).is_some_and(|start| start.eq_ignore_ascii_case("avatar")) {
        "CAvatarImagePanel"
    } else if props.has("scaleimage") || props.has("image") {
        "ImagePanel"
    } else {
        "Panel"
    }
}

/// The panel file that a panel's own code loads into it, always (`CTFHudPlayerHealth::GetResFilename` and others). HUDs
/// often name such a panel's class as a plain one, for the game makes it by its name, so the name counts too.
pub fn embedded_file(control: Option<&str>, name: &str) -> Option<&'static str> {
    let by_control = control.and_then(|control| match control.to_lowercase().as_str() {
        "ctffreezepanelhealth" => Some("resource/ui/freezepanelkillerhealth.res"),
        "ctfspectatorguihealth" => Some("resource/ui/spectatorguihealth.res"),
        // Of Mann vs. Machine.
        "cwavestatuspanel" => Some("resource/ui/wavestatuspanel.res"),
        "cwavecompletesummarypanel" => Some("resource/ui/wavecompletesummarypanel.res"),
        "cmvmbossstatuspanel" => Some("resource/ui/tankstatuspanel.res"),
        "cinworldcurrencystatus" => Some("resource/ui/mvminworldcurrency.res"),
        "ctfflagstatus" => Some("resource/ui/flagstatus.res"),
        _ => None,
    });
    by_control.or_else(|| match name.to_lowercase().as_str() {
        "freezepanelhealth" => Some("resource/ui/freezepanelkillerhealth.res"),
        "spectatorguihealth" => Some("resource/ui/spectatorguihealth.res"),
        "objectivestatustimepanel" => Some("resource/ui/hudobjectivetimepanel.res"),
        _ => None,
    })
}

/// The files that panels of `doc` load into themselves, each once.
pub fn embedded_files(doc: &Doc, env: Env) -> Vec<&'static str> {
    fn look(block: Node, env: Env, deep: usize, out: &mut Vec<&'static str>) {
        for child in block.live(env).filter(Node::is_block) {
            let named = child.live(env).find(|entry| entry.value().is_some() && same(entry.key(), "controlname"));
            let file = embedded_file(named.and_then(Node::value), child.key());
            if let Some(file) = file.filter(|file| !out.contains(file)) {
                out.push(file);
            }
            if deep < 16 {
                look(child, env, deep + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(top) = doc.block() {
        look(top, env, 0, &mut out);
    }
    out
}

/// Where each element of the HUD stands. What it says goes before the element's own file, and a drag changes it.
pub const HUD_LAYOUT_FILE: &str = "scripts/hudlayout.res";

/// The name of the panel file, without its ending, that a block of [`HUD_LAYOUT_FILE`] places.
pub fn layout_file(block: &str) -> String {
    let name = block.to_lowercase();
    let file = match name.as_str() {
        "hudweaponammo" => "hudammoweapons",
        "chealthaccountpanel" => "hudhealthaccount",
        "cdamageaccountpanel" => "huddamageaccount",
        "cmaintargetid" => "targetid",
        "currencystatuspanel" => "hudcurrencyaccount",
        "hudkothtimestatus" => "hudobjectivekothtimepanel",
        "hudobjectivestatus" => "hudobjectiveflagpanel",
        "disguisestatus" => "disguisestatuspanel",
        "hudflamerocketcharge" => "hudrocketpack",
        _ => name.strip_prefix('c').filter(|rest| rest.starts_with("hud")).unwrap_or(&name),
    };
    file.to_owned()
}

// The panels of a file, and what is in them.

fn common(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let w = ((a.x + a.w).min(b.x + b.w) - x).max(0.0);
    let h = ((a.y + a.h).min(b.y + b.h) - y).max(0.0);
    Rect { x, y, w, h }
}

/// A block that is a panel, with what it says.
struct Child<'a> {
    block: Block<'a>,
    own: Props,
}

/// What a panel knows of the one it is in.
#[derive(Default)]
struct Host<'h> {
    /// The file its block is in: a file put into a panel is its own.
    file: &'h str,
    id: Option<String>,
    /// How many panels it is in.
    level: usize,
    shown: bool,
    key_path: Vec<String>,
    /// VGUI draws nothing of a panel outside of what it is in.
    clip: Option<Rect>,
    alpha: f64,
    embed: Option<&'h Embed>,
    /// What a button with a picture gives its `SubImage` (`CExImageButton`).
    sub_image: Option<Props>,
    vars: Option<Rc<Named<String>>>,
}

impl Host<'_> {
    fn path(&self, block: &Block) -> Vec<String> {
        self.key_path.iter().cloned().chain([block.node.key().to_owned()]).collect()
    }
}

/// What a panel is called and where it is written.
struct Written<'w, 'a> {
    name: &'w str,
    /// None for a frame that only the layout file has.
    block: Option<&'w Block<'a>>,
    file: String,
    key_path: Vec<String>,
    source: Source,
    is_frame: bool,
}

struct Placed {
    panel: Panel,
    order: usize,
    inside: Vec<Placed>,
}

struct Builder<'a, 'c> {
    ctx: &'a Context<'c>,
    files: &'a Files<'c>,
    scale: f64,
    images: Images,
    /// How many panels there are so far.
    count: usize,
    // Of the file that is read now:
    has_frame: bool,
    /// How often each id was there.
    seen: HashMap<String, usize>,
}

fn source_of(node: Node) -> Source {
    let (start, end) = node.range();
    Source { start, end }
}

impl<'a> Builder<'a, '_> {
    fn props(&self, block: &Block, file: &str) -> Props {
        let reading = Reading { env: self.ctx.env, minmode: self.ctx.minmode };
        let mut props = block.props(reading);
        if !self.ctx.conditions.is_empty() {
            let is_on = |inside: &Block| self.ctx.conditions.contains(&inside.node.key().to_lowercase());
            for inside in block.blocks(self.ctx.env).into_iter().filter(is_on).take(MOST_CONDITIONS) {
                props = inside.props(reading).over(props);
            }
        }
        match self.ctx.style {
            Some(style) => style(file, block.node.key(), props),
            None => props,
        }
    }

    fn child(&self, block: Block<'a>, file: &str) -> Child<'a> {
        Child { own: self.props(&block, file), block }
    }

    /// The panels written in a block: those that name what they are, or a field that the panel's code makes. Others are
    /// conditions and lists.
    fn children(&self, block: &Block<'a>, file: &str) -> Vec<Child<'a>> {
        let is_panel = |own: &Props| own.has("controlname") || own.has("fieldname") && own.has("wide");
        let all = block.blocks(self.ctx.env).into_iter().map(|child| self.child(child, file));
        all.filter(|child| is_panel(&child.own)).collect()
    }

    /// Its settings with what the game's code sets over them, or None when it sets nothing.
    fn settle(&self, own: &Props, host: &Host, path: &[String]) -> Option<Props> {
        let name = path.last().map(|name| name.to_lowercase()).unwrap_or_default();
        let sub = host.sub_image.as_ref().filter(|_| name == "subimage").cloned();
        let set = self.ctx.set.and_then(|set| set(host.file, path));
        let copy = host.embed.and_then(|embed| embed.panels.get(&name)).cloned();
        let over = [sub, set, copy].into_iter().flatten().reduce(|under, over| over.over(under))?;
        Some(over.over(own.clone()))
    }

    fn make(&mut self, written: Written, settled: &Props, rect: Rect, host: &Host) -> Panel {
        let ctx = self.ctx;
        let Written { name, block, file, key_path, source, is_frame } = written;
        let control = settled.get("controlname").unwrap_or_else(|| match block {
            Some(_) => made_by_code(name, settled),
            None => "HudElement",
        });
        let kind = control_of(control);
        let mut id = [host.file, "#", name].concat();
        let again = self.seen.entry(id.clone()).or_default();
        if *again > 0 {
            id = [&id, "~", &again.to_string()].concat();
        }
        *again += 1;
        self.count += 1;

        let hot = (ctx.armed == Some(id.as_str()) && kind == Control::Button).then(|| armed(settled.clone(), true));
        let props = hot.as_ref().unwrap_or(settled);
        let visible = props.bool("visible", true);
        let gated = ctx.gate.filter(|_| !ctx.show_hidden).and_then(|gate| gate(host.file, name));
        let mut shown = gated.unwrap_or(visible || ctx.show_hidden);
        shown |= ctx.force_shown.contains(&id);
        shown &= !ctx.force_hidden.contains(&id);
        // What is in a hidden panel is hidden with it.
        shown &= is_frame || host.shown || !self.has_frame && host.id.is_none();

        let own_alpha = if props.has(ALPHA_KEY) { props.num(ALPHA_KEY, 0.0) } else { props.num("alpha", 255.0) };
        let alpha = host.alpha * (own_alpha / 255.0).clamp(0.0, 1.0);
        let vars = host.vars.as_deref().unwrap_or(ctx.vars);
        let ops = if shown {
            let progress = ctx.progress_for.and_then(|of| of(host.file, name)).unwrap_or(ctx.progress);
            let images = &mut self.images;
            let draw = Draw { ctx, props, vars, rect, scale: self.scale, ops: Vec::new(), images };
            draw.all(kind, control, progress, block)
        } else {
            Vec::new()
        };
        let command = props.get("command").filter(|command| shown && !command.is_empty());
        Panel {
            id,
            file,
            key_path,
            name: props.get("fieldname").unwrap_or(name).to_owned(),
            control: control.to_owned(),
            rect,
            z: props.num("zpos", 0.0),
            visible,
            shown,
            is_frame,
            alpha: Some(alpha).filter(|alpha| *alpha < 1.0),
            parent_id: host.id.clone().filter(|_| !is_frame),
            clip: host.clip.filter(|_| !is_frame),
            source,
            command: command.map(|command| label_text(command, vars, ctx.strings)),
            ops,
        }
    }

    /// Where each of the panels is in one of that size. One may be pinned to another, that one to a third, and so on
    /// round to the first, which then stands as if it were not pinned.
    fn rects(&self, children: &[Child], settled: &[Option<Props>], size: Rect) -> Vec<Rect> {
        let props = |at: usize| settled[at].as_ref().unwrap_or(&children[at].own);
        let pins: Vec<_> = (0..children.len()).map(|at| Pin::of(props(at))).collect();
        let mut names = HashMap::new();
        if pins.iter().any(Option::is_some) {
            for (at, child) in children.iter().enumerate() {
                names.entry(child.block.node.key().to_lowercase()).or_insert(at);
            }
        }
        let target = |at: usize| {
            let to = names.get(&pins[at].as_ref()?.sibling.to_lowercase()).copied();
            to.filter(|to| *to != at)
        };
        let lay = |at: usize, sibling| place(props(at), size, self.scale, sibling);

        let mut done: Vec<Option<Rect>> = vec![None; children.len()];
        let mut open = vec![false; children.len()];
        // Not by calling itself: a file may pin thousands in a row.
        let mut chain = Vec::new();
        for first in 0..children.len() {
            let mut at = first;
            let mut rect = loop {
                if let Some(rect) = done[at] {
                    break rect;
                }
                match target(at) {
                    Some(to) if !open[at] => {
                        open[at] = true;
                        chain.push(at);
                        at = to;
                    }
                    _ => {
                        let rect = lay(at, None);
                        done[at] = Some(rect);
                        break rect;
                    }
                }
            };
            while let Some(at) = chain.pop() {
                open[at] = false;
                rect = lay(at, Some(rect));
                done[at] = Some(rect);
            }
        }
        done.into_iter().map(Option::unwrap_or_default).collect()
    }

    /// Panels in one that is `size` large and begins at `(x, y)` on the screen. `deep` is how many files in files.
    fn place(
        &mut self,
        children: Vec<Child<'a>>,
        (x, y): (f64, f64),
        size: Rect,
        host: &Host,
        deep: usize,
    ) -> Vec<Placed> {
        if self.count >= MOST_PANELS || host.level > DEEPEST {
            return Vec::new();
        }
        let settled: Vec<_> =
            children.iter().map(|child| self.settle(&child.own, host, &host.path(&child.block))).collect();
        let rects = self.rects(&children, &settled, size);
        let all = children.into_iter().zip(settled).zip(rects).enumerate();
        all.map(|(order, ((child, settled), local))| self.panel(child, settled, local.moved(x, y), host, order, deep))
            .collect()
    }

    fn panel(
        &mut self,
        Child { block, own }: Child<'a>,
        settled: Option<Props>,
        rect: Rect,
        host: &Host,
        order: usize,
        deep: usize,
    ) -> Placed {
        let ctx = self.ctx;
        let name = block.node.key();
        // One that came with a `#base` file is known to the game's code by where it is written there.
        let (file, key_path, settled) = match &block.origin {
            None => (host.file.to_owned(), host.path(&block), settled),
            Some(origin) => {
                let path: Vec<_> = origin.path.iter().map(|key| (*key).to_owned()).collect();
                let settled = self.settle(&own, host, &path);
                (origin.file.to_string(), path, settled)
            }
        };
        let props = settled.as_ref().unwrap_or(&own);
        let written =
            Written { name, block: Some(&block), file, key_path, source: source_of(block.node), is_frame: false };
        let mut panel = self.make(written, props, rect, host);
        if is(&panel.control, "cautofittinglabel") {
            for op in &mut panel.ops {
                if let Op::Text(text) = op {
                    text.fit = fitting_faces(ctx, &block);
                }
            }
        }

        let nested = self.children(&block, host.file);
        let is_sub = |child: &Child| same(child.block.node.key(), "subimage");
        let mut sub_image = None;
        if control_of(&panel.control) == Control::Button && nested.iter().any(is_sub) {
            let armed = ctx.armed == Some(panel.id.as_str());
            let color = props.get(if armed { "image_armedcolor" } else { "image_drawcolor" });
            let picture = props.get("image_armed").filter(|_| armed).or(props.get("image_default"));
            let given = [("drawcolor", color), ("image", picture)];
            let filled = |value: &&str| !value.is_empty();
            sub_image = Some(Props::from_pairs(
                given.into_iter().filter_map(|(key, value)| Some((key, value.filter(filled)?))),
            ));
            // The picture is that of the panel inside, and not over all of the button.
            if picture.as_ref().is_some_and(filled) && !props.get("image").as_ref().is_some_and(filled) {
                let own = image_path(props.get("image_default").unwrap_or_default());
                panel.ops.retain(|op| !matches!(op, Op::Image(image) if image.path == own && image.nine.is_none()));
            }
        }

        let at = (rect.x, rect.y);
        let size = Rect { x: 0.0, y: 0.0, ..rect };
        let inner = |file| Host {
            file,
            id: Some(panel.id.clone()),
            level: host.level + 1,
            shown: panel.shown,
            clip: Some(host.clip.map_or(rect, |clip| common(clip, rect))),
            alpha: panel.alpha.unwrap_or(1.0),
            ..Host::default()
        };
        let count = nested.len();
        let mut inside = Vec::new();
        if count > 0 {
            let host = Host {
                key_path: panel.key_path.clone(),
                embed: host.embed,
                sub_image,
                vars: host.vars.clone(),
                ..inner(host.file)
            };
            inside = self.place(nested, at, size, &host, deep);
        }
        if deep < DEEPEST_EMBED {
            let embeds = ctx.embeds.map(|embeds| embeds(host.file, name)).unwrap_or_default();
            // What the panel loads itself, unless the game's code says more of it below.
            let loads = embedded_file(own.get("controlname"), name)
                .filter(|file| *file != host.file && !embeds.iter().any(|embed| embed.file == *file));
            let files = self.files;
            if let Some((file, top)) = loads.and_then(|file| Some((file, Block::from(files.get(file)?.block()?)))) {
                let host = Host { key_path: vec![top.node.key().to_owned()], ..inner(file) };
                let blocks = self.blocks(&top, file);
                for mut placed in self.place(blocks, at, size, &host, deep + 1) {
                    placed.order += count;
                    inside.push(placed);
                }
            }
            for (copy, embed) in embeds.iter().enumerate().filter(|(_, embed)| embed.file != host.file) {
                let Some(top) = files.panels(&embed.file) else { continue };
                let size = embed.at.map_or(size, |at| {
                    let [x, y, w, h] = [at.x, at.y, at.w, at.h].map(|n| (n * self.scale).trunc());
                    Rect { x, y, w, h }
                });
                let vars = if embed.vars.is_empty() {
                    host.vars.clone()
                } else {
                    let mut vars = host.vars.as_deref().unwrap_or(ctx.vars).clone();
                    for (name, value) in embed.vars.iter() {
                        vars.set(name, value.clone());
                    }
                    Some(Rc::new(vars))
                };
                let host =
                    Host { key_path: vec![top.node.key().to_owned()], embed: Some(embed), vars, ..inner(&embed.file) };
                let blocks = self.blocks(&top, &embed.file);
                let at = (rect.x + size.x, rect.y + size.y);
                for mut placed in self.place(blocks, at, Rect { x: 0.0, y: 0.0, ..size }, &host, deep + 1) {
                    placed.order += (copy + 1) * 1000;
                    inside.push(placed);
                }
            }
        }
        Placed { panel, order, inside }
    }

    /// Every block of a file put into a panel.
    fn blocks(&self, top: &Block<'a>, file: &str) -> Vec<Child<'a>> {
        top.blocks(self.ctx.env).into_iter().map(|block| self.child(block, file)).collect()
    }

    /// A file's panels in the order they are drawn, and how high its frame is.
    fn file(&mut self, file: &str, layout: &Layout<'a>) -> Option<(f64, Vec<Panel>)> {
        let ctx = self.ctx;
        self.seen.clear();
        let top = self.files.panels(file)?;
        let mut entries = top.blocks(ctx.env);
        let first = entries.first()?.clone();
        let first_name = first.node.key();

        // The frame is the file's first block with what the layout says of it, or what the layout says alone. A file
        // with neither is on the whole screen.
        let element = layout.of(file, first_name);
        let placed = element.map(|block| self.props(&Block::from(block), file));
        let is_sized = |props: &Props| props.has("wide") && props.has("tall");
        let mut frame = None;
        let mut frame_block = None;
        match (element, placed) {
            (Some(block), Some(props)) if same(block.key(), first_name) => {
                frame = Some(props.over(self.props(&first, file)));
                frame_block = Some(first.clone());
            }
            (_, Some(props)) if is_sized(&props) => frame = Some(props),
            _ => {
                let own = self.props(&first, file);
                if is_sized(&own) {
                    frame = Some(own);
                    frame_block = Some(first.clone());
                }
            }
        }
        let top_name = top.node.key();
        let frame_name = frame_block.as_ref().map(|block| block.node).or(element).unwrap_or(first.node).key();
        let path = [top_name, frame_name].map(str::to_owned);
        // The game moves some frames itself: a side panel that slides.
        if let Some(over) = ctx.set.filter(|_| frame.is_some()).and_then(|set| set(file, &path)) {
            frame = frame.map(|own| over.over(own));
        }
        let screen = Rect { x: 0.0, y: 0.0, w: ctx.screen.w, h: ctx.screen.h };
        let rect = frame.as_ref().map_or(screen, |frame| place(frame, screen, self.scale, None));

        // What is written in the frame's own block is in it too (`EditablePanel::ApplySettings`).
        let mut children = Vec::new();
        if let Some(block) = &frame_block {
            entries.remove(0);
            children = self.children(block, file);
            for child in &mut children {
                let origin = match &block.origin {
                    Some(at) => Origin { file: at.file.clone(), path: at.path.clone() },
                    None => Origin { file: file.into(), path: vec![top_name, frame_name] },
                };
                let path = [origin.path.as_slice(), &[child.block.node.key()]].concat();
                child.block = child.block.clone().moved_to(Origin { path, ..origin });
            }
        }
        children.extend(entries.into_iter().map(|block| self.child(block, file)));

        self.has_frame = frame.is_some();
        let mut host = Host {
            file,
            id: frame.is_some().then(|| [file, "#", frame_name].concat()),
            shown: true,
            key_path: vec![top_name.to_owned()],
            alpha: 1.0,
            ..Host::default()
        };
        let mut panels = Vec::new();
        if let Some(frame) = &frame {
            // To move the frame is to change the layout, when it says something of it.
            let (in_file, key_path) = match element {
                Some(block) => (HUD_LAYOUT_FILE, vec![layout.name.to_owned(), block.key().to_owned()]),
                None => (file, path.into()),
            };
            let written = Written {
                name: frame_name,
                block: frame_block.as_ref(),
                file: in_file.to_owned(),
                key_path,
                source: source_of(element.unwrap_or(first.node)),
                is_frame: true,
            };
            let panel = self.make(written, frame, rect, &host);
            host.shown = panel.shown;
            host.alpha = panel.alpha.unwrap_or(1.0);
            panels.push(panel);
        }
        let size = Rect { x: 0.0, y: 0.0, ..rect };
        flatten(self.place(children, (rect.x, rect.y), size, &host, 0), &mut panels);
        Some((frame.map_or(0.0, |frame| frame.num("zpos", 0.0)), panels))
    }
}

/// The lowest `zpos` first, and what is in a panel after it. Of two that are as high the later is above, and over 0 the
/// earlier: a panel begins at 0, and `SetZPos` moves it up only past lower ones, so it stops below those that are there
/// already.
fn flatten(mut placed: Vec<Placed>, into: &mut Vec<Panel>) {
    kit::js::sort_by(&mut placed, |a, b| {
        let order = if a.panel.z > 0.0 { b.order.cmp(&a.order) } else { a.order.cmp(&b.order) };
        a.panel.z.partial_cmp(&b.panel.z).unwrap_or(std::cmp::Ordering::Equal).then(order)
    });
    for one in placed {
        into.push(one.panel);
        flatten(one.inside, into);
    }
}

/// The blocks of [`HUD_LAYOUT_FILE`].
#[derive(Default)]
struct Layout<'a> {
    name: &'a str,
    by_name: HashMap<String, Node<'a>>,
    by_file: HashMap<String, Node<'a>>,
}

impl<'a> Layout<'a> {
    fn read(top: Node<'a>, env: Env) -> Self {
        let mut out = Self { name: top.key(), ..Self::default() };
        for block in top.live(env).filter(Node::is_block) {
            out.by_name.entry(block.key().to_lowercase()).or_insert(block);
            out.by_file.entry(layout_file(block.key())).or_insert(block);
        }
        out
    }

    /// What it says of a file, or of the element that is first in it.
    fn of(&self, file: &str, first: &str) -> Option<Node<'a>> {
        self.by_file.get(&base_name(file)).or_else(|| self.by_name.get(&first.to_lowercase())).copied()
    }
}

/// The order files are drawn in, from how high the frame of each is: the lowest first, then as they come. The panels of
/// the class and of the health are both in `HudPlayerStatus`, and how high they are counts only between the two: the
/// disguise, an element made after that one, is over both.
pub fn paint_order(files: &[&str], heights: &[Option<f64>]) -> Vec<usize> {
    const PLAYER: [&str; 2] = ["resource/ui/hudplayerclass.res", "resource/ui/hudplayerhealth.res"];
    let all = || files.iter().zip(heights).enumerate().filter_map(|(at, (file, z))| Some((at, *file, (*z)?)));
    let player = all().filter(|(_, file, _)| PLAYER.contains(file)).map(|(.., z)| z + 0.5).reduce(f64::max);
    let mut out: Vec<_> = all()
        .map(|(at, file, z)| match player {
            Some(player) if z >= 0.0 && file == "resource/ui/disguisestatuspanel.res" => (at, z.max(player)),
            _ => (at, z),
        })
        .collect();
    kit::js::sort_by(&mut out, |a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    out.into_iter().map(|(at, _)| at).collect()
}

pub fn build(ctx: &Context, names: &[&str]) -> Scene {
    let files = Files::new(ctx.read);
    // A file that another on the page loads into one of its panels is drawn there, and not by itself.
    let mut embedded = HashSet::new();
    for file in names {
        let inside = files.get(file).map(|doc| embedded_files(doc, ctx.env)).unwrap_or_default();
        embedded.extend(inside.into_iter().filter(|inside| inside != file));
    }
    let layout = files.get(HUD_LAYOUT_FILE).and_then(Doc::block);
    let layout = layout.map(|top| Layout::read(top, ctx.env)).unwrap_or_default();

    let mut builder = Builder {
        ctx,
        files: &files,
        scale: ctx.screen.scale(),
        images: Images::default(),
        count: 0,
        has_frame: false,
        seen: HashMap::new(),
    };
    let mut groups: Vec<_> =
        names.iter().map(|file| if embedded.contains(file) { None } else { builder.file(file, &layout) }).collect();
    let heights: Vec<_> = groups.iter().map(|group| group.as_ref().map(|(z, _)| *z)).collect();
    let order = paint_order(names, &heights);
    let nodes = order.into_iter().filter_map(|at| groups[at].take()).flat_map(|(_, panels)| panels).collect();
    Scene { screen: ctx.screen, nodes, images: builder.images.all }
}

impl Scene {
    /// The panel at a point that is above all others there. A frame as large as the screen is not meant.
    pub fn hit(&self, x: f64, y: f64) -> Option<&Panel> {
        let is_all = |rect: Rect| rect.w >= self.screen.w - 1.0 && rect.h >= self.screen.h - 1.0;
        self.nodes
            .iter()
            .rfind(|panel| panel.shown && panel.rect.holds(x, y) && !(panel.is_frame && is_all(panel.rect)))
    }
}
