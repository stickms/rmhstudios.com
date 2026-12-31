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
mod awards;
mod battlepass;
mod bingo;
mod blog;
mod bookmarks;
mod books;
mod build_talk;
mod builds;
mod calc;
mod calls;
mod canvas;
mod cards;
mod census;
mod challenge;
mod circle;
mod cloud_saves;
mod communities;
mod communities_admin;
mod communities_join;
mod communities_members;
mod communities_mod;
mod communities_ownership;
mod community_goals;
mod community_guard;
mod community_pages;
mod connections;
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
mod events;
mod explore;
mod feed_controls;
mod feed_tools;
mod feeds;
mod follows;
mod friendly;
mod gabriels_horn;
mod games;
mod gifting;
mod groups;
mod guides;
mod history;
mod home;
mod hunt;
mod inbox;
mod jam_entries;
mod jams;
mod laundry_sort;
mod leaderboards;
mod library;
mod lights_out;
mod lists;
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
mod office_hours;
mod outside;
mod personas;
mod photo;
mod planner;
mod playlists;
mod post;
mod post_actions;
mod post_extras;
mod post_states;
mod predictions;
mod preferences;
mod profile;
mod profile_extras;
mod push;
mod qotd;
mod ranked;
mod read_alongs;
mod reading;
mod reading_marking;
mod recipes;
mod recurring;
mod referrals;
mod reminders;
mod removal;
mod removals;
mod replays;
mod requests;
mod research;
mod review;
mod reviews;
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
mod spaces;
mod speedrun;
mod stamps;
mod streak;
mod webrings;
mod when;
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
    // These registrations came from port-a-cards without comparison cases.
    "PUT /api/medschools/me/tracker/cycle",
    "DELETE /api/medschools/me/tracker/cycle",
    "POST /api/medschools/me/tracker/applications",
    "PATCH /api/medschools/me/tracker/applications/$id",
    "DELETE /api/medschools/me/tracker/applications/$id",
    "PUT /api/medschools/me/tracker/applications/$id/milestones/$type",
    "DELETE /api/medschools/me/tracker/applications/$id/milestones/$type",
    "POST /api/medschools/me/tracker/import/save",
    "POST /api/medschools/me/lists/$id/add-to-tracker",
    "GET /api/study/decks/$id/test",
    "POST /api/reading/highlights",
    "PUT /api/reading/shelves",
    "GET /api/game-saves/$gameId",
    "POST /api/game-saves/$gameId",
    "DELETE /api/game-saves/$gameId",
    "GET /api/game-saves/$gameId/snapshots",
    "GET /api/game-saves/$gameId/snapshots/$id",
    "POST /api/game-saves/$gameId/restore",
    "GET /api/replays/mine",
    "GET /api/replays/board",
    "GET /api/replays/ghost",
    "GET /api/replays/ghost/friends",
    "GET /api/replays/$id",
    "PATCH /api/replays/$id",
    "DELETE /api/replays/$id",
    "GET /api/discord/daily-progress",
    "POST /api/discord/daily-progress",
    "GET /api/discord/vibe-launch",
    "GET /api/rmhtube/rooms/$roomId/items/$itemId/subtitles/$subtitleId",
    "GET /api/rmhbox/history",
    "GET /api/rmhbox/stats",
    "GET /api/rmhbox/leaderboard",
    "GET /api/rmhbox/packs",
    "DELETE /api/rmhbox/packs/$id",
    "PATCH /api/rmhbox/packs/$id",
    "DELETE /api/rmhbox/presets/$id",
    "GET /api/rmhmusic/folders",
    "POST /api/rmhmusic/folders",
    "PATCH /api/rmhmusic/folders/$id",
    "DELETE /api/rmhmusic/folders/$id",
    "PUT /api/rmhmusic/folders/$id/songs/$songId",
    "DELETE /api/rmhmusic/folders/$id/songs/$songId",
    "GET /api/rmhmusic/songbook",
    "GET /api/rmhmusic/songbook/search",
    "GET /api/rmhmusic/songbook/$id",
    "DELETE /api/rmhmusic/songbook/$id",
    "GET /api/rmhmusic/songs",
    "GET /api/rmhmusic/history/entries",
    "GET /api/rmhmusic/history/songs/$songId",
    "GET /api/rmhmusic/social",
    "PUT /api/rmhmusic/social",
    "DELETE /api/rmhmusic/share",
    "DELETE /api/rmhmusic/share/$id",
    "GET /api/jams/$slug",
    "POST /api/jams",
    "GET /api/connections/grids",
    "POST /api/connections/grids",
    "GET /api/connections/grids/$id",
    "PATCH /api/connections/grids/$id",
    "DELETE /api/connections/grids/$id",
    "POST /api/connections/grids/$id/guess",
    "POST /api/connections/grids/$id/publish",
    "POST /api/connections/grids/$id/rate",
    "POST /api/connections/grids/$id/schedule",
    "GET /api/connections/mine",
    "GET /api/slice-it/songs/$id/cover",
    "POST /api/slice-it/admin/takedown",
    "POST /api/tournaments/$id/matches/$matchId/withdraw",
    // The case for each waits on its own comparison with Node; until then Node answers them (CI, 2026-12-31).
    "DELETE /api/v1/exchange/orders",
    "DELETE /api/v1/exchange/orders/$id",
    "DELETE /api/v1/me/highlights/$id",
    "DELETE /api/v1/me/homes/saved/$listingId",
    "DELETE /api/v1/me/rmhtube/watch-later/$id",
    "DELETE /api/v1/me/scheduled/$id",
    "DELETE /api/v1/me/shelves/$slug",
    "DELETE /api/v1/posts/$id/bookmark",
    "DELETE /api/v1/webhooks/$id",
    "GET /api/communities/$slug/invite-preview",
    "GET /api/jams",
    "GET /api/jams/$slug/theme-vote",
    "GET /api/v1/blog",
    "GET /api/v1/blog/$slug",
    "GET /api/v1/builds",
    "GET /api/v1/builds/$slug",
    "GET /api/v1/communities/$slug",
    "GET /api/v1/communities/$slug/rules",
    "GET /api/v1/exchange/account",
    "GET /api/v1/exchange/fills",
    "GET /api/v1/exchange/firms",
    "GET /api/v1/exchange/index/$sym/candles",
    "GET /api/v1/exchange/leaderboard",
    "GET /api/v1/exchange/markets",
    "GET /api/v1/exchange/markets/$sym/book",
    "GET /api/v1/exchange/markets/$sym/candles",
    "GET /api/v1/exchange/markets/$sym/ticker",
    "GET /api/v1/exchange/markets/$sym/trades",
    "GET /api/v1/exchange/news",
    "GET /api/v1/exchange/orders",
    "GET /api/v1/exchange/seasons/current",
    "GET /api/v1/feed",
    "GET /api/v1/games",
    "GET /api/v1/me",
    "GET /api/v1/me/achievements",
    "GET /api/v1/me/bookmarks",
    "GET /api/v1/me/communities",
    "GET /api/v1/me/decks",
    "GET /api/v1/me/decks/$id",
    "GET /api/v1/me/decks/$id/cards",
    "GET /api/v1/me/decks/$id/due",
    "GET /api/v1/me/deleted",
    "GET /api/v1/me/feeds",
    "GET /api/v1/me/feeds/$id",
    "GET /api/v1/me/focus-sessions",
    "GET /api/v1/me/followers",
    "GET /api/v1/me/following",
    "GET /api/v1/me/games",
    "GET /api/v1/me/games/$gameId/days",
    "GET /api/v1/me/highlights",
    "GET /api/v1/me/homes/saved",
    "GET /api/v1/me/homes/searches",
    "GET /api/v1/me/ladder/applications",
    "GET /api/v1/me/ladder/applications/$id",
    "GET /api/v1/me/music/practice",
    "GET /api/v1/me/notifications",
    "GET /api/v1/me/notifications/unread-count",
    "GET /api/v1/me/personal-bests",
    "GET /api/v1/me/reading-goal",
    "GET /api/v1/me/rmhtube/stats",
    "GET /api/v1/me/rmhtube/watch-later",
    "GET /api/v1/me/shelves",
    "GET /api/v1/me/typing",
    "GET /api/v1/me/typing/daily",
    "GET /api/v1/me/typing/keys",
    "GET /api/v1/news",
    "GET /api/v1/news/$slug",
    "GET /api/v1/openapi.json",
    "GET /api/v1/posts",
    "GET /api/v1/rmhtube/parties",
    "GET /api/v1/rmhtube/parties/$id",
    "GET /api/v1/search/people",
    "GET /api/v1/search/posts",
    "GET /api/v1/users/$handle",
    "GET /api/v1/users/$handle/followers",
    "GET /api/v1/users/$handle/following",
    "GET /api/v1/users/$handle/games",
    "GET /api/v1/users/$handle/posts",
    "GET /api/v1/webhooks",
    "GET /api/v1/webhooks/$id",
    "PATCH /api/v1/me/decks/$id",
    "PATCH /api/v1/me/highlights/$id",
    "PATCH /api/v1/me/ladder/applications/$id",
    "PATCH /api/v1/webhooks/$id",
    "POST /api/admin/medschools/qa-limit-requests",
    "POST /api/developer/keys",
    "POST /api/v1/exchange/orders",
    "POST /api/v1/exchange/stream-token",
    "POST /api/v1/me/decks",
    "POST /api/v1/me/ladder/own-jobs",
    "POST /api/v1/me/notifications/read",
    "POST /api/v1/me/rmhtube/watch-later",
    "POST /api/v1/tournaments/$id/check-in",
    "POST /api/v1/tournaments/$id/matches/$matchId/claim/withdraw",
    "POST /api/v1/webhooks",
    "PUT /api/communities/$slug/sisters",
    "PUT /api/jams/$slug/theme-vote",
    "PUT /api/v1/me/feeds/$id/members",
    "PUT /api/v1/me/homes/saved/$listingId",
    "PUT /api/v1/rmhtube/parties/$id/going",
];
pub mod datacenter;
mod developer_console;
pub mod exchange;
mod globeset;
mod handles;
mod memory;
mod presence;
mod rebar;
mod rideshare;
mod rideshare_maps;
mod rmhcode;
mod saved_replies;
mod translate;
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
mod velum2099;
mod wiki_sso;
mod wishlist;
mod wrapped;

/// A line for each file of this folder.
pub fn all() -> Vec<Endpoint> {
    let mut all: Vec<Endpoint> = [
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
        awards::endpoints(),
        canvas::endpoints(),
        census::endpoints(),
        challenge::endpoints(),
        circle::endpoints(),
        communities_admin::endpoints(),
        communities_join::endpoints(),
        communities_members::endpoints(),
        communities_mod::endpoints(),
        communities_ownership::endpoints(),
        community_goals::endpoints(),
        community_pages::endpoints(),
        context_notes::endpoints(),
        events::endpoints(),
        feeds::endpoints(),
        friendly::endpoints(),
        gifting::endpoints(),
        guides::endpoints(),
        jam_entries::endpoints(),
        lists::endpoints(),
        office_hours::endpoints(),
        photo::endpoints(),
        profile_extras::endpoints(),
        read_alongs::endpoints(),
        recurring::endpoints(),
        requests::endpoints(),
        reviews::endpoints(),
        spaces::endpoints(),
        stamps::endpoints(),
        webrings::endpoints(),
        when::endpoints(),
        datacenter::endpoints(),
        developer_console::endpoints(),
        exchange::endpoints(),
        globeset::endpoints(),
        handles::endpoints(),
        memory::endpoints(),
        presence::endpoints(),
        rebar::endpoints(),
        rideshare::endpoints(),
        rideshare_maps::endpoints(),
        rmhcode::endpoints(),
        saved_replies::endpoints(),
        translate::endpoints(),
        v1::endpoints(),
        v1_content::endpoints(),
        v1_me::endpoints(),
        v1_mine::endpoints(),
        v1_search::endpoints(),
        v1_social::endpoints(),
        v1_webhooks::endpoints(),
        v1_write_decks::endpoints(),
        v1_write_own::endpoints(),
        v1_write_play::endpoints(),
        velum2099::endpoints(),
        wiki_sso::endpoints(),
    ]
    .into_iter()
    .flatten()
    .filter(|endpoint| !UNPROVEN.contains(&&*format!("{} {}", endpoint.method, endpoint.path)))
    .collect();
    all.extend(crate::developer::preflights(&all));
    all
}
