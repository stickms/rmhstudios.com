//! TF2's main menu, and the same screen behind Escape in a match: `CHudMainMenuOverride` with all that its classes put
//! into `mainmenuoverride.res`. It shows what TF2 shows, for a HUD's author; the menu of this game's own match, which
//! lists what the browser game has, is another.

use std::collections::HashMap;

use tf2_hud::cond::Env;
use tf2_hud::js::{round, same, units};
use tf2_hud::kv::{Doc, Node};
use tf2_hud::layout::{Rect, Screen};
use tf2_hud::props::Props;
use tf2_hud::scene::{Embed, Scene, image_path};

use crate::common::{Common, Fill, at, block, embed, index, inside, keys, mid, num, props, quoted, rect, verb, yes};
use crate::holiday::{self, Look};
use crate::popup::{self, BY_BUTTON, Item};
use crate::rank::{self, Play, Rank};
use crate::scene::{Action, Made, Target, blocks, build, is, owner_of, targets};

pub const MENU: &str = "resource/ui/mainmenuoverride.res";
const ENTRIES: &str = "resource/gamemenu.res";
const FRIEND: &str = "resource/ui/steamfriendpanel.res";
const ADS: &str = "resource/ui/econ/cyclingadcontainer.res";
const AD: &str = "resource/ui/econ/itemaddefault.res";
pub const FILES: [&str; 5] = [MENU, ENTRIES, FRIEND, ADS, AD];
/// The buttons of the list, in a file that is made here.
const MADE: &str = "resource/ui/_rmh_mainmenu_entries.res";

/// How long an item of the shop is shown (`CCyclingAdContainerPanel`).
pub const AD_SECONDS: f64 = 10.0;

pub struct News<'a> {
    pub header: &'a str,
    pub title: &'a str,
    pub date: &'a str,
    pub body: &'a str,
}

/// The small menu that is open, with the id of the button it hangs from.
#[derive(Clone, Debug, PartialEq)]
pub enum Popup {
    /// Whose rank is shown.
    Rank(String),
    Friend(String, usize),
}

pub struct Menu<'a, 'h> {
    pub common: Common<'h>,
    /// Over a match.
    pub in_game: bool,
    pub look: &'a Look,
    /// The background of a day without a holiday (`background_upward`).
    pub background: &'a str,
    /// Which of the shop's items is shown. Any number: they go round.
    pub ad: i32,
    pub news: Option<News<'a>>,
    /// Whether a texture is there. None is not known yet.
    pub has_image: &'a dyn Fn(&str) -> Option<bool>,
    /// The badge was pressed, and does this.
    pub medal: Option<Play>,
    pub rank: Rank,
    pub popup: Option<&'a Popup>,
}

// The sample account.

#[derive(Clone, Copy, PartialEq)]
enum Status {
    InTf2,
    InOther,
    Online,
    Away,
    Offline,
}

impl Status {
    fn about(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::InTf2 => ("TF_Friends_PlayingTF2", "Playing TF2", "CreditsGreen"),
            Self::InOther => ("TF_Friends_PlayingOther", "Playing other game", "ProgressBarBlue"),
            Self::Online => ("TF_Friends_Online", "Online", "ProgressBarBlue"),
            Self::Away => ("TF_Friends_Away", "Away", "ProgressBarBlue"),
            Self::Offline => ("TF_Friends_Offline", "Offline", "QuestMap_InactiveGrey"),
        }
    }
}

/// Names that TF2 gives its own bots, in the order of `CSteamFriendsListPanel`: those in the game first.
const FRIENDS: [(&str, Status, &str); 8] = [
    ("Saxton Hale", Status::InTf2, "soldier"),
    ("Archimedes!", Status::InTf2, "medic"),
    ("Mentlegen", Status::InOther, "spy"),
    ("Tiny Baby Man", Status::Online, "heavy"),
    ("Crazed Gunman", Status::Online, "sniper"),
    ("Kill Me", Status::Away, "pyro"),
    ("Ribs Grow Back", Status::Offline, "demoman"),
    ("Totally Not A Bot", Status::Offline, "engineer"),
];

pub fn friend(at: usize) -> &'static str {
    FRIENDS.get(at).map_or("", |friend| friend.0)
}

/// Panels the game keeps off this screen until something happens: a note, a question, VR.
const OFF: [&str; 13] = [
    "mouseoveritempanel",
    "Notifications_ShowButtonPanel",
    "Notifications_Panel",
    "VRBGPanel",
    "VRModeButton",
    "CompetitiveAccessInfoPanel",
    "SafeMode",
    "ShowPromoCodesButton",
    "StoreHasNewItemsImage",
    "BackToReplaysButton",
    "icon_generator",
    // Those of the SDK for mods. The game's own are on the screen.
    "SettingsButtonSDK",
    "TF2SettingsButtonSDK",
];

// Words.

/// What the buttons without words say while the pointer is on them (`ApplySchemeSettings`), by their names.
fn tooltip(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "commentarybutton" => ("MMenu_Tooltip_Commentary", "Developer Commentary"),
        "coachplayersbutton" => ("MMenu_Tooltip_Coach", "Be a Coach"),
        "reportbugbutton" => ("MMenu_Tooltip_ReportBug", "Report a Bug"),
        "achievementsbutton" => ("MMenu_Tooltip_Achievements", "View Achievements"),
        "newuserforumsbutton" => ("MMenu_Tooltip_NewUserForum", "New User Forum"),
        "replaybutton" => ("MMenu_Tooltip_Replay", "Replays"),
        "workshopbutton" => ("MMenu_Tooltip_Workshop", "Workshop"),
        "settingsbutton" => ("MMenu_Tooltip_Options", "Options"),
        "tf2settingsbutton" => ("MMenu_Tooltip_AdvOptions", "Advanced Options"),
        _ => return None,
    })
}

/// What a picture is called that says nothing in the game, by its command.
fn picture_name(command: &str) -> Option<(&'static str, &'static str)> {
    Some(match command {
        "watch_stream" => ("MMenu_Stream_LiveStream", "Live streams"),
        "questlog" => ("TF_Quest_Title", "Contracts"),
        "motd_show" => ("MMenu_MOTD_Show", "Messages"),
        "motd_hide" => ("GameUI_Close", "Close"),
        "open_rank_type_menu" => ("TF_Competitive_Ranks", "Ranks"),
        "prev" => ("TF_PreviousPage", "Previous item"),
        "next" => ("TF_NextPage", "Next item"),
        _ => return None,
    })
}

/// A command as the menu passes it on: in small letters, one space between words, without `engine`.
pub fn plain_command(raw: &str) -> String {
    let small = raw.to_lowercase();
    let mut words: Vec<_> = small.split_whitespace().collect();
    if words.len() > 1 && words[0] == "engine" {
        words.remove(0);
    }
    words.join(" ")
}

/// The picture for a screen of that shape (`CBasePanel`), as a panel of the menu names it.
pub fn background_image(name: &str, screen: Screen) -> String {
    let wide = if holiday::shape(screen) == "if_wider" { "_widescreen" } else { "" };
    ["../console/", name, wide].concat()
}

// `gamemenu.res`.

const MOST_ENTRIES: usize = 64;

/// The child of that name that is a block.
fn child<'a>(block: Node<'a>, env: Env, name: &str) -> Option<Node<'a>> {
    blocks(block, env).find(|child| same(child.key(), name))
}

impl Menu<'_, '_> {
    /// `LoadMenuEntries`, `OnUpdateMenu` and the stack of `PerformLayout`. An entry with the name of a panel of the
    /// screen's file dresses that panel, and any other is a button like the file's `button_kv` in the stack. Gives the
    /// file of those buttons, and what buttons say while the pointer is on them, by their names in small letters.
    fn entries(&self, menu: &Doc, fill: &mut Fill) -> (Option<String>, HashMap<String, String>) {
        let common = &self.common;
        let env = common.env;
        let read = |node: Node| Props::of(node, common.plain());
        let panels: Vec<_> = menu.block().into_iter().flat_map(|top| blocks(top, env)).collect();
        let frame = panels.first().copied();
        let own = frame.map(read).unwrap_or_default();
        let template = frame.and_then(|frame| child(frame, env, "button_kv"));
        let inner = template.and_then(inside).unwrap_or_default();
        let step = template.map_or(26.0, |template| read(template).num("tall", 26.0)) + own.num("button_y_delta", 0.0);
        let x = own.num("button_x_offset", 0.0);
        let mut y = own.num("button_y", 0.0);
        let mut tooltips = HashMap::new();
        let mut made = String::new();
        let list = common.doc(ENTRIES);
        let list = list.iter().flat_map(|doc| doc.block()).flat_map(|top| blocks(top, env)).take(MOST_ENTRIES);
        for (at, entry) in list.enumerate() {
            let says = read(entry);
            let is = |key: &str| says.bool(key, false);
            let on = !(is("onlyingame") && !self.in_game)
                && !(is("onlyatmenu") && self.in_game)
                // Those are for VR, and for while a replay is seen.
                && !is("onlywhenvrenabled")
                && !is("onlyinreplay");
            let filled = |key: &str| says.get(key).filter(|value| !value.is_empty());
            let Some(command) = filled("command") else {
                if on {
                    y += 20.0;
                }
                continue;
            };
            // A panel with a `SubButton` in it. One that is a button itself is another thing with the same name.
            let own = panels.iter().find(|panel| same(panel.key(), entry.key())).filter(|panel| {
                !read(**panel).get("controlname").unwrap_or_default().to_lowercase().ends_with("button")
            });
            let (file, name) = match own {
                Some(own) => (MENU, own.key().to_owned()),
                None => (MADE, [entry.key(), "_", &at.to_string()].concat()),
            };
            fill.show(file, &name, on);
            if let Some(tooltip) = filled("tooltip") {
                tooltips.insert(name.to_lowercase(), tooltip.to_owned());
            }
            let label = says.get("label").unwrap_or("<unknown>");
            fill.set(file, &[&name, "/SubButton"].concat(), &keys!["labeltext": label, "command": command]);
            if let Some(image) = filled("subimage") {
                fill.set(file, &[&name, "/SubButton/SubImage"].concat(), &keys!["image": image]);
            }
            if own.is_some() || !on {
                continue;
            }
            fill.set(file, &name, &keys!["xpos": mid(x), "ypos": num(y)]);
            y += step;
            made += &block(&name, &keys!["ControlName": "EditablePanel"], inner);
        }
        if made.is_empty() {
            return (None, tooltips);
        }
        let name = "RmhMenuEntries";
        let frame = keys![
            "ControlName": "EditablePanel", "fieldName": name, "xpos": "0", "ypos": "0", "wide": "f0", "tall": "f0",
        ];
        (Some([&quoted(MADE), " { ", &block(name, &frame, ""), &made, "}"].concat()), tooltips)
    }
}

// What the shop shows.

/// One of the items in `CyclingAd`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ad {
    /// The item's English name in the game's schema.
    pub item: String,
    market: bool,
    name: bool,
    words: bool,
    background: bool,
}

pub fn ads(common: &Common) -> Vec<Ad> {
    fn find<'a>(block: Node<'a>, env: Env, deep: usize) -> Option<Node<'a>> {
        blocks(block, env).find_map(|child| {
            if same(child.key(), "cyclingad") {
                Some(child)
            } else if deep < 64 {
                find(child, env, deep + 1)
            } else {
                None
            }
        })
    }
    let env = common.env;
    let Some(menu) = common.doc(MENU) else { return Vec::new() };
    let items = menu.block().and_then(|top| child(find(top, env, 0).unwrap_or(top), env, "items"));
    let read = |node: Node| {
        let own = Props::of(node, common.plain());
        Some(Ad {
            item: own.get("item").filter(|item| !item.is_empty())?.to_owned(),
            market: own.bool("show_market", true),
            name: own.bool("show_name", true),
            words: own.bool("show_ad_text", true),
            background: own.bool("show_background", true),
        })
    };
    items.into_iter().flat_map(|items| blocks(items, env)).filter_map(read).collect()
}

/// The item that is shown, for the page to lay its picture over the panel `ItemIcon`.
pub fn ad(common: &Common, index: i32) -> Option<Ad> {
    let mut all = ads(common);
    let count = i32::try_from(all.len()).ok().filter(|count| *count > 0)?;
    Some(all.swap_remove(index.rem_euclid(count) as usize))
}

/// An item by its English name: what it is called in the player's language, and what is said of it.
fn item_words(common: &Common, item: &str) -> (String, String) {
    let strings = common.strings;
    let stem: String = item.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let of_map = stem.strip_prefix("maptoken").map(|map| ["tf_maptoken_", map].concat());
    let tokens = [["tf_", &stem].concat(), ["tf_tool_", &stem].concat()];
    let known = tokens.into_iter().chain(of_map).find(|token| strings.contains_key(token));
    // Or else the token whose words are its name. Of several the first by name, so that it is the same each time.
    let token = known.or_else(|| {
        let named = strings.iter().filter(|(token, words)| *words == item && token.starts_with("tf_"));
        named.map(|(token, _)| token).min().cloned()
    });
    let of = |end: &str| strings.get(&[token.as_ref()?, end].concat()).cloned();
    (of("").unwrap_or_else(|| item.to_owned()), of("_adtext").or_else(|| of("_desc")).unwrap_or_default())
}

/// The game's own picture of an item, where the HUD's files have one.
fn item_image(item: &str) -> Option<String> {
    if let Some(map) = item.strip_prefix("Map Token ").filter(|map| !map.is_empty() && !map.contains('\n')) {
        let map = map.to_lowercase();
        let parts = map.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit());
        // One line for any number of other signs, at the ends too.
        let mut name = String::new();
        for (at, part) in parts.enumerate() {
            if at > 0 && !name.ends_with('_') {
                name.push('_');
            }
            name.push_str(part);
        }
        return Some(["../backpack/player/items/all_class/stamp_", &name, "_large"].concat());
    }
    let before = item.strip_suffix("Case")?.chars().next_back();
    let is_word = before.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
    is_word.then(|| "../backpack/player/items/crafting/crate".to_owned())
}

impl Menu<'_, '_> {
    fn fill_ad(&self, fill: &mut Fill) {
        let common = &self.common;
        fill.embed(MENU, "CyclingAd", vec![embed(ADS)]);
        fill.hide(ADS, &["FadeTransition"]);
        let Some(ad) = ad(common, self.ad) else { return };
        let (name, words) = item_words(common, &ad.item);
        let label = common.props(AD, "ItemName").unwrap_or_default();
        let font = common.font(label.get("font").unwrap_or("AdFont_ItemName"));
        let name_tall = common.units(font.map_or(12.0, |(_, px)| px));
        let mut content = embed(AD);
        content.vars.set("item_name", name);
        content.vars.set("item_ad_text", words.replace("\\n", "\n"));
        content.vars.set("price", "$2.49".to_owned());
        let text_y = num(label.num("ypos", 5.0) + name_tall);
        let mut panels = vec![
            ("buybutton", keys!["visible": yes(!ad.market)]),
            ("marketbutton", keys!["visible": yes(ad.market)]),
            ("itemname", keys!["visible": yes(ad.name)]),
            ("background", keys!["visible": yes(ad.background)]),
            ("scrollableitemtext", keys!["visible": yes(ad.words), "ypos": text_y]),
            ("itemadtext", keys!["tall": "200"]),
        ];
        let image = item_image(&ad.item).filter(|image| (self.has_image)(&image_path(image)) == Some(true));
        if let Some(image) = image {
            panels.push(("itemicon", keys!["controlname": "ImagePanel", "image": image, "scaleimage": "1"]));
        }
        content.panels = panels.into_iter().map(|(name, keys)| (name.to_owned(), props(&keys))).collect();
        fill.embed(ADS, "AdsContainer", vec![content]);
    }

    fn fill_friends(&self, fill: &mut Fill) {
        let common = &self.common;
        let Some(list) = common.props(MENU, "SteamFriendsList") else { return };
        let cell = common.props(MENU, "friendpanel_kv").unwrap_or_default();
        let (w, h) = (cell.num("wide", 110.0), cell.num("tall", 20.0));
        let of = |key: &str| list.num(key, 0.0);
        let columns = list.num("columns_count", 1.0).max(1.0);
        let one = |(at, (name, status, class)): (usize, (&str, Status, &str))| -> Embed {
            let at = at as f64;
            let (token, words, color) = status.about();
            let mut content = embed(FRIEND);
            content.at = Some(rect(
                at % columns * (w + of("column_gap")) + of("inset_x"),
                (at / columns).floor() * (h + of("row_gap")) + of("inset_y"),
                w,
                h,
            ));
            content.vars.set("name", name.to_owned());
            content.vars.set("status", common.text(token, words));
            // It stands for the friend's picture on Steam.
            let image = ["class_portraits/", class].concat();
            let avatar = keys!["controlname": "ImagePanel", "image": image, "scaleimage": "1"];
            content.panels.set("statuslabel", props(&keys!["fgcolor_override": color]));
            content.panels.set("avatar", props(&avatar));
            content.panels.set("interactbutton", props(&keys!["visible": yes(status != Status::Offline)]));
            content
        };
        fill.embed(MENU, "SteamFriendsList", FRIENDS.into_iter().enumerate().map(one).collect());
    }
}

/// What a small menu lists (`CSteamFriendPanel::OnCommand`, `open_rank_type_menu`).
pub fn popup_items(common: &Common, popup: &Popup) -> Vec<Item> {
    let item =
        |token: &str, words: &str, command: &str| Item { label: common.text(token, words), command: command.into() };
    let at = match popup {
        Popup::Rank(_) => {
            return vec![
                item("TF_Matchmaking_HeaderCasual", "Casual", "view_match_rank_casual"),
                item("TF_Matchmaking_HeaderCompetitive", "Competitive", "view_match_rank_comp"),
            ];
        }
        Popup::Friend(_, at) => *at,
    };
    let status = FRIENDS.get(at).unwrap_or(&FRIENDS[0]).1;
    let mut out = Vec::new();
    if status == Status::InTf2 {
        out.push(item("TF_Friends_JoinParty", "Join party", "context_joinparty"));
    }
    out.push(item("TF_Friends_InviteParty", "Invite to party", "context_inviteparty"));
    out.push(item("TF_Friends_SendMessage", "Send message", "context_sendmessage"));
    out
}

/// What of a press on a friend: his place in the list.
pub fn opens_friend(command: &str) -> Option<usize> {
    let (word, at) = verb(command);
    index(at).filter(|_| word == "open_menu" && !at.is_empty())
}

// The screen.

/// Whether the file has a background of its own for the holiday.
fn is_dressed(common: &Common, menu: &Doc, conditions: &[String]) -> bool {
    let env = common.env;
    let Some(own) = menu.block().and_then(|top| child(top, env, "background")) else { return false };
    let has_image = |node: Node| Props::of(node, common.plain()).get("image").is_some_and(|image| !image.is_empty());
    has_image(own) || blocks(own, env).any(|one| conditions.contains(&one.key().to_lowercase()) && has_image(one))
}

impl Menu<'_, '_> {
    /// None for a HUD without the screen's file.
    pub fn make(&self) -> Option<Made> {
        let Self { common, in_game, look, news, .. } = self;
        let menu = common.doc(MENU)?;
        let mut fill = Fill::default();
        fill.conditions = look.conditions.clone();
        fill.conditions.push(holiday::shape(common.screen).to_owned());
        fill.hide(MENU, &OFF);
        fill.show(MENU, "QuitButton", !in_game);
        fill.show(MENU, "DisconnectButton", *in_game);

        let news = news.as_ref();
        for (name, says) in [
            ("motdheader", news.map(|news| news.header)),
            ("motdtitle", news.map(|news| news.title)),
            ("motddate", news.map(|news| news.date)),
            ("motdtext", news.map(|news| news.body)),
        ] {
            fill.var(name, says.unwrap_or_default());
        }
        fill.show(MENU, "MOTD_Panel", news.is_some());
        fill.hide(MENU, &["MOTD_URLButton"]);
        let character = look.character.as_deref().unwrap_or_default();
        for (name, keys) in [
            ("MOTD_HeaderLabel", keys!["bgcolor_override": "183 108 58 255", "paintbackground": "1"]),
            (
                "MOTD_TitleImage",
                keys![
                    "image": "../logo/new_tf2_logo", "scaleimage": "1", "xpos": "0", "ypos": "44", "wide": "250",
                    "tall": "62",
                ],
            ),
            ("TFCharacterImage", keys!["image": character]),
        ] {
            if common.props(MENU, name).is_some() {
                fill.set(MENU, name, &keys);
            }
        }
        fill.show(MENU, "TFCharacterImage", !in_game && !character.is_empty());

        for name in ["RankPanel", "RankModelPanel"] {
            rank::fill(common, &mut fill, MENU, name, self.rank);
        }
        fill.hide(MENU, &["NoGCMessage", "NoGCImage", "RankBorder"]);
        self.fill_friends(&mut fill);
        self.fill_ad(&mut fill);
        let (entries, tooltips) = self.entries(&menu, &mut fill);

        // The screen's own background alone: the frame of the shop's items has one too.
        let mut backdrop = keys!["visible": yes(!in_game)];
        if !is_dressed(common, &menu, &fill.conditions) {
            backdrop.push(("image", background_image(self.background, common.screen)));
        }
        let backdrop = props(&backdrop);
        let set_at = |file: &str, path: &[String]| {
            (file == MENU && path.len() == 2 && is(&path[1], "background")).then(|| backdrop.clone())
        };
        let draw = |popup: Option<&str>| {
            let made = [(MADE, entries.as_deref()), (popup::FILE, popup)];
            let read = |path: &str| {
                let own = made.iter().find(|(file, _)| *file == path).and_then(|(_, text)| *text);
                own.map(Into::into).or_else(|| (common.read)(path))
            };
            let mut files = vec![MENU];
            files.extend(made.iter().filter(|(_, text)| text.is_some()).map(|(file, _)| *file));
            build(&common.over(&read), &files, &fill, Some(&set_at))
        };
        let mut scene = draw(None);
        if let Some(popup) = self.popup {
            let (Popup::Rank(id) | Popup::Friend(id, _)) = popup;
            if let Some(by) = scene.nodes.iter().find(|panel| panel.id == *id).map(|panel| panel.rect) {
                scene = draw(Some(&popup::make(common, &popup_items(common, popup), by, BY_BUTTON)));
            }
        }
        rank::segments(common, &mut scene);

        let mut all = targets(common, &scene, |_, command| Some(Action::Command(plain_command(command))));
        let owners: HashMap<&str, &str> =
            scene.nodes.iter().map(|panel| (panel.id.as_str(), owner_of(panel))).collect();
        let owner = |target: &Target| {
            let owner = owners.get(target.id.as_str()).copied().filter(|owner| !owner.is_empty());
            owner.unwrap_or(&target.name).to_lowercase()
        };
        let mut friends = 0;
        for target in &mut all {
            target.minor = target.file == FRIEND;
            if target.minor {
                target.label = friend(friends).to_owned();
                target.action = Action::Command(["open_menu ", &friends.to_string()].concat());
                friends += 1;
            } else if !has_word(&target.label) {
                target.label = name_of(common, &tooltips, &owner(target), target);
            }
        }
        let tip = all.iter().find(|target| common.hover == Some(&target.id)).and_then(|target| {
            let owner = owner(target);
            let has_tip = tooltip(&owner).is_some() || tooltips.contains_key(&owner);
            has_tip.then(|| (name_of(common, &tooltips, &owner, target), target.rect))
        });
        // The arrows come out while the pointer is on the item. Until then they are buttons that are not drawn.
        let on_ad = common.hover.and_then(|id| id.split_once('#')).is_some_and(|(file, _)| [ADS, AD].contains(&file));
        if !on_ad {
            let is_arrow = |command: Option<&str>| matches!(command, Some("prev" | "next"));
            for panel in &mut scene.nodes {
                if panel.file == ADS && is_arrow(panel.command.as_deref()) {
                    panel.ops.clear();
                }
            }
        }
        if let Some((words, by)) = tip {
            self.tooltip(&mut scene, &words, by);
        }
        let mut made = Made::new(scene, all);
        made.shows.push(("rankmodel", rank::Show { play: self.medal.clone(), ..rank::badge(self.rank) }));
        Some(made)
    }

    /// `CMainMenuToolTip`: `TooltipPanel`, as large as its words and by the button.
    fn tooltip(&self, scene: &mut Scene, words: &str, by: Rect) {
        let common = &self.common;
        let (scale, screen) = (common.scale(), common.screen);
        let label = common.props(MENU, "TipLabel").unwrap_or_default();
        let font = common.font(label.get("font").unwrap_or("HudFontSmallBold"));
        let px = font.map_or(14.0 * scale, |(_, px)| px);
        // Until the font is there the measure is a guess: a letter is at least half as wide as it is high.
        let drawn = font.map_or(0.0, |font| common.line(words, font));
        let wide = ((drawn * 1.04).max(units(words) as f64 * px * 0.5) / scale).ceil() + 2.0;
        let w = wide + label.num("xpos", 20.0) * 2.0;
        let h = label.num("tall", 30.0) + label.num("ypos", 5.0) * 2.0;
        let x = ((by.x + by.w / 2.0) / scale - w / 2.0).min(screen.w / scale - w).max(0.0);
        let y = (by.y / scale - h - 2.0).max(0.0);
        let mut fill = Fill::default();
        fill.gate.insert(at(MENU, "TooltipPanel"), true);
        let place = keys!["xpos": num(round(x)), "ypos": num(round(y)), "wide": num(w), "tall": num(h)];
        fill.set(MENU, "TooltipPanel", &place);
        fill.set(MENU, "TipLabel", &keys!["wide": num(wide)]);
        fill.var("tiptext", words);
        fill.var("tipsubtext", "");
        let alone = build(common, &[MENU], &fill, None).nodes;
        scene.nodes.extend(alone.into_iter().filter(|panel| is(owner_of(panel), "tooltippanel")).map(|mut panel| {
            panel.id += "~tip";
            panel
        }));
    }
}

/// Two letters in a row: what is less is a sign, and no name.
fn has_word(text: &str) -> bool {
    text.chars().zip(text.chars().skip(1)).any(|(a, b)| a.is_alphabetic() && b.is_alphabetic())
}

fn name_of(common: &Common, tooltips: &HashMap<String, String>, owner: &str, target: &Target) -> String {
    if let Some(own) = tooltips.get(owner) {
        return common.says(own);
    }
    match tooltip(owner).or_else(|| picture_name(target.command())) {
        Some((token, words)) => common.text(token, words),
        None => target.name.clone(),
    }
}

/// The names in `scripts/chapterbackgrounds.txt`, one of which is behind the menu on a day without a holiday.
pub fn backgrounds(text: &str) -> Vec<String> {
    let doc = Doc::read(text);
    let is_name = |name: &&str| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    for root in doc.roots().filter(Node::is_block) {
        let mut out: Vec<String> = Vec::new();
        for name in root.children().filter_map(Node::value).filter(is_name).take(MOST_ENTRIES) {
            if !out.iter().any(|had| had == name) {
                out.push(name.to_owned());
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    Vec::new()
}
/// What it is when the list names none: TF2's own for years.
pub const BACKGROUND: &str = "background_upward";
