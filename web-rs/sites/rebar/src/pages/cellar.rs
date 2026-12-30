//! `/rebar-rutabaga/cellar`.

use site_ui::Address;
use site_ui::pages::{Answers, Drawn};

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    None
}
