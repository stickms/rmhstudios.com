//! Spider Solitaire (`SpiderApp.tsx`) on the card table. Its statistics are kept under `dunesday:spider`.

pub mod rules;

use kit::{Html, Key};

use crate::apps::cards::table::{Msg, Table};
use crate::ui::app::{App, At, Ctx};

const KEY: &str = "dunesday:spider";

pub struct Spider(pub Table);

impl App for Spider {
    type Msg = Msg;
    const KEYS: &'static [&'static str] = &[KEY];

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        Self(Table::open(ctx, true, KEY))
    }
    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        self.0.update(msg, ctx);
    }
    fn view(&self, at: &At<Msg>) -> Html {
        self.0.view(at)
    }
    fn key(&self, key: &Key) -> Option<Msg> {
        self.0.key(key)
    }
}
