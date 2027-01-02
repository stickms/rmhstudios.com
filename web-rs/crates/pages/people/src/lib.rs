//! What is read and who wrote it: the home page, posts, the news, Logs, the library, Explore, profiles, communities
//! and messages. A part of the site's pages: `../registry` lists their addresses, and `site-ui` has what they are
//! drawn with, under the names its own modules have.

// The pages drawn as one deep view type ask the compiler for more than its usual depth.
#![recursion_limit = "256"]

pub mod album;
pub mod blog;
pub mod calendar;
pub mod communities;
pub mod communities_tabs;
pub mod community;
pub mod community_member;
pub mod community_mod;
pub mod community_tabs;
pub mod credits;
pub mod explore;
pub mod explore_map;
pub mod follows;
pub mod gifting;
pub mod groups;
pub mod handbook;
pub mod help;
pub mod history;
pub mod home;
pub mod home_mine;
pub mod hours;
pub mod hubs;
pub mod inbox;
pub mod library;
pub mod library_book;
pub mod library_playlist;
pub mod library_reading;
pub mod library_time;
pub mod meet;
pub mod messages;
pub mod moment;
pub mod museum;
pub mod news;
pub mod news_article;
pub mod news_picture;
pub mod news_stories;
pub mod news_story;
pub mod out;
pub mod photo;
pub mod post;
pub mod post_history;
pub mod post_widgets;
pub mod profile;
pub mod profile_guestbook;
pub mod profile_show;
pub mod qotd;
pub mod requests;
pub mod sections;
pub mod share;
pub mod spaces;
pub mod tag;
pub mod talk;
pub mod talk_rich;
pub mod thread;

pub(crate) use site_ui::page::*;
pub(crate) use site_ui::{address, avatar, calc, dates, i18n, icons, islands, layout, link, nav, titles, ui, viewer};
