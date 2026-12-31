//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod account;
mod achievements;
mod activity;
mod admin;
mod admin_actions;
mod admin_albums;
mod admin_appeals;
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
mod admin_insights;
mod admin_jobs;
mod admin_library;
mod admin_lookup;
mod admin_medschools;
mod admin_members;
mod admin_misc;
mod admin_notes;
mod admin_outbox;
mod admin_reads;
mod admin_records;
mod admin_rideshare;
mod admin_stories;
mod admin_sweeps;
mod admin_uploads;
mod admin_webhooks;
mod altair;
mod arcade;
mod battlepass;
mod bingo;
mod blog;
mod bookmarks;
mod books;
mod build_talk;
mod builds;
mod calc;
mod calls;
mod cards;
mod communities;
mod creations;
mod creator;
mod cursed_logic;
mod daily_puzzles;
pub(crate) mod datacenter;
mod deadlock;
mod decks;
mod delight;
mod developer_console;
mod discovery;
mod doctrine;
mod dream_rift;
mod emoji;
mod engagement;
pub mod exchange;
mod explore;
mod feed_controls;
mod feed_tools;
mod follows;
mod gabriels_horn;
mod games;
mod globeset;
mod groups;
mod handles;
mod history;
mod home;
mod hunt;
mod inbox;
mod laundry_sort;
mod leaderboards;
mod library;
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
mod media_files;
mod member_safety;
mod memory;
mod messages;
mod mutes;
mod neon_driftway;
mod news;
mod nightrail;
mod notifications;
mod outside;
mod personas;
mod planner;
mod playlists;
mod post;
mod post_actions;
mod post_extras;
mod post_states;
mod predictions;
mod preferences;
mod presence;
mod profile;
mod push;
mod qotd;
mod ranked;
mod reading;
mod rebar;
mod recipes;
mod referrals;
mod reminders;
mod removal;
mod removals;
mod research;
mod review;
mod rideshare;
mod rideshare_maps;
mod rmhcharacters;
mod rmhcode;
mod rmhtype;
mod saved_replies;
mod saves;
mod schedule;
mod scheduled;
mod search;
mod series;
mod settings;
mod shop;
mod signal_forge;
mod sitewide_announcement;
mod slice_it;
mod speedrun;
mod streak;
mod streams;
mod studio;
mod study;
mod studying;
mod temple_of_joy;
mod themes;
mod timeline;
mod today;
mod tournaments;
mod translate;
mod tube;
mod uploads;
mod v1;
mod v1_body;
mod v1_content;
mod v1_me;
mod v1_mine;
mod v1_search;
mod v1_social;
mod v1_webhooks;
mod v1_write_decks;
mod v1_write_own;
mod v1_write_play;
mod vega;
mod velum2099;
mod versecraft;
mod vibe;
mod viewer;
mod void_breaker;
mod waiting;
mod wheel;
mod wiki_sso;
mod wishlist;
mod wrapped;

/// Written, and not compared with Node yet: **Node goes on answering them**. A line goes when its cases pass
/// (testing/integration/rust-api). Nothing that is written is live before that.
const UNPROVEN: &[&str] = &[
    "POST /api/admin/emoji-packs/$id",
    "POST /api/admin/appeals/$id",
    "PATCH /api/admin/api-keys/$id",
    "POST /api/admin/communities/$slug/delist",
    "PUT /api/admin/communities/$slug/owner",
    "PATCH /api/admin/feedback/$id",
    "POST /api/admin/daily-puzzles/review",
];

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    let mut all: Vec<Endpoint> = [
        admin_uploads::endpoints(),
        books::endpoints(),
        account::endpoints(),
        admin::endpoints(),
        admin_actions::endpoints(),
        admin_albums::endpoints(),
        admin_appeals::endpoints(),
        admin_bots::endpoints(),
        admin_census::endpoints(),
        admin_canvas::endpoints(),
        admin_coins::endpoints(),
        admin_communities::endpoints(),
        admin_content::endpoints(),
        admin_delight::endpoints(),
        admin_medschools::endpoints(),
        admin_library::endpoints(),
        admin_lookup::endpoints(),
        admin_desk_ops::endpoints(),
        admin_feedback::endpoints(),
        admin_flags::endpoints(),
        admin_insights::endpoints(),
        admin_jobs::endpoints(),
        admin_desk::endpoints(),
        admin_misc::endpoints(),
        admin_members::endpoints(),
        admin_notes::endpoints(),
        admin_outbox::endpoints(),
        admin_reads::endpoints(),
        admin_records::endpoints(),
        admin_rideshare::endpoints(),
        admin_stories::endpoints(),
        admin_sweeps::endpoints(),
        admin_webhooks::endpoints(),
        bookmarks::endpoints(),
        activity::endpoints(),
        blog::endpoints(),
        build_talk::endpoints(),
        builds::endpoints(),
        calls::endpoints(),
        communities::endpoints(),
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
        feed_controls::endpoints(),
        feed_tools::endpoints(),
        follows::endpoints(),
        gabriels_horn::endpoints(),
        games::endpoints(),
        groups::endpoints(),
        history::endpoints(),
        home::endpoints(),
        inbox::endpoints(),
        laundry_sort::endpoints(),
        leaderboards::endpoints(),
        hunt::endpoints(),
        library::endpoints(),
        lights_out::endpoints(),
        marathon_lists::endpoints(),
        market::endpoints(),
        media_files::endpoints(),
        med_lists::endpoints(),
        med_member::endpoints(),
        med_detail::endpoints(),
        med_flows::endpoints(),
        med_insight::endpoints(),
        med_secondaries::endpoints(),
        med_public::endpoints(),
        member_safety::endpoints(),
        messages::endpoints(),
        neon_driftway::endpoints(),
        mutes::endpoints(),
        news::endpoints(),
        nightrail::endpoints(),
        notifications::endpoints(),
        outside::endpoints(),
        playlists::endpoints(),
        personas::endpoints(),
        post::endpoints(),
        post_actions::endpoints(),
        post_extras::endpoints(),
        post_states::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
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
        removals::endpoints(),
        saves::endpoints(),
        scheduled::endpoints(),
        search::endpoints(),
        series::endpoints(),
        settings::endpoints(),
        shop::endpoints(),
        slice_it::endpoints(),
        signal_forge::endpoints(),
        speedrun::endpoints(),
        streak::endpoints(),
        temple_of_joy::endpoints(),
        streams::endpoints(),
        themes::endpoints(),
        timeline::endpoints(),
        uploads::endpoints(),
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
        datacenter::endpoints(),
        developer_console::endpoints(),
        exchange::endpoints(),
        globeset::endpoints(),
        handles::endpoints(),
        memory::endpoints(),
        presence::endpoints(),
        rebar::endpoints(),
        rmhcode::endpoints(),
        rideshare::endpoints(),
        rideshare_maps::endpoints(),
        saved_replies::endpoints(),
        translate::endpoints(),
        v1::endpoints(),
        v1_content::endpoints(),
        v1_me::endpoints(),
        v1_mine::endpoints(),
        v1_search::endpoints(),
        v1_social::endpoints(),
        velum2099::endpoints(),
        v1_write_decks::endpoints(),
        v1_write_own::endpoints(),
        v1_write_play::endpoints(),
        v1_webhooks::endpoints(),
        wiki_sso::endpoints(),
    ]
    .into_iter()
    .flatten()
    .filter(|endpoint| !UNPROVEN.contains(&&*format!("{} {}", endpoint.method, endpoint.path)))
    .collect();
    all.extend(crate::developer::preflights(&all));
    all
}
