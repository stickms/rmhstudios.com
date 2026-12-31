//! TF2's loadout of a class (`CClassLoadoutPanel`): the file has the words and lines, and the code puts the items about
//! the middle of the screen, four on the left and four on the right.

use tf2_hud::kv::Node;
use tf2_hud::layout::{Rect, Screen, scaled};
use tf2_hud::props::{Props, Reading};
use tf2_hud::scene::{Context, Scene, build, read_cached};

use crate::scene::Source;

pub const FILE: &str = "resource/ui/classloadoutpanel.res";

/// The place of a slot, from 1 (`g_VisibleLoadoutSlotsPerClass`). A Spy has his watch and sapper there, and an Engineer
/// what he builds with.
pub fn place(class: &str, slot: &str) -> Option<usize> {
    let own: &[&str] = match class {
        "spy" => &["secondary", "melee", "pda2", "building"],
        "engineer" => &["primary", "secondary", "melee", "pda"],
        _ => &["primary", "secondary", "melee"],
    };
    let worn = ["cosmetic1", "cosmetic2", "cosmetic3", "action"];
    let find = |all: &[&str], first: usize| all.iter().position(|had| *had == slot).map(|at| at + first);
    find(own, 1).or_else(|| find(&worn, 5))
}

pub struct Made<'a> {
    pub scene: Scene,
    /// By their places.
    pub slots: Vec<(&'a str, Rect)>,
    /// Where the class stands.
    pub model: Option<Rect>,
}

/// `name` is the class as the game calls it. None without the game's file: the page then has places of its own.
pub fn make<'a>(source: &Source, screen: Screen, class: &str, name: &str, slots: &[&'a str]) -> Option<Made<'a>> {
    let doc = read_cached((source.read)(FILE)?);
    let frame = doc.block()?.live(source.env).find(Node::is_block)?;
    let props = |node| Props::of(node, Reading { env: source.env, minmode: false });
    let own = props(frame);
    let is_model = |child: &Node| child.is_block() && child.key().eq_ignore_ascii_case("modelpanels_kv");
    let model = frame.live(source.env).find(is_model).map(props).unwrap_or_default();

    // Taunts have a page of their own, there are no presets, and the page's own tiles name their items.
    let gate = |file: &str, name: &str| {
        let gone = [
            "tauntcaratlabel",
            "tauntlabel",
            "taunthintlabel",
            "characterloadoutbutton",
            "tauntloadoutbutton",
            "loadout_preset_panel",
            "mouseoveritempanel",
        ];
        (file == FILE && gone.iter().any(|gone| name.eq_ignore_ascii_case(gone))).then_some(false)
    };
    // The token is the class's name itself. Without it that is said another way.
    let knows = source.strings.contains_key("classbeingequipped");
    let set = |file: &str, path: &[String]| {
        let is = file == FILE && path.len() == 2 && path[1].eq_ignore_ascii_case("classlabel");
        (is && !knows).then(|| Props::from_pairs([("labeltext", "%loadoutclass%")]))
    };
    let vars = [("loadoutclass".to_owned(), name.to_owned())].into_iter().collect();
    let read = |path: &str| (source.read)(path);
    let context = Context {
        gate: Some(&gate),
        set: Some(&set),
        vars: &vars,
        ..source.context(&read, screen)
    };
    let scene = build(&context, &[FILE]);

    let scale = screen.scale();
    let of = |props: &Props, key, otherwise| scaled(props.num(key, otherwise), scale);
    let (w, h) = (of(&model, "wide", 140.0), of(&model, "tall", 70.0));
    let middle = (screen.w * 0.5).trunc();
    let columns = [of(&own, "item_xpos_offcenter_a", 0.0), of(&own, "item_xpos_offcenter_b", 0.0)];
    let (top, step) = (of(&own, "item_ypos", 0.0), of(&own, "item_ydelta", 0.0));
    let mut placed: Vec<_> = slots.iter().filter_map(|slot| Some((place(class, slot)? - 1, *slot))).collect();
    placed.sort_by_key(|(at, _)| *at);
    let rect = |at: usize| Rect { x: middle + columns[at / 4], y: top + step * (at % 4) as f64, w, h };
    let slots = placed.into_iter().map(|(at, slot)| (slot, rect(at))).collect();
    let is_model = |panel: &&tf2_hud::scene::Panel| panel.shown && panel.name.eq_ignore_ascii_case("classmodelpanel");
    let model = scene.nodes.iter().find(is_model).map(|panel| panel.rect);
    Some(Made { scene, slots, model })
}
