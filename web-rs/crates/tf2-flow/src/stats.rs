//! The bars and records of `CTFStatsSummaryPanel`, as `tf_statsummary.cpp` fills them: on the loading screen of Mann
//! vs. Machine, and on the Stats page behind Items. The career is a sample.

use tf2_hud::js::{round, show};
use tf2_hud::scene::TEXT_KEY;

use crate::common::{Common, Fill, from_mid, keys, mid, num, yes};

/// A class: its name in the game's tokens, its English name, its most points and its hours.
type Career = (&'static str, &'static str, f64, f64);
/// By hours, as `CompareClassStats` sorts them.
const CAREER: [Career; 9] = [
    ("Soldier", "Soldier", 41.0, 64.2),
    ("Scout", "Scout", 37.0, 48.6),
    ("Medic", "Medic", 33.0, 39.1),
    ("Demoman", "Demoman", 44.0, 31.5),
    ("Engineer", "Engineer", 29.0, 27.8),
    ("Sniper", "Sniper", 24.0, 18.3),
    ("Pyro", "Pyro", 26.0, 15.9),
    ("HWGuy", "Heavy", 31.0, 12.4),
    ("Spy", "Spy", 18.0, 9.7),
];
const MOST_POINTS: f64 = 44.0;
const MOST_HOURS: f64 = 64.2;

/// A record (`g_PerClassStatDetails`): its token, its English, what it is, the class it was made as, and what it is in
/// Mann vs. Machine, which does not count them all.
type Record = (&'static str, &'static str, &'static str, &'static str, Option<&'static str>);
const RECORDS: [Record; 15] = [
    ("MostPoints", "Most points:", "44", "Demoman", Some("212")),
    ("MostKills", "Most kills:", "31", "Soldier", Some("187")),
    ("MostAssists", "Most assists:", "22", "Medic", Some("96")),
    ("MostCaptures", "Most captures:", "6", "Scout", None),
    ("MostDefenses", "Most defenses:", "9", "Pyro", Some("14")),
    ("MostDamage", "Most damage:", "7421", "Demoman", Some("98304")),
    ("MostDestruction", "Most destruction:", "12", "Demoman", None),
    ("MostDominations", "Most dominations:", "4", "Sniper", None),
    ("LongestLife", "Longest life:", "9m 42s", "Engineer", Some("21m 08s")),
    ("MostHealing", "Most healing:", "15230", "Medic", Some("20466")),
    ("MostInvulns", "Most invulns:", "8", "Medic", Some("11")),
    ("MostSentryKills", "Most kills by sentry:", "17", "Engineer", Some("143")),
    ("MostTeleports", "Most teleports:", "38", "Engineer", Some("52")),
    ("MostHeadshots", "Most headshots:", "14", "Sniper", Some("61")),
    ("MostBackstabs", "Most backstabs:", "11", "Spy", Some("73")),
];

/// `FormatSeconds`.
fn time(hours: f64) -> String {
    let minutes = round(hours * 60.0) as i64;
    [&(minutes / 60).to_string(), "h ", &(minutes % 60).to_string(), "m 0s"].concat()
}

pub(crate) fn fill(common: &Common, fill: &mut Fill, file: &str, interactive: bool, mvm: bool) {
    let own = |name: &str| common.block(&[file], &["StatData", name]).map(|found| found.props).unwrap_or_default();
    let px = common.units(1.0);
    let most = own("ClassBar1A").num("wide", 151.0);
    let start = |name: &str| from_mid(own(name).get("xpos")).unwrap_or(0.0);
    let (left, right) = (start("ClassBar1A"), start("ClassBar1B"));
    let gap = 4.0 * px;
    for (at, (token, name, points, hours)) in CAREER.into_iter().enumerate() {
        let n = (at + 1).to_string();
        fill.var(&["class", &n].concat(), common.text(&["TF_Class_Name_", token].concat(), name));
        let sides = [("A", show(points), points / MOST_POINTS), ("B", time(hours), hours / MOST_HOURS)];
        for (side, words, share) in sides {
            let label = ["ClassBarLabel", &n, side].concat();
            let font = common.font(own(&label).get("font").unwrap_or("ScoreboardVerySmall"));
            let w = font.map_or(20.0, |font| common.line(&words, font) * px);
            let bar = (most * share).max(px);
            // The words are in the bar when there is no room beside it.
            let beside = bar + w + gap <= most;
            let (x, words_x) = if side == "A" {
                let x = left + most - bar;
                (x, if beside { x - w - gap } else { x + gap })
            } else {
                (right, if beside { right + bar + gap } else { right + bar - w - gap })
            };
            let name = ["ClassBar", &n, side].concat();
            fill.set(file, &name, &keys!["xpos": mid(x), "wide": num(bar)]);
            fill.set(file, &label, &keys!["xpos": mid(words_x), "labeltext": words]);
        }
    }
    let class_name = |name: &str| {
        let found = CAREER.iter().find(|class| class.1 == name).unwrap_or(&CAREER[0]);
        common.text(&["TF_Class_Name_", found.0].concat(), found.1)
    };
    let kept = RECORDS.iter().filter_map(|(token, words, value, class, in_mvm)| {
        let value = if mvm { (*in_mvm)? } else { value };
        let label = common.text(&["TF_ClassRecord_", token].concat(), words);
        Some((label, common.with("StatSummary_ScoreAsClassFmt", "%s1 (as %s2)", &[value, &class_name(class)])))
    });
    let mut kept = kept.collect::<Vec<_>>().into_iter();
    for row in 1..=RECORDS.len() {
        let (label, value) = kept.next().unwrap_or_default();
        let row = ["classrecord", &row.to_string()].concat();
        fill.var(&[&row, "label"].concat(), label);
        fill.var(&[&row, "value"].concat(), value);
    }
    if mvm {
        fill.set(file, "RecordsLabel1", &keys!["labeltext": "#StatSummary_Label_BestMVMMoments"]);
    }
    fill.show(file, "StatData", true);
    for name in ["InteractiveHeaders", "NextTipButton", "ResetStatsButton"] {
        fill.show(file, name, interactive);
    }
    fill.show(file, "NonInteractiveHeaders", !interactive);
    // The footer is the Xbox's: the code of the PC makes no such panel.
    fill.hide(file, &["CloseButton", "Footer"]);
    for (name, token, words) in [
        ("BarChartComboA", "StatSummary_StatTitle_MostPoints", "Most points"),
        ("BarChartComboB", "StatSummary_StatTitle_TotalPlaytime", "Total playtime"),
        ("ClassCombo", "StatSummary_Label_AsAnyClass", "As any class:"),
    ] {
        fill.set(file, name, &vec![(TEXT_KEY, common.text(token, words))]);
    }
}

/// Of the classes as a tip's token numbers them, from 1 (`Tip_3_12`).
const TIP_CLASSES: [&str; 9] = ["scout", "sniper", "soldier", "demoman", "medic", "heavy", "pyro", "spy", "engineer"];

/// The class and the number of a tip's token.
fn tip(token: &str) -> Option<(usize, u32)> {
    let (class, at) = token.strip_prefix("tip_")?.split_once('_')?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if class.len() != 1 || !digits(at) {
        return None;
    }
    Some((class.parse().ok().filter(|class| *class > 0)?, at.parse().ok()?))
}

/// A tip and the picture of its class, by a number from 0 up to 1 (`CTFTips::GetRandomTip`).
pub(crate) fn fill_tip(common: &Common, fill: &mut Fill, file: &str, pick: f64) {
    // One that names a key (`%+attack%`) would be read with the sign for it.
    let all = common.strings.iter().filter(|(_, words)| !words.contains('%'));
    let mut tips: Vec<_> = all.filter_map(|(token, words)| Some((tip(token)?, words))).collect();
    tips.sort_unstable();
    let at = (pick * tips.len() as f64).floor().max(0.0) as usize % tips.len().max(1);
    let (class, words) = tips.get(at).map_or((0, ""), |((class, _), words)| (*class, words.as_str()));
    fill.var("tiptext", words);
    fill.show(file, "TipImage", class > 0);
    if let Some(class) = class.checked_sub(1).and_then(|at| TIP_CLASSES.get(at)) {
        let image = ["class_portraits/", class].concat();
        fill.set(file, "TipImage", &keys!["controlname": "ImagePanel", "image": image, "scaleimage": "1"]);
    }
    // Beside the picture (`PerformLayout`): `XRES(8)` is an eightieth of the screen's width.
    let image = common.block(&[file], &["TipImage"]).map(|found| found.props).unwrap_or_default();
    let x = from_mid(image.get("xpos")).unwrap_or(-285.0) + image.num("wide", 35.0);
    let beside = x + common.units(common.screen.w) / 80.0;
    fill.set(file, "TipText", &keys!["xpos": mid(beside), "visible": yes(!words.is_empty())]);
}
