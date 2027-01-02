//! A member’s own: settings, the shop, the library and the news, Med Schools and studying. A part of the site's API:
//! `../registry` lists the endpoints, and `site-api` has what they stand on, under the names its own modules have.

pub mod account;
pub mod blog;
pub mod bookmarks;
pub mod books;
pub mod calc;
pub mod datacenter;
pub mod decks;
pub mod handles;
pub mod history;
pub mod library;
pub mod med;
pub mod med_detail;
pub mod med_flows;
pub mod med_insight;
pub mod med_lists;
pub mod med_member;
pub mod med_public;
pub mod med_release;
pub mod med_secondaries;
pub mod med_tracker;
pub mod media_files;
pub mod member_safety;
pub mod memory;
pub mod news;
pub mod notifications;
pub mod planner;
pub mod playlists;
pub mod preferences;
pub mod push;
pub mod reading;
pub mod reading_marking;
pub mod rebar;
pub mod recipes;
pub mod recurring;
pub mod referrals;
pub mod reminders;
pub mod removal;
pub mod removals;
pub mod research;
pub mod review;
pub mod rideshare;
pub mod rideshare_maps;
pub mod rmhcode;
pub mod saves;
pub mod schedule;
pub mod series;
pub mod settings;
pub mod shop;
pub mod sitewide_announcement;
pub mod stamps;
pub mod study;
pub mod study_test;
pub mod studying;
pub mod subtitles;
pub mod themes;
pub mod translate;
pub mod tube;
pub mod uploads;
pub mod vibe;
pub mod viewer;
pub mod wiki_sso;

pub(crate) use site_api::{
    App, Shortcut, cache, catalog, chats, client_ip, cursor, db, developer_input, endpoint, entitle, fail, featured,
    guard, id, in_time, js, ledger, limit, media, metrics, multipart, notify, outbound, people, picture, posts,
    profile_modules, reply, restrictions, sniff, storage, stream, upsert, valid, visible, webhooks, zone,
};
