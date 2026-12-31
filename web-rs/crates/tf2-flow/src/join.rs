//! What is shown on joining a match: the server's message of the day (`CTFTextWindow`) and the map's page
//! (`CTFMapInfoMenu`).

use crate::common::{Common, Fill, at, keys};
use crate::maps::Mode;
use crate::scene::{Action, Made, Request, build, paragraph, targets};

const MOTD: &str = "resource/ui/textwindow.res";
const MAP_INFO: &str = "resource/ui/mapinfomenu.res";
pub const FILES: [&str; 2] = [MOTD, MAP_INFO];

/// `body` is the server's `motd.txt`.
pub fn motd(common: &Common, title: Option<&str>, body: &str) -> Made {
    let mut fill = Fill::default();
    // Those of a web page, which is not drawn.
    fill.hide(MOTD, &["TextMessage", "MessageTitle", "HTMLMessage"]);
    if let Some(title) = title.filter(|title| !title.is_empty()) {
        fill.set(MOTD, "TFMessageTitle", &keys!["labeltext": title]);
    }
    let mut scene = build(common, &[MOTD], &fill, None);
    paragraph(common, &mut scene, MOTD, "TFTextMessage", body);
    let targets =
        targets(common, &scene, |_, command| (command == "okay").then_some(Action::Request(Request::Continue)));
    Made::new(scene, targets)
}

pub struct MapInfo<'a> {
    /// The name of its file, and its title.
    pub map: &'a str,
    pub title: &'a str,
    pub mode: Option<Mode>,
    /// A match of Mann vs. Machine, whatever `mode` says.
    pub mvm: bool,
    /// Whether a texture is there. None is not known yet.
    pub has_image: &'a dyn Fn(&str) -> Option<bool>,
    /// What to say of a map that the game has no words for.
    pub otherwise: &'a str,
}

pub fn map_info(common: &Common, of: &MapInfo) -> Made {
    let mut fill = Fill::default();
    let mode = if of.mvm {
        common.text("Gametype_MVM", "Mann vs. Machine")
    } else {
        of.mode.map(|mode| mode.about().name(common)).unwrap_or_default()
    };
    fill.var("mapname", of.title);
    fill.var("gamemode", mode);
    let map = of.map.to_lowercase();
    let photo = ["maps/menu_photos_", &map].concat();
    fill.set(MAP_INFO, "MapImage", &keys!["image": photo.as_str(), "scaleimage": "1"]);
    let there = (of.has_image)(&["materials/vgui/", &photo].concat()) == Some(true);
    fill.gate.insert(at(MAP_INFO, "MapImage"), there);
    fill.hide(MAP_INFO, &["MapInfoWatchIntro"]);
    // `CTFMapInfoMenu::LoadMapPage`: the map's own words, or else those of its mode.
    let kind = match of.mode {
        _ if of.mvm => Some("mvm"),
        Some(Mode::CpAd) => Some("cp"),
        Some(Mode::Pl) => Some("payload"),
        mode => mode.map(Mode::word),
    };
    let words = common.strings.get(&[&map, "_description"].concat());
    let words = words.or_else(|| common.strings.get(&["default_", kind?, "_description"].concat()));
    let mut scene = build(common, &[MAP_INFO], &fill, None);
    paragraph(common, &mut scene, MAP_INFO, "MapInfoText", words.map_or(of.otherwise, String::as_str));
    let targets = targets(common, &scene, |_, command| match command {
        "continue" => Some(Action::Request(Request::Continue)),
        "back" => Some(Action::Request(Request::Back)),
        _ => None,
    });
    Made::new(scene, targets)
}
