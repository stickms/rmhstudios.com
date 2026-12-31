//! The card at the end of a round (`CTFWinPanel`): who won and why, who took the last point, the scores, which go up
//! two seconds in, and the three best of those who won.

use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::show;

use super::match_bar::shown_scores;
use super::{Live, Over, Part, words};
use crate::hud::state::{Mode, Win};

pub const FILE: &str = "resource/ui/winpanel.res";

// `WINREASON_*`.
const POINTS: i32 = 1;
const DEAD: i32 = 2;
const FLAGS: i32 = 3;
const DEFENDED: i32 = 4;
const STALEMATE: i32 = 5;

pub fn team_name(live: &Live, team: i32) -> String {
    let (token, name) = if team == TF_TEAM_BLUE { ("TF_BlueTeam_Name", "BLU") } else { ("TF_RedTeam_Name", "RED") };
    live.say(token, name, &[])
}

pub struct WinPanel<'a> {
    live: Live<'a>,
    win: Option<&'a Win>,
}

impl<'a> WinPanel<'a> {
    pub fn new(live: Live<'a>) -> Self {
        Self { live, win: live.state.round.win.as_ref() }
    }
    pub fn on(&self) -> Option<&'static str> {
        self.win.map(|_| FILE)
    }

    fn title(&self, win: &Win) -> String {
        if win.team == 0 {
            return self.live.say("Winpanel_Stalemate", "STALEMATE!", &[]);
        }
        let (token, words) = if win.round_complete {
            ("Winpanel_TeamWins", "%s1 %s2 WINS!")
        } else if win.reason == DEFENDED {
            ("Winpanel_TeamDefends", "%s1 %s2 DEFENDS!")
        } else {
            ("Winpanel_TeamAdvances", "%s1 %s2 SEIZES AREA")
        };
        let team = self.live.say("Winpanel_Team1", "TEAM", &[]);
        self.live.say(token, words, &[&team_name(&self.live, win.team), &team])
    }

    fn reason(&self, win: &Win) -> String {
        let round = &self.live.state.round;
        let (token, words) = match win.reason {
            POINTS if round.payloads.len() > 1 && win.rounds_remaining == 0.0 => {
                ("Winreason_PayloadRace", "%s1 won the payload race")
            }
            POINTS => ("Winreason_AllPointsCaptured", "%s1 captured all control points"),
            DEAD if round.mode == Mode::Arena => ("Winreason_Arena", "%s1 killed all opponents"),
            DEAD => ("Winreason_OpponentsDead", "%s1 killed all opponents during sudden death"),
            FLAGS if round.flag_cap_limit == 1.0 => {
                ("Winreason_FlagCaptureLimit_One", "%s1 captured the enemy intelligence %s2 time")
            }
            FLAGS => ("Winreason_FlagCaptureLimit", "%s1 captured the enemy intelligence %s2 times"),
            DEFENDED => ("Winreason_DefendedUntilTimeLimit", "%s1 successfully defended until time ran out"),
            STALEMATE => ("Winreason_Stalemate", "You're all losers"),
            6 => ("Winreason_TimeLimit", "%s1 had more points when the time limit was reached"),
            7 => ("Winreason_WinLimit", "%s1 had more points when the win limit was reached"),
            8 => ("Winreason_WinDiffLimit", "%s1 was ahead by the required difference to win"),
            _ => return String::new(),
        };
        let team = if win.team == 0 { String::new() } else { team_name(&self.live, win.team) };
        self.live.say(token, words, &[&team, &show(round.flag_cap_limit)])
    }

    fn details(&self, win: &Win) -> String {
        if !win.round_complete && win.reason != STALEMATE {
            let left = win.rounds_remaining;
            let (token, words) = if left == 1.0 {
                ("Winpanel_CapturePointRemaining", "%s1 more area to win")
            } else {
                ("Winpanel_CapturePointsRemaining", "%s1 more areas to win")
            };
            self.live.say(token, words, &[&show(left)])
        } else if matches!(win.reason, POINTS | FLAGS) && !win.cappers.is_empty() {
            self.live.say("Winpanel_WinningCapture", "Winning capture: %s1", &[&win.cappers.join(", ")])
        } else {
            String::new()
        }
    }

    pub fn all_vars(&self) -> Vec<(&'static str, String)> {
        let Some(win) = self.win else { return Vec::new() };
        let live = &self.live;
        let title = self.title(win);
        // A part of the map goes in the smaller label.
        let (winning, advancing) = if win.round_complete { (title, String::new()) } else { (String::new(), title) };
        let (token, words) = match win.team {
            TF_TEAM_BLUE => ("Winpanel_BlueMVPs", "BLU Team MVPs:"),
            TF_TEAM_RED => ("Winpanel_RedMVPs", "RED Team MVPs:"),
            _ => ("Winpanel_TopPlayers", "Top Players:"),
        };
        let (red, blue) = shown_scores(live.state);
        vec![
            ("winningteamlabel", winning),
            ("advancingteamlabel", advancing),
            ("winreasonlabel", self.reason(win)),
            ("detailslabel", self.details(win)),
            ("topplayerslabel", live.say(token, words, &[])),
            ("redteamname", team_name(live, TF_TEAM_RED)),
            ("blueteamname", team_name(live, TF_TEAM_BLUE)),
            ("redteamscore", show(red)),
            ("blueteamscore", show(blue)),
        ]
    }
}

/// `player2name`: the place from 1, and what of him.
fn row(name: &str) -> Option<(usize, &str)> {
    let rest = name.strip_prefix("player")?;
    let place = rest.bytes().next().filter(u8::is_ascii_digit)? - b'0';
    Some((usize::from(place), &rest[1..]))
}

impl Part for WinPanel<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        let win = self.win.filter(|_| file == FILE)?;
        if name == "teamscorespanel" {
            return Some(win.round_complete);
        }
        if let Some((place, what)) = row(name) {
            return Some(!what.starts_with("badge") && place <= win.top.len());
        }
        // Nobody counts streaks here, and the faces of captains are for tournaments.
        let streak =
            name.strip_prefix("killstreakplayer").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
        (streak || name.starts_with("redleaderavatar") || name.starts_with("blueleaderavatar")).then_some(false)
    }

    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        let win = self.win.filter(|_| file == FILE)?;
        let border = |name: &str| Some(vec![("border", name.to_owned())]);
        let (red, blue) = ("TFFatLineBorderRedBG", "TFFatLineBorderBlueBG");
        match name {
            "winpanelbgborder" if win.team == TF_TEAM_RED => return border(red),
            "winpanelbgborder" if win.team == TF_TEAM_BLUE => return border(blue),
            "winpanelbgborder" => return border("TFFatLineBorder"),
            "bluescorebg" => return border(blue),
            "redscorebg" => return border(red),
            _ => {}
        }
        let (place, what) = row(name)?;
        let player = win.top.get(place.checked_sub(1)?)?;
        let text = match what {
            "name" => player.name.clone(),
            "score" => show(player.score),
            "class" => words::class(player.cls).map_or(String::new(), |(token, name)| self.live.say(token, name, &[])),
            _ => return None,
        };
        // `COLOR_RED` and `COLOR_BLUE`.
        let color = if player.team == TF_TEAM_BLUE { "153 204 255 255" } else { "255 64 64 255" };
        Some(vec![("labeltext", text), ("fgcolor", color.into()), ("fgcolor_override", color.into())])
    }
}
