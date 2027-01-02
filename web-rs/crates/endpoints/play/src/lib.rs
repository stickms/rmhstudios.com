//! What the games ask, and what is played for a place: the arcade, leaderboards, tournaments, jams and cards. A part
//! of the site's API: `../registry` lists the endpoints, and `site-api` has what they stand on, under the names its
//! own modules have.

pub mod achievements;
pub mod activity;
pub mod activity_sync;
pub mod altair;
pub mod arcade;
pub mod awards;
pub mod battlepass;
pub mod bingo;
pub mod canvas;
pub mod cards;
pub mod census;
pub mod challenge;
pub mod cloud_saves;
pub mod connections;
pub mod cursed_logic;
pub mod daily_puzzles;
pub mod deadlock;
pub mod doctrine;
pub mod dream_rift;
pub mod engagement;
pub mod exchange;
pub mod gabriels_horn;
pub mod games;
pub mod globeset;
pub mod guides;
pub mod hunt;
pub mod jam_entries;
pub mod jam_votes;
pub mod jams;
pub mod laundry_sort;
pub mod leaderboards;
pub mod lights_out;
pub mod lists;
pub mod marathon_lists;
pub mod market;
pub mod neon_driftway;
pub mod nightrail;
pub mod predictions;
pub mod ranked;
pub mod replays;
pub mod rmhbox;
pub mod rmhcharacters;
pub mod rmhmusic;
pub mod rmhtype;
pub mod signal_forge;
pub mod slice_it;
pub mod slice_rest;
pub mod speedrun;
pub mod streak;
pub mod temple_of_joy;
pub mod tournament_claim;
pub mod tournaments;
pub mod vega;
pub mod velum2099;
pub mod versecraft;
pub mod void_breaker;
pub mod wheel;

pub(crate) use site_api::{
    App, arcade_lists, cache, catalog, client_ip, coins, days, db, developer, discord, endpoint, entitle, fail, guard,
    id, idempotency, js, limit, metrics, music_boards, notify, outbound, paths, people, play_lists, reply,
    restrictions, session, time_cursor, valid, visible, zod, zone,
};
