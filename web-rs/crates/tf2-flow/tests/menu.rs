//! The main menu, the loading screen, and the pages on joining (`compare/menu.ts`).

mod common;

use common::{at, compare, list, said, screen, text};
use serde_json::{Value, json};
use tf2_flow::holiday;
use tf2_flow::join::{MapInfo, map_info, motd};
use tf2_flow::loading::Loading;
use tf2_flow::main_menu::{self, Menu, News, Popup};
use tf2_flow::maps::Mode;
use tf2_flow::rank::{Play, Rank};

fn menu(ask: &Value) -> Value {
    let common = screen(ask);
    let day = &ask["day"];
    let mut rolls = list(&day["rolls"]).iter().map(|roll| roll.as_f64().unwrap());
    let mut roll = |n: usize| (rolls.next().unwrap() * n as f64) as usize;
    let look = holiday::look(day["characters"].as_str(), day["ms"].as_f64().unwrap(), &mut roll);
    let news = &ask["news"];
    let medal = &ask["medal"];
    let popup = &ask["popup"];
    let popup = popup.is_object().then(|| {
        let by = text(&popup["at"]).to_owned();
        if popup["kind"] == "rank" { Popup::Rank(by) } else { Popup::Friend(by, at(&popup["friend"])) }
    });
    let index = ask["ad"].as_i64().unwrap() as i32;
    let menu = Menu {
        common,
        in_game: ask["inGame"] == true,
        look: &look,
        background: text(&ask["background"]),
        ad: index,
        news: news.is_object().then(|| News {
            header: text(&news["header"]),
            title: text(&news["title"]),
            date: text(&news["date"]),
            body: text(&news["body"]),
        }),
        has_image: &|_| ask["images"].as_bool(),
        medal: medal.is_object().then(|| Play { name: text(&medal["name"]).to_owned(), at: at(&medal["at"]) as u32 }),
        rank: if ask["rank"] == "comp" { Rank::Competitive } else { Rank::Casual },
        popup: popup.as_ref(),
    };
    let items = popup.as_ref().map(|popup| {
        let items = main_menu::popup_items(&common, popup).into_iter();
        items.map(|item| json!({ "label": item.label, "command": item.command })).collect::<Vec<_>>()
    });
    json!({
        "look": { "conditions": look.conditions, "character": look.character },
        "ads": main_menu::ads(&common).iter().map(|ad| &ad.item).collect::<Vec<_>>(),
        "ad": main_menu::ad(&common, index).map(|ad| ad.item),
        "popup": items,
        "made": menu.make().map(|made| said(&made)),
    })
}

#[test]
fn the_menu_is_the_typescripts() {
    compare("menu", |ask| {
        if ask["commands"].is_array() {
            let commands = list(&ask["commands"]).iter().map(|raw| main_menu::plain_command(text(raw)));
            let chapters = list(&ask["chapters"]).iter().map(|raw| main_menu::backgrounds(text(raw)));
            return json!({ "commands": commands.collect::<Vec<_>>(), "chapters": chapters.collect::<Vec<_>>() });
        }
        let has_image = |_: &str| ask["images"].as_bool();
        let mode = ask["mode"].as_str().and_then(Mode::read);
        let title = ask["title"].as_str().unwrap_or_default();
        let mvm = ask["mvm"] == true;
        let made = match text(&ask["screenOf"]) {
            "menu" => return menu(ask),
            "loading" => Loading {
                common: screen(ask),
                map: ask["map"].as_str(),
                title,
                mode,
                mvm,
                fraction: ask["fraction"].as_f64().unwrap(),
                stage: text(&ask["stage"]),
                pick: ask["pick"].as_f64().unwrap(),
            }
            .make(),
            "motd" => Some(motd(&screen(ask), Some(title).filter(|title| !title.is_empty()), text(&ask["body"]))),
            _ => {
                let map = text(&ask["map"]);
                let of = MapInfo { map, title, mode, mvm, has_image: &has_image, otherwise: text(&ask["body"]) };
                Some(map_info(&screen(ask), &of))
            }
        };
        json!({ "made": made.map(|made| said(&made)) })
    });
}

#[test]
fn a_friends_button_is_known() {
    assert_eq!(main_menu::opens_friend("open_menu 3"), Some(3));
    assert_eq!(main_menu::opens_friend("open_rank_type_menu"), None);
}
