//! Solitaire (`SolitaireApp.tsx`): Klondike on the card table. Its statistics are kept under `dunesday:solitaire`.

pub mod rules;

use kit::{Html, Key};

use crate::apps::cards::table::{Msg, Table};
use crate::ui::app::{App, At, Ctx};

const KEY: &str = "dunesday:solitaire";

pub struct Solitaire(pub Table);

impl App for Solitaire {
    type Msg = Msg;
    const KEYS: &'static [&'static str] = &[KEY];

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        Self(Table::open(ctx, false, KEY))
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
