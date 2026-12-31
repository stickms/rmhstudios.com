//! A menu that drops from a button or from a box (`vgui::Menu`), as a file made for the scene.

use tf2_hud::js::units;
use tf2_hud::layout::Rect;

use crate::common::{Common, block, keys, num, quoted};

pub const FILE: &str = "resource/ui/_rmh_dropped_menu.res";

pub struct Item {
    pub label: String,
    pub command: String,
}

/// How it looks: a font, how high a line is in units of the files, and whether it is as wide as the box above it.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub font: &'a str,
    pub row: f64,
    pub under: bool,
}

/// At the button it was opened from, and on the screen.
pub const BY_BUTTON: Look = Look { font: "HudFontMediumSecondary", row: 22.0, under: false };
/// The list of a combo box.
pub const BY_BOX: Look = Look { font: "HudFontSmallest", row: 14.0, under: true };

pub fn make(common: &Common, items: &[Item], from: Rect, look: Look) -> String {
    let (scale, screen) = (common.scale(), common.screen);
    let px = common.font(look.font).map_or(24.0, |(_, px)| px);
    // No text is measured: a letter of these fonts is about half as wide as it is high.
    let longest = items.iter().map(|item| units(&item.label)).max().unwrap_or(0) as f64;
    let words = (longest * px * 0.5 / scale).ceil() + 20.0;
    let wide = if look.under { words.max(from.w / scale) } else { words };
    let tall = items.len() as f64 * look.row + 8.0;
    let left = if look.under { from.x } else { from.x + from.w / 2.0 };
    let x = left.min(screen.w - wide * scale) / scale;
    let y = (from.y + from.h).min(screen.h - tall * scale) / scale;
    let mut rows = String::new();
    for (at, item) in items.iter().enumerate() {
        let name = ["Item", &at.to_string()].concat();
        rows += &block(
            &name,
            &keys![
                "ControlName": "CExButton", "fieldName": name.as_str(), "xpos": "4",
                "ypos": num(4.0 + at as f64 * look.row), "zpos": "2", "wide": num(wide - 8.0), "tall": num(look.row),
                "visible": "1", "enabled": "1", "labelText": item.label.as_str(), "command": item.command.as_str(),
                "font": look.font, "textAlignment": "west", "textinsetx": "6", "border_default": "",
                "border_armed": "", "defaultFgColor_override": "Menu.TextColor",
                "defaultBgColor_override": "Menu.BgColor", "armedFgColor_override": "Menu.ArmedTextColor",
                "armedBgColor_override": "Menu.ArmedBgColor",
            ],
            "",
        );
    }
    let frame = block(
        "RmhMenuPopup",
        &keys![
            "ControlName": "EditablePanel", "fieldName": "RmhMenuPopup", "xpos": num(x), "ypos": num(y),
            "zpos": "30000", "wide": num(wide), "tall": num(tall), "visible": "1", "enabled": "1",
            "paintbackground": "1", "border": "NotificationDefault",
        ],
        &rows,
    );
    [&quoted(FILE), " { ", &frame, "}"].concat()
}
