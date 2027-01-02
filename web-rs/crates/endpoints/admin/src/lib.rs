//! The admin desk, and the developer API (`/api/v1`) with the desk of its keys. A part of the site's API:
//! `../registry` lists the endpoints, and `site-api` has what they stand on, under the names its own modules have.

pub mod admin;
pub mod admin_actions;
pub mod admin_albums;
pub mod admin_appeals;
pub mod admin_b_accounts;
pub mod admin_b_desk;
pub mod admin_b_files;
pub mod admin_b_mail;
pub mod admin_b_moderation;
pub mod admin_b_ops;
pub mod admin_b_sweep;
pub mod admin_ban;
pub mod admin_bots;
pub mod admin_canvas;
pub mod admin_census;
pub mod admin_coins;
pub mod admin_communities;
pub mod admin_content;
pub mod admin_delight;
pub mod admin_desk;
pub mod admin_desk_ops;
pub mod admin_feedback;
pub mod admin_flags;
pub mod admin_grants;
pub mod admin_insights;
pub mod admin_jobs;
pub mod admin_library;
pub mod admin_logs;
pub mod admin_lookup;
pub mod admin_medschools;
pub mod admin_members;
pub mod admin_misc;
pub mod admin_moderation;
pub mod admin_notes;
pub mod admin_outbox;
pub mod admin_page_speed;
pub mod admin_payouts;
pub mod admin_reads;
pub mod admin_records;
pub mod admin_rideshare;
pub mod admin_stories;
pub mod admin_sweeps;
pub mod admin_uploads;
pub mod admin_webhooks;
pub mod developer_console;
pub mod v1;
pub mod v1_body;
pub mod v1_content;
pub mod v1_me;
pub mod v1_mine;
pub mod v1_search;
pub mod v1_social;
pub mod v1_webhooks;
pub mod v1_write_decks;
pub mod v1_write_own;
pub mod v1_write_play;

pub(crate) use site_api::{
    PlainChart, ai, brand, cache, catalog, coins, db, developer, developer_input, endpoint, entitle, fail, fuzzy, id,
    js, limit, mail, media, metrics, multipart, music_boards, notify, outbound, people, picture, reply, sniff, storage,
    valid, visible, webhooks,
};
use site_endpoints_member::library;
use site_endpoints_people::search;
use site_endpoints_people::timeline;
