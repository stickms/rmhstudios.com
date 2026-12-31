//! winver (`AboutApp.tsx`).

use kit::Html;
use maud::html;
use serde::{Deserialize, Serialize};

use crate::engine::state::DUNESDAY;
use crate::engine::vfs::{self, QUOTA_BYTES};
use crate::ui::app::{App, At, Ctx};

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Ok,
}

pub struct About {
    /// The sandbox's size in KB as the window opened.
    used: usize,
}

impl App for About {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        // As React's button has `autoFocus`.
        ctx.focus(".ds-os-win--active .ds-dialog-foot .ds-btn7");
        Self { used: vfs::byte_size(&ctx.desk.os.vfs).div_ceil(1024) }
    }

    fn update(&mut self, Msg::Ok: Msg, ctx: &mut Ctx<Msg>) {
        ctx.close();
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let version = "Dunesday 7 · Version 6.1 (Build 7601: Service Pack Doomsday)";
        let copyright = "© RMH Studios. A fan-made marathon planner; not affiliated with Microsoft, Marvel or Legendary.";
        let credits = "Window frames from 7.css by Khang Nguyen (MIT). Icons drawn for Dunesday 7.";
        let storage = t.with(
            "about-storage",
            "Sandbox storage: {{used}} KB of {{total}} KB used",
            &[("used", &self.used), ("total", &(QUOTA_BYTES / 1024))],
        );
        html! {
            div class="ds-about" {
                div class="ds-about-banner" aria-hidden="true" {
                    span class="ds-orb7 ds-orb7--static" { span class="ds-orb7-flag" {} }
                    span class="ds-about-word" { "Dunesday" b { "7" } small { "Ultimate" } }
                }
                hr;
                p { (t.s("about-version", version)) br; (t.s("about-copyright", copyright)) }
                p { (t.s("about-licensed", "This product is licensed to:")) br; strong { (at.desk.name()) } }
                p {
                    (t.with("about-target", "Countdown target: {{date}}", &[("date", &DUNESDAY)])) br; (storage)
                }
                p class="ds-about-credits" { (t.s("about-credits", credits)) }
                div class="ds-dialog-foot" {
                    button type="button" class="ds-btn7" data-do=(at.act(Msg::Ok)) { (t.s("ok", "OK")) }
                }
            }
        }
    }
}
