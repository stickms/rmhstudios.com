//! What is played: the games and apps, their store and cards, the arena, tournaments, jams, daily puzzles, predictions
//! and the wallet. A part of the site's pages: `../registry` lists their addresses, and `site-ui` has what they are
//! drawn with, under the names its own modules have.

// The pages drawn as one deep view type ask the compiler for more than its usual depth.
#![recursion_limit = "256"]

pub mod arcade;
pub mod arena;
pub mod canvas;
pub mod card_inventory;
pub mod card_market;
pub mod card_trades;
pub mod cards_common;
pub mod daily_connections;
pub mod deadlock;
pub mod dh_rooms;
pub mod exclusion;
pub mod games;
pub mod games_hub;
pub mod games_member;
pub mod games_profile;
pub mod games_shop;
pub mod games_store;
pub mod games_store_title;
pub mod hunt;
pub mod jam_admin;
pub mod jam_team;
pub mod jams;
pub mod join;
pub mod ledger;
pub mod lights_out;
pub mod marathon;
pub mod packs;
pub mod predictions;
pub mod predictions_casino;
pub mod predictions_more;
pub mod progress;
pub mod slice_hub;
pub mod slice_pages;
pub mod speedruns;
pub mod steam;
pub mod tournament;
pub mod trade;
pub mod wallet;

pub(crate) use site_ui::page::*;
pub(crate) use site_ui::{address, avatar, calc, dates, i18n, icons, islands, layout, link, titles, ui, viewer};
