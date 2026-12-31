//! The loading screen: `CTFStatsSummaryPanel` with the map's card, its picture and who made it or who won most duels,
//! or for Mann vs. Machine the player's records. Over it is the engine's own loading box (`CLoadingDialog`), in the
//! corner at the bottom right. The names are samples.

use tf2_hud::js::round;
use tf2_hud::scene::{Op, Panel};

use crate::common::{Common, Fill, embed, from_mid, keys, props, rect};
use crate::dialog::{self, Dialog, Ink};
use crate::maps::Mode;
use crate::scene::{Action, Made, build, fill_op, is, targets};
use crate::stats;

const STATS: &str = "resource/ui/statsummary.res";
/// The same as a page of the character's screen.
pub(crate) const STATS_PAGE: &str = "resource/ui/statsummary_embedded.res";
const ROW: &str = "resource/ui/leaderboardentry.res";
const DIALOG: &str = "resource/loadingdialognobanner.res";
pub const FILES: [&str; 6] = [STATS, STATS_PAGE, ROW, DIALOG, dialog::SCHEME, dialog::SCHEME_BASE];

pub struct Loading<'a, 'h> {
    pub common: Common<'h>,
    /// The name of the map's file, when it is known.
    pub map: Option<&'a str>,
    pub title: &'a str,
    pub mode: Option<Mode>,
    /// A match of Mann vs. Machine.
    pub mvm: bool,
    /// How much is loaded, to 1, and what the box says it does.
    pub fraction: f64,
    pub stage: &'a str,
    /// Which tip, from 0 up to 1.
    pub pick: f64,
}

/// Names of TF2's own bots, and how many duels they won.
const DUELISTS: [(&str, u32); 10] = [
    ("Chucklenuts", 48_213),
    ("Crowbar", 41_960),
    ("Archimedes!", 38_474),
    ("Divide by Zero", 30_118),
    ("Hostage", 27_655),
    ("IvanTheSpaceBiker", 21_904),
    ("Nom Nom Nom", 19_387),
    ("Soulless", 17_240),
    ("Totally Not A Bot", 15_022),
    ("Zepheniah Mann", 12_896),
];

impl Loading<'_, '_> {
    /// None for a HUD without the screen's file.
    pub fn make(&self) -> Option<Made> {
        let Self { common, mvm, .. } = self;
        if !common.has(STATS) {
            return None;
        }
        let mut fill = Fill::default();
        let map = self.map.filter(|map| !map.is_empty()).map(str::to_lowercase);
        if *mvm {
            stats::fill(common, &mut fill, STATS, false, true);
        } else {
            fill.hide(STATS, &["StatData", "NextTipButton", "ResetStatsButton", "CloseButton", "Footer"]);
        }
        stats::fill_tip(common, &mut fill, STATS, self.pick);
        fill.hide(STATS, &["MainBackground", "ContributedLabel"]);
        fill.show(STATS, "MapInfo", true);
        fill.show(STATS, "InfoBG", !mvm);
        // Four by three, as the picture is, from the left edge.
        let image = if *mvm { "mvm_background_map" } else { "stamp_background_map" };
        fill.set(STATS, "Background", &keys!["image": image, "wide": "640"]);
        fill.show(STATS, "MapImage", map.is_some());
        if let Some(map) = &map {
            fill.set(STATS, "MapImage", &keys!["image": ["maps/menu_photos_", map].concat()]);
        }
        fill.var("maplabel", self.title);
        let kind = if *mvm {
            common.text("Gametype_MVM", "Mann vs. Machine")
        } else {
            self.mode.map(|mode| mode.about().name(common)).unwrap_or_default()
        };
        fill.var("maptype", kind);
        let authors = map.and_then(|map| common.strings.get(&[&map, "_authors"].concat()));
        self.fill_people(&mut fill, authors.filter(|authors| !mvm && !authors.is_empty()));

        let mut scene = build(common, &[STATS], &fill, None);
        if let Some(dialog) = self.dialog() {
            scene.nodes.extend(dialog.nodes);
            scene.images.extend(dialog.images);
        }
        let targets = targets(common, &scene, |panel, command| {
            (panel.file == DIALOG && command == "cancel").then(|| Action::Command(command.to_owned()))
        });
        Some(Made::new(scene, targets))
    }

    /// Who made a map of the community's and who gave for it, or else the winners of duels (`UpdateLeaderboard`).
    fn fill_people(&self, fill: &mut Fill, authors: Option<&String>) {
        let common = &self.common;
        let title = match authors {
            _ if self.mvm => String::new(),
            Some(_) => common.text("TF_MapAuthors_Community_Title", "A Community Map Made By"),
            None => common.text("TF_DuelLeaderboard_Title", "Top Duel Wins"),
        };
        fill.var("title", title);
        fill.var("authors", authors.cloned().unwrap_or_default());
        let donators = || common.with("TF_MapDonators_Title", "Supporters (%s1 Worldwide!)", &["1284"]);
        fill.var("map_leaderboard_title", authors.map(|_| donators()).unwrap_or_default());
        if self.mvm {
            return;
        }
        let of = |file: &str, path: &[&str]| common.block(&[file], path).map(|found| found.props).unwrap_or_default();
        let over = of(STATS, &["MapInfo", if authors.is_some() { "MapLeaderboardTitle" } else { "Title" }]);
        let x = common.units(common.screen.w) / 2.0 + from_mid(over.get("xpos")).unwrap_or(20.0);
        let y = over.num("ypos", 135.0) + over.num("tall", 30.0);
        let row = of(ROW, &["LeaderboardEntry"]);
        let (w, h) = (row.num("wide", 275.0), row.num("tall", 22.0));
        let entry = |(at, (name, wins)): (usize, &(&str, u32))| {
            let count = if authors.is_some() { round(f64::from(*wins) / 100.0) as u32 } else { *wins };
            let mut content = embed(ROW);
            content.at = Some(rect(x, y + at as f64 * h, w, h));
            let says = [&(at + 1).to_string(), ". ", name, " - ", &count.to_string()].concat();
            content.vars.set("username", says);
            // For the picture on Steam.
            let square = keys!["controlname": "EditablePanel", "bgcolor_override": "92 86 76 255"];
            content.panels.set("avatarimage", props(&square));
            content
        };
        let some = if authors.is_some() { 5 } else { DUELISTS.len() };
        fill.embed(STATS, "MapInfo", DUELISTS.iter().take(some).enumerate().map(entry).collect());
    }

    fn dialog(&self) -> Option<tf2_hud::scene::Scene> {
        /// How wide a part of `ProgressBar` is, and what is between two and around them.
        const PART: f64 = 8.0;
        const GAP: f64 = 4.0;
        /// How far the box is from the corner (`CLoadingDialog::PerformLayout`).
        const MARGIN: f64 = 10.0;
        let screen = self.common.screen;
        let set = [
            ("infolabel", keys!["labeltext": self.stage]),
            (
                "progress",
                keys![
                    "controlname": "EditablePanel", "border": "ButtonDepressedBorder",
                    "bgcolor_override": "ProgressBar.BgColor",
                ],
            ),
        ];
        let bar = |panel: &Panel, ink: &Ink| -> Vec<Op> {
            if !is(&panel.name, "progress") {
                return Vec::new();
            }
            let r = panel.rect;
            let all = (r.w / (GAP + PART)).floor();
            let color = ink.color("ProgressBar.FgColor");
            let part = |at: usize| {
                let x = r.x + GAP + at as f64 * (GAP + PART);
                fill_op(rect(x, r.y + GAP, PART, r.h - 2.0 * GAP), color)
            };
            (0..(all * self.fraction.clamp(0.0, 1.0)).floor() as usize).map(part).collect()
        };
        let dialog = Dialog {
            title: ("GameUI_Loading", "LOADING..."),
            place: Some(&|w, h| (screen.w - w - MARGIN, screen.h - h - MARGIN)),
            set: &set,
            extra: &bar,
        };
        dialog::build(&self.common, DIALOG, &dialog)
    }
}
