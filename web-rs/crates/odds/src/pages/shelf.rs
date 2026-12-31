//! /rmhcode and its CLI sign-in, the embeds, a replay and the referral landing. The vibe pages (`/v/*`) are React's:
//! their sandbox host, its bridge and the post composer are not ported.

use site_ui::Page;

mod embed;
#[path = "../player.rs"]
mod player;
mod referral;
mod replay;
mod rmhcode;

pub static PAGES: &[Page] =
    &[rmhcode::INDEX, rmhcode::AUTH, embed::POST, embed::REPLAY, replay::VIEWER, referral::REFERRAL];
