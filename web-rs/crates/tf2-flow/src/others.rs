//! The screens behind the main menu's small buttons, each from its own file: Contracts, Replays, the Workshop, and the
//! engine's dialogs, whose lists are filled with samples as their code fills them. What needs Steam or a server does
//! nothing.

use serde::Serialize;
use tf2_hud::scene::{Op, Panel, Scene};
use tf2_hud::scheme::Rgba;

use crate::common::{Common, Fill, Keys, keys, rect, yes};
use crate::dialog::{self, HIGH, Ink};
use crate::scene::{face, fill_op, is, line_op};

pub(crate) const CONTRACTS: &str = "resource/ui/econ/questmappanel.res";
pub(crate) const REPLAYS: &str = "resource/ui/replaybrowser/mainpanel.res";
pub(crate) const REPLAYS_PAGE: &str = "resource/ui/replaybrowser/basepage.res";
pub(crate) const WORKSHOP: &str = "resource/ui/steamworkshopdialog.res";
const ACHIEVEMENTS: &str = "resource/ui/achievementsdialog.res";
const COMMENTARY: &str = "resource/loadcommentarydialog.res";
const BUG: &str = "resource/buguipanel_public.res";
pub const FILES: [&str; 7] = [CONTRACTS, REPLAYS, REPLAYS_PAGE, WORKSHOP, ACHIEVEMENTS, COMMENTARY, BUG];

/// The three pages of the ConTracker. Past the first the game waits for Valve's item server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Contracts {
    Intro,
    Map,
    Store,
}

/// A dialog that vgui draws in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialog {
    Achievements,
    Commentary,
    Bug,
}

pub(crate) fn closes(command: &str) -> bool {
    matches!(command, "anim_close" | "close_quest_map" | "confirm")
}

/// The ConTracker switched on for the first time. Each of its three buttons shows its own page while the pointer is on
/// it. Past that there are the map and the rewards, of which without a server there is nothing but static
/// (`m_bMapLoaded`).
pub(crate) fn fill_contracts(hover: Option<&str>, page: Contracts) -> Fill {
    let mut fill = Fill::default();
    fill.set(CONTRACTS, "QuestMap", &keys!["visible": "1"]);
    let off = [
        "SelectedNodeInfoPanel",
        "QuestObjective",
        "RewardsShop",
        "BlackOverlay",
        "StaticBar1",
        "StaticBar2",
        "StaticOverlay",
    ];
    fill.hide(CONTRACTS, &off);
    fill.show(CONTRACTS, "DisconnetedContainer", page != Contracts::Intro);
    fill.show(CONTRACTS, "Introduction", page == Contracts::Intro);
    let hover = hover.unwrap_or_default().to_lowercase();
    let armed = hover.split("hoverbuttonstage").skip(1).find_map(|rest| rest.chars().next()?.to_digit(10)).unwrap_or(0);
    for at in 0..=3 {
        let number = at.to_string();
        if at > 0 {
            let button = keys!["controlname": "CExImageButton", "command": ["_stage ", &number].concat()];
            fill.set(CONTRACTS, &["HoverButtonStage", &number].concat(), &button);
        }
        fill.set(CONTRACTS, &["IntroStage", &number].concat(), &keys!["visible": yes(at == armed)]);
    }
    fill
}

/// What each of the two lists of `CReplayBrowserPanel` says when nothing is recorded.
pub(crate) fn no_replays(common: &Common) -> [String; 2] {
    let none = "CURRENTLY YOU HAVE NO REPLAYS.\nPRESS [ %s1 ] DURING A GAME TO CREATE ONE.";
    let no_movies =
        "CURRENTLY YOU HAVE NO SAVED MOVIES.\nYOU CAN SAVE REPLAYS INTO MOVIES AND SHARE THEM\nWITH YOUR FRIENDS.";
    [common.with("Replay_NoReplays", none, &["F6"]), common.text("Replay_NoMovies", no_movies)]
}

/// Earned ones first.
const SAMPLES: [(&str, &str, &str); 5] = [
    ("TF_GET_TURRETKILLS", "Sentry Gunner", "Accumulate 10 sentry gun kills with a single sentry."),
    ("TF_KILL_NEMESIS", "Nemesis", "Get five revenge kills."),
    ("TF_GET_CONSECUTIVEKILLS_NODEATHS", "Hard to Kill", "Get five kills in a row without dying."),
    ("TF_GET_HEALED_BYENEMY", "Master of Disguise", "Trick an opposing Medic into healing you."),
    ("TF_PLAY_GAME_EVERYCLASS", "Head of the Class", "Play a complete round with every class."),
];
const EARNED: usize = 3;

const fn grey(r: f64, g: f64, b: f64) -> Rgba {
    Rgba { r, g, b, a: 255.0 }
}

/// Paints inside a panel, in pixels from its corner.
struct Inside<'i> {
    panel: &'i Panel,
    ink: &'i Ink<'i>,
    ops: Vec<Op>,
}

impl Inside<'_> {
    fn fill(&mut self, [x, y, w, h]: [f64; 4], color: Rgba) {
        self.ops.push(fill_op(rect(self.panel.rect.x + x, self.panel.rect.y + y, w, h), color));
    }
    fn line(&mut self, [x, y, w, h]: [f64; 4], words: &str, font: &str, color: &str) {
        let place = rect(self.panel.rect.x + x, self.panel.rect.y + y, w, h);
        let face = face(self.ink.scheme, &[font, "Default"], HIGH, ("Tahoma", 16.0, 400.0));
        self.ops.push(Op::Text(line_op(place, words.to_owned(), self.ink.color(color), face)));
    }
}

fn achievements(common: &Common, inside: &mut Inside) {
    let (w, h) = (inside.panel.rect.w, inside.panel.rect.h);
    if is(&inside.panel.name, "achievement_pack_combo") {
        return inside.line([6.0, 0.0, w - 12.0, h], "Team Fortress 2 (3/35)", "Default", "ComboBox.TextColor");
    }
    if !is(&inside.panel.name, "listpanel_achievements") {
        return;
    }
    // `CAchievementDialogItemPanel` is 64 pixels high, and one that is earned is lighter.
    for (at, (key, name, about)) in SAMPLES.into_iter().enumerate() {
        let y = at as f64 * 65.0;
        if y + 64.0 > h {
            break;
        }
        let earned = at < EARNED;
        inside.fill([0.0, y, w - 6.0, 64.0], if earned { grey(78.0, 73.0, 67.0) } else { grey(52.0, 48.0, 45.0) });
        inside.fill([4.0, y + 4.0, 56.0, 56.0], grey(32.0, 32.0, 32.0));
        let name = common.text(&[key, "_NAME"].concat(), name);
        let about = common.text(&[key, "_DESC"].concat(), about);
        let color = if earned { "TanLight" } else { "Label.TextColor" };
        inside.line([70.0, y + 2.0, 400.0, 20.0], &name, "AchievementItemTitle", color);
        inside.line([71.0, y + 24.0, 490.0, 16.0], &about, "AchievementItemDescription", "Label.TextColor");
    }
}

fn commentary(inside: &mut Inside) {
    if !is(&inside.panel.name, "listpanel_commentary") {
        return;
    }
    let picked = inside.ink.color("ListPanel.SelectedBgColor");
    inside.fill([2.0, 2.0, inside.panel.rect.w - 4.0, 136.0], picked);
    for (y, map) in [(8.0, "Gravel Pit"), (148.0, "Well")] {
        inside.fill([8.0, y, 196.0, 116.0], grey(0.0, 0.0, 0.0));
        inside.line([216.0, y, 180.0, 24.0], map, "UiBold", "ListPanel.TextColor");
    }
}

/// None without its file.
pub(crate) fn build(common: &Common, which: Dialog) -> Option<Scene> {
    let field = || -> Keys {
        keys![
            "controlname": "EditablePanel", "border": "ButtonDepressedBorder", "bgcolor_override": "TextEntry.BgColor",
        ]
    };
    let (file, title, set) = match which {
        Dialog::Achievements => (
            ACHIEVEMENTS,
            ("GameUI_Achievements_Title", "My Achievements"),
            vec![
                ("achievement_pack_combo", field()),
                ("percentagebarbackground", keys!["visible": "1"]),
                ("percentagebar", keys!["visible": "1", "wide": "118"]),
                ("percentagetext", keys!["visible": "1", "labeltext": "105 / 520"]),
                ("listpanel_achievements", keys!["controlname": "EditablePanel"]),
            ],
        ),
        Dialog::Commentary => {
            let title = ("GameUI_LoadCommentary", "DEVELOPER COMMENTARY");
            (COMMENTARY, title, vec![("listpanel_commentary", field())])
        }
        Dialog::Bug => {
            let fields = ["bugtitle", "bugdescription", "bugemail", "bugreporttype"].map(|name| (name, field()));
            (BUG, ("", "BUG REPORTER"), fields.into())
        }
    };
    let extra = |panel: &Panel, ink: &Ink| {
        let mut inside = Inside { panel, ink, ops: Vec::new() };
        match which {
            Dialog::Achievements => achievements(common, &mut inside),
            Dialog::Commentary => commentary(&mut inside),
            Dialog::Bug => {}
        }
        inside.ops
    };
    dialog::build(common, file, &dialog::Dialog { title, place: None, set: &set, extra: &extra })
}
