//! A Windows 7 message box (`DialogApp.tsx`): params `text` and `icon`. Enter or Escape dismisses it.

use kit::{Html, Key};
use maud::html;
use serde::{Deserialize, Serialize};

use crate::ui::app::{App, At, Ctx};
use crate::ui::icons::icon;
use crate::ui::sfx::Sfx;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Ok,
}

pub struct Dialog;

impl App for Dialog {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let loud = matches!(ctx.param("icon").as_deref(), Some("error" | "warning"));
        ctx.sfx(if loud { Sfx::Undo } else { Sfx::Bloop });
        ctx.focus(".ds-os-win--active .ds-dialog .ds-btn7");
        Self
    }

    fn update(&mut self, Msg::Ok: Msg, ctx: &mut Ctx<Msg>) {
        ctx.close();
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let name = at.param("icon").filter(|i| ["warning", "error", "question"].contains(i)).unwrap_or("info");
        html! {
            div class="ds-dialog" role="alert" {
                div class="ds-dialog-body" {
                    (icon(name, 32))
                    p { (at.param("text").unwrap_or_default()) }
                }
                div class="ds-dialog-foot" {
                    button type="button" class="ds-btn7" data-do=(at.act(Msg::Ok)) { (at.t.s("ok", "OK")) }
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        (key.key == "Escape").then_some(Msg::Ok)
    }
}
