//! The endpoints Rust answers. What is not here is Node's.

use crate::endpoint::Endpoint;

mod account;
mod achievements;
mod activity;
mod activity_sync;
mod admin;
mod admin_actions;
mod admin_albums;
mod admin_appeals;
mod admin_b_accounts;
mod admin_b_desk;
mod admin_b_files;
pub(crate) mod admin_b_mail;
mod admin_b_moderation;
mod admin_b_ops;
mod admin_b_sweep;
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
mod cloud_saves;
mod communities;
mod connections;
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
mod feed_controls;
mod feed_tools;
mod follows;
mod gabriels_horn;
mod games;
mod groups;
mod history;
mod home;
mod hunt;
mod inbox;
mod jams;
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
mod med_tracker;
mod media_files;
mod member_safety;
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
mod profile;
mod push;
mod qotd;
mod ranked;
mod reading;
mod reading_marking;
mod recipes;
mod referrals;
mod reminders;
mod removal;
mod removals;
mod replays;
mod research;
mod review;
mod rmhbox;
mod rmhcharacters;
mod rmhmusic;
mod rmhtype;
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
mod slice_rest;
mod speedrun;
mod streak;
/// Today's featured items, for the wishlist job too.
pub use shop::featured as daily_featured;
mod streams;
mod studio;
mod study;
mod study_test;
mod studying;
mod subtitles;
mod temple_of_joy;
mod themes;
mod timeline;
mod today;
mod tournament_claim;
mod tournaments;
mod tube;
mod uploads;
mod vega;
mod versecraft;
mod vibe;
mod viewer;
mod void_breaker;
mod waiting;
mod wheel;

/// Written, and not compared with Node yet: **Node goes on answering them**. A line goes when its cases pass
/// (testing/integration/rust-api). Nothing that is written is live before that.
const UNPROVEN: &[&str] = &[
    // admin_b_mail.rs and admin_b_desk.rs: written, not compared.
    "POST /api/admin/email/preview",
    "POST /api/admin/email/render",
    "POST /api/admin/email/test",
    "POST /api/admin/email/ai/rewrite",
    "POST /api/admin/release-notes/draft",
    "POST /api/admin/studio-challenges",
    "GET /api/admin/publishing",
    "GET /api/admin/view-as",
    "POST /api/admin/vibe/backfill-thumbs",
    "GET /api/admin/reports/groups",
    "GET /api/admin/security-reports",
    "POST /api/admin/security-reports",
    "POST /api/admin/sweeps",
    "PATCH /api/admin/users",
    "POST /api/admin/users/$id/secure",
    "DELETE /api/admin/albums/$id",
    "DELETE /api/admin/albums/$id/slides/$slideId",
    "DELETE /api/admin/library/$id",
    "POST /api/admin/media-sweep/run",
    // Its cases reach only an unconfigured watchdog.
    "GET /api/admin/oncall",
    "POST /api/admin/oncall/alarm",
    "GET /api/admin/library/storage-health",
    "GET /api/admin/reading/stories/$id/suggest",
    "POST /api/admin/media-sweep/preview",
];
mod wishlist;
mod wrapped;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    [
        books::endpoints(),
        account::endpoints(),
        admin::endpoints(),
        admin_actions::endpoints(),
        admin_albums::endpoints(),
        admin_appeals::endpoints(),
        admin_b_desk::endpoints(),
        admin_b_mail::endpoints(),
        admin_b_files::endpoints(),
        admin_b_ops::endpoints(),
        admin_b_sweep::endpoints(),
        admin_b_accounts::endpoints(),
        admin_b_moderation::endpoints(),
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
        activity::endpoints(),
        blog::endpoints(),
        build_talk::endpoints(),
        admin_uploads::endpoints(),
        builds::endpoints(),
        calls::endpoints(),
        rmhmusic::endpoints(),
        rmhbox::endpoints(),
        subtitles::endpoints(),
        activity_sync::endpoints(),
        cloud_saves::endpoints(),
        replays::endpoints(),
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
        med_lists::endpoints(),
        med_member::endpoints(),
        med_detail::endpoints(),
        med_flows::endpoints(),
        med_insight::endpoints(),
        med_secondaries::endpoints(),
        med_tracker::endpoints(),
        med_public::endpoints(),
        member_safety::endpoints(),
        media_files::endpoints(),
        messages::endpoints(),
        neon_driftway::endpoints(),
        mutes::endpoints(),
        news::endpoints(),
        nightrail::endpoints(),
        notifications::endpoints(),
        playlists::endpoints(),
        personas::endpoints(),
        outside::endpoints(),
        post::endpoints(),
        post_actions::endpoints(),
        post_extras::endpoints(),
        post_states::endpoints(),
        predictions::endpoints(),
        preferences::endpoints(),
        profile::endpoints(),
        reading::endpoints(),
        reading_marking::endpoints(),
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
        tube::endpoints(),
        tournaments::endpoints(),
        jams::endpoints(),
        connections::endpoints(),
        slice_rest::endpoints(),
        tournament_claim::endpoints(),
        vega::endpoints(),
        sitewide_announcement::endpoints(),
        studio::endpoints(),
        today::endpoints(),
        versecraft::endpoints(),
        vibe::endpoints(),
        uploads::endpoints(),
        viewer::endpoints(),
        void_breaker::endpoints(),
        waiting::endpoints(),
        study::endpoints(),
        study_test::endpoints(),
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
