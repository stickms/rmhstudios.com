//! The feed and the people: posts, search, the streams, profiles, communities and messages. A part of the site's API:
//! `../registry` lists the endpoints, and `site-api` has what they stand on, under the names its own modules have.

pub mod build_talk;
pub mod builds;
pub mod calls;
pub mod circle;
pub mod communities;
pub mod communities_admin;
pub mod communities_join;
pub mod communities_members;
pub mod communities_mod;
pub mod communities_ownership;
pub mod community_goals;
pub mod community_guard;
pub mod community_pages;
pub mod context_notes;
pub mod creations;
pub mod creator;
pub mod delight;
pub mod discovery;
pub mod emoji;
pub mod events;
pub mod explore;
pub mod feed_controls;
pub mod feed_tools;
pub mod feeds;
pub mod follows;
pub mod friendly;
pub mod gifting;
pub mod groups;
pub mod home;
pub mod inbox;
pub mod messages;
pub mod mutes;
pub mod office_hours;
pub mod outside;
pub mod personas;
pub mod photo;
pub mod post;
pub mod post_actions;
pub mod post_extras;
pub mod post_states;
pub mod presence;
pub mod profile;
pub mod profile_extras;
pub mod qotd;
pub mod read_alongs;
pub mod requests;
pub mod reviews;
pub mod saved_replies;
pub mod scheduled;
pub mod search;
pub mod spaces;
pub mod streams;
pub mod studio;
pub mod timeline;
pub mod today;
pub mod waiting;
pub mod webrings;
pub mod when;
pub mod wishlist;
pub mod wrapped;

pub(crate) use site_api::{
    App, Place, cache, chats, client_ip, coins, cursor, db, discord, endpoint, entitle, explore_map, fail, fuzzy,
    guard, id, js, limit, metrics, notify, outbound, people, picture, posts, profile_modules, ranking, reply,
    restrictions, safe_fetch, session, stream, unfurl, valid, visible, zod,
};
