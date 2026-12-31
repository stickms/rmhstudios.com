//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod account;
mod achievements;
mod activity;
mod admin;
mod admin_appeals;
mod admin_canvas;
mod admin_communities;
mod admin_content;
mod admin_delight;
mod admin_feedback;
mod admin_flags;
mod admin_insights;
mod admin_notes;
mod admin_outbox;
mod admin_records;
mod admin_rideshare;
mod admin_stories;
mod altair;
mod arcade;
mod battlepass;
mod bingo;
mod blog;
mod bookmarks;
mod books;
mod build_talk;
mod builds;
mod canvas;
mod calc;
mod calls;
mod cards;
mod communities;
mod community_about;
mod community_goals;
mod community_guard;
mod community_mod;
mod context_notes;
mod creations;
mod creator;
mod cursed_logic;
mod daily_puzzles;
mod deadlock;
mod decks;
mod delight;
mod discovery;
mod doctrine;
mod dream_rift;
mod emoji;
mod engagement;
mod explore;
mod feeds;
mod follow_lists;
mod follows;
mod friendly;
mod gifting;
mod feed_controls;
mod feed_tools;
mod gabriels_horn;
mod games;
mod groups;
mod guides;
mod history;
mod home;
mod hunt;
mod inbox;
mod laundry_sort;
mod leaderboards;
mod library;
mod lists;
mod lights_out;
mod marathon_lists;
mod market;
pub(crate) mod med;
mod med_detail;
mod med_flows;
mod med_insight;
mod med_lists;
mod med_member;
mod med_public;
mod med_release;
mod med_secondaries;
mod messages;
mod mutes;
mod neon_driftway;
mod news;
mod nightrail;
mod notifications;
mod photo;
mod personas;
mod planner;
mod playlists;
mod post;
mod post_actions;
mod post_extras;
mod post_states;
mod predictions;
mod preferences;
mod profile;
mod profile_reads;
mod requests;
mod push;
mod qotd;
mod ranked;
mod reading;
mod recipes;
mod referrals;
mod reminders;
mod removal;
mod research;
mod review;
mod rmhcharacters;
mod rmhtype;
mod saves;
mod schedule;
mod scheduled;
mod search;
mod series;
mod settings;
mod shop;
mod stamps;
mod signal_forge;
mod sitewide_announcement;
mod slice_it;
mod speedrun;
mod streak;
mod studio;
mod study;
mod studying;
mod temple_of_joy;
mod themes;
mod timeline;
mod today;
mod tournaments;
mod tube;
mod vega;
mod versecraft;
mod vibe;
mod viewer;
mod void_breaker;
mod waiting;
mod webrings;
mod wheel;

/// Written, and not compared with Node yet: **Node goes on answering them**. A line goes when its cases pass
/// (testing/integration/rust-api). Nothing that is written is live before that.
const UNPROVEN: &[&str] = &[];
mod wishlist;
mod wrapped;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        books::endpoints(),
        account::endpoints(),
        admin::endpoints(),
        admin_appeals::endpoints(),
        admin_canvas::endpoints(),
        admin_communities::endpoints(),
        admin_content::endpoints(),
        admin_delight::endpoints(),
        admin_feedback::endpoints(),
        admin_flags::endpoints(),
        admin_insights::endpoints(),
        admin_notes::endpoints(),
        admin_outbox::endpoints(),
        admin_records::endpoints(),
        admin_rideshare::endpoints(),
        admin_stories::endpoints(),
        bookmarks::endpoints(),
        activity::endpoints(),
        blog::endpoints(),
        build_talk::endpoints(),
        builds::endpoints(),
        canvas::endpoints(),
        calls::endpoints(),
        communities::endpoints(),
        community_about::endpoints(),
        community_goals::endpoints(),
        community_mod::endpoints(),
        context_notes::endpoints(),
        creations::endpoints(),
        creator::endpoints(),
        deadlock::endpoints(),
        delight::endpoints(),
        discovery::endpoints(),
        doctrine::endpoints(),
        achievements::endpoints(),
        altair::endpoints(),
        arcade::endpoints(),
        battlepass::endpoints(),
        cards::endpoints(),
        cursed_logic::endpoints(),
        daily_puzzles::endpoints(),
        dream_rift::endpoints(),
        emoji::endpoints(),
        engagement::endpoints(),
        explore::endpoints(),
        feeds::endpoints(),
        follow_lists::endpoints(),
        follows::endpoints(),
        friendly::endpoints(),
        gifting::endpoints(),
        feed_controls::endpoints(),
        feed_tools::endpoints(),
        gabriels_horn::endpoints(),
        games::endpoints(),
        groups::endpoints(),
        guides::endpoints(),
        history::endpoints(),
        home::endpoints(),
        inbox::endpoints(),
        laundry_sort::endpoints(),
        leaderboards::endpoints(),
        hunt::endpoints(),
        library::endpoints(),
        lists::endpoints(),
        lights_out::endpoints(),
        marathon_lists::endpoints(),
        market::endpoints(),
        med_lists::endpoints(),
        med_member::endpoints(),
        med_detail::endpoints(),
        med_flows::endpoints(),
        med_insight::endpoints(),
        med_secondaries::endpoints(),
        med_public::endpoints(),
        messages::endpoints(),
        neon_driftway::endpoints(),
        mutes::endpoints(),
        news::endpoints(),
        nightrail::endpoints(),
        notifications::endpoints(),
        photo::endpoints(),
        playlists::endpoints(),
        personas::endpoints(),
        post::endpoints(),
        post_actions::endpoints(),
        post_extras::endpoints(),
        post_states::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        profile_reads::endpoints(),
        requests::endpoints(),
        reading::endpoints(),
        research::endpoints(),
        ranked::endpoints(),
        rmhtype::endpoints(),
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
        stamps::endpoints(),
        slice_it::endpoints(),
        signal_forge::endpoints(),
        speedrun::endpoints(),
        streak::endpoints(),
        temple_of_joy::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        tube::endpoints(),
        tournaments::endpoints(),
        vega::endpoints(),
        sitewide_announcement::endpoints(),
        studio::endpoints(),
        today::endpoints(),
        versecraft::endpoints(),
        vibe::endpoints(),
        viewer::endpoints(),
        void_breaker::endpoints(),
        waiting::endpoints(),
        webrings::endpoints(),
        study::endpoints(),
        recipes::endpoints(),
        planner::endpoints(),
        decks::endpoints(),
        review::endpoints(),
        studying::endpoints(),
        bingo::endpoints(),
        schedule::endpoints(),
        calc::endpoints(),
        wheel::endpoints(),
        wrapped::endpoints(),
        wishlist::endpoints(),
    ]
    .into_iter()
    .flatten()
    .filter(|endpoint| !UNPROVEN.contains(&&*format!("{} {}", endpoint.method, endpoint.path)))
    .collect()
}
