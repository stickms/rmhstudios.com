//! A member’s own: the doors, the settings, the shop, what they make, the developer’s desk, the Toolbox and studying.
//! A part of the site's pages: `../registry` lists their addresses, and `site-ui` has what they are drawn with, under
//! the names its own modules have.

// The pages drawn as one deep view type ask the compiler for more than its usual depth.
#![recursion_limit = "256"]

pub mod analytics;
pub mod announcement_related;
pub mod build_issues;
pub mod builds;
pub mod connections;
pub mod create;
pub mod create_builds;
pub mod create_earnings;
pub mod create_insights;
pub mod create_manage;
pub mod create_personas;
pub mod create_submit;
pub mod deck;
pub mod developer;
pub mod developer_explorer;
pub mod developer_webhooks;
pub mod door;
pub mod drafts;
pub mod feeds;
pub mod office;
pub mod persona;
pub mod pile_on;
pub mod practice;
pub mod review;
pub mod rings;
pub mod saves;
pub mod series;
pub mod settings;
pub mod settings_acts;
pub mod settings_appearance;
pub mod settings_content;
pub mod settings_device;
pub mod settings_keys;
pub mod settings_lists;
pub mod settings_people;
pub mod settings_privacy;
pub mod settings_profile;
pub mod settings_saves;
pub mod settings_security;
pub mod settings_security_brands;
pub mod settings_security_kinds;
pub mod settings_security_log;
pub mod settings_sidebar;
pub mod settings_tell;
pub mod settings_themes;
pub mod settings_trash;
pub mod store;
pub mod store_daily;
pub mod store_lists;
pub mod store_market;
pub mod store_member;
pub mod store_seller;
pub mod study;
pub mod tool;
pub mod tool_forms;
pub mod tools;
pub mod translate;

pub(crate) use site_ui::page::*;
pub(crate) use site_ui::{address, avatar, calc, dates, i18n, icons, layout, link, nav, shell, titles, ui, viewer};
