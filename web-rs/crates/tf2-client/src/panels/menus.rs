//! The menus that a HUD draws: the scoreboard, the choice of a team and that of a class. The panels are the files'; what
//! the game's code adds is here: the numbers, what shows for this player, the rows of the scoreboard, and what each
//! button does, for the page's own buttons over the picture.

use tf2_hud::js::{Named, round, show, words as split};
use tf2_hud::kv::Node;
use tf2_hud::layout::Rect;
use tf2_hud::props::{Props, Reading};
use tf2_hud::scene::{
    Across, Context, Embed, Face, Op, Panel, Scene, TextOp, armed, build, image_path, read_cached,
};
use tf2_hud::scheme::Rgba;
use tf2_hud::tables::{Class, Team};

use source_sim::constants::{TF_CLASS_COUNT, TF_TEAM_BLUE, TF_TEAM_RED};

use super::brush::{Brush, TAN, WHITE, both, color, fill};
use super::elements::{image_op, picture_at};
use super::files::block;
use super::mvm::Wave;
use super::test::class_of;
use super::{Live, Over, Part, embed, props, shown, targets, words};
use crate::hud::State;
use crate::hud::state::{ScoreRow, Stats};
use crate::scene::Source;

pub const SCOREBOARD: &str = "resource/ui/scoreboard.res";
pub const TEAM: &str = "resource/ui/teammenu.res";
pub const CLASS: &str = "resource/ui/classselection.res";
/// What the scoreboard loads into itself in Mann vs. Machine.
pub const MVM_SCOREBOARD: &str = "resource/ui/mvmscoreboard.res";
const TIPS_LIST: &str = "resource/ui/classtipslist.res";
const TIPS_ITEM: &str = "resource/ui/classtipsitem.res";
pub const FILES: [&str; 6] = [SCOREBOARD, TEAM, CLASS, MVM_SCOREBOARD, TIPS_LIST, TIPS_ITEM];

/// A HUD's own texts, with the files that the game reads under another name: the one of whom one watches is that of the
/// one under the crosshair, which `hudlayout.res` places in another block.
pub fn real_file(path: &str) -> &str {
    if path == super::death::SPECTATOR_TARGET { targets::MAIN } else { path }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamChoice {
    Blue,
    Red,
    Auto,
    Spectator,
}
/// None is any class.
pub type ClassChoice = Option<i32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Team(TeamChoice),
    Class(ClassChoice),
    Close,
    Loadout,
}

/// By the numbers the game has for them.
const CLASSES: [&str; 10] =
    ["", "scout", "sniper", "soldier", "demoman", "medic", "heavy", "pyro", "spy", "engineer"];
/// From left to right in the menu, which is also the order of their keys.
const ORDER: [i32; 9] = [1, 3, 7, 4, 6, 9, 5, 2, 8];

fn class_named(name: &str) -> Option<i32> {
    let name = if name == "heavyweapons" { "heavy" } else { name };
    CLASSES.iter().position(|own| *own == name && !own.is_empty()).map(|at| at as i32)
}
fn class_name(class: i32) -> &'static str {
    usize::try_from(class).ok().and_then(|at| CLASSES.get(at)).copied().unwrap_or_default()
}
/// As the pictures are named, `class_sel_sm_demo_red`.
fn picture_name(class: ClassChoice) -> &'static str {
    match class.map(class_name) {
        None => "random",
        Some("demoman") => "demo",
        Some(name) => name,
    }
}

/// What the `command` of a button does.
pub fn action(raw: &str) -> Option<Action> {
    let small = raw.to_lowercase();
    let all = split(tf2_hud::js::trim(&small));
    let all = match all.split_first() {
        Some((&"engine", rest)) if !rest.is_empty() => rest,
        _ => &all,
    };
    let (command, arg) = (all.first().copied().unwrap_or_default(), all.get(1).copied().unwrap_or_default());
    match command {
        "close" | "cancel" | "vguicancel" | "cancelmenu" | "back" => Some(Action::Close),
        "jointeam" => Some(Action::Team(match arg {
            "blue" => TeamChoice::Blue,
            "red" => TeamChoice::Red,
            "auto" => TeamChoice::Auto,
            "spectate" | "spectator" => TeamChoice::Spectator,
            _ => return None,
        })),
        // By their numbers, and 12 for any.
        "select" => match tf2_hud::js::number(arg)? {
            12.0 => Some(Action::Class(None)),
            n if n.fract() == 0.0 && n >= 1.0 && n < f64::from(TF_CLASS_COUNT) => Some(Action::Class(Some(n as i32))),
            _ => None,
        },
        "joinclass" | "join_class" if arg == "random" => Some(Action::Class(None)),
        "joinclass" | "join_class" => Some(Action::Class(Some(class_named(arg)?))),
        "openloadout" | "open_charinfo" => Some(Action::Loadout),
        _ => None,
    }
}

/// A button, for the page's own over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    pub name: String,
    pub rect: Rect,
    pub action: Action,
    /// The number that presses it.
    pub key: Option<u32>,
    /// It is what the player is now.
    pub current: bool,
    /// Its picture. While that is missing the page says in words what it is.
    pub image: Option<String>,
}

/// The door that a button opens (`CTFTeamButton`), unless that team cannot be joined.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub button: String,
    pub model: String,
    pub shut: bool,
}

pub struct Made {
    pub scene: Scene,
    pub targets: Vec<Target>,
}

/// What a menu is made from. `live.source` reads through [`real_file`].
pub struct Menu<'a> {
    pub live: Live<'a>,
    /// The name of the button that the pointer or the keyboard is on.
    pub hover: Option<&'a str>,
}

/// The number in a label that VGUI takes for a key: `&3`.
fn hotkey(props: &Props) -> Option<u32> {
    let label = props.get("labeltext")?;
    label.split('&').skip(1).find_map(|rest| rest.chars().next()?.to_digit(10))
}

type Asks<'q> = (
    &'q dyn Fn(&str, &str) -> Option<bool>,
    &'q dyn Fn(&str, &[String]) -> Option<Over>,
    &'q dyn Fn(&str, &str) -> Vec<Embed>,
);

impl Menu<'_> {
    fn state(&self) -> &State {
        self.live.state
    }
    fn team(&self) -> i32 {
        self.live.local().map_or(0, |local| local.team)
    }

    fn build(&self, file: &str, vars: &Named<String>, player: (Class, Team), mvm: bool, asks: Asks) -> Scene {
        let source = self.live.source;
        let read = |path: &str| (source.read)(real_file(path));
        let armed_id = self.hover.map(|hover| [file, "#", hover].concat());
        let style = |of: &str, name: &str, own: Props| {
            if of == file && Some(name) == self.hover { armed(own, false) } else { own }
        };
        let (gate, set, embeds) = asks;
        let set = |of: &str, path: &[String]| set(of, path).map(|over| props(&over));
        let conditions = if mvm { vec!["if_mvm".to_owned()] } else { Vec::new() };
        let context = Context {
            vars,
            gate: Some(gate),
            set: Some(&set),
            embeds: Some(embeds),
            style: Some(&style),
            armed: armed_id.as_deref(),
            player: Some(player),
            conditions: &conditions,
            ..source.context(&read, self.live.screen)
        };
        build(&context, &[file])
    }

    /// The buttons of a menu that do something here.
    fn targets(&self, scene: &Scene, file: &str, is_now: impl Fn(Action) -> bool) -> Vec<Target> {
        let there = |panel: &&Panel| {
            let is_button = panel.control.to_ascii_lowercase().contains("button");
            panel.shown && panel.file == file && !panel.is_frame && panel.rect.w > 0.0 && panel.rect.h > 0.0 && is_button
        };
        let one = |panel: &Panel| {
            let name = panel.key_path.last().unwrap_or(&panel.name);
            let own = block(self.live.source, file, name)?;
            let action = action(own.get("command")?)?;
            let inside = |other: &&Panel| {
                other.parent_id.as_ref() == Some(&panel.id) && other.name.to_lowercase() == "subimage"
            };
            let picture = scene.nodes.iter().find(inside);
            let ops = panel.ops.iter().chain(picture.into_iter().flat_map(|picture| &picture.ops));
            let image = ops.into_iter().find_map(|op| match op {
                Op::Image(op) => Some(op.path.clone()),
                _ => None,
            });
            let usual = match action {
                Action::Team(TeamChoice::Blue) => Some(1),
                Action::Team(TeamChoice::Red) => Some(2),
                Action::Team(TeamChoice::Auto) => Some(3),
                Action::Team(TeamChoice::Spectator) => Some(4),
                Action::Class(class) => ORDER.iter().position(|own| Some(*own) == class).map(|at| at as u32 + 1),
                _ => None,
            };
            Some(Target {
                id: panel.id.clone(),
                name: name.clone(),
                rect: panel.rect,
                action,
                key: hotkey(&own).or(usual),
                current: is_now(action),
                image,
            })
        };
        scene.nodes.iter().filter(there).filter_map(one).collect()
    }

    pub fn teams(&self) -> (Made, Vec<Door>) {
        let on = |team: i32| self.state().scoreboard.iter().filter(|row| row.team == team).count().to_string();
        let vars: Named<String> = [("bluecount", on(TF_TEAM_BLUE)), ("redcount", on(TF_TEAM_RED))]
            .into_iter()
            .map(|(name, count)| (name.to_owned(), count))
            .collect();
        let now = self.team();
        // The notices of full teams are the server's to put up, and none does. Before the first choice there is nothing
        // to go back to (`CTFTeamMenu::Update`).
        let gate = |file: &str, name: &str| {
            let name = name.to_lowercase();
            match name.as_str() {
                _ if file != TEAM => None,
                "cancelbutton" => Some(now != 0),
                _ => (name.starts_with("highlander") || name.starts_with("teamsfull")).then_some(false),
            }
        };
        let class = self.live.local().and_then(|local| class_of(local.cls)).unwrap_or(Class::Scout);
        let team = if now == TF_TEAM_BLUE { Team::Blue } else { Team::Red };
        let mut scene = self.build(TEAM, &vars, (class, team), false, (&gate, &|_, _| None, &|_, _| Vec::new()));
        let mut targets = self.targets(&scene, TEAM, |action| match action {
            Action::Team(TeamChoice::Blue) => now == TF_TEAM_BLUE,
            Action::Team(TeamChoice::Red) => now == TF_TEAM_RED,
            Action::Team(TeamChoice::Spectator) => now == 1,
            _ => false,
        });
        // The robots have BLU's door to themselves.
        if self.state().mvm.is_some() {
            targets.retain(|target| target.action != Action::Team(TeamChoice::Blue));
        }
        let mut doors = Vec::new();
        for panel in &mut scene.nodes {
            if !panel.shown || !panel.control.to_ascii_lowercase().contains("teambutton") {
                continue;
            }
            // Only the number shows, and nothing behind it (`CTFTeamButton::ApplySchemeSettings`).
            panel.ops.retain(|op| matches!(op, Op::Text(_)));
            let button = panel.key_path.last().unwrap_or(&panel.name).clone();
            let own = block(self.live.source, TEAM, &button);
            let model = own.as_ref().and_then(|own| own.get("associated_model")).unwrap_or_default().to_lowercase();
            if !model.is_empty() {
                let shut = !targets.iter().any(|target| target.id == panel.id);
                doors.push(Door { button, model, shut });
            }
        }
        (Made { scene, targets }, doors)
    }

    /// `selected` is the class that was pointed at last, by the name of its button. The menu opens on the player's own,
    /// or the Heavy (`CTFClassMenu::SelectClass`). It gives the class that is picked out, too.
    pub fn classes(&self, selected: Option<&str>, team: Option<i32>) -> (Made, ClassChoice) {
        let state = self.state();
        let local = self.live.local();
        let own_team = local.map(|local| local.team).filter(|team| *team >= 2);
        let team = team.or(own_team).unwrap_or(TF_TEAM_RED);
        let red = team != TF_TEAM_BLUE;
        let on_team = || state.scoreboard.iter().filter(|row| row.team == team);
        let mut vars = Named::default();
        vars.set("hint", String::new());
        for class in 1..TF_CLASS_COUNT {
            // Empty when nobody plays it (`UpdateNumClassLabels`).
            let count = on_team().filter(|row| row.cls == class).count();
            let says = count > 0 && local.is_none_or(|local| local.team != 1);
            vars.set(["num", class_name(class)].concat(), if says { count.to_string() } else { String::new() });
        }
        // Who else is on the team, a portrait each (`UpdateClassCounts`), of which there are eleven.
        let mates: Vec<i32> = ORDER
            .iter()
            .flat_map(|class| on_team().filter(|row| row.cls == *class && !row.is_local).map(|_| *class))
            .take(11)
            .collect();
        let mine = local.map_or(0, |local| local.desired_cls.filter(|class| *class != 0).unwrap_or(local.cls));
        let mine = Some(mine).filter(|class| !class_name(*class).is_empty());
        let picked = mine.is_some();
        let asked = selected.map(str::to_lowercase).filter(|name| !name.is_empty());
        let chosen: ClassChoice = match asked.as_deref() {
            Some("random") => None,
            Some(name) => class_named(name).or(mine).or(Some(6)),
            None => mine.or(Some(6)),
        };
        let mate = |name: &str| mates.get(name.strip_prefix("countimage")?.parse::<usize>().ok()?).copied();
        let picture = |class: ClassChoice| {
            ["class_sel_sm_", picture_name(class), if red { "_red" } else { "_blu" }].concat()
        };
        let gate = |file: &str, name: &str| {
            let name = name.to_lowercase();
            Some(match name.as_str() {
                _ if file != CLASS => return None,
                "cancelbutton" => picked,
                "classmenuselect" => !picked,
                "countlabel" => !mates.is_empty(),
                // Upgrades and what is told to a newcomer are not in this game.
                "resetbutton" | "startexplanation" | "classhighlightpanel" => false,
                "localplayerimage" | "localplayerbg" => picked && own_team.is_some(),
                "editloadoutbutton" => chosen.is_some(),
                _ if name.starts_with("countimage") => mate(&name).is_some(),
                _ if name.starts_with("mvmupgradeimage") => false,
                _ => return None,
            })
        };
        let set = |file: &str, path: &[String]| {
            let name = path.last().filter(|_| file == CLASS)?.to_lowercase();
            match name.as_str() {
                // As wide as its words (`SizeToContents`).
                "countlabel" => return Some(vec![("wide", "300".to_owned())]),
                "localplayerimage" => return Some(vec![("image", picture(Some(mine?)))]),
                _ if name.starts_with("countimage") => return Some(vec![("image", picture(Some(mate(&name)?)))]),
                _ => {}
            }
            // The one that is picked out is in the team's colours (`SetImageSelected`).
            let is_image = name == "subimage";
            let button = if is_image { path.get(path.len().checked_sub(2)?)?.to_lowercase() } else { name };
            let class = if button == "random" { None } else { Some(class_named(&button)?) };
            if class != chosen {
                return None;
            }
            let image = picture(class);
            let mut out = vec![("image", image.clone())];
            if !is_image {
                out.push(("image_default", image));
            }
            Some(out)
        };
        let embeds = |file: &str, name: &str| {
            let is = file == CLASS && name.eq_ignore_ascii_case("classtipspanel");
            if is { self.tips(chosen) } else { Vec::new() }
        };
        let class = local.and_then(|local| class_of(local.cls)).unwrap_or(Class::Scout);
        let of_team = if red { Team::Red } else { Team::Blue };
        let scene = self.build(CLASS, &vars, (class, of_team), false, (&gate, &set, &embeds));
        let targets = self.targets(&scene, CLASS, |action| picked && action == Action::Class(mine));
        (Made { scene, targets }, chosen)
    }

    /// The class's tips that have words, without those of Mann vs. Machine (`CTFClassTipsPanel::SetClass`).
    fn tips(&self, class: ClassChoice) -> Vec<Embed> {
        /// Between the rows, and what the scrollbar takes.
        const GAP: f64 = 5.0;
        const BAR: f64 = 29.0;
        const MOST: usize = 64;
        let source = self.live.source;
        let Some(class) = class.filter(|_| (source.read)(TIPS_ITEM).is_some()) else { return Vec::new() };
        let of = |file: &str, name: &str| block(source, file, name).unwrap_or_default();
        let w = of(TIPS_LIST, "ClassTipsListPanel").num("wide", 235.0) - GAP - BAR / self.live.screen.scale();
        let item = of(TIPS_ITEM, "ClassTipsItemPanel");
        let h = item.num("tall", 30.0);
        // The words grow with the row (`autoResize 3`), and stop where it does.
        let text = of(TIPS_ITEM, "TipLabel");
        let wide = (text.num("wide", 140.0) + w - item.num("wide", 160.0)).min(w - text.num("xpos", 25.0));
        let start = ["classtips_", &class.to_string(), "_"].concat();
        let say = |end: &str| source.strings.get(&[&start, end].concat());
        let count = say("count").and_then(|count| tf2_hud::js::number(count)).unwrap_or(0.0);
        let mut out = Vec::new();
        for at in (1..=MOST).take_while(|at| *at as f64 <= count) {
            let at = at.to_string();
            let Some(words) = say(&at).filter(|words| !words.is_empty()) else { continue };
            let icon = say(&[&at, "_icon"].concat()).map(|icon| {
                let icon = icon.strip_prefix('/').unwrap_or(icon);
                icon.strip_suffix(".vmt").unwrap_or(icon)
            });
            let icon = icon.filter(|icon| !icon.is_empty());
            let panels = vec![
                ("classtipsitempanel", vec![("wide", show(w))]),
                ("tiplabel", vec![("labeltext", words.clone()), ("wide", show(wide))]),
                ("tipicon", vec![icon.map_or(shown(false), |icon| ("image", icon.to_owned()))]),
            ];
            let mut one = embed(TIPS_ITEM.to_owned(), panels);
            one.at = Some(Rect { x: GAP, y: GAP + out.len() as f64 * (h + GAP), w, h });
            out.push(one);
        }
        out
    }

    pub fn scoreboard(&self) -> Scene {
        if self.state().mvm.is_some() { self.mvm_scoreboard() } else { self.casual_scoreboard() }
    }

    fn player(&self) -> (Class, Team) {
        let class = self.live.local().and_then(|local| class_of(local.cls)).unwrap_or(Class::Scout);
        (class, if self.team() == TF_TEAM_BLUE { Team::Blue } else { Team::Red })
    }

    /// `CTFClientScoreBoardDialog`.
    pub fn casual_scoreboard(&self) -> Scene {
        let state = self.state();
        let source = self.live.source;
        let vars = scoreboard_vars(&self.live);
        let local = self.live.local();
        let gate = |file: &str, name: &str| {
            let name = name.to_lowercase();
            Some(match name.as_str() {
                _ if file != SCOREBOARD => return None,
                "localplayerduelstatspanel" | "mvmscoreboard" => false,
                "classimage" => local.is_some_and(|local| local.cls > 0 && local.team >= 2),
                _ if name.starts_with("buttonlegend") || name.contains("mannvsmachine") => false,
                _ => return None,
            })
        };
        let limited = state.round.map_time_left.unwrap_or(0.0) >= 1.0;
        let ink = row_color(self.team()).map(|ink| [ink.r, ink.g, ink.b, 255.0].map(show).join(" "));
        let set = |file: &str, path: &[String]| {
            let name = path.last().filter(|_| file == SCOREBOARD)?.to_lowercase();
            // The player's name and the line under it are in his team's colour, and what he has done is green
            // (`UpdatePlayerDetails`).
            match (name.as_str(), &ink) {
                ("servertimeleftvalue", _) => {
                    let font = if limited { "ScoreboardMediumSmall" } else { "ScoreboardVerySmall" };
                    return Some(vec![("font", font.to_owned())]);
                }
                ("playernamelabel", Some(ink)) => return Some(vec![("fgcolor_override", ink.clone())]),
                ("horizontalline", Some(ink)) => return Some(vec![("fillcolor", ink.clone())]),
                _ => {}
            }
            let stat = match name.as_str() {
                "domination" => "dominations",
                "invuln" => "invulns",
                "kills" | "deaths" | "assists" | "destruction" | "captures" | "defenses" | "revenge" | "healing"
                | "teleports" | "headshots" | "backstabs" | "bonus" | "support" | "damage" => &name,
                _ => return self.portrait(&name),
            };
            if !path.iter().any(|name| name.eq_ignore_ascii_case("localplayerstatspanel")) {
                return self.portrait(&name);
            }
            let some = vars.get(stat).and_then(|value| tf2_hud::js::number(value)).is_some_and(|n| n > 0.0);
            let color = if some { "0 255 0 255" } else { "255 255 255 255" };
            Some(vec![("fgcolor_override", color.to_owned())])
        };
        let mut scene = self.build(SCOREBOARD, &vars, self.player(), false, (&gate, &set, &|_, _| Vec::new()));
        let doc = (source.read)(SCOREBOARD).map(read_cached);
        let first = doc.as_ref().and_then(|doc| doc.block()?.live(source.env).find(Node::is_block));
        let reading = Reading { env: source.env, minmode: source.minmode };
        let dialog = first.map(|first| Props::of(first, reading)).unwrap_or_default();
        self.with_rows(&mut scene, |list, name| {
            if !list.control.eq_ignore_ascii_case("sectionedlistpanel") || list.file != SCOREBOARD {
                return None;
            }
            let small = name.to_lowercase();
            let team = if small.starts_with("blue") {
                TF_TEAM_BLUE
            } else if small.starts_with("red") {
                TF_TEAM_RED
            } else {
                return None;
            };
            Some(self.rows(list, team, &dialog, &block(source, SCOREBOARD, name).unwrap_or_default()))
        });
        scene
    }

    /// The rows that the game puts into a list go after it, and their pictures to those of the scene.
    fn with_rows(&self, scene: &mut Scene, rows: impl Fn(&Panel, &str) -> Option<Vec<Panel>>) {
        let mut images: Named<()> = scene.images.drain(..).map(|image| (image, ())).collect();
        let mut nodes = Vec::with_capacity(scene.nodes.len());
        for panel in scene.nodes.drain(..) {
            let name = panel.key_path.last().cloned().unwrap_or_default();
            let made = if panel.shown { rows(&panel, &name) } else { None };
            nodes.push(panel);
            for op in made.iter().flatten().flat_map(|row| &row.ops) {
                if let Op::Image(op) = op {
                    images.set(op.path.as_str(), ());
                }
            }
            nodes.extend(made.into_iter().flatten());
        }
        scene.nodes = nodes;
        scene.images = images.0.into_iter().map(|(image, ())| image).collect();
    }

    /// `UpdatePlayerDetails`.
    fn portrait(&self, name: &str) -> Option<Over> {
        let local = self.live.local().filter(|local| local.cls > 0 && name.eq_ignore_ascii_case("classimage"))?;
        Some(vec![("image", portrait(Some(local.cls), local.team))])
    }

    /// `InitPlayerList` and `UpdatePlayerList`: a place for a medal and a face, which nobody has here, the name, whom he
    /// dominates, the score, the class and the ping, as wide as the dialog says. The name has what is left.
    fn rows(&self, list: &Panel, team: i32, dialog: &Props, own: &Props) -> Vec<Panel> {
        /// `SectionedListPanel::COLUMN_DATA_INDENT` and `_GAP`, in pixels.
        const INDENT: f64 = 6.0;
        const GAP: f64 = 2.0;
        /// The pictures of the list are as high and as wide.
        const ICON: f64 = 13.0;
        const MOST_DOMINATED: f64 = 16.0;
        let source = self.live.source;
        let screen = self.live.screen;
        let scale = screen.scale();
        let brush = Brush::new(source, screen);
        let px = |key: &str, otherwise| (dialog.num(key, otherwise) * scale).trunc();
        let before = px("medal_column_width", 15.0) + px("avatar_width", 34.0) + px("spacer", 5.0);
        let streak = px("killstreak_width", 20.0) + px("killstreak_image_width", 20.0);
        let nemesis = px("nemesis_width", 20.0);
        let class_w = px("class_width", 20.0);
        let score_w = px("score_width", 35.0);
        let ping_w = px("ping_width", 23.0);
        let high = (own.num("linespacing", 18.0) * scale).trunc().max(1.0);
        let gap = (own.num("linegap", 0.0) * scale).trunc();
        let at = list.rect;
        let name_x = at.x + before;
        let taken = before + streak + 2.0 * nemesis + score_w + class_w + ping_w + px("spacer", 5.0);
        let name_w = (at.w - 2.0 * INDENT - taken).max(0.0);
        let face = plain(brush.face(Some("Default")));
        let ink = row_color(team).unwrap_or(TAN);
        let selected = source.scheme.color(Some("SectionedListPanel.OutOfFocusSelectedBgColor"));
        let selected = selected.unwrap_or(Rgba { a: 32.0, ..WHITE });
        let text = |rect: Rect, words: String, face: &Face, color: Rgba, align: Across| {
            Op::Text(TextOp { rect, text: words, color, face: face.clone(), align, ..TextOp::default() })
        };

        // The names of the columns, and a line under them.
        let head_face = match source.scheme.font(Some("DefaultVerySmall"), screen.h) {
            Some((font, px)) => Face { font_name: font.name.clone(), px, weight: font.weight, ..face.clone() },
            None => Face { font_name: "Verdana".into(), px: 9.0 * scale, weight: 0.0, ..face.clone() },
        };
        let head_h = round(head_face.px * 1.12) + 7.0;
        let head_y = at.y + 5.0;
        let score_x = name_x + name_w + streak + 2.0 * nemesis;
        let head = vec![
            text(
                Rect { x: name_x, y: head_y, w: name_w, h: head_h },
                self.live.say("TF_Scoreboard_Name", "Name", &[]),
                &head_face,
                WHITE,
                Across::Left,
            ),
            text(
                Rect { x: score_x - score_w, y: head_y, w: score_w * 2.0, h: head_h },
                self.live.say("TF_Scoreboard_Score", "Score", &[]),
                &head_face,
                WHITE,
                Across::Right,
            ),
            fill(Rect { x: at.x + 1.0, y: head_y + head_h - 2.0, w: (at.w - 2.0).max(0.0), h: 1.0 }, WHITE, 0.0),
        ];
        let part = |id: String, name: String, control: &str, rect: Rect, ops: Vec<Op>| {
            let mut key_path = list.key_path.clone();
            key_path.push(id.clone());
            Panel {
                id: [&list.id, "/", &id].concat(),
                key_path,
                name,
                control: control.to_owned(),
                rect,
                parent_id: Some(list.id.clone()),
                ops,
                ..list.clone()
            }
        };
        let rect = Rect { x: at.x, y: head_y, w: at.w, h: head_h };
        let mut out = vec![part("header".into(), "header".into(), "SectionedListPanelHeader", rect, head)];

        let clip = list.clip.map_or(at, |clip| both(clip, at));
        let sees_classes = self.team() == team || self.team() < 2;
        let mut rows: Vec<&ScoreRow> = self.state().scoreboard.iter().filter(|row| row.team == team).collect();
        // The one who came later first among equals (`TFPlayerSortFunc`).
        rows.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.id.cmp(&a.id)));
        for (place, row) in rows.into_iter().enumerate() {
            let y = head_y + head_h + place as f64 * (high + gap);
            let foot = at.y + at.h;
            if y >= foot {
                break;
            }
            let ink = match (row.dead, team, row.is_local) {
                (true, TF_TEAM_BLUE, false) => color(81, 97, 129),
                (true, TF_TEAM_BLUE, true) => color(123, 153, 187),
                (true, TF_TEAM_RED, false) => color(135, 83, 83),
                (true, TF_TEAM_RED, true) => color(182, 75, 75),
                _ => ink,
            };
            let mut ops = Vec::new();
            if row.is_local {
                ops.push(fill(Rect { y, h: high, ..at }, selected, 0.0));
            }
            let picture = |x: f64, w: f64, name: &str, align: Across| {
                let path = image_path(&["../hud/", name, if row.dead { "_d" } else { "" }].concat());
                let size = (ICON * scale).trunc();
                let h = size.min(high);
                let spare = match align {
                    Across::Left => 0.0,
                    Across::Center => (w - size) / 2.0,
                    Across::Right => w - size,
                };
                let rect = Rect { x: x + spare.trunc(), y: y + ((high - h) / 2.0).trunc(), w: size, h };
                image_op(picture_at(rect, path))
            };
            let mut x = name_x;
            let name_at = Rect { x, y, w: (name_w - GAP).max(0.0), h: high };
            ops.push(text(name_at, row.name.clone(), &face, ink, Across::Left));
            x += name_w + streak;
            let dominates = row.dominating.min(MOST_DOMINATED);
            if dominates > 0.0 {
                ops.push(picture(x, nemesis, &["leaderboard_dom", &show(dominates)].concat(), Across::Center));
            }
            x += nemesis;
            if row.nemesis {
                ops.push(picture(x, nemesis, "leaderboard_nemesis", Across::Center));
            } else if row.dominated {
                ops.push(picture(x, nemesis, "leaderboard_dominated", Across::Center));
            }
            x += nemesis;
            ops.push(text(Rect { x, y, w: score_w, h: high }, show(row.score), &face, ink, Across::Right));
            x += score_w;
            if !class_name(row.cls).is_empty() && (sees_classes || row.is_local) {
                ops.push(picture(x, class_w, &board_picture(row.cls), Across::Right));
            }
            x += class_w;
            // `tf_scoreboard_ping_as_text 0`: a bot's mark, or how good the way to him is.
            let ping = if row.bot {
                if team == TF_TEAM_RED { "bot_red" } else { "bot_blue" }
            } else if row.ping < 1.0 {
                ""
            } else if row.ping < 125.0 {
                "low"
            } else if row.ping < 200.0 {
                "med"
            } else if row.ping < 275.0 {
                "high"
            } else {
                "very_high"
            };
            if !ping.is_empty() {
                ops.push(picture(x, ping_w, &["scoreboard_ping_", ping].concat(), Across::Right));
            }
            let rect = Rect { x: at.x, y, w: at.w, h: high.min(foot - y) };
            let id = ["row", &row.id.to_string()].concat();
            let made = part(id, row.name.clone(), "SectionedListPanelRow", rect, ops);
            let clip = Some(clip);
            out.push(Panel { visible: true, is_frame: false, alpha: None, command: None, clip, ..made });
        }
        out
    }

    /// `CTFHudMannVsMachineScoreboard`: the same file with what it has for this, and the waves in it.
    pub fn mvm_scoreboard(&self) -> Scene {
        let live = &self.live;
        let source = live.source;
        let wave = Wave::new(*live, MVM_SCOREBOARD);
        let mut vars = scoreboard_vars(live);
        for (name, value) in wave.iter().flat_map(Wave::all_vars) {
            vars.set(name, value);
        }
        vars.set("popfile", live.say("TF_MVM_Challenge_CoalTown1", "Crash Course", &[]));
        vars.set("difficultyvalue", live.say("TF_MvM_Normal", "Normal", &[]));
        let gate = |file: &str, name: &str| {
            let name = name.to_lowercase();
            match file {
                SCOREBOARD if name == "mvmscoreboard" => Some(true),
                SCOREBOARD => {
                    (name == "localplayerduelstatspanel" || name.starts_with("buttonlegend")).then_some(false)
                }
                // Nobody counts what is in them.
                MVM_SCOREBOARD => (name == "creditstatscontainer").then_some(false),
                _ => wave.as_ref()?.gate(file, &name, file),
            }
        };
        let set = |file: &str, path: &[String]| {
            let name = path.last()?.to_lowercase();
            if file == SCOREBOARD { self.portrait(&name) } else { wave.as_ref()?.set(file, &name, file, "") }
        };
        let embeds = |file: &str, name: &str| {
            let name = name.to_lowercase();
            if file == SCOREBOARD && name == "mvmscoreboard" {
                return vec![embed(MVM_SCOREBOARD.to_owned(), Vec::new())];
            }
            wave.as_ref().and_then(|wave| wave.embeds(file, &name)).unwrap_or_default()
        };
        let mut scene = self.build(SCOREBOARD, &vars, self.player(), true, (&gate, &set, &embeds));
        let doc = (source.read)(MVM_SCOREBOARD).map(read_cached);
        let reading = Reading { env: source.env, minmode: source.minmode };
        let dialog = doc.as_ref().and_then(|doc| doc.block()).map(|top| Props::of(top, reading)).unwrap_or_default();
        let own = block(source, MVM_SCOREBOARD, "MvMPlayerList").unwrap_or_default();
        self.with_rows(&mut scene, |list, name| {
            name.eq_ignore_ascii_case("mvmplayerlist").then(|| self.mvm_rows(list, &dialog, &own))
        });
        scene
    }

    fn mvm_rows(&self, list: &Panel, dialog: &Props, own: &Props) -> Vec<Panel> {
        /// What a dead player's row has of its opacity.
        const DIM: f64 = 0.45;
        let live = &self.live;
        let scale = live.screen.scale();
        let brush = Brush::new(live.source, live.screen);
        let px = |key: &str, otherwise| (dialog.num(key, otherwise) * scale).trunc();
        let face = brush.face(Some(own.get("font").unwrap_or("ScoreboardSmall")));
        let face = Face { outline: false, dropshadow: false, ..plain(face) };
        let ink = live.source.scheme.color(own.get("fgcolor")).unwrap_or(TAN);
        let high = (own.num("linespacing", 22.0) * scale).trunc().max(1.0);
        let at = list.rect;
        let line = |y: f64, cells: [String; 8], row: Option<&ScoreRow>| {
            let dim = row.is_some_and(|row| row.dead);
            let ink = if dim { Rgba { a: round(ink.a * DIM), ..ink } } else { ink };
            let mut ops = Vec::new();
            if row.is_some_and(|row| row.is_local) {
                ops.push(fill(Rect { y, h: high, ..at }, Rgba { a: 200.0, ..color(46, 43, 42) }, 0.0));
            }
            let mut x = at.x
                + px("medal_width", 20.0)
                + px("medal_spacer_width", 4.0)
                + 32.0
                + px("spacer_width", 2.0);
            let class_w = px("class_width", 25.0);
            let stat = px("stat_width", 43.0);
            for (column, words) in cells.into_iter().enumerate() {
                let (w, align) = match column {
                    0 => (px("name_width", 94.0), Across::Left),
                    7 => (px("ping_width", 25.0), Across::Right),
                    _ => (stat, Across::Right),
                };
                if column == 7 {
                    x += stat;
                }
                let rect = Rect { x, y, w, h: high };
                let text = TextOp { rect, text: words, color: ink, face: face.clone(), align, ..TextOp::default() };
                ops.push(Op::Text(text));
                x += w;
                if column > 0 {
                    continue;
                }
                if let Some(row) = row.filter(|row| !class_name(row.cls).is_empty()) {
                    let size = class_w.min(high);
                    let rect = Rect {
                        x: x + (class_w - size) / 2.0,
                        y: y + (high - size) / 2.0,
                        w: size,
                        h: size,
                    };
                    let name = ["../hud/", &board_picture(row.cls), if dim { "_d" } else { "" }].concat();
                    ops.push(image_op(picture_at(rect, image_path(&name))));
                }
                x += class_w * 2.0;
            }
            ops
        };
        let part = |id: String, name: String, y: f64, ops: Vec<Op>| {
            let mut key_path = list.key_path.clone();
            key_path.push(id.clone());
            Panel {
                id: [&list.id, "/", &id].concat(),
                key_path,
                name,
                control: "SectionedListPanelRow".to_owned(),
                rect: Rect { x: at.x, y, w: at.w, h: high },
                is_frame: false,
                parent_id: Some(list.id.clone()),
                command: None,
                ops,
                ..list.clone()
            }
        };
        let head = [
            ("TF_Scoreboard_Name", "Name"),
            ("TF_Scoreboard_Score", "Score"),
            ("TF_MvMScoreboard_Damage", "Damage"),
            ("TF_MvMScoreboard_Tank", "Tank"),
            ("TF_MvMScoreboard_Healing", "Healing"),
            ("TF_MvMScoreboard_Support", "Support"),
            ("TF_MvMScoreboard_Money", "Credits"),
            ("TF_Scoreboard_Ping", "Ping"),
        ];
        let head = head.map(|(token, words)| live.say(token, words, &[]));
        let mut out = vec![part("header".into(), "header".into(), at.y, line(at.y, head, None))];
        let mut rows: Vec<&ScoreRow> =
            live.state.scoreboard.iter().filter(|row| row.team == TF_TEAM_RED).collect();
        rows.sort_by(|a, b| b.score.total_cmp(&a.score));
        for (place, row) in rows.into_iter().enumerate() {
            let y = at.y + (place as f64 + 1.0) * high;
            if y + high > at.y + at.h + 1.0 {
                break;
            }
            // Only the score is counted. The others are the wave's, and nobody has fought one yet.
            let none = || "0".to_owned();
            let credits = live.state.mvm.as_ref().filter(|_| row.is_local).map_or(0.0, |mvm| mvm.credits);
            let ping = if row.bot { live.say("TF_Scoreboard_Bot", "BOT", &[]) } else { show(row.ping) };
            let cells =
                [row.name.clone(), show(row.score), none(), none(), none(), none(), show(credits), ping];
            let id = ["row", &row.id.to_string()].concat();
            out.push(part(id, row.name.clone(), y, line(y, cells, Some(row))));
        }
        out
    }
}

/// A face as a list sets it: never leaning, and never with a line under it.
fn plain(face: Face) -> Face {
    Face { italic: false, underline: false, ..face }
}
/// `g_PR->GetTeamColor`.
fn row_color(team: i32) -> Option<Rgba> {
    match team {
        TF_TEAM_BLUE => Some(color(153, 204, 255)),
        TF_TEAM_RED => Some(color(255, 64, 64)),
        _ => None,
    }
}
fn board_picture(class: i32) -> String {
    ["leaderboard_class_", picture_name(Some(class))].concat()
}
/// `hud/class_demored`, below `materials/vgui/`.
fn portrait(class: ClassChoice, team: i32) -> String {
    let name = match class.map(class_name).unwrap_or_default() {
        "demoman" => "demo",
        "engineer" => "engi",
        name => name,
    };
    ["../hud/class_", name, if team == TF_TEAM_BLUE { "blue" } else { "red" }].concat()
}

/// What stands in for a class's button (`class_sel_sm_demo_red`) while its picture is missing: the portrait that every
/// HUD has.
pub fn stand_in(path: &str, team: i32) -> Option<String> {
    let name = path.rsplit_once("class_sel_sm_")?.1;
    let name = ["_inactive", "_red", "_blu"].iter().find_map(|end| name.strip_suffix(end))?;
    let class = ORDER.iter().find(|class| picture_name(Some(**class)) == name)?;
    Some(image_path(&portrait(Some(*class), team)))
}

/// The keys of the team menu as its file marks them. None are marked in a file that leaves the game's own, 1 to 4.
pub fn team_keys(source: &Source) -> Vec<(u32, TeamChoice)> {
    let mut out: Vec<(u32, TeamChoice)> = Vec::new();
    let doc = (source.read)(TEAM).map(read_cached);
    let Some(top) = doc.as_ref().and_then(|doc| doc.block()) else { return out };
    for button in top.live(source.env).filter(Node::is_block) {
        let own = Props::of(button, Reading { env: source.env, minmode: source.minmode });
        let does = own.get("command").and_then(action).filter(|_| own.bool("visible", true));
        if let (Some(Action::Team(team)), Some(key)) = (does, hotkey(&own))
            && !out.iter().any(|(had, _)| *had == key)
        {
            out.push((key, team));
        }
    }
    out
}

/// How long the map goes on, in words or alone (`UpdateServerTimeLeft`).
fn time_left(live: &Live, alone: bool) -> String {
    let say = |token: &str, words: &str, args: &[&str]| {
        let token = [token, if alone { "New" } else { "" }].concat();
        let words = if alone { words.to_owned() } else { ["Server map time left: ", words].concat() };
        live.say(&token, &words, args)
    };
    let Some(left) = live.state.round.map_time_left else {
        return say("Scoreboard_NoTimeLimit", "No time limit", &[]);
    };
    let t = left.floor();
    if t <= 0.0 {
        return if alone {
            live.say("Scoreboard_ChangeOnRoundEndNew", "Map change on round end...", &[])
        } else {
            let words = "(Map change on round end...) Server map time left: 00:00";
            live.say("Scoreboard_ChangeOnRoundEnd", words, &[])
        };
    }
    let two = |n: f64| [if n < 10.0 { "0" } else { "" }, &show(n)].concat();
    let (hours, minutes, seconds) = ((t / 3600.0).floor(), two((t % 3600.0 / 60.0).floor()), two(t % 60.0));
    if hours == 0.0 {
        return say("Scoreboard_TimeLeftNoHours", "%s1:%s2", &[&minutes, &seconds]);
    }
    say("Scoreboard_TimeLeft", "%s1:%s2:%s3", &[&show(hours), &minutes, &seconds])
}

/// `UpdateTeamInfo`, `UpdatePlayerDetails` and `UpdateSpectatorList`.
pub fn scoreboard_vars(live: &Live) -> Named<String> {
    let state = live.state;
    let round = &state.round;
    let rows = &state.scoreboard;
    let me = rows.iter().find(|row| row.is_local);
    let players = |team: i32| {
        let count = rows.iter().filter(|row| row.team == team).count();
        let (token, words) = if count == 1 {
            ("TF_ScoreBoard_Player", "%s1 player")
        } else {
            ("TF_ScoreBoard_Players", "%s1 players")
        };
        live.say(token, words, &[&count.to_string()])
    };
    let watchers: Vec<&str> = rows.iter().filter(|row| row.team < 2).map(|row| row.name.as_str()).collect();
    let (count, names) = (watchers.len().to_string(), watchers.join(", "));
    let watchers = match watchers.len() {
        0 => String::new(),
        1 => live.say("ScoreBoard_Spectator", "%s1 spectator: %s2", &[&count, &names]),
        _ => live.say("ScoreBoard_Spectators", "%s1 spectators: %s2", &[&count, &names]),
    };
    let points = |score: f64| {
        let (token, words) = if score == 1.0 {
            ("TF_ScoreBoard_Point", "%s1 point")
        } else {
            ("TF_ScoreBoard_Points", "%s1 points")
        };
        live.say(token, words, &[&show(score)])
    };
    let server = round.server.as_deref().filter(|name| !name.is_empty());
    let name = me.map(|me| &me.name).or_else(|| live.local().map(|local| &local.name));
    let of = |n: fn(&ScoreRow) -> f64| show(me.map_or(0.0, n));
    let stats = me.and_then(|me| me.stats).unwrap_or_default();
    let stat = |n: fn(&Stats) -> f64| show(n(&stats));
    [
        ("blueteamname", super::win::team_name(live, TF_TEAM_BLUE)),
        ("redteamname", super::win::team_name(live, TF_TEAM_RED)),
        ("blueteamscore", show(round.blue_score)),
        ("redteamscore", show(round.red_score)),
        ("blueteamplayercount", players(TF_TEAM_BLUE)),
        ("redteamplayercount", players(TF_TEAM_RED)),
        ("server", server.map(|name| live.say("Scoreboard_Server", "Server: %s1", &[name])).unwrap_or_default()),
        ("mapname", words::map_name(&round.map)),
        ("servertime", time_left(live, true)),
        ("servertimeleft", time_left(live, false)),
        ("gametype", String::new()),
        ("waitingtoplay", String::new()),
        ("spectators", watchers),
        ("playername", name.cloned().unwrap_or_default()),
        ("playerscore", me.map(|me| points(me.score)).unwrap_or_default()),
        ("kills", of(|row| row.kills)),
        ("deaths", of(|row| row.deaths)),
        ("assists", of(|row| row.assists)),
        ("destruction", stat(|own| own.destruction)),
        ("captures", stat(|own| own.captures)),
        ("defenses", stat(|own| own.defenses)),
        ("dominations", stat(|own| own.dominations)),
        ("revenge", stat(|own| own.revenge)),
        ("healing", stat(|own| own.healing)),
        ("invulns", stat(|own| own.invulns)),
        ("teleports", stat(|own| own.teleports)),
        ("headshots", stat(|own| own.headshots)),
        ("backstabs", stat(|own| own.backstabs)),
        ("bonus", stat(|own| own.bonus)),
        ("support", stat(|own| own.support)),
        ("damage", stat(|own| own.damage)),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}
