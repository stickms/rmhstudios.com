//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod activity;
mod blog;
mod build_talk;
mod builds;
mod communities;
mod creations;
mod creator;
mod delight;
mod discovery;
mod emoji;
mod engagement;
mod explore;
mod feed_controls;
mod feed_tools;
mod follows;
mod groups;
mod history;
mod home;
mod library;
mod market;
mod messages;
mod news;
mod notifications;
mod personas;
mod post;
mod post_actions;
mod post_extras;
mod post_states;
mod predictions;
mod preferences;
mod profile;
mod push;
mod qotd;
mod referrals;
mod reminders;
mod removal;
mod rmhcharacters;
mod saves;
mod scheduled;
mod search;
mod series;
mod settings;
mod shop;
mod sitewide_announcement;
mod studio;
mod themes;
mod timeline;
mod today;
mod versecraft;
mod viewer;
mod waiting;
mod wishlist;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        activity::endpoints(),
        blog::endpoints(),
        build_talk::endpoints(),
        builds::endpoints(),
        communities::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        delight::endpoints(),
        discovery::endpoints(),
        emoji::endpoints(),
        engagement::endpoints(),
        explore::endpoints(),
        feed_controls::endpoints(),
        feed_tools::endpoints(),
        follows::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        library::endpoints(),
        market::endpoints(),
        messages::endpoints(),
        news::endpoints(),
        notifications::endpoints(),
        personas::endpoints(),
        post::endpoints(),
        post_actions::endpoints(),
        post_extras::endpoints(),
        post_states::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        push::endpoints(),
        qotd::endpoints(),
        referrals::endpoints(),
        reminders::endpoints(),
        removal::endpoints(),
        rmhcharacters::endpoints(),
        saves::endpoints(),
        scheduled::endpoints(),
        search::endpoints(),
        series::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        sitewide_announcement::endpoints(),
        studio::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        today::endpoints(),
        versecraft::endpoints(),
        viewer::endpoints(),
        waiting::endpoints(),
        wishlist::endpoints(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
