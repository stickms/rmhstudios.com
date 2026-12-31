//! `CTFMatchmakingDashboard`: the bar on top with "Find a Game" and the way out, the queue that drops from it, the side
//! panels one over the other from the right edge, and "your match is ready".

use std::collections::HashSet;

use tf2_hud::js::{number, round};
use tf2_hud::layout::Rect;
use tf2_hud::scene::{Embed, Op, Panel as Node, RectOp, Scene};
use tf2_hud::scheme::Rgba;

use crate::common::{Common, Fill, at, embed, index, keys, num, off, props, rect, verb, yes};
use crate::explain::{self, Step, Tree};
use crate::flow::{self, AUTO_JOIN_SECONDS, CASUAL, Flow, Kind, MISSIONS, Panel, Row, TOURS};
use crate::maps::{self, Mode};
use crate::rank::{self, Rank};
use crate::scene::{Action, Made, Request, Scroll, build, fill_op, is, key_of, targets, text_op, tick_box};

const DASHBOARD: &str = "resource/ui/matchmakingdashboard.res";
const PARTY: &str = "resource/ui/dashboardpartymember.res";
const PLAYLIST: &str = "resource/ui/matchmakingplaylist.res";
const PLAYLIST_ENTRY: &str = "resource/ui/mainmenuplaylistentry.res";
const CASUAL_LIST: &str = "resource/ui/matchmakingcasualcriteria.res";
const CATEGORY: &str = "resource/ui/matchmakingcategorypanel.res";
const CATEGORY_MAP: &str = "resource/ui/matchmakingcategorymappanel.res";
const GROUP: &str = "resource/ui/matchmakinggrouppanel.res";
const MVM: &str = "resource/ui/mvmcriteria.res";
const FOUND: &str = "resource/ui/matchmakingdashboardpopup_newmatch.res";

pub const FILES: [&str; 14] = [
    DASHBOARD,
    Panel::Playlist.file(),
    Panel::Casual.file(),
    Panel::MvmModes.file(),
    Panel::Mvm.file(),
    PARTY,
    PLAYLIST,
    PLAYLIST_ENTRY,
    CASUAL_LIST,
    CATEGORY,
    CATEGORY_MAP,
    GROUP,
    MVM,
    FOUND,
];

/// How far a side panel looks out from under the next (`tf_mm_dashboard_slide_panel_step`).
const STEP: f64 = 20.0;

impl Panel {
    const fn file(self) -> &'static str {
        match self {
            Self::Playlist => "resource/ui/matchmakingdashboardplaylist.res",
            Self::Casual => "resource/ui/matchmakingdashboardcasualcriteria.res",
            Self::MvmModes => "resource/ui/matchmakingdashboardmvmmodeselect.res",
            Self::Mvm => "resource/ui/matchmakingdashboardmvmcriteria.res",
        }
    }
    fn frame(self) -> &'static str {
        match self {
            Self::Playlist => "ExpandableList",
            Self::Casual => "CasualCriteria",
            Self::MvmModes => "MVMModeSelect",
            Self::Mvm => "MVMCriteria",
        }
    }
}

pub struct Dashboard<'a, 'h> {
    pub common: Common<'h>,
    pub flow: &'a Flow,
    /// In seconds, by the clock that `flow` is stepped with.
    pub now: f64,
    /// Over a match.
    pub in_game: bool,
    /// Without its side panels: on a phone the page lists what is in them.
    pub bare: bool,
}

pub fn kind_name(common: &Common, kind: Kind) -> String {
    match kind {
        Kind::Mvm => common.text("MMenu_PlayList_MvM_Button", "Mann vs. Machine"),
        Kind::Casual => common.text("MMenu_PlayList_Casual_Button", "Casual"),
    }
}

impl Dashboard<'_, '_> {
    pub fn make(&self) -> Made {
        let Self { common, flow, in_game, .. } = self;
        let mut fill = Fill::default();
        let mut files = vec![DASHBOARD];
        let panels = if self.bare { &[][..] } else { &flow.panels };
        let top = panels.last().copied();

        fill.show(DASHBOARD, "QuitButton", !in_game);
        fill.show(DASHBOARD, "DisconnectButton", *in_game);
        fill.show(DASHBOARD, "ResumeButton", *in_game);
        fill.hide(DASHBOARD, &["JoinPartyLobbyContainer", "MultiQueuesManageButton"]);
        // `UpdateFindAGameButton`: away while a side panel is open.
        fill.show(DASHBOARD, "FindAGameButton", panels.is_empty());
        self.place_buttons(&mut fill);
        fill_party(&mut fill);
        fill.show(DASHBOARD, "QueueContainer", flow.queue.is_some());
        if let Some(queue) = flow.queue {
            fill.set(DASHBOARD, "QueueContainer", &keys!["ypos": "0"]);
            let what = kind_name(common, queue.kind);
            fill.var("queue_state", common.with("TF_MM_QueueState_Format", "Queued for %s1", &[&what]));
        }

        // `RepositionSidePanels`: the active one at the edge, and each under it a step further in.
        let mut edge = 0.0_f64;
        for (at, panel) in panels.iter().enumerate().rev() {
            let (file, frame) = (panel.file(), panel.frame());
            let wide = common.props(file, frame).map_or(270.0, |own| own.num("wide", 270.0));
            let x = edge.max(wide);
            edge = x + STEP;
            let on_top = at + 1 == panels.len();
            let dim = |alpha: &str| keys!["alpha": if on_top { "0" } else { alpha }];
            fill.set(file, frame, &keys!["xpos": ["r", &num(x)].concat()]);
            fill.set(file, "Shade", &dim("50"));
            fill.set(file, "InnerGradient", &dim("230"));
            fill.set(file, "OuterGradient", &dim("230"));
            fill.show(file, "ReturnButton", !on_top);
            match panel {
                Panel::Playlist => fill_playlist(common, &mut fill),
                Panel::Casual => self.fill_casual(&mut fill),
                Panel::MvmModes => {}
                Panel::Mvm => self.fill_mvm(&mut fill),
            }
            files.push(file);
        }
        // The Casual list's "?" opens the dashboard's own popups, over everything.
        let bubble = flow.help.filter(|_| top == Some(Panel::Casual));
        let bubble = bubble.and_then(|at| explain::fill(common, &mut fill, explain::GLOBAL, "CasualIntro", at));
        if bubble.is_some() {
            files.push(explain::GLOBAL);
        }
        if flow.found.is_some() {
            files.push(FOUND);
            self.fill_found(&mut fill);
        }

        let mut scene = build(common, &files, &fill, None);
        self.party_line(&mut scene);
        if panels.contains(&Panel::Mvm) {
            self.mvm_lists(&mut scene);
        }
        if panels.contains(&Panel::Casual) {
            rank::segments(common, &mut scene);
            self.slider(&mut scene);
        }
        self.ticks(&mut scene);
        if let Some(bubble) = &bubble {
            explain::tail(common, &mut scene, explain::GLOBAL, bubble);
        }

        let help = bubble.as_ref().and(flow.help);
        let mut all = targets(common, &scene, |panel, command| self.action(panel, command, help));
        let tree = Tree::of(&scene);
        // A panel under the active one takes only the press that goes back to it.
        all.retain(|target| {
            if let Some(bubble) = &bubble {
                return tree.is_in(target, explain::GLOBAL, bubble);
            }
            matches!(target.action, Action::Flow(flow::Action::Return | flow::Action::Close))
                || [DASHBOARD, FOUND].contains(&target.file.as_str())
                || top.is_none_or(|top| {
                    // What is in it comes from files of its own.
                    let root = tree.up(&target.id).last();
                    root.is_some_and(|root| root.id.split('#').next() == Some(top.file()))
                })
        });
        for target in &mut all {
            let Action::Flow(action) = target.action else { continue };
            target.checked = match action {
                flow::Action::Mode(mode) => Some(flow.is_on(mode)),
                flow::Action::Map(map) => Some(flow.maps.contains(map)),
                flow::Action::Late => Some(flow.mvm.late),
                flow::Action::Mission(at) => Some(flow.mvm.missions.contains(&at)),
                flow::Action::Tour(at) => Some(flow.mvm.tour == at),
                _ => None,
            };
            if let flow::Action::Unfold(mode) = action {
                target.expanded = Some(flow.open.contains(&mode));
            }
        }
        let mut made = Made::new(scene, all);
        if panels.contains(&Panel::Casual) {
            made.shows.push(("badgepanel", rank::badge(Rank::Casual)));
        }
        if top == Some(Panel::Casual) && bubble.is_none() {
            made.scroll = Some(self.casual_list().1);
        }
        made
    }

    /// `help` is the open bubble, if one is.
    fn action(&self, panel: &Node, command: &str, help: Option<usize>) -> Option<Action> {
        use flow::Action as Do;
        if let Some(help) = help {
            return explain::step(command, help).map(|step| {
                Action::Flow(Do::Help(match step {
                    Step::To(at) => Some(at),
                    Step::Close => None,
                }))
            });
        }
        let can = |kind| self.flow.can_queue(kind).then_some(Do::Queue(kind));
        let of_page = |request| Some(Action::Request(request));
        let action = match command {
            "find_game" if panel.file == DASHBOARD => Do::Find,
            "find_game" => can(Kind::Casual)?,
            "start_search" => can(Kind::Mvm)?,
            "quit" | "quitnoconfirm" | "disconnect" => {
                return of_page(if self.in_game { Request::Disconnect } else { Request::Quit });
            }
            "resume_game" | "resumegame" => return of_page(Request::Resume),
            "leave_queue" => Do::LeaveQueue,
            "play_casual" => Do::Casual,
            "play_mvm" => Do::MvmModes,
            "play_competitive" | "play_community" | "play_training" | "create_server" => {
                return of_page(Request::Unavailable);
            }
            "mannup" | "mann_up_now" => Do::MvmMode(true),
            "bootcamp" => Do::MvmMode(false),
            "_late" => Do::Late,
            "select_tour" => Do::Missions(true),
            "back" => Do::Missions(false),
            "save_search_criteria" => Do::SaveMaps,
            "restore_search_criteria" => Do::RestoreMaps,
            "show_explanations" => Do::Help(Some(0)),
            "join_match" => Do::Join,
            "nav_close" => Do::Close,
            "nav_to" => Do::Return,
            _ => match verb(command) {
                ("_mode", "all") => Do::Mode(None),
                ("_mode", mode) => Do::Mode(Some(Mode::read(mode)?)),
                ("_map", map) => Do::Map(maps::find(map)?.name),
                ("_unfold", mode) => Do::Unfold(Mode::read(mode)?),
                ("_scroll", to) => Do::Scroll(number(to)?),
                ("_tour", at) => Do::Tour(index(at)?),
                ("_mission", at) => Do::Mission(index(at)?),
                _ => return None,
            },
        };
        Some(Action::Flow(action))
    }

    /// `UpdateDisconnectAndResume`: "Find a Game" is left of the way out, and "Resume" left of that.
    fn place_buttons(&self, fill: &mut Fill) {
        let wide = |name: &str| self.common.props(DASHBOARD, name).map_or(0.0, |own| own.num("wide", 0.0));
        let way_out = wide(if self.in_game { "DisconnectButton" } else { "QuitButton" });
        let play = way_out + wide("FindAGameButton") + 1.0;
        let from_right = |x: f64| keys!["xpos": ["r", &num(x)].concat()];
        fill.set(DASHBOARD, "FindAGameButton", &from_right(play));
        fill.set(DASHBOARD, "ResumeButton", &from_right(play + wide("ResumeButton") + 1.0));
    }

    fn fill_found(&self, fill: &mut Fill) {
        let Some(found) = self.flow.found else { return };
        let common = &self.common;
        // The dashboard places it: ten units up under its bar, less the card's own margin of five
        // (`CTFMatchmakingDashboard::PositionNotifications`, `CMatchInviteNotification::GetYMargin`).
        let bar = common.props(DASHBOARD, "TopBar").map_or(35.0, |own| own.num("tall", 35.0));
        fill.set(FOUND, "NewMatchFound", &keys!["ypos": num(if bar == 0.0 { 35.0 } else { bar } - 15.0)]);
        let seconds = (AUTO_JOIN_SECONDS - (self.now - found.at)).ceil().max(0.0);
        let ready = common.text("TF_Matchmaking_RollingQueue_NewTypedMatchReady", "Your %matchtype% match is ready");
        fill.var("match_type", ready.replace("%matchtype%", &kind_name(common, found.kind)));
        let joining = common.with("TF_Matchmaking_RollingQueue_AutojoinWarning", "Joining in %s1", &[&num(seconds)]);
        fill.var("auto_join", joining);
        fill.hide(FOUND, &["AbandonButton", "SmallJoinButton"]);
        for name in ["WideJoinButton", "DescLabel", "AutoJoinLabel"] {
            fill.show(FOUND, name, !found.joining);
        }
        for name in ["Spinner", "JoiningLabel"] {
            fill.show(FOUND, name, found.joining);
        }
    }

    /// `CDashboardPartyMember::PostChildPaint`: a line in the member's colour along the foot of a slot that is taken.
    fn party_line(&self, scene: &mut Scene) {
        let Some(color) = self.common.scheme.color(Some("PartyMember1")) else { return };
        let is_slot = |panel: &Node| panel.file == DASHBOARD && is(key_of(panel), "partyslot0");
        let mut from = 0;
        while let Some(at) = scene.nodes[from..].iter().position(is_slot).map(|at| at + from) {
            let slot = &scene.nodes[at];
            let inside = |panel: &Node| panel.parent_id.as_ref() == Some(&slot.id) || panel.file == PARTY;
            let end = at + 1 + scene.nodes[at + 1..].iter().take_while(|panel| inside(panel)).count();
            from = end;
            if slot.shown {
                let r = slot.rect;
                let y = r.y + r.h - self.common.scale().trunc() - 1.0;
                let line = Node {
                    id: [&slot.id, "/line"].concat(),
                    parent_id: Some(slot.id.clone()),
                    ops: vec![fill_op(rect(r.x + 1.0, y, r.w - 2.0, 2.0), color)],
                    ..slot.clone()
                };
                scene.nodes.insert(end, line);
                from += 1;
            }
        }
    }

    fn fill_casual(&self, fill: &mut Fill) {
        let common = &self.common;
        fill.embed(Panel::Casual.file(), "criteria", vec![embed(CASUAL_LIST)]);
        rank::fill(common, fill, CASUAL_LIST, "RankPanel", Rank::Casual);
        fill.embed(CASUAL_LIST, "RankImage", vec![embed(rank::BADGE)]);
        let count = self.flow.maps.len();
        let (token, english) = match count {
            1 => ("TF_Casual_SelectedMaps_Singular", "%s1 map selected"),
            _ => ("TF_Casual_SelectedMaps_Plural", "%s1 maps selected"),
        };
        fill.var("selected_maps_count", common.with(token, english, &[&count.to_string()]));
        fill.embed(CASUAL_LIST, "GameModesList", self.casual_list().0);
    }

    /// `CCasualCriteriaPanel::WriteCategories`: the group's name, and a row for each mode with its maps under it, two to
    /// a line, while it is open. From where the list is moved to, and how far it can be.
    fn casual_list(&self) -> (Vec<Embed>, Scroll) {
        /// What `CScrollableList::AddPanel` leaves between two rows, and above the group's name.
        const GAP: f64 = 5.0;
        const GROUP_GAP: f64 = -4.0;
        let (common, flow) = (&self.common, self.flow);
        let tall = |file: &str, name: &str, otherwise: f64| {
            common.props(file, name).map_or(otherwise, |own| own.num("tall", otherwise))
        };
        let category = common.props(CATEGORY, "MatchmakingCategoryPanel").unwrap_or_default();
        let collapsed = category.num("collapsed_height", 57.0);
        // The files of a row measure themselves by a panel 50 high (`p1.17`).
        let row_tall = category.num("tall", 50.0);
        let map_tall = tall(CATEGORY_MAP, "MatchmakingCategoryMapPanel", 18.0);
        let group_tall = tall(GROUP, "MatchmakingGroupPanel", 25.0);
        let (wide, high) = self.casual_size();

        let mut group = embed(GROUP);
        group.at = Some(rect(0.0, GROUP_GAP, wide, group_tall));
        let all = keys!["command": "_mode all", "labeltext": common.text("TF_MMCat_Core", "Core Game Modes")];
        group.panels.set("checkbutton", props(&all));
        let mut rows = vec![group];
        let mut y = GROUP_GAP + group_tall;
        for (at, mode) in CASUAL.into_iter().enumerate() {
            let (about, maps, open) = (mode.about(), mode.maps(), flow.open.contains(&mode));
            let glyph = if open { "glyph_collapse" } else { "glyph_expand" };
            let inside = 16.0 + maps.len().div_ceil(2) as f64 * map_tall;
            if at > 0 {
                y += GAP;
            }
            let top = y;
            let mut row = embed(CATEGORY);
            row.at = Some(rect(0.0, top, wide, row_tall));
            row.vars.set("title_token", about.name(common));
            row.vars.set("desc_token", about.about(common));
            let command = |verb: &str| [verb, mode.word()].concat();
            for (panel, keys) in [
                // The mode's `list_image`, which is cut for the row.
                ("bgimage", keys!["image": ["casual/gametype_", about.image].concat()]),
                ("checkbutton", keys!["command": command("_mode ")]),
                (
                    "entrytogglebutton",
                    keys!["command": command("_unfold "), "image_default": glyph, "image_armed": glyph],
                ),
                ("subimage", keys!["image": glyph]),
                // The row ends where its maps do, and this shadow and their box with it.
                ("playlistdropshadow", keys!["visible": yes(open), "tall": num(inside)]),
                (
                    "mapscontainer",
                    keys!["visible": yes(open), "ypos": num(collapsed - 10.0), "tall": num(inside + 10.0)],
                ),
            ] {
                row.panels.set(panel, props(&keys));
            }
            rows.push(row);
            y += collapsed;
            if !open {
                continue;
            }
            for (at, map) in maps.iter().enumerate() {
                let x = if at % 2 == 1 { wide / 2.0 } else { 0.0 };
                let mut one = embed(CATEGORY_MAP);
                let line = (at / 2) as f64 * map_tall;
                one.at = Some(rect(x, top + collapsed - 10.0 + 16.0 + line, wide / 2.0, map_tall));
                one.vars.set("title_token", map.title.to_owned());
                one.panels.set("mapcheckbutton", props(&keys!["command": ["_map ", map.name].concat()]));
                // `HealthProgressBar_Selected` and `_NotSelected`.
                let alpha = if flow.maps.contains(map.name) { "255" } else { "50" };
                one.panels.set("healthprogressbar", props(&keys!["alpha": alpha]));
                rows.push(one);
            }
            y += inside;
        }
        let max = (y - high).max(0.0);
        let at = flow.scroll.min(max);
        for place in rows.iter_mut().filter_map(|row| row.at.as_mut()) {
            place.y -= at;
        }
        (rows, Scroll { at, max })
    }

    /// How large `GameModesList` is, in units: its file gives it a share of what it is in, and so on up.
    fn casual_size(&self) -> (f64, f64) {
        let all = [
            (Panel::Casual.file(), Panel::Casual.frame()),
            (Panel::Casual.file(), "criteria"),
            (CASUAL_LIST, "PlaylistBGPanel"),
            (CASUAL_LIST, "GameModesList"),
        ];
        let all = all.map(|(file, name)| self.common.props(file, name).unwrap_or_default());
        let size = |raw: Option<&str>, parent: f64| {
            let raw = raw.unwrap_or_default();
            let bare = raw.strip_prefix(['f', 'p']).unwrap_or(raw);
            let digits = !bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            match number(bare).filter(|_| digits) {
                None => parent,
                Some(n) if raw.starts_with('f') => parent - n,
                Some(n) if raw.starts_with('p') => parent * n,
                Some(n) => n,
            }
        };
        let of = |key: &str, screen: f64| all.iter().fold(screen, |parent, own| size(own.get(key), parent)).floor();
        (of("wide", 270.0), of("tall", 480.0))
    }

    /// The list's scroll bar (`CExScrollBar`): its knob, and what is above and below it to press.
    fn slider(&self, scene: &mut Scene) {
        let Scroll { at: from, max } = self.casual_list().1;
        let is_list = |panel: &Node| panel.shown && panel.file == CASUAL_LIST && is(&panel.name, "gamemodeslist");
        let Some(at) = scene.nodes.iter().position(is_list).filter(|_| max > 0.0) else { return };
        let list = &scene.nodes[at];
        let scale = self.common.scale();
        let w = round(5.0 * scale);
        let track = rect(list.rect.x + list.rect.w - w, list.rect.y, w, list.rect.h);
        let page = list.rect.h / scale;
        let knob = round(track.h * page / (page + max));
        let y = track.y + round((track.h - knob) * from / max);
        let color = Rgba { r: 117.0, g: 107.0, b: 94.0, a: 255.0 };
        let color = self.common.scheme.color(Some("TanDark")).unwrap_or(color);
        let part = |name: &str, rect: Rect, command: Option<f64>| Node {
            id: [&list.id, "/", name].concat(),
            name: name.to_owned(),
            key_path: list.key_path.iter().cloned().chain([name.to_owned()]).collect(),
            parent_id: Some(list.id.clone()),
            rect,
            ops: if command.is_none() { vec![fill_op(rect, color)] } else { Vec::new() },
            command: command.map(|to| ["_scroll ", &num(to)].concat()),
            ..list.clone()
        };
        let mut bar = vec![part("Slider", Rect { y, h: knob, ..track }, None)];
        if from > 0.0 {
            bar.push(part("ScrollUp", Rect { h: y - track.y, ..track }, Some((from - page / 2.0).max(0.0))));
        }
        if from < max {
            let below = Rect { y: y + knob, h: track.y + track.h - y - knob, ..track };
            bar.push(part("ScrollDown", below, Some((from + page / 2.0).min(max))));
        }
        // After the last panel that is in the list.
        let mut under = HashSet::from([list.id.as_str()]);
        let mut last = at;
        for (at, panel) in scene.nodes.iter().enumerate().skip(at + 1) {
            if panel.parent_id.as_deref().is_some_and(|parent| under.contains(parent)) {
                under.insert(&panel.id);
                last = at;
            }
        }
        scene.nodes.splice(last + 1..last + 1, bar);
    }

    /// The panels' boxes, which `CExCheckButton` draws itself.
    fn ticks(&self, scene: &mut Scene) {
        let by = round(18.0 * self.common.scale());
        for panel in scene.nodes.iter_mut().filter(|panel| panel.shown) {
            let on = match panel.command.as_deref().map(verb) {
                Some(("_late", "")) if panel.command.as_deref() == Some("_late") => self.flow.mvm.late,
                Some(("_map", map)) => self.flow.maps.contains(map),
                Some(("_mode", "all")) => self.flow.is_on(None),
                Some(("_mode", mode)) => Mode::read(mode).is_some_and(|mode| self.flow.is_on(Some(mode))),
                _ => continue,
            };
            if !panel.control.to_lowercase().contains("check") {
                continue;
            }
            // Its own words are past the box.
            panel.ops.retain_mut(|op| {
                let Op::Text(op) = op else { return false };
                (op.rect.x, op.rect.w) = (op.rect.x + by, op.rect.w - by);
                !op.text.is_empty()
            });
            panel.ops.extend(tick_box(&self.common, panel.rect, on));
        }
    }

    fn fill_mvm(&self, fill: &mut Fill) {
        let (common, mvm, file) = (&self.common, &self.flow.mvm, Panel::Mvm.file());
        let (missions, mann_up) = (mvm.at_missions, mvm.mann_up);
        fill.embed(file, "criteria", vec![embed(MVM)]);
        // `UpdateFlowControlButtonsVisibility`.
        fill.show(file, "BootCampQueueButton", missions && !mann_up);
        fill.show(file, "MannUpQueueButton", missions && mann_up);
        fill.show(file, "BackButton", missions && mann_up);
        fill.show(file, "NextButton", !missions);
        fill.set(file, "JoinLateCheckButton", &keys!["command": "_late"]);
        // `CMVMCriteriaPanel::WriteControls`.
        for name in ["MvMTourOfDutyGroupBox", "MannUpTourLootDescriptionBox"] {
            fill.show(MVM, name, !missions);
        }
        for name in ["MvMSelectChallengeGroupBox", "MvMPracticeGroupBox"] {
            fill.show(MVM, name, missions);
        }
        fill.hide(MVM, &["MvMEconItemsGroupBox", "GreyOutPanel", "TourLevelImage"]);
        let tour = TOURS.get(mvm.tour).unwrap_or(&TOURS[0]);
        let (token, name) = if missions && mann_up { (tour.token, tour.name) } else { ("TF_MvM_Missions", "Missions") };
        fill.var("tour_name", common.text(token, name));
        fill.var("complete_heading", common.text("TF_MvM_Difficulty", "Difficulty"));
        fill.var("tour_level", "");
        fill.var("tour_loot_detail", common.text(&[tour.token, "_LootDescription"].concat(), ""));
    }

    /// The rows that `CMVMCriteriaPanel` puts into its two lists: the tours, and the missions with their boxes.
    fn mvm_lists(&self, scene: &mut Scene) {
        let scale = self.common.scale();
        let mut nodes = Vec::with_capacity(scene.nodes.len() + 16);
        for panel in std::mem::take(&mut scene.nodes) {
            let key = key_of(&panel).to_lowercase();
            let rows: &[Row] = match key.as_str() {
                "tourlist" if panel.shown => &TOURS,
                "challengelist" if panel.shown => &MISSIONS,
                _ => {
                    nodes.push(panel);
                    continue;
                }
            };
            let own = self.common.props(MVM, &key);
            let line = own.as_ref().map_or(23.0, |own| own.num("linespacing", 23.0));
            let tall = (line * scale).trunc().min((panel.rect.h / rows.len() as f64).floor());
            let made: Vec<_> = rows
                .iter()
                .enumerate()
                .map(|(at, row)| self.mvm_row(&panel, &key, own.as_ref(), (at, row), tall))
                .collect();
            nodes.push(panel);
            nodes.extend(made);
        }
        scene.nodes = nodes;
    }

    fn mvm_row(
        &self,
        list: &Node,
        key: &str,
        own: Option<&tf2_hud::props::Props>,
        (at, row): (usize, &Row),
        tall: f64,
    ) -> Node {
        let (common, mvm) = (&self.common, &self.flow.mvm);
        let px = |units: f64| round(units * common.scale());
        let tours = key == "tourlist";
        let place = rect(list.rect.x, list.rect.y + at as f64 * tall, list.rect.w, tall);
        let picked = if tours { mvm.tour == at } else { mvm.missions.contains(&at) };
        let name = [key, "-row", &at.to_string()].concat();
        let id = [&list.id, "/", &name].concat();
        let mut ops = Vec::new();
        if picked || common.hover == Some(&id) {
            let fill = Rgba { r: 235.0, g: 226.0, b: 202.0, a: if picked { 40.0 } else { 20.0 } };
            ops.push(Op::Rect(RectOp { rect: place, fill, radius: 0.0 }));
        }
        let box_wide = px(22.0);
        ops.extend(tick_box(common, Rect { w: box_wide, ..place }, picked));
        let mut cell = |from: f64, wide: f64, words: &str| {
            let mut op = text_op(common, rect(place.x + from, place.y, wide, tall), words, own, None);
            op.valign = tf2_hud::scene::Down::Middle;
            ops.push(Op::Text(op));
        };
        let skill_at = if tours { px(189.0) } else { place.w - px(110.0) };
        cell(box_wide, skill_at - box_wide - 2.0, &common.text(row.token, row.name));
        cell(skill_at, px(85.0), &common.text(&["TF_MvM_", row.skill].concat(), row.skill));
        if tours {
            cell(px(279.0), px(60.0), "0 / 6");
            cell(px(355.0), px(30.0), "0");
        }
        Node {
            id,
            key_path: list.key_path.iter().cloned().chain([name.clone()]).collect(),
            name,
            control: "SectionedListPanelRow".into(),
            rect: place,
            visible: true,
            shown: true,
            is_frame: false,
            alpha: None,
            parent_id: Some(list.id.clone()),
            command: Some([if tours { "_tour " } else { "_mission " }, &at.to_string()].concat()),
            ops,
            ..list.clone()
        }
    }
}

/// `CDashboardPartyMember`: the player, alone in the first of six slots.
fn fill_party(fill: &mut Fill) {
    // It stands for the player's picture on Steam.
    let me = props(&keys!["controlname": "ImagePanel", "image": "class_portraits/all_class", "scaleimage": "1"]);
    for slot in 0..6 {
        let mut member = embed(PARTY);
        member.panels.set("avatar", if slot == 0 { me.clone() } else { off() });
        for name in ["leadericon", "bannedicon", "outofdateicon", "offlineicon", "statusdimmer", "spinner"] {
            member.panels.set(name, off());
        }
        fill.embed(DASHBOARD, &["PartySlot", &slot.to_string()].concat(), vec![member]);
    }
}

fn fill_playlist(common: &Common, fill: &mut Fill) {
    fill.embed(Panel::Playlist.file(), "playlist", vec![embed(PLAYLIST)]);
    // That of the season's event, and none is on.
    fill.hide(PLAYLIST, &["EventEntry"]);
    for name in
        ["CasualEntry", "CompetitiveEntry", "MvMEntry", "ServerBrowserEntry", "TrainingEntry", "CreateServerEntry"]
    {
        let Some(own) = common.props(PLAYLIST, name) else { continue };
        let of = |key: &str| own.get(key).unwrap_or_default();
        let mut entry = embed(PLAYLIST_ENTRY);
        entry.vars.set("button_token", common.says(of("button_token")));
        entry.vars.set("button_command", of("button_command").to_owned());
        entry.vars.set("desc_token", common.says(of("desc_token")));
        entry.panels.set("modeimage", props(&keys!["image": of("image_name")]));
        fill.embeds.insert(at(PLAYLIST, name), vec![entry]);
    }
}
