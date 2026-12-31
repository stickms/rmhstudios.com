//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod account;
mod admin;
mod admin_actions;
mod admin_albums;
mod admin_appeals;
mod admin_ban;
mod admin_bots;
mod admin_canvas;
mod admin_census;
mod admin_coins;
mod admin_communities;
mod admin_content;
mod admin_delight;
mod admin_desk;
mod admin_desk_ops;
mod admin_feedback;
mod admin_flags;
mod admin_grants;
mod admin_insights;
mod admin_jobs;
mod admin_library;
mod admin_logs;
mod admin_lookup;
mod admin_medschools;
mod admin_members;
mod admin_misc;
mod admin_moderation;
mod admin_notes;
mod admin_outbox;
mod admin_payouts;
mod admin_reads;
mod admin_records;
mod admin_rideshare;
mod admin_stories;
mod admin_sweeps;
mod admin_webhooks;
mod bookmarks;
mod builds;
mod calls;
mod communities;
mod creations;
mod creator;
mod discovery;
mod explore;
mod follows;
mod groups;
mod history;
mod home;
mod inbox;
mod library;
mod market;
mod member_safety;
mod messages;
mod mutes;
mod news;
mod notifications;
mod playlists;
mod post;
mod predictions;
mod preferences;
mod profile;
mod removals;
mod saves;
mod search;
mod settings;
mod shop;
mod themes;
mod timeline;
mod tube;
mod viewer;
mod waiting;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        account::endpoints(),
        admin::endpoints(),
        admin_actions::endpoints(),
        admin_albums::endpoints(),
        admin_appeals::endpoints(),
        admin_ban::endpoints(),
        admin_bots::endpoints(),
        admin_census::endpoints(),
        admin_canvas::endpoints(),
        admin_coins::endpoints(),
        admin_communities::endpoints(),
        admin_content::endpoints(),
        admin_delight::endpoints(),
        admin_grants::endpoints(),
        admin_medschools::endpoints(),
        admin_library::endpoints(),
        admin_lookup::endpoints(),
        admin_desk_ops::endpoints(),
        admin_feedback::endpoints(),
        admin_flags::endpoints(),
        admin_insights::endpoints(),
        admin_logs::endpoints(),
        admin_jobs::endpoints(),
        admin_desk::endpoints(),
        admin_misc::endpoints(),
        admin_moderation::endpoints(),
        admin_members::endpoints(),
        admin_notes::endpoints(),
        admin_outbox::endpoints(),
        admin_payouts::endpoints(),
        admin_reads::endpoints(),
        admin_records::endpoints(),
        admin_rideshare::endpoints(),
        admin_stories::endpoints(),
        admin_sweeps::endpoints(),
        admin_webhooks::endpoints(),
        bookmarks::endpoints(),
        builds::endpoints(),
        calls::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        discovery::endpoints(),
        explore::endpoints(),
        follows::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        inbox::endpoints(),
        library::endpoints(),
        market::endpoints(),
        member_safety::endpoints(),
        messages::endpoints(),
        mutes::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        playlists::endpoints(),
        post::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        removals::endpoints(),
        saves::endpoints(),
        search::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        tube::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
