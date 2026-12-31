//! A player's rank as the menus show it (`CPvPRankPanel`, `CTFBadgePanel`): the badge, a model whose parts say the
//! level, and the bar of experience. The player is a sample.

use serde::Serialize;
use tf2_hud::js::Named;
use tf2_hud::scene::{Op, Scene, image_path};
use tf2_hud::scheme::Rgba;

use crate::common::{Common, Fill, at, embed, keys, props, rect, yes};
use crate::scene::{fill_op, is, key_of};

const CASUAL: &str = "resource/ui/pvpcasualrankpanel.res";
const COMPETITIVE: &str = "resource/ui/pvpcomprankpanel.res";
const BASE: &str = "resource/ui/pvprankpanel.res";
pub const BADGE: &str = "resource/ui/badgepanel.res";
pub const FILES: [&str; 4] = [CASUAL, COMPETITIVE, BASE, BADGE];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rank {
    #[default]
    Casual,
    Competitive,
}

const LEVEL: i32 = 27;
/// What the player has, and what this level and the next one begin at: 1250 to a level.
const XP: [f64; 3] = [20_625.0, 20_000.0, 21_250.0];
/// The fifth of 13, half way through its fifty points.
const COMPETITIVE_LEVEL: i32 = 5;
const COMPETITIVE_XP: &str = "1475";

/// What a panel with a model shows, over what its file says.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Show {
    pub model: &'static str,
    pub skin: i32,
    pub bodygroups: Named<i32>,
    /// An animation, by the file's name for it. Another number plays it again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play: Option<Play>,
    /// The flat picture for when the model is not to be had, and how much of the panel's height it takes.
    pub fallback: Fallback,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Play {
    pub name: String,
    pub at: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fallback {
    pub image: String,
    pub tall: f64,
}

fn show(model: &'static str, skin: i32, parts: &[(&str, i32)], picture: i32) -> Show {
    let number = picture.to_string();
    let image = ["competitive/competitive_badge_rank", &"0".repeat(3_usize.saturating_sub(number.len())), &number];
    Show {
        model,
        skin,
        bodygroups: parts.iter().map(|(name, at)| ((*name).to_owned(), *at)).collect(),
        play: None,
        fallback: Fallback { image: image_path(&image.concat()), tall: 0.5 },
    }
}

/// The badge of a Casual level (`CCasualBadge::SetupBadgePanel`): another metal every 25 levels, bullets, plates and a
/// banner every five of those, and a star for each.
pub fn casual_badge(level: i32) -> Show {
    let level = (level - 1).max(0);
    let (bullets, plates, banner) = match level / 5 % 5 {
        0 => (0, 0, 0),
        1 => (1, 0, 0),
        2 => (2, 1, 0),
        3 => (3, 2, 1),
        _ => (4, 3, 1),
    };
    let parts = [("bullets", bullets), ("plates", plates), ("banner", banner), ("stars", level % 5 + 1), ("logo", 0)];
    show("models/vgui/12v12_badge.mdl", level / 25, &parts, 2)
}

/// The badge of one of the 13 Competitive ranks (`CGlickoProgressionDesc::SetupBadgePanel`): in each three laurels come,
/// and then a star.
pub fn competitive_badge(level: i32) -> Show {
    let (at, top) = (level - 1, level == 13);
    let part = |is: bool| i32::from(top || is);
    let parts =
        [("main", 0), ("laurels", part(at % 3 > 0)), ("star", part(at % 3 == 2)), ("sparkle", part(false))];
    show("models/vgui/competitive_badge.mdl", at, &parts, level)
}

/// The sample player's.
pub fn badge(rank: Rank) -> Show {
    match rank {
        Rank::Casual => casual_badge(LEVEL),
        Rank::Competitive => competitive_badge(COMPETITIVE_LEVEL),
    }
}

/// Fills one rank panel of a file. Its block says which parts it shows.
pub(crate) fn fill(common: &Common, fill: &mut Fill, file: &str, name: &str, rank: Rank) {
    let Some(own) = common.props(file, name) else { return };
    let vars = match rank {
        Rank::Casual => {
            let xp = |n: f64| [&tf2_hud::js::show(n), " ", &common.text("TF_Units_XP", "xp")].concat();
            [
                ("desc1", common.text("TF_Matchmaking_HeaderCasual", "Casual")),
                ("desc2", common.with("TF_Competitive_LevelTier1", "Level: %s1", &[&LEVEL.to_string()])),
                ("current_xp", xp(XP[0])),
                ("next_level_xp", xp(XP[2])),
            ]
        }
        Rank::Competitive => [
            ("desc1", common.text("TF_Matchmaking_HeaderCompetitive", "Competitive")),
            ("desc2", common.text("TF_Competitive_Rank_5", "Contract Killer II")),
            ("current_xp", [COMPETITIVE_XP, " ", &common.text("TF_Units_MMR", "MMR")].concat()),
            ("next_level_xp", String::new()),
        ],
    };
    let vars = [("name", String::new())].into_iter().chain(vars).map(|(name, value)| (name.to_owned(), value));
    let mut content = embed(if rank == Rank::Casual { CASUAL } else { COMPETITIVE });
    content.vars = vars.collect();
    for (panel, key) in [
        ("bgpanel", "show_progress"),
        ("modelcontainer", "show_model"),
        ("namelabel", "show_name"),
        ("descline2", "show_type"),
    ] {
        content.panels.set(panel, props(&keys!["visible": yes(own.bool(key, true))]));
    }
    content.panels.set("rankmodel", props(&keys!["modelname": badge(rank).model]));
    fill.show(file, name, true);
    fill.embed(file, name, vec![content]);
    for file in [CASUAL, BASE] {
        fill.progress.insert(at(file, "ContinuousProgressBar"), (XP[0] - XP[1]) / (XP[2] - XP[1]));
    }
}

/// The bar has a mask of ten parts over it, of which `SetSegmentInfo( wide / 10 - 1, 2 )` draws the gaps alone.
pub(crate) fn segments(common: &Common, scene: &mut Scene) {
    for panel in scene.nodes.iter_mut().filter(|panel| panel.shown && is(&panel.control, "progressbar")) {
        let file = panel.file.to_lowercase();
        // `pvprankpanel.res`, `pvpcasualrankpanel.res` and any other between.
        let is_rank = file.split("pvp").skip(1).any(|rest| {
            rest.match_indices("rankpanel")
                .any(|(at, _)| rest[..at].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        });
        if !is_rank {
            continue;
        }
        let own = common.props(&panel.file, key_of(panel));
        let color = common.scheme.color(own.as_ref().and_then(|own| own.get("fgcolor_override")));
        let color = color.unwrap_or(Rgba { r: 20.0, g: 20.0, b: 20.0, a: 180.0 });
        let gap = (panel.rect.w / 10.0).trunc() - 1.0;
        let count = if gap > 0.0 { (panel.rect.w / (gap + 2.0)) as usize } else { 0 };
        let line = |at: usize| -> Op {
            let x = panel.rect.x + gap + at as f64 * (gap + 2.0);
            fill_op(rect(x, panel.rect.y, 2.0, panel.rect.h), color)
        };
        panel.ops = (0..count).map(line).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_says_the_level() {
        let part = |show: Show, name: &str| show.bodygroups.get(name).copied();
        assert_eq!((casual_badge(27).skin, part(casual_badge(27), "stars")), (1, Some(2)));
        assert_eq!((casual_badge(25).skin, part(casual_badge(25), "bullets")), (0, Some(4)));
        let top = |level| ["laurels", "star", "sparkle"].map(|name| part(competitive_badge(level), name).unwrap());
        assert_eq!([top(1), top(3), top(5), top(13)], [[0, 0, 0], [1, 1, 0], [1, 0, 0], [1, 1, 1]]);
        assert!(competitive_badge(13).fallback.image.ends_with("rank013"));
    }
}
