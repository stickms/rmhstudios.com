//! The dialogs of the menu behind Escape that are about the other players: Mute Players, Report Player and Vote Setup.
//! Here nobody hears of a report or a vote: the dialog does what TF2's does, and closes.

use serde::Serialize;
use tf2_hud::js::show;
use tf2_hud::props::Props;
use tf2_hud::scene::{Across, Face, Op, Panel, Scene, TEXT_KEY};
use tf2_hud::scheme::Rgba;

use crate::common::{Common, Fill, Keys, index, keys, rect, verb};
use crate::scene::{TAN_LIGHT, face, fill_op, line_op, seen};

const MUTE: &str = "resource/muteplayerdialog.res";
const REPORT: &str = "resource/reportplayerdialog.res";
const VOTE: &str = "resource/ui/votehud.res";
pub const FILES: [&str; 3] = [MUTE, REPORT, VOTE];

type Words = (&'static str, &'static str);

/// What is seen of a player.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub name: String,
    /// 2 is red and 3 is blue, as in the engine.
    pub team: i32,
    pub score: i32,
    pub bot: bool,
    pub is_local: bool,
}

/// A place in a list is that of [`listed`].
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum View {
    Mute {
        pick: usize,
        muted: Vec<usize>,
    },
    Report {
        pick: usize,
        reason: usize,
        /// The list of reasons is open.
        drop: bool,
    },
    Vote {
        issue: usize,
        /// Whom or what it is about. None until one is pressed.
        pick: Option<usize>,
        reason: usize,
        drop: bool,
    },
}

const REPORT_REASONS: [Words; 5] = [
    ("GameUI_ReportPlayer_Choose", "Choose a reason"),
    ("GameUI_ReportPlayer_Cheating", "Cheating"),
    ("GameUI_ReportPlayer_Idle", "Idling"),
    ("GameUI_ReportPlayer_Harassment", "Harassment"),
    ("GameUI_ReportPlayer_Griefing", "Griefing"),
];
const KICK_REASONS: [Words; 4] = [
    ("TF_VoteKickReason_Other", "No Reason Given"),
    ("TF_VoteKickReason_Cheating", "Player is Cheating"),
    ("TF_VoteKickReason_Idle", "Player is Idle"),
    ("TF_VoteKickReason_Scamming", "Player is Scamming"),
];

/// What a vote is about.
#[derive(Clone, Copy, PartialEq)]
enum About {
    Nothing,
    Player,
    Map,
}
const ISSUES: [(Words, About); 5] = [
    (("Vote_Kick", "Kick"), About::Player),
    (("Vote_RestartGame", "Restart Game"), About::Nothing),
    (("Vote_ChangeLevel", "Change Map"), About::Map),
    (("Vote_NextLevel", "Next Map"), About::Map),
    (("Vote_ScrambleTeams", "Scramble Teams"), About::Nothing),
];
const MAPS: [&str; 7] =
    ["cp_badlands", "cp_dustbowl", "ctf_2fort", "koth_harvest_final", "koth_viaduct", "pl_badwater", "pl_upward"];

fn about(issue: usize) -> About {
    ISSUES.get(issue).map_or(About::Nothing, |issue| issue.1)
}

/// What a press does to a dialog.
pub(crate) enum Step {
    To(View),
    Close,
}

impl View {
    /// The one that a command of the main menu opens.
    pub(crate) fn open(command: &str) -> Option<Self> {
        Some(match command {
            "openmuteplayerdialog" => Self::Mute { pick: 0, muted: Vec::new() },
            "openreportplayerdialog" => Self::Report { pick: 0, reason: 0, drop: false },
            "callvote" => Self::Vote { issue: 0, pick: None, reason: 0, drop: false },
            _ => return None,
        })
    }

    pub(crate) fn reasons(&self) -> &'static [Words] {
        match self {
            Self::Mute { .. } => &[],
            Self::Report { .. } => &REPORT_REASONS,
            Self::Vote { .. } => &KICK_REASONS,
        }
    }
    /// The words in the box of reasons.
    pub(crate) fn reason(&self) -> Option<Words> {
        let (Self::Report { reason, .. } | Self::Vote { reason, .. }) = self else { return None };
        self.reasons().get(*reason).copied()
    }
    pub(crate) fn is_dropped(&self) -> bool {
        matches!(self, Self::Report { drop: true, .. } | Self::Vote { drop: true, .. })
    }
    /// The panel of the box of reasons, in small letters.
    pub(crate) fn combo(&self) -> &'static str {
        if matches!(self, Self::Vote { .. }) { "combobox" } else { "reasonbox" }
    }
    pub(crate) fn file(&self) -> &'static str {
        match self {
            Self::Mute { .. } => MUTE,
            Self::Report { .. } => REPORT,
            Self::Vote { .. } => VOTE,
        }
    }
    /// Whether a row of the lists is the one that is picked, by its command.
    pub(crate) fn is_picked(&self, command: &str) -> Option<bool> {
        let (word, at) = verb(command);
        let at = index(at);
        match (word, self) {
            ("_issue", Self::Vote { issue, .. }) => Some(at == Some(*issue)),
            ("_player", Self::Vote { pick, .. }) => Some(pick.is_some() && at == *pick),
            ("_player", Self::Mute { pick, .. } | Self::Report { pick, .. }) => Some(at == Some(*pick)),
            _ => None,
        }
    }

    /// Whether the last button does something: the game has it grey otherwise.
    fn is_ready(&self) -> bool {
        match self {
            Self::Mute { .. } => true,
            Self::Report { reason, .. } => *reason > 0,
            Self::Vote { issue, pick, .. } => about(*issue) == About::Nothing || pick.is_some(),
        }
    }

    /// None for a command of nobody's.
    pub(crate) fn step(&self, command: &str) -> Option<Step> {
        let (word, raw) = verb(command);
        let n = index(raw).unwrap_or(0);
        let mut next = self.clone();
        if command == "back" && self.is_dropped() {
            if let Self::Report { drop, .. } | Self::Vote { drop, .. } = &mut next {
                *drop = false;
            }
            return Some(Step::To(next));
        }
        if matches!(command, "back" | "close") {
            return Some(Step::Close);
        }
        match (&mut next, word) {
            (Self::Mute { pick, .. } | Self::Report { pick, .. }, "_player") => *pick = n,
            (Self::Vote { pick, .. }, "_player") => *pick = Some(n),
            (Self::Mute { pick, muted }, _) if command == "mute" => {
                let had = muted.contains(pick);
                muted.retain(|one| one != pick);
                if !had {
                    muted.push(*pick);
                }
            }
            (Self::Report { drop, .. } | Self::Vote { drop, .. }, "_reason_open") => *drop = !*drop,
            (Self::Report { drop, reason, .. } | Self::Vote { drop, reason, .. }, "_reason") => {
                (*drop, *reason) = (false, n);
            }
            (Self::Vote { .. }, "_issue") => next = Self::Vote { issue: n, pick: None, reason: 0, drop: false },
            (Self::Report { .. }, _) if command == "report" => return Some(self.last()),
            (Self::Vote { .. }, _) if command == "callvote" => return Some(self.last()),
            _ => return None,
        }
        Some(Step::To(next))
    }
    fn last(&self) -> Step {
        if self.is_ready() { Step::Close } else { Step::To(self.clone()) }
    }

    /// Whom a dialog lists: never oneself, and to kick only one's own team.
    pub fn listed<'p>(&self, players: &'p [Player]) -> Vec<&'p Player> {
        let me = players.iter().find(|player| player.is_local);
        let mine = me.filter(|_| matches!(self, Self::Vote { .. })).map(|me| me.team);
        players.iter().filter(|player| !player.is_local && mine.is_none_or(|team| player.team == team)).collect()
    }
}

/// Those that are listed where there is no match.
fn samples() -> Vec<Player> {
    let sample = |name: &str, team, score| Player { name: name.to_owned(), team, score, bot: false, is_local: false };
    vec![sample("Saxton Hale", 2, 14), sample("Archimedes!", 3, 11)]
}

/// What the code of a dialog sets on its file.
pub(crate) fn fill(common: &Common, view: &View) -> Fill {
    let mut fill = Fill::default();
    let file = view.file();
    let unready = if view.is_ready() {
        Keys::new()
    } else {
        // A button that is not enabled.
        keys!["command": "", "fgcolor_override": "52 48 45 255", "defaultfgcolor_override": "52 48 45 255"]
    };
    let reason = view.reason().or(view.reasons().first().copied());
    let reason =
        reason.map(|(token, words)| vec![(TEXT_KEY, common.text(token, words)), ("command", "_reason_open".into())]);
    if let View::Vote { issue, .. } = view {
        let kick = about(*issue) == About::Player;
        fill.set(file, "VoteSetupDialog", &keys!["controlname": "EditablePanel"]);
        // The file's first block stands for its frame. Here that is the screen, with nothing of the block's own.
        fill.show(file, "VotePassed", true);
        let frame =
            keys!["controlname": "EditablePanel", "xpos": "0", "ypos": "0", "wide": "f0", "tall": "480", "border": ""];
        fill.set(file, "VotePassed", &frame);
        fill.hide(file, &["VoteActive", "CallVoteFailed", "VoteFailed", "PassedIcon", "PassedTitle", "PassedResult"]);
        fill.show(file, "ComboBox", kick);
        let label = if kick { common.text("TF_VoteKickReason", "Kick Reason:") } else { String::new() };
        fill.var("combo_label", label);
        fill.set(file, "ComboBox", &reason.unwrap_or_default());
        fill.set(file, "CallVoteButton", &unready);
        fill.set(file, "Button1", &keys!["labeltext": common.text("GameUI_Close", "Close")]);
        return fill;
    }
    let frame = keys!["controlname": "EditablePanel", "border": "FrameBorder", "bgcolor_override": "Frame.BgColor"];
    if let View::Mute { pick, muted } = view {
        fill.set(file, "MutePlayerDialog", &frame);
        let words = if muted.contains(pick) {
            common.text("GameUI_UnmuteIngameVoice", "Unmute in-game voice")
        } else {
            common.text("GameUI_MuteIngameVoice", "Mute in-game voice")
        };
        fill.set(file, "MuteButton", &keys!["labeltext": words]);
    } else {
        fill.set(file, "ReportPlayerDialog", &frame);
        let mut button = keys!["labeltext": common.text("GameUI_ReportPlayer", "Report Player")];
        button.extend(unready);
        fill.set(file, "ReportButton", &button);
        fill.set(file, "ReasonBox", &reason.unwrap_or_default());
    }
    fill
}

struct Cell {
    words: String,
    x: f64,
    w: f64,
    center: bool,
    color: Option<Rgba>,
}

struct Row {
    cells: Vec<Cell>,
    /// None is the head of the list.
    command: Option<String>,
    on: bool,
}

/// How the rows of a list look.
struct Look<'a> {
    font: &'a str,
    head: &'a str,
    head_color: Rgba,
    tall: f64,
}

/// The rows of a list as panels, so that each can be pressed. The first is its head.
fn rows(common: &Common, list: &Panel, look: &Look, all: Vec<Row>) -> Vec<Panel> {
    let color = |name: &str| common.scheme.color(Some(name)).unwrap_or(Rgba { r: 255.0, g: 255.0, b: 255.0, a: 255.0 });
    let place = list.rect;
    let fits = |(at, _): &(usize, Row)| (*at + 1) as f64 * look.tall <= place.h;
    let make = |(at, row): (usize, Row)| {
        let own = rect(place.x, place.y + at as f64 * look.tall, place.w, look.tall);
        let id = [&list.id, "~row", &at.to_string()].concat();
        let hot = row.command.is_some() && common.hover == Some(&id);
        let mut ops = Vec::new();
        if row.on || hot {
            let name =
                if row.on { "ListPanel.SelectedBgColor" } else { "SectionedListPanel.OutOfFocusSelectedBgColor" };
            ops.push(fill_op(own, color(name)));
        }
        let font = if at > 0 { look.font } else { look.head };
        let face: Face = face(common.scheme, &[font, "Default"], common.screen.h, ("Tahoma", 16.0, 400.0));
        for cell in row.cells {
            let ink = match cell.color {
                _ if at == 0 => look.head_color,
                _ if row.on => color("ListPanel.SelectedTextColor"),
                Some(own) => own,
                None => color("TanLight"),
            };
            let mut line = line_op(rect(place.x + cell.x, own.y, cell.w, own.h), cell.words, ink, face.clone());
            if cell.center {
                line.align = Across::Center;
            }
            ops.push(Op::Text(line));
        }
        Panel {
            id,
            name: ["Row", &at.to_string()].concat(),
            control: "Label".into(),
            rect: own,
            ops,
            command: row.command,
            z: list.z + 1.0,
            parent_id: Some(list.id.clone()),
            ..list.clone()
        }
    };
    all.into_iter().enumerate().filter(fits).map(make).collect()
}

/// Puts the lists and the title that `Frame` writes over the scene of a dialog's file.
pub(crate) fn with_lists(common: &Common, view: &View, scene: &mut Scene, players: Option<&[Player]>) {
    let samples = samples();
    let others = view.listed(players.unwrap_or(&samples));
    let over = match view {
        View::Vote { issue, pick, .. } => vote_lists(common, scene, *issue, *pick, &others),
        _ => player_list(common, scene, view, &others),
    };
    if !matches!(view, View::Vote { .. }) {
        title(common, scene, matches!(view, View::Mute { .. }));
    }
    scene.nodes.extend(over);
}

fn color(common: &Common, name: &str, otherwise: &str) -> Rgba {
    let found = common.scheme.color(Some(name)).or_else(|| common.scheme.color(Some(otherwise)));
    found.unwrap_or(TAN_LIGHT)
}

fn vote_lists(common: &Common, scene: &Scene, issue: usize, pick: Option<usize>, others: &[&Player]) -> Vec<Panel> {
    let scale = common.scale();
    let own = common.props(VOTE, "VoteSetupDialog").unwrap_or_default();
    let list = common.props(VOTE, "VoteSetupList").unwrap_or_default();
    let look = Look {
        font: own.get("issue_font").unwrap_or("ItemFontNameSmall"),
        head: own.get("header_font").unwrap_or("ItemFontNameLarge"),
        head_color: color(common, own.get("header_fgcolor").unwrap_or("Orange"), "TanLight"),
        tall: list.num("linespacing", 16.0) * scale,
    };
    let ink = Some(color(common, own.get("issue_fgcolor").unwrap_or("TanLight"), "TanLight"));
    let row = |words: String, (x, w, center): (f64, f64, bool), command: Option<String>, on: bool| {
        let color = command.as_ref().and(ink);
        Row { cells: vec![Cell { words, x, w, center, color }], command, on }
    };
    let mut out = Vec::new();
    if let Some(panel) = seen(scene, "votesetuplist") {
        let at = (0.0, own.num("issue_width", 180.0) * scale, true);
        let mut all = vec![row(common.text("TF_Vote_Column_Issue", "Vote Issue"), at, None, false)];
        for (n, ((token, words), _)) in ISSUES.iter().enumerate() {
            let command = ["_issue ", &n.to_string()].concat();
            all.push(row(common.text(token, words), at, Some(command), n == issue));
        }
        out.extend(rows(common, panel, &look, all));
    }
    if let Some(panel) = seen(scene, "voteparameterlist") {
        let x = 21.0 * scale;
        let at = (x, panel.rect.w - x * 2.0, false);
        let names: Vec<&str> = match about(issue) {
            About::Player => others.iter().map(|player| player.name.as_str()).collect(),
            About::Map => MAPS.into(),
            About::Nothing => Vec::new(),
        };
        let mut all = vec![row(common.text("TF_Vote_Column_Name", "Vote Target"), at, None, false)];
        for (n, name) in names.into_iter().enumerate() {
            let command = ["_player ", &n.to_string()].concat();
            all.push(row(name.to_owned(), at, Some(command), pick == Some(n)));
        }
        out.extend(rows(common, panel, &look, all));
    }
    out
}

fn player_list(common: &Common, scene: &Scene, view: &View, others: &[&Player]) -> Vec<Panel> {
    let Some(panel) = seen(scene, "playerlist") else { return Vec::new() };
    let (pick, muted) = match view {
        View::Mute { pick, muted } => (*pick, Some(muted)),
        View::Report { pick, .. } => (*pick, None),
        View::Vote { .. } => return Vec::new(),
    };
    let name = if muted.is_some() { "MutePlayerDialog" } else { "ReportPlayerDialog" };
    let own: Props = common.props(view.file(), name).unwrap_or_default();
    let of = |key: &str, otherwise: f64| own.num(key, otherwise) * common.scale();
    let start = of("medal_width", 20.0) + of("avatar_width", 65.0);
    let (score, time) = (of("score_width", 50.0), of("time_width", 75.0));
    let status = if muted.is_some() { of("status_width", 125.0) } else { 0.0 };
    let wide = panel.rect.w - start - score - time - status;
    let columns =
        [(start, wide), (start + wide, score), (start + wide + score, time), (start + wide + score + time, status)];
    let cells = |words: [String; 4], color: Option<Rgba>| -> Vec<Cell> {
        let all = words.into_iter().zip(columns).filter(|(words, _)| !words.is_empty());
        all.map(|(words, (x, w))| Cell { words, x, w, center: false, color }).collect()
    };
    let head = [
        common.text("TF_Scoreboard_Name", "Name"),
        common.text("TF_Scoreboard_Score", "Score"),
        common.text("TF_Connected", "Connected"),
        String::new(),
    ];
    let mut all = vec![Row { cells: cells(head, None), command: None, on: false }];
    for (at, player) in others.iter().enumerate() {
        let is_muted = muted.is_some_and(|muted| muted.contains(&at));
        let words = [
            player.name.clone(),
            show(player.score.into()),
            if player.bot { common.text("TF_Scoreboard_Bot", "BOT") } else { "12:34".into() },
            if is_muted { common.text("TF_Muted", "Muted") } else { String::new() },
        ];
        let team = match player.team {
            2 => "TeamRed",
            3 => "TeamBlue",
            _ => "TanLight",
        };
        all.push(Row {
            cells: cells(words, Some(color(common, team, "TanLight"))),
            command: Some(["_player ", &at.to_string()].concat()),
            on: at == pick,
        });
    }
    let look = Look {
        font: "Default",
        head: "Default",
        head_color: color(common, "ListPanel.TextColor", "Orange"),
        tall: 20.0 * common.scale(),
    };
    rows(common, panel, &look, all)
}

fn title(common: &Common, scene: &mut Scene, mute: bool) {
    let Some(frame) = scene.nodes.iter_mut().find(|panel| panel.shown && panel.is_frame) else { return };
    let words = if mute {
        common.text("TF_MutePlayerCaps", "MUTE PLAYER")
    } else {
        common.text("GameUI_ReportPlayerCaps", "REPORT PLAYER")
    };
    let scale = common.scale();
    let font = common.scheme.base.get("frametitlebar.font").map_or("DefaultLarge", String::as_str);
    let face = face(common.scheme, &[font], common.screen.h, ("TF2 Build", 24.0, 500.0));
    let r = frame.rect;
    let place = rect(r.x + 28.0 * scale, r.y + 9.0 * scale, r.w - 56.0 * scale, 24.0 * scale);
    let mut line = line_op(place, words, color(common, "FrameTitleBar.TextColor", "Orange"), face);
    line.valign = tf2_hud::scene::Down::Top;
    frame.ops.push(Op::Text(line));
}
