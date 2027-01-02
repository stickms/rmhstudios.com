//! Every page the Rust server draws.

mod admin;
mod ai_practices;
mod album;
mod analytics;
mod announcement_related;
mod arcade;
mod arena;
mod blog;
mod brand_capital;
mod brand_datacenter;
mod brand_deeplink;
mod brand_pmc;
mod brand_rmhtech;
mod build_issues;
mod builds;
mod calendar;
mod canvas;
mod card_inventory;
mod card_market;
mod card_trades;
mod cards_common;
mod communities;
mod communities_tabs;
mod community;
mod community_member;
mod community_mod;
mod community_tabs;
mod connections;
mod cookies;
mod copyright;
mod create;
mod create_builds;
mod create_earnings;
mod create_insights;
mod create_manage;
mod create_personas;
mod create_submit;
mod credits;
mod daily_connections;
mod deadlock;
mod deck;
mod developer;
mod developer_explorer;
mod developer_webhooks;
mod dh_rooms;
mod door;
mod drafts;
mod elections;
mod exclusion;
mod explore;
mod explore_map;
mod feeds;
mod follows;
pub mod games;
mod games_hub;
mod games_member;
mod games_profile;
mod games_shop;
pub mod games_store;
mod games_store_title;
mod gifting;
mod groups;
mod handbook;
mod help;
mod history;
mod home;
mod home_mine;
mod hours;
mod hubs;
mod hunt;
mod inbox;
mod jam_admin;
mod jam_team;
mod jams;
mod join;
mod ledger;
mod legal;
mod library;
mod library_book;
mod library_playlist;
mod library_reading;
mod library_time;
mod lights_out;
mod marathon;
mod meet;
mod messages;
mod moment;
mod moved;
mod museum;
mod news;
mod news_article;
mod news_picture;
mod news_stories;
mod news_story;
mod office;
mod out;
mod packs;
mod page;
mod persona;
mod photo;
mod pile_on;
mod post;
mod post_history;
mod post_widgets;
mod practice;
mod predictions;
mod predictions_casino;
mod predictions_more;
mod privacy;
mod profile;
mod profile_guestbook;
mod profile_show;
mod progress;
mod qotd;
mod quotes;
mod requests;
pub mod research;
mod review;
mod rings;
mod roadmap;
mod saves;
mod sections;
mod security;
mod series;
mod settings;
mod settings_acts;
mod settings_appearance;
mod settings_content;
mod settings_device;
mod settings_keys;
mod settings_lists;
mod settings_people;
mod settings_privacy;
mod settings_profile;
mod settings_saves;
mod settings_security;
mod settings_security_brands;
mod settings_security_kinds;
mod settings_security_log;
mod settings_sidebar;
mod settings_tell;
mod settings_themes;
mod settings_trash;
mod share;
mod site_history;
mod slice_hub;
mod slice_pages;
mod spaces;
mod speedruns;
mod steam;
mod store;
mod store_daily;
mod store_lists;
mod store_market;
mod store_member;
mod store_seller;
mod study;
mod tag;
mod talk;
mod talk_rich;
mod terms;
mod thread;
mod tool;
mod tool_forms;
pub mod tools;
mod tournament;
mod trade;
mod translate;
mod wallet;

use leptos::prelude::*;

pub use page::{Answer, Answers, Drawn, Head, Image, Kept, PAGE, Page, Said, drawn};

use crate::address::Address;
use crate::i18n::{Locale, URL_LOCALES, use_t};
pub use crate::i18n::{is_localized, with_locale};
use crate::layout::Early;
use crate::link::AddressLocale;
use crate::shell::SiteShell;
use crate::viewer::{Scripted, Viewer};

/// The year a page says it is, handed in so that a page kept in memory is redrawn when it changes.
#[derive(Clone, Copy)]
pub struct Year(pub i32);

const STACK_CARD_ALT: &str = "The RMH Stack card: the day’s or week’s leader and the stack’s win rate, KDA and souls.";

pub static PAGES: &[Page] = &[
    Page {
        path: "/deadlock/stack",
        route: "/deadlock/stack",
        title: "Members | RMH Deadlock",
        description: "Everyone on the RMH Stack in Deadlock, with callsigns, ranks and records.",
        image_alt: Some(STACK_CARD_ALT),
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::roster::asks),
        data: Some("deadlock"),
        draw: deadlock::roster::draw,
        ..PAGE
    },
    Page {
        path: "/deadlock/heroes",
        route: "/deadlock/heroes/",
        title: "Hero stats | RMH Deadlock",
        description: "Every Deadlock hero’s win rate, pick rate, KDA and souls, by rank and patch.",
        image_alt: Some(STACK_CARD_ALT),
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::heroes::asks),
        data: Some("deadlock"),
        draw: deadlock::heroes::draw,
        ..PAGE
    },
    Page {
        path: "/deadlock/heroes/:heroId",
        route: "/deadlock/heroes/$heroId",
        title: "Hero | RMH Deadlock",
        description: "A hero in Deadlock: win rate, matchups, items, ability order and builds.",
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::hero::asks),
        data: Some("deadlock"),
        draw: deadlock::hero::draw,
        ..PAGE
    },
    Page {
        path: "/deadlock/items",
        route: "/deadlock/items",
        title: "Item stats | RMH Deadlock",
        description: "Every Deadlock item’s win rate, pick rate and buy time, for every hero or one.",
        image_alt: Some(STACK_CARD_ALT),
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::items::asks),
        data: Some("deadlock"),
        draw: deadlock::items::draw,
        ..PAGE
    },
    Page {
        path: "/deadlock/builds",
        route: "/deadlock/builds",
        title: "Builds | RMH Deadlock",
        description: "The most played Deadlock community builds for every hero, phase by phase.",
        image_alt: Some(STACK_CARD_ALT),
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::builds::asks),
        data: Some("deadlock"),
        draw: deadlock::builds::draw,
        ..PAGE
    },
    Page {
        path: "/deadlock/leaderboard",
        route: "/deadlock/leaderboard",
        title: "Leaderboard | RMH Deadlock",
        description: "Deadlock’s ranked leaderboards by region and hero, and how players spread across the ranks.",
        image_alt: Some(STACK_CARD_ALT),
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::leaderboard::asks),
        data: Some("deadlock"),
        draw: deadlock::leaderboard::draw,
        ..PAGE
    },
    Page {
        path: "/deadlock/patches",
        route: "/deadlock/patches",
        title: "Patch notes | RMH Deadlock",
        description: "Deadlock’s latest patch notes, from Valve’s announcements, with every hero change.",
        image_alt: Some(STACK_CARD_ALT),
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::patches::asks),
        data: Some("deadlock"),
        draw: deadlock::patches::draw,
        ..PAGE
    },
    Page {
        path: "/deadlock/match/:matchId",
        route: "/deadlock/match/$matchId",
        title: "Match scoreboard | RMH Deadlock",
        description: "A Deadlock match scoreboard: both teams, every player’s line and final build.",
        bare: true,
        script: true,
        parts: &["deadlock"],
        asks: Some(deadlock::board::asks),
        data: Some("deadlock"),
        draw: deadlock::board::draw,
        ..PAGE
    },
    Page {
        path: "/library/:slug",
        // The site's sheets and the library's: the reader is outside the frame.
        route: "/_site/library/",
        sheet: Some(concat!(
            include_str!("../../../../../components/library/library/reader.css"),
            include_str!("../../../../../components/reading/reading.css"),
            include_str!("../../sheets/reader.css")
        )),
        title: "Book | RMH Studios Library",
        description: "Read this book in the RMH Studios library.",
        script: true,
        parts: &["reader"],
        bare: true,
        data: Some("book-reader"),
        asks: Some(library_book::asks),
        draw: library_book::draw,
        ..PAGE
    },
    Page {
        path: "/library/albums/:albumId",
        // The site's sheets and the library's: the viewer is outside the frame and brings its own.
        route: "/_site/library/",
        sheet: Some(include_str!("../../sheets/album.css")),
        title: "Album | RMH Studios",
        description: "Browse this album in the RMH Studios library.",
        script: true,
        parts: &["album"],
        bare: true,
        asks: Some(album::asks),
        draw: album::draw,
        ..PAGE
    },
    Page {
        path: "/arcade",
        route: "/arcade",
        title: "Arcade | RMH Studios",
        description: "Daily challenges, your streak and the ranked summary across every RMH Studios game.",
        asks: Some(arcade::asks),
        data: Some("arcade"),
        // Its menu and its clock work for every reader.
        script: true,
        parts: &["arcade"],
        bare: true,
        draw: arcade::draw,
        ..PAGE
    },
    Page {
        path: "/builds/:slug",
        route: "/_site/builds/$slug",
        title: "Builds | RMH Studios",
        description: "A build on RMH Studios.",
        sheet: Some(include_str!("../../sheets/builds.css")),
        script: true,
        parts: &["builds"],
        asks: Some(builds::asks),
        draw: builds::page,
        ..PAGE
    },
    Page {
        path: "/builds/:slug/issues",
        route: "/_site/builds/$slug_/issues",
        title: "Build issues | RMH Studios",
        description: "Bugs reported on a build, and whether the creator has fixed them.",
        sheet: Some(include_str!("../../sheets/builds.css")),
        script: true,
        parts: &["builds"],
        asks: Some(build_issues::asks),
        draw: build_issues::page,
        ..PAGE
    },
    Page {
        path: "/privacy",
        route: "/_site/privacy",
        title: "Privacy Policy | RMH Studios",
        description: "What personal data RMH Studios collects, how it is used and stored, and the rights you have over it.",
        seo: Some("privacy"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <privacy::PrivacyPage /> }),
        ..PAGE
    },
    Page {
        path: "/terms",
        route: "/_site/terms",
        title: "Terms of Use | RMH Studios",
        description: "The Terms of Use governing your access to RMH Studios websites, products and services.",
        seo: Some("terms"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <terms::TermsPage /> }),
        ..PAGE
    },
    Page {
        path: "/cookies",
        route: "/_site/cookies",
        title: "Cookie Policy | RMH Studios",
        description: "The cookies and similar technologies RMH Studios uses, what each is for, and how to control them.",
        seo: Some("cookies"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <cookies::CookiesPage /> }),
        ..PAGE
    },
    Page {
        path: "/copyright",
        route: "/_site/copyright",
        title: "Copyright | RMH Studios",
        description: "Copyright, DMCA takedown and counter-notice procedures for content on RMH Studios.",
        seo: Some("copyright"),
        kept: Kept::Shortly,
        draw: |_, _| drawn(view! { <copyright::CopyrightPage /> }),
        ..PAGE
    },
    Page {
        path: "/quotes",
        route: "/_site/quotes",
        title: "Steve Jobs Quotes | RMH Studios",
        description: "A collection of the most inspiring Steve Jobs quotes on innovation, design, life, and technology.",
        draw: |_, _| drawn(view! { <quotes::QuotesPage /> }),
        ..PAGE
    },
    Page {
        path: "/developer/ai-practices",
        route: "/_site/developer/ai-practices",
        title: "Coding with AI | RMH Studios Developer",
        description: "How we use AI coding tools on rmhstudios.com: the loop, the rules, the commit gate, review.",
        draw: |_, _| drawn(view! { <ai_practices::AiPracticesPage /> }),
        ..PAGE
    },
    Page {
        path: "/blog/:slug",
        route: "/_site/blog/$slug",
        kept: Kept::Shortly,
        script: true,
        parts: &["blog", "story"],
        asks: Some(blog::asks),
        data: Some("blog-page"),
        sheet: Some(include_str!("../../sheets/blog.css")),
        draw: blog::page,
        ..PAGE
    },
    Page {
        path: "/news",
        route: "/_site/news/",
        title: "RMH News | RMH Studios",
        description: "Headlines from BBC News, The Guardian, NPR, Ars Technica, NASA and more, sorted into topics and updated every 20 minutes.",
        kept: Kept::Shortly,
        script: true,
        asks: Some(news::front_asks),
        sheet: Some(include_str!("../../sheets/news.css")),
        draw: news::front,
        early: true,
        ..PAGE
    },
    Page {
        path: "/",
        route: "/_site/",
        title: "RMH Studios",
        description: "A social-first home for original games, creative tools, music, learning, and the people making them.",
        asks: Some(home::asks),
        member_asks: Some(home::own_asks),
        seo: Some("home-about"),
        kept: Kept::Shortly,
        script: true,
        parts: &["posts"],
        data: Some("feed"),
        draw: home::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/tag/:tag",
        route: "/_site/tag/$tag",
        title: "RMH Studios",
        description: "Posts on RMH Studios.",
        // Its cards and its next page work in the browser.
        script: true,
        parts: &["posts", "explore"],
        sheet: Some(include_str!("../../sheets/explore.css")),
        asks: Some(tag::asks),
        data: Some("post-badges"),
        early: true,
        draw: tag::page,
        ..PAGE
    },
    Page {
        path: "/explore",
        route: "/_site/explore",
        title: "Explore | RMH Studios",
        description: "Search people, posts, builds and writing, or see what the RMH Studios community is talking about right now.",
        script: true,
        parts: &["explore"],
        sheet: Some(concat!(
            include_str!("../../../../../components/explore/nebula/nebula.css"),
            include_str!("../../sheets/explore.css")
        )),
        asks: Some(explore::asks),
        member_asks: Some(explore::member_asks),
        data: Some("explore-nebula"),
        early: true,
        draw: explore::page,
        ..PAGE
    },
    Page {
        path: "/rings",
        route: "/_site/rings/",
        title: "Webrings | RMH Studios",
        description: "Member-run webrings: small circles of people sharing a thing, with prev and next on each profile.",
        script: true,
        parts: &["rings"],
        sheet: Some(include_str!("../../sheets/rings.css")),
        asks: Some(rings::directory_asks),
        early: true,
        draw: rings::directory,
        ..PAGE
    },
    Page {
        path: "/rings/:slug",
        route: "/_site/rings/$slug",
        script: true,
        parts: &["rings"],
        sheet: Some(include_str!("../../sheets/rings.css")),
        asks: Some(rings::ring_asks),
        draw: rings::ring,
        ..PAGE
    },
    Page {
        path: "/series",
        route: "/_site/series/",
        script: true,
        parts: &["series"],
        sheet: Some(include_str!("../../sheets/series.css")),
        asks: Some(series::index_asks),
        early: true,
        draw: series::index,
        ..PAGE
    },
    Page {
        path: "/series/:id",
        route: "/_site/series/$id",
        script: true,
        parts: &["posts", "series"],
        data: Some("post-badges"),
        sheet: Some(include_str!("../../sheets/series.css")),
        asks: Some(series::asks),
        draw: series::page,
        ..PAGE
    },
    Page {
        path: "/saves",
        route: "/_site/saves/",
        script: true,
        parts: &["saves"],
        sheet: Some(include_str!("../../sheets/saves.css")),
        asks: Some(saves::asks),
        early: true,
        draw: saves::page,
        ..PAGE
    },
    Page {
        path: "/feeds",
        route: "/_site/feeds/",
        script: true,
        sheet: Some(include_str!("../../sheets/feeds.css")),
        asks: Some(feeds::index_asks),
        parts: &["feeds"],
        early: true,
        draw: feeds::index,
        ..PAGE
    },
    Page {
        path: "/feeds/:id",
        route: "/_site/feeds/$id",
        script: true,
        sheet: Some(include_str!("../../sheets/feeds.css")),
        asks: Some(feeds::asks),
        parts: &["posts", "feeds"],
        data: Some("post-badges"),
        draw: feeds::page,
        ..PAGE
    },
    Page {
        path: "/lists/:id",
        route: "/_site/lists/$id",
        script: true,
        sheet: Some(include_str!("../../sheets/feeds.css")),
        asks: Some(feeds::list_asks),
        parts: &["feeds"],
        draw: feeds::list,
        ..PAGE
    },
    Page {
        path: "/daily",
        route: "/daily/",
        title: "Daily Puzzles | RMH Studios",
        description: "Seven daily brain puzzles, the daily arcade mutator and member-made Connections grids. A new set at midnight EST.",
        bare: true,
        asks: Some(daily_connections::asks),
        draw: daily_connections::page,
        ..PAGE
    },
    Page {
        path: "/connections/mine",
        route: "/_site/connections/mine",
        script: true,
        parts: &["connections"],
        sheet: Some(include_str!("../../sheets/connections.css")),
        asks: Some(connections::mine_asks),
        early: true,
        draw: connections::mine,
        ..PAGE
    },
    Page {
        path: "/connections/new",
        route: "/_site/connections/new",
        script: true,
        parts: &["connections"],
        sheet: Some(include_str!("../../sheets/connections.css")),
        draw: connections::new,
        ..PAGE
    },
    Page {
        path: "/connections/u/:id",
        route: "/_site/connections/u/$id",
        script: true,
        parts: &["connections"],
        sheet: Some(include_str!("../../sheets/connections.css")),
        asks: Some(connections::asks),
        draw: connections::page,
        ..PAGE
    },
    Page {
        path: "/spaces/:id",
        route: "/_site/spaces/$id",
        script: true,
        hub: true,
        parts: &["spaces"],
        sheet: Some(include_str!("../../sheets/spaces.css")),
        asks: Some(spaces::asks),
        draw: spaces::page,
        ..PAGE
    },
    Page {
        path: "/follows",
        route: "/_site/follows",
        script: true,
        asks: Some(follows::asks),
        sheet: Some(include_str!("../../sheets/follows.css")),
        parts: &["follows"],
        early: true,
        draw: follows::draw,
        ..PAGE
    },
    Page {
        path: "/u/:userid",
        route: "/_site/u/$userid/",
        asks: Some(profile::asks),
        script: true,
        parts: &["posts", "profile"],
        data: Some("profile"),
        sheet: Some(include_str!("../../sheets/profile.css")),
        draw: profile::page,
        ..PAGE
    },
    Page {
        path: "/u/:userid/post/:postid",
        route: "/_site/u/$userid/post/$postid",
        asks: Some(post::asks),
        script: true,
        parts: &["posts"],
        data: Some("post-badges"),
        sheet: Some(include_str!("../../sheets/post.css")),
        draw: post::page,
        ..PAGE
    },
    // Before `/news/:slug`, which would take it for an article.
    Page {
        path: "/news/stories",
        route: "/_site/news/stories/",
        title: "Stories | RMH News",
        description: "Running stories from RMH News: related articles kept together on one dated timeline.",
        kept: Kept::Article,
        script: true,
        parts: &["reading"],
        asks: Some(news_stories::index_asks),
        sheet: Some(include_str!("../../sheets/news.css")),
        draw: news_stories::index,
        ..PAGE
    },
    Page {
        path: "/news/stories/:slug",
        route: "/_site/news/stories/$slug",
        kept: Kept::Article,
        script: true,
        parts: &["reading"],
        asks: Some(news_stories::story_asks),
        sheet: Some(include_str!("../../sheets/news.css")),
        draw: news_stories::story,
        ..PAGE
    },
    Page {
        path: "/news/:slug",
        route: "/_site/news/$slug",
        kept: Kept::Article,
        script: true,
        parts: &["reading"],
        asks: Some(news_article::asks),
        data: Some("news-reading"),
        sheet: Some(concat!(
            include_str!("../../sheets/news.css"),
            include_str!("../../../../../components/reading/reading.css"),
        )),
        draw: news_article::article,
        ..PAGE
    },
    Page {
        path: "/games/slice-it",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/slice_hub.css"))),
        title: "Slice It! \u{2014} charts, records and uploaders | RMH Studios",
        description: "Upload any track and Slice It! charts it automatically \u{2014} four nested difficulties, replays, leaderboards and eight-player races.",
        kept: Kept::Shortly,
        script: true,
        asks: Some(slice_hub::asks),
        member_asks: Some(slice_hub::member_asks),
        draw: slice_hub::hub,
        ..PAGE
    },
    // Part of the game: its own frame, on the game's own sheet. `script` keeps the visit among the recents.
    Page {
        path: "/slice-it/artist/:key",
        route: "/slice-it/artist/$key",
        sheet: Some(include_str!("../../sheets/slice_pages.css")),
        title: "Slice It! | RMH Studios",
        description: "Every Slice It! chart by one artist.",
        bare: true,
        script: true,
        asks: Some(slice_pages::artist_asks),
        draw: slice_pages::artist,
        ..PAGE
    },
    Page {
        path: "/slice-it/player/:handle",
        route: "/slice-it/player/$handle",
        sheet: Some(include_str!("../../sheets/slice_pages.css")),
        title: "Slice It! | RMH Studios",
        description: "Slice It! scores: personal bests, clear lamps and recent runs.",
        bare: true,
        script: true,
        asks: Some(slice_pages::player_asks),
        draw: slice_pages::player,
        ..PAGE
    },
    Page {
        path: "/games/market",
        route: "/_site/tools/",
        sheet: Some(cards_common::SHEET),
        title: "Community Market | RMH Studios",
        description: "Buy and sell trading cards with RMH coins. A 10% fee is burned on every sale.",
        script: true,
        parts: &["cards"],
        asks: Some(card_market::market_asks),
        member_asks: Some(card_market::shell_asks),
        draw: card_market::market,
        ..PAGE
    },
    Page {
        path: "/games/market/:game/:card",
        route: "/_site/tools/",
        sheet: Some(cards_common::SHEET),
        title: "Card | RMH Studios",
        description: "One trading card on the Community Market.",
        script: true,
        parts: &["cards"],
        asks: Some(card_market::card_asks),
        member_asks: Some(card_market::shell_asks),
        draw: card_market::card,
        ..PAGE
    },
    Page {
        path: "/games/marketplace",
        route: "/_site/tools/",
        sheet: Some(cards_common::SHEET),
        title: "Player marketplace | RMH Studios",
        description: "Cosmetics other players are selling for coins. A tenth of each sale is burned.",
        script: true,
        parts: &["cards"],
        asks: Some(card_inventory::marketplace_asks),
        member_asks: Some(card_market::shell_asks),
        draw: card_inventory::marketplace,
        ..PAGE
    },
    Page {
        path: "/games/inventory",
        route: "/_site/tools/",
        sheet: Some(cards_common::SHEET),
        title: "Inventory | RMH Studios",
        description: card_inventory::INVENTORY_ABOUT,
        script: true,
        parts: &["cards"],
        // Nothing to ask for a visitor, whom React sends to sign in.
        asks: Some(|_| Vec::new()),
        member_asks: Some(card_inventory::inventory_asks),
        draw: card_inventory::inventory,
        ..PAGE
    },
    Page {
        path: "/games/trades",
        route: "/_site/tools/",
        sheet: Some(cards_common::SHEET),
        title: "Trade Offers | RMH Studios",
        description: card_trades::TRADES_ABOUT,
        script: true,
        parts: &["cards"],
        asks: Some(|_| Vec::new()),
        member_asks: Some(card_trades::trades_asks),
        draw: card_trades::trades,
        ..PAGE
    },
    Page {
        path: "/games/trades/new/:id",
        route: "/_site/tools/",
        sheet: Some(cards_common::SHEET),
        title: "New trade offer | RMH Studios",
        description: "Choose cards to trade with another member.",
        script: true,
        parts: &["cards"],
        asks: Some(|_| Vec::new()),
        member_asks: Some(card_trades::composer_asks),
        draw: card_trades::composer,
        ..PAGE
    },
    Page {
        path: "/games/store",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/games_store.css"))),
        title: "Store — games and apps | RMH Studios",
        description: "Discover what people are playing on RMH Studios: featured, trending, top rated, and browse by tag.",
        script: true,
        parts: &["games_store"],
        asks: Some(games_store::asks),
        member_asks: Some(|_| vec![steam::SHELL_ASK.to_owned()]),
        draw: games_store::page,
        ..PAGE
    },
    Page {
        path: "/games/store/:gameId",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/games_store.css"))),
        title: "Store | RMH Studios",
        description: "Screenshots, features and player reviews.",
        script: true,
        parts: &["games_store"],
        asks: Some(games_store_title::asks),
        member_asks: Some(|_| vec![steam::SHELL_ASK.to_owned()]),
        draw: games_store_title::page,
        ..PAGE
    },
    Page {
        path: "/games/hub/:gameId",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/steam_hub.css"))),
        title: "Community Hub | RMH Studios",
        description: "Discussions about one game on RMH Studios.",
        script: true,
        asks: Some(games_hub::hub_asks),
        member_asks: Some(games_hub::shell_asks),
        draw: games_hub::hub,
        ..PAGE
    },
    Page {
        path: "/games/hub/:gameId/t/:threadId",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/steam_hub.css"))),
        title: "Discussion | RMH Studios",
        description: "A game discussion on RMH Studios.",
        script: true,
        asks: Some(games_hub::thread_asks),
        member_asks: Some(games_hub::thread_member_asks),
        draw: games_hub::thread,
        ..PAGE
    },
    Page {
        path: "/games/profile/:id",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/steam_hub.css"))),
        title: "Profile | RMH Studios",
        description: "A player's games and badges on RMH Studios.",
        script: true,
        asks: Some(games_profile::asks),
        member_asks: Some(games_hub::shell_asks),
        data: Some("medals"),
        draw: games_profile::profile,
        ..PAGE
    },
    Page {
        path: "/games/shop",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/steam_hub.css"))),
        title: "Points shop | RMH Studios",
        description: "Spend points on cosmetics for your profile and games, then choose which to wear.",
        script: true,
        asks: Some(games_shop::shop_asks),
        member_asks: Some(games_hub::shell_asks),
        draw: games_shop::shop,
        ..PAGE
    },
    Page {
        path: "/games/membership",
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/steam_hub.css"))),
        title: "Membership | RMH Studios",
        description: "What an RMH Studios membership includes and what it costs, billed monthly and yours to cancel at any time.",
        script: true,
        asks: Some(games_shop::membership_asks),
        member_asks: Some(games_hub::shell_asks),
        draw: games_shop::membership,
        ..PAGE
    },
    Page {
        path: "/games",
        // A page of the site, on the site's sheets.
        route: "/_site/tools/",
        sheet: Some(concat!(include_str!("../../sheets/steam.css"), include_str!("../../sheets/games.css"))),
        title: "Games and apps | RMH Studios",
        description: "Every game and app made at RMH Studios: party games, puzzles, city builders, racers, multiplayer arenas, and tools to watch, listen, study, type and code. Free to play in the browser, no install.",
        seo: Some("games"),
        kept: Kept::Shortly,
        script: true,
        parts: &["games"],
        // Drawn for each request: the address's filters change it.
        asks: Some(|_| Vec::new()),
        member_asks: Some(|_| vec!["/api/games/library".to_owned()]),
        draw: games::games,
        ..PAGE
    },
    Page {
        path: "/tools",
        route: "/_site/tools/",
        title: "Toolbox | RMH Studios",
        description: "Free, private browser utilities: text, JSON, regex, hashes, IDs, colours, dates, money and more. Almost all of them run entirely on your device.",
        script: true,
        parts: &["tools"],
        sheet: Some(include_str!("../../sheets/tools.css")),
        draw: tools::tools,
        ..PAGE
    },
    Page {
        path: "/tools/cron",
        route: "/_site/tools/",
        title: "Cron Expression Helper | RMH Studios",
        description: "Check a cron expression field by field and see the next times it runs, in your time zone or UTC.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_clock.css"))),
        script: true,
        parts: &["tool_clock"],
        draw: |_, _| tool::frame("cron", "tool_clock", tool_forms::clock::cron),
        ..PAGE
    },
    Page {
        path: "/tools/cron-builder",
        route: "/_site/tools/",
        title: "Cron Expression Builder | RMH Studios",
        description: "Build a cron expression from plain choices for each field and preview its next runs.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_clock.css"))),
        script: true,
        parts: &["tool_clock"],
        draw: |_, _| tool::frame("cron-builder", "tool_clock", tool_forms::clock::cron_builder),
        ..PAGE
    },
    Page {
        path: "/tools/timezones",
        route: "/_site/tools/",
        title: "Time Zone Converter | RMH Studios",
        description: "See one moment in several time zones at once, with offsets, day changes and working hours, for planning a call.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_clock.css"))),
        script: true,
        parts: &["tool_clock"],
        draw: |_, _| tool::frame("timezones", "tool_clock", tool_forms::clock::timezones),
        ..PAGE
    },
    Page {
        path: "/tools/locale",
        route: "/_site/tools/",
        title: "Number and Date Locale Formatter | RMH Studios",
        description: "See how a number, currency, date, list or plural reads in 25 locales, using your browser's Intl.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_clock.css"))),
        script: true,
        parts: &["tool_clock"],
        draw: |_, _| tool::frame("locale", "tool_clock", tool_forms::clock::locale),
        ..PAGE
    },
    Page {
        path: "/tools/metadata",
        route: "/_site/tools/",
        title: "Metadata Editor for Music, Books and Photos | RMH Studios",
        description: "Edit the tags, covers and track numbers of whole albums, book covers, photo dates and locations, and video, PDF and Word details in your browser. Nothing is uploaded.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_metadata.css"))),
        script: true,
        parts: &["tool_metadata"],
        draw: |_, _| tool::frame("metadata", "tool_metadata", tool_forms::metadata::metadata),
        ..PAGE
    },
    Page {
        path: "/tools/crop",
        route: "/_site/tools/",
        title: "Image, GIF and Video Cropper | RMH Studios",
        description: "Crop a picture, GIF or video in your browser to any shape, keep its format or save it as another, and fit it under a size. Nothing is uploaded.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_pictures.css"))),
        script: true,
        parts: &["tool_pictures"],
        draw: |_, _| tool::frame("crop", "tool_pictures", tool_forms::pictures::crop),
        ..PAGE
    },
    Page {
        path: "/tools/compress",
        route: "/_site/tools/",
        title: "File Compressor | RMH Studios",
        description: "Make videos, sound, GIFs and photos smaller or resize them, fit them under a size, or pack any files into a ZIP or GZIP, in your browser. Nothing is uploaded.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_pictures.css"))),
        script: true,
        parts: &["tool_pictures"],
        draw: |_, _| tool::frame("compress", "tool_pictures", tool_forms::pictures::compress),
        ..PAGE
    },
    Page {
        path: "/tools/convert",
        route: "/_site/tools/",
        title: "File Converter | RMH Studios",
        description: "Convert video, audio, GIFs, pictures and data files in your browser. Pull the sound or frames from a video, turn a GIF into an MP4. Nothing is uploaded.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_pictures.css"))),
        script: true,
        parts: &["tool_pictures"],
        draw: |_, _| tool::frame("convert", "tool_pictures", tool_forms::pictures::convert),
        ..PAGE
    },
    Page {
        path: "/tools/clip",
        route: "/_site/tools/",
        title: "Video and GIF Clipper | RMH Studios",
        description: "Cut the part you want from a video, song or GIF in your browser, keep its format or save it as another, and fit it under a size. Nothing is uploaded.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_pictures.css"))),
        script: true,
        parts: &["tool_pictures"],
        draw: |_, _| tool::frame("clip", "tool_pictures", tool_forms::pictures::clip),
        ..PAGE
    },
    Page {
        path: "/tools/pdf",
        route: "/_site/tools/",
        title: "PDF Editor | RMH Studios",
        description: "Change the text in a PDF or a scan, erase, sign, fill in forms and rearrange pages. It all happens in your browser and nothing is uploaded.",
        sheet: Some(concat!(
            include_str!("../../sheets/tool.css"),
            include_str!("../../../../../app/palettes/pdf.css"),
            include_str!("../../sheets/tool_pdf.css")
        )),
        script: true,
        parts: &["tool_pdf"],
        draw: |_, _| tool::frame("pdf", "tool_pdf", tool_forms::pdf::pdf),
        ..PAGE
    },
    Page {
        path: "/tools/ocr",
        route: "/_site/tools/",
        title: "Image to Text (OCR) | RMH Studios",
        description: "Copy the text out of a photo, scan, screenshot or PDF, in 12 languages. It is read in your browser and nothing is uploaded.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_ocr.css"))),
        script: true,
        parts: &["tool_ocr"],
        draw: |_, _| tool::frame("ocr", "tool_ocr", tool_forms::ocr::ocr),
        ..PAGE
    },
    Page {
        path: "/tools/downloader",
        route: "/_site/tools/",
        title: "X, Instagram and TikTok Downloader | RMH Studios",
        description: "Paste links to public X, Instagram and TikTok posts to save their videos and pictures, split carousels, convert or compress them, and put music over photos.",
        sheet: Some(concat!(
            include_str!("../../sheets/tool.css"),
            include_str!("../../sheets/tool_pictures.css"),
            include_str!("../../sheets/tool_downloader.css")
        )),
        script: true,
        parts: &["tool_downloader"],
        draw: |_, _| tool::frame("downloader", "tool_downloader", tool_forms::downloader::downloader),
        ..PAGE
    },
    Page {
        path: "/tools/calc",
        route: "/_site/tools/",
        title: "Calculator Scratchpad | RMH Studios",
        description: "A calculator that works line by line, with named values, percentages and functions, like a notepad that does the sums.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_clock.css"))),
        script: true,
        parts: &["tool_clock"],
        draw: |_, _| tool::frame("calc", "tool_clock", tool_forms::clock::calc),
        ..PAGE
    },
    Page {
        path: "/tools/health",
        route: "/_site/tools/",
        title: "BMI and Daily Calorie Calculator | RMH Studios",
        description: "Body mass index with the healthy range for your height, plus an estimate of daily calories for your activity level.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_sums"],
        draw: |_, _| tool::frame("health", "tool_sums", tool_forms::sums::health),
        ..PAGE
    },
    Page {
        path: "/tools/home",
        route: "/_site/tools/",
        title: "Home Affordability and Rent vs Buy Calculator | RMH Studios",
        description: "Estimate the home price you can afford from your income, and compare renting with buying over the years you plan to stay.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_sums"],
        draw: |_, _| tool::frame("home", "tool_sums", tool_forms::sums::home),
        ..PAGE
    },
    Page {
        path: "/tools/paper",
        route: "/_site/tools/",
        title: "Aspect Ratio and Paper Size Reference | RMH Studios",
        description: "Find the aspect ratio of a width and height, resize while keeping the shape, and look up paper sizes in millimetres, inches and pixels.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_sums"],
        draw: |_, _| tool::frame("paper", "tool_sums", tool_forms::sums::paper),
        ..PAGE
    },
    Page {
        path: "/tools/recipe",
        route: "/_site/tools/",
        title: "Recipe Scaler | RMH Studios",
        description: "Scale a recipe up or down for a different number of servings, with quantities written as cooking fractions.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_sums"],
        draw: |_, _| tool::frame("recipe", "tool_sums", tool_forms::sums::recipe),
        ..PAGE
    },
    Page {
        path: "/tools/clean",
        route: "/_site/tools/",
        title: "Text Cleaner: Sort, Dedupe and Replace | RMH Studios",
        description: "Trim, sort and deduplicate lines, remove blanks, find and replace, add prefixes and number lines.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_words"],
        draw: |_, _| tool::frame("clean", "tool_words", tool_forms::words::clean),
        ..PAGE
    },
    Page {
        path: "/tools/keywords",
        route: "/_site/tools/",
        title: "Keyword Density and Word Frequency | RMH Studios",
        description: "Count how often words and phrases appear in a text, with each one's share of the total.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_words"],
        draw: |_, _| tool::frame("keywords", "tool_words", tool_forms::words::keywords),
        ..PAGE
    },
    Page {
        path: "/tools/ciphers",
        route: "/_site/tools/",
        title: "Morse, NATO, ROT13 and Caesar Cipher | RMH Studios",
        description: "Encode and decode Morse code, ROT13 and Caesar shifts, Atbash and Vigen\\u00e8re, and spell with the NATO alphabet.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_words"],
        draw: |_, _| tool::frame("ciphers", "tool_words", tool_forms::words::ciphers),
        ..PAGE
    },
    Page {
        path: "/tools/diff",
        route: "/_site/tools/",
        title: "Text Diff Checker | RMH Studios",
        description: "Compare two texts line by line, ignore whitespace or case, and copy the result as a unified diff.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_words"],
        draw: |_, _| tool::frame("diff", "tool_words", tool_forms::words::diff),
        ..PAGE
    },
    Page {
        path: "/tools/typing",
        route: "/_site/tools/",
        title: "Typing Speed Test | RMH Studios",
        description: "Test your typing speed and accuracy on a passage or random words, with words per minute and mistakes.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_words"],
        draw: |_, _| tool::frame("typing", "tool_words", tool_forms::words::typing),
        ..PAGE
    },
    Page {
        path: "/tools/hash",
        route: "/_site/tools/",
        title: "Hash Generator and Checksum Verifier | RMH Studios",
        description: "MD5, SHA-1, SHA-256, SHA-384 and SHA-512 of text or a file, computed on your device, and a checksum check.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_secrets.css"))),
        script: true,
        parts: &["tool_secrets"],
        draw: |_, _| tool::frame("hash", "tool_secrets", tool_forms::secrets::hash),
        ..PAGE
    },
    Page {
        path: "/tools/password",
        route: "/_site/tools/",
        title: "Password and Passphrase Generator | RMH Studios",
        description: "Generate strong random passwords and passphrases on your device, with exact entropy, and check a password’s strength.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_secrets.css"))),
        script: true,
        parts: &["tool_secrets"],
        draw: |_, _| tool::frame("password", "tool_secrets", tool_forms::secrets::password),
        ..PAGE
    },
    Page {
        path: "/tools/datauri",
        route: "/_site/tools/",
        title: "Base64 Image and SVG Optimizer | RMH Studios",
        description: "Turn a picture into a data URI, turn a data URI back into a picture, and shrink SVG files.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_secrets.css"))),
        script: true,
        parts: &["tool_secrets"],
        draw: |_, _| tool::frame("datauri", "tool_secrets", tool_forms::secrets::datauri),
        ..PAGE
    },
    Page {
        path: "/tools/qr",
        route: "/_site/tools/",
        title: "QR Code Generator | RMH Studios",
        description: "Make a QR code for a link, Wi-Fi login, contact or email in your browser, and download it as PNG or SVG.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_secrets.css"))),
        script: true,
        parts: &["tool_secrets"],
        draw: |_, _| tool::frame("qr", "tool_secrets", tool_forms::secrets::qr),
        ..PAGE
    },
    Page {
        path: "/tools/jwt",
        route: "/_site/tools/",
        title: "JWT Decoder | RMH Studios",
        description: "Decode a JSON Web Token in your browser: algorithm, claims, and whether it has expired. It does not verify the signature.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_data"],
        draw: |_, _| tool::frame("jwt", "tool_data", tool_forms::data::jwt),
        ..PAGE
    },
    Page {
        path: "/tools/json-diff",
        route: "/_site/tools/",
        title: "JSON Diff | RMH Studios",
        description: "Compare two JSON documents by structure and list every added, removed and changed value by path.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_data"],
        draw: |_, _| tool::frame("json-diff", "tool_data", tool_forms::data::json_diff),
        ..PAGE
    },
    Page {
        path: "/tools/user-agent",
        route: "/_site/tools/",
        title: "User-Agent Parser and Browser Info | RMH Studios",
        description: "Read a User-Agent string, and see your own browser, screen, language and time zone.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_data"],
        draw: |_, _| tool::frame("user-agent", "tool_data", tool_forms::data::user_agent),
        ..PAGE
    },
    Page {
        path: "/tools/totp",
        route: "/_site/tools/",
        title: "TOTP Code Generator | RMH Studios",
        description: "Generate time-based one-time passcodes from a Base32 secret, with a live countdown, to test two-factor setups.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_data"],
        draw: |_, _| tool::frame("totp", "tool_data", tool_forms::data::totp),
        ..PAGE
    },
    Page {
        path: "/tools/color",
        route: "/_site/tools/",
        title: "Color Converter and Palette Generator | RMH Studios",
        description: "Convert colours between HEX, RGB, HSL and OKLCH, and generate shades and matching colour schemes.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_colour"],
        draw: |_, _| tool::frame("color", "tool_colour", tool_forms::colour::color),
        ..PAGE
    },
    Page {
        path: "/tools/contrast",
        route: "/_site/tools/",
        title: "Colour Contrast Checker (WCAG 2.2) | RMH Studios",
        description: "Check a text and background colour pair against WCAG 2.2 AA and AAA, and get the nearest passing colour.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_colour"],
        draw: |_, _| tool::frame("contrast", "tool_colour", tool_forms::colour::contrast),
        ..PAGE
    },
    Page {
        path: "/tools/css",
        route: "/_site/tools/",
        title: "CSS Generators: Shadow, Gradient, Flexbox and Fluid Type | RMH Studios",
        description: "Generate CSS for box shadows, gradients, border radius, flexbox layouts and fluid clamp() font sizes, with live previews.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_colour"],
        draw: |_, _| tool::frame("css", "tool_colour", tool_forms::colour::css),
        ..PAGE
    },
    Page {
        path: "/tools/percent",
        route: "/_site/tools/",
        title: "Percentage Calculator | RMH Studios",
        description: "Percent of a number, what percent one number is of another, percent change, adding or removing a percentage, and working backwards.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_money"],
        draw: |_, _| tool::frame("percent", "tool_money", tool_forms::money::percent),
        ..PAGE
    },
    Page {
        path: "/tools/discount",
        route: "/_site/tools/",
        title: "Discount and Sale Price Calculator | RMH Studios",
        description: "Work out a sale price with one or two discounts and sales tax, and see how much you save.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_money"],
        draw: |_, _| tool::frame("discount", "tool_money", tool_forms::money::discount),
        ..PAGE
    },
    Page {
        path: "/tools/split-bill",
        route: "/_site/tools/",
        title: "Tip Calculator and Bill Splitter | RMH Studios",
        description: "Add tax and tip, then split a bill evenly or by shares, to the cent, with optional rounding up for cash.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_money"],
        draw: |_, _| tool::frame("split-bill", "tool_money", tool_forms::money::split_bill),
        ..PAGE
    },
    Page {
        path: "/tools/savings",
        route: "/_site/tools/",
        title: "Compound Interest and Savings Calculator | RMH Studios",
        description: "See how savings grow with monthly contributions and compound interest, or work out how much to save each month to reach a goal.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_money"],
        draw: |_, _| tool::frame("savings", "tool_money", tool_forms::money::savings),
        ..PAGE
    },
    Page {
        path: "/tools/loan",
        route: "/_site/tools/",
        title: "Loan and Mortgage Calculator | RMH Studios",
        description: "Monthly payment, total interest and a full amortization schedule, with the effect of paying extra each month.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_money"],
        draw: |_, _| tool::frame("loan", "tool_money", tool_forms::money::loan),
        ..PAGE
    },
    Page {
        path: "/tools/trip",
        route: "/_site/tools/",
        title: "Trip Fuel Cost Calculator | RMH Studios",
        description: "Work out the fuel and cost of a drive from distance, fuel economy and price, in miles or kilometres, split between people.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_money"],
        draw: |_, _| tool::frame("trip", "tool_money", tool_forms::money::trip),
        ..PAGE
    },
    Page {
        path: "/tools/age",
        route: "/_site/tools/",
        title: "Age and Birthday Calculator | RMH Studios",
        description: "Work out exact age in years, months and days, the weekday of birth and the days until the next birthday.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_time"],
        draw: |_, _| tool::frame("age", "tool_time", tool_forms::time::age),
        ..PAGE
    },
    Page {
        path: "/tools/date-calc",
        route: "/_site/tools/",
        title: "Date Calculator: Days Between Dates | RMH Studios",
        description: "Count the days, weeks, months and weekdays between two dates, or add and subtract time from a date.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_time"],
        draw: |_, _| tool::frame("date-calc", "tool_time", tool_forms::time::date_calc),
        ..PAGE
    },
    Page {
        path: "/tools/duration",
        route: "/_site/tools/",
        title: "ISO 8601 Duration Converter | RMH Studios",
        description: "Convert between ISO 8601 durations like PT1H30M and seconds, minutes, hours and days.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_time"],
        draw: |_, _| tool::frame("duration", "tool_time", tool_forms::time::duration),
        ..PAGE
    },
    Page {
        path: "/tools/timecard",
        route: "/_site/tools/",
        title: "Time Card and Hours Calculator | RMH Studios",
        description: "Add up hours worked from start and end times and breaks, with overtime and pay.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_time"],
        draw: |_, _| tool::frame("timecard", "tool_time", tool_forms::time::timecard),
        ..PAGE
    },
    Page {
        path: "/tools/timestamp",
        route: "/_site/tools/",
        title: "Unix Timestamp Converter | RMH Studios",
        description: "Convert Unix timestamps in seconds, milliseconds, microseconds or nanoseconds to dates, and dates back to timestamps.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_time"],
        draw: |_, _| tool::frame("timestamp", "tool_time", tool_forms::time::timestamp),
        ..PAGE
    },
    Page {
        path: "/tools/countdown",
        route: "/_site/tools/",
        title: "Countdown, Timer and Stopwatch | RMH Studios",
        description: "Count down to a date, run a timer that sounds when it ends, or time laps with a stopwatch.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_time"],
        draw: |_, _| tool::frame("countdown", "tool_time", tool_forms::time::countdown),
        ..PAGE
    },
    Page {
        path: "/tools/pomodoro",
        route: "/_site/tools/",
        title: "Pomodoro Timer | RMH Studios",
        description: "A Pomodoro focus timer with short and long breaks, adjustable lengths, a bell and the countdown in the tab title.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_time"],
        draw: |_, _| tool::frame("pomodoro", "tool_time", tool_forms::time::pomodoro),
        ..PAGE
    },
    Page {
        path: "/tools/dice",
        route: "/_site/tools/",
        title: "Dice Roller | RMH Studios",
        description: "Roll any dice in standard notation: 2d6+3, 4d6kh3, advantage with 2d20kh1, exploding dice and more.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_chance"],
        draw: |_, _| tool::frame("dice", "tool_chance", tool_forms::chance::dice),
        ..PAGE
    },
    Page {
        path: "/tools/bingo",
        route: "/_site/tools/",
        title: "Bingo Card Maker and Caller, Free and Printable | RMH Studios",
        description: "Make sets of word bingo cards or 75-ball and 90-ball number cards. Edit them with other people, print them, share a link to play on a phone, and call the game from the same page.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_bingo.css"))),
        script: true,
        parts: &["tool_bingo"],
        member_asks: Some(|_| vec!["/api/toolbox/bingo-sets".into()]),
        draw: tool_forms::bingo::home,
        ..PAGE
    },
    Page {
        path: "/tools/bingo/:id",
        route: "/_site/tools/",
        title: "Bingo set | RMH Studios",
        description: "A set of bingo cards to print, or to play and call on this page.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_bingo.css"))),
        script: true,
        parts: &["tool_bingo"],
        asks: Some(tool_forms::bingo::asks),
        draw: tool_forms::bingo::set,
        ..PAGE
    },
    Page {
        path: "/tools/coin",
        route: "/_site/tools/",
        title: "Coin Flip and Random Number | RMH Studios",
        description: "Flip one or many coins, get a yes or no answer, or draw random numbers with or without repeats.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_chance"],
        draw: |_, _| tool::frame("coin", "tool_chance", tool_forms::chance::coin),
        ..PAGE
    },
    Page {
        path: "/tools/picker",
        route: "/_site/tools/",
        title: "Random Name Picker and Team Generator | RMH Studios",
        description: "Draw fair random winners from a list, shuffle it, or split it into balanced teams. Runs in your browser.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_chance"],
        draw: |_, _| tool::frame("picker", "tool_chance", tool_forms::chance::picker),
        ..PAGE
    },
    Page {
        path: "/tools/case",
        route: "/_site/tools/",
        title: "Case Converter | RMH Studios",
        description: "Convert text between camelCase, PascalCase, snake_case, kebab-case, CONSTANT_CASE, Title Case and more, line by line.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_text"],
        draw: |_, _| tool::frame("case", "tool_text", tool_forms::text::case),
        ..PAGE
    },
    Page {
        path: "/tools/slug",
        route: "/_site/tools/",
        title: "Slug Generator and Title Case Converter | RMH Studios",
        description: "Turn text into clean URL slugs, or convert it to headline-style title case or sentence case.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_text"],
        draw: |_, _| tool::frame("slug", "tool_text", tool_forms::text::slug),
        ..PAGE
    },
    Page {
        path: "/tools/lorem",
        route: "/_site/tools/",
        title: "Lorem Ipsum and Fake Data Generator | RMH Studios",
        description: "Generate placeholder text, or rows of fake names, emails, addresses and more as JSON or CSV.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_text"],
        draw: |_, _| tool::frame("lorem", "tool_text", tool_forms::text::lorem),
        ..PAGE
    },
    Page {
        path: "/tools/text-stats",
        route: "/_site/tools/",
        title: "Word and Character Counter | RMH Studios",
        description: "Count words, characters, sentences and paragraphs, estimate reading time, and see your most used words.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_text"],
        draw: |_, _| tool::frame("text-stats", "tool_text", tool_forms::text::text_stats),
        ..PAGE
    },
    Page {
        path: "/tools/readability",
        route: "/_site/tools/",
        title: "Readability Score Checker | RMH Studios",
        description: "Score English text with Flesch reading ease, Flesch-Kincaid, Gunning fog, SMOG and more.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_text"],
        draw: |_, _| tool::frame("readability", "tool_text", tool_forms::text::readability),
        ..PAGE
    },
    Page {
        path: "/tools/base",
        route: "/_site/tools/",
        title: "Number Base Converter | RMH Studios",
        description: "Convert integers between binary, octal, decimal, hex and any base to 36, exactly, with two’s-complement views.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("base", "tool_dev", tool_forms::dev::base),
        ..PAGE
    },
    Page {
        path: "/tools/escape",
        route: "/_site/tools/",
        title: "String Escape and Unescape | RMH Studios",
        description: "Escape and unescape text for JSON, JavaScript, regular expressions, SQL, the shell, CSV and XML.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("escape", "tool_dev", tool_forms::dev::escape),
        ..PAGE
    },
    Page {
        path: "/tools/url",
        route: "/_site/tools/",
        title: "URL Parser and Query String Editor | RMH Studios",
        description: "Split a URL into its parts, edit query parameters as rows and copy the rebuilt URL.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("url", "tool_dev", tool_forms::dev::url),
        ..PAGE
    },
    Page {
        path: "/tools/encode",
        route: "/_site/tools/",
        title: "Base64, URL and HTML Encoder and Decoder | RMH Studios",
        description: "Encode and decode Base64, URL-safe Base64, percent-encoding, HTML entities and hex, as UTF-8, in your browser.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("encode", "tool_dev", tool_forms::dev::encode),
        ..PAGE
    },
    Page {
        path: "/tools/unicode",
        route: "/_site/tools/",
        title: "Unicode Inspector | RMH Studios",
        description: "See the code points, UTF-8 and UTF-16 bytes of any text, find a character by code and normalise it.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("unicode", "tool_dev", tool_forms::dev::unicode),
        ..PAGE
    },
    Page {
        path: "/tools/units",
        route: "/_site/tools/",
        title: "Unit Converter | RMH Studios",
        description: "Convert length, mass, volume and cooking measures, temperature, speed, area, data size and time. Type in either box and the other follows.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("units", "tool_dev", tool_forms::dev::units),
        ..PAGE
    },
    Page {
        path: "/tools/ids",
        route: "/_site/tools/",
        title: "UUID, ULID and Nano ID Generator | RMH Studios",
        description: "Generate UUID v4 and v7, ULIDs and nano IDs in bulk, and read the version and creation time inside an ID.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("ids", "tool_dev", tool_forms::dev::ids),
        ..PAGE
    },
    Page {
        path: "/tools/semver",
        route: "/_site/tools/",
        title: "Semver Checker | RMH Studios",
        description: "Parse and compare semantic versions, test them against npm-style ranges and bump them.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("semver", "tool_dev", tool_forms::dev::semver),
        ..PAGE
    },
    Page {
        path: "/tools/http-status",
        route: "/_site/tools/",
        title: "HTTP Status Code Reference | RMH Studios",
        description: "Search every HTTP status code by number, name or meaning, grouped by class.",
        sheet: Some(include_str!("../../sheets/tool.css")),
        script: true,
        parts: &["tool_dev"],
        draw: |_, _| tool::frame("http-status", "tool_dev", tool_forms::dev::http_status),
        ..PAGE
    },
    Page {
        path: "/tools/regex",
        route: "/_site/tools/",
        title: "Regex Builder and Tester (JavaScript) | RMH Studios",
        description: "Build a JavaScript regular expression from pieces, examples or a description, then test it with highlighted matches and groups, read a plain-English explanation and copy it as code.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_inspect.css"))),
        script: true,
        parts: &["tool_inspect"],
        draw: |_, _| tool::frame("regex", "tool_inspect", tool_forms::inspect::regex),
        ..PAGE
    },
    Page {
        path: "/tools/colorblind",
        route: "/_site/tools/",
        title: "Color Blindness Simulator | RMH Studios",
        description: "See colours and pictures as people with protanopia, deuteranopia, tritanopia or no colour vision see them.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_inspect.css"))),
        script: true,
        parts: &["tool_inspect"],
        draw: |_, _| tool::frame("colorblind", "tool_inspect", tool_forms::inspect::colorblind),
        ..PAGE
    },
    Page {
        path: "/tools/json",
        route: "/_site/tools/",
        title: "JSON Formatter and Validator | RMH Studios",
        description: "Validate JSON with the exact line and column of any error, then format, minify or sort it. Runs in your browser.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_format.css"))),
        script: true,
        parts: &["tool_format"],
        draw: |_, _| tool::frame("json", "tool_format", tool_forms::format::json),
        ..PAGE
    },
    Page {
        path: "/tools/csv",
        route: "/_site/tools/",
        title: "CSV to JSON Converter | RMH Studios",
        description: "Convert CSV to JSON and JSON to CSV in your browser, with quoted fields, any delimiter and a table preview.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_format.css"))),
        script: true,
        parts: &["tool_format"],
        draw: |_, _| tool::frame("csv", "tool_format", tool_forms::format::csv),
        ..PAGE
    },
    Page {
        path: "/tools/data",
        route: "/_site/tools/",
        title: "YAML, JSON and TOML Converter | RMH Studios",
        description: "Convert between YAML, JSON and TOML. Edit either side and the other follows.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_format.css"))),
        script: true,
        parts: &["tool_format"],
        draw: |_, _| tool::frame("data", "tool_format", tool_forms::format::data),
        ..PAGE
    },
    Page {
        path: "/tools/markdown",
        route: "/_site/tools/",
        title: "Markdown Previewer | RMH Studios",
        description: "Write Markdown and see it rendered as you type, with tables and task lists, then copy the HTML.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_format.css"))),
        script: true,
        parts: &["tool_format"],
        draw: |_, _| tool::frame("markdown", "tool_format", tool_forms::format::markdown),
        ..PAGE
    },
    Page {
        path: "/tools/sql",
        route: "/_site/tools/",
        title: "SQL Formatter and Minifier | RMH Studios",
        description: "Format SQL for PostgreSQL, MySQL, SQLite, SQL Server, BigQuery and more, or minify it.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_format.css"))),
        script: true,
        parts: &["tool_format"],
        draw: |_, _| tool::frame("sql", "tool_format", tool_forms::format::sql),
        ..PAGE
    },
    Page {
        path: "/tools/codeformat",
        route: "/_site/tools/",
        title: "Code Beautifier and Minifier | RMH Studios",
        description: "Beautify or minify JavaScript, TypeScript, CSS, HTML and JSON in your browser.",
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_format.css"))),
        script: true,
        parts: &["tool_format"],
        draw: |_, _| tool::frame("codeformat", "tool_format", tool_forms::format::codeformat),
        ..PAGE
    },
    Page {
        path: "/settings",
        route: "/_site/settings/",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Settings | RMH Studios",
        description: "Your RMH Studios settings, from appearance and notifications to privacy and security.",
        script: true,
        parts: &["settings"],
        member_asks: Some(settings::owned_asks),
        draw: settings::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/privacy",
        route: "/_site/settings/privacy",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Privacy & data | RMH Studios",
        description: "Choose who sees your posts and profile, and pick your close friends.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_privacy::asks),
        draw: settings_privacy::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/appearance",
        route: "/_site/settings/appearance",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Appearance | RMH Studios",
        description: "Choose the theme, fonts, text size and motion you want on RMH Studios.",
        script: true,
        parts: &["settings"],
        member_asks: Some(settings::owned_asks),
        draw: settings_appearance::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/themes",
        route: "/_site/settings/themes",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Theme Studio | RMH Studios",
        description: "Design a theme of your own for RMH Studios, or buy one that another member made.",
        script: true,
        parts: &["settings"],
        member_asks: Some(settings_themes::asks),
        draw: settings_themes::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/blocked",
        route: "/_site/settings/blocked",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Blocked and muted | RMH Studios",
        description: "People you blocked or muted on RMH Studios, and how to undo it.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_people::blocked_asks),
        draw: settings_people::blocked,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/feedback",
        route: "/_site/settings/feedback",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Your feedback | RMH Studios",
        description: "The bugs and barriers you reported to RMH Studios, with our answers.",
        script: true,
        parts: &["settings"],
        member_asks: Some(settings_people::feedback_asks),
        draw: settings_people::feedback,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/game-assists",
        route: "/_site/settings/game-assists",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Game assists | RMH Studios",
        description: "Assists that follow you into every game that supports them, such as no flashing and hold to repeat.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_people::assists_asks),
        draw: settings_people::assists,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/replays",
        route: "/_site/settings/replays",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Replays | RMH Studios",
        description: "The game replays you saved, and which of them other people can watch.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_people::replays_asks),
        draw: settings_people::replays,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/cloud-saves",
        route: "/_site/settings/cloud-saves",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Cloud saves | RMH Studios",
        description: "The game saves kept with your account, with a way to back one up and restore it.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_saves::asks),
        draw: settings_saves::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/security",
        route: "/_site/settings/security",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Account security | RMH Studios",
        description: "Your password, passkeys and the accounts that sign in to RMH Studios for you.",
        script: true,
        parts: &["settings", "security_desk"],
        member_asks: Some(settings_security::member_asks),
        draw: settings_security::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/trash",
        route: "/_site/trash",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Trash | RMH Studios",
        description: "Posts and comments you deleted, kept for a while so that you can restore them.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_trash::asks),
        draw: settings_trash::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/notifications",
        route: "/_site/settings/notifications",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Notifications | RMH Studios",
        description: "Choose what RMH Studios tells you about, in your inbox or by push, and set keyword alerts.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_tell::asks),
        draw: settings_tell::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/content",
        route: "/_site/settings/content",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Content preferences | RMH Studios",
        description: "Choose what your feed shows, and set old posts to move to your recycle bin.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_content::asks),
        draw: settings_content::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/keyboard",
        route: "/_site/settings/keyboard",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Keyboard | RMH Studios",
        description: "The keyboard shortcuts on RMH Studios. Change one, or turn the plain-key ones off.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_keys::asks),
        draw: settings_keys::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/layout",
        route: "/_site/settings/layout",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Sidebar | RMH Studios",
        description: "Arrange the sidebar. Move places and groups, or take out the ones you do not use.",
        script: true,
        parts: &["settings", "desk"],
        draw: settings_sidebar::draw,
        ..PAGE
    },
    Page {
        path: "/library",
        route: "/_site/library/",
        sheet: Some(include_str!("../../sheets/library.css")),
        title: "Library | RMH Studios",
        description: "Browse and read the RMH Studios library: a shelf of documents, theses, and plans.",
        seo: Some("library"),
        script: true,
        parts: &["communities"],
        asks: Some(library::asks),
        member_asks: Some(library_reading::member_asks),
        data: Some("library-analyze"),
        draw: library::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/calendar",
        route: "/_site/calendar",
        sheet: Some(include_str!("../../sheets/calendar.css")),
        title: "Calendar | RMH Studios",
        description: "Puzzle drops, game nights, tournaments, premieres and community events: everything on this week.",
        script: true,
        parts: &["time"],
        asks: Some(calendar::asks),
        member_asks: Some(calendar::member_asks),
        draw: calendar::page,
        ..PAGE
    },
    Page {
        path: "/when",
        route: "/_site/when/",
        sheet: Some(include_str!("../../sheets/meet.css")),
        title: "Find a time | RMH Studios",
        description: "Availability polls: everyone paints the times they are free, in their own timezone.",
        script: true,
        parts: &["time"],
        member_asks: Some(meet::when_member_asks),
        draw: meet::when,
        ..PAGE
    },
    Page {
        path: "/when/:id",
        route: "/_site/when/$id",
        sheet: Some(include_str!("../../sheets/meet.css")),
        script: true,
        parts: &["time"],
        asks: Some(meet::poll_asks),
        draw: meet::poll_page,
        ..PAGE
    },
    Page {
        path: "/office-hours",
        route: "/_site/office-hours/",
        sheet: Some(include_str!("../../sheets/meet.css")),
        title: "Office hours | RMH Studios",
        description: "Offer office hours on RMH Studios, choose what people can book you for and see your bookings.",
        script: true,
        parts: &["time"],
        member_asks: Some(hours::member_asks),
        draw: hours::manage,
        ..PAGE
    },
    Page {
        path: "/office-hours/:userId",
        route: "/_site/office-hours/$userId",
        sheet: Some(include_str!("../../sheets/meet.css")),
        script: true,
        parts: &["time"],
        asks: Some(hours::book_asks),
        draw: hours::book,
        ..PAGE
    },
    Page {
        path: "/qotd",
        route: "/_site/qotd",
        sheet: Some(concat!(include_str!("../../sheets/post.css"), include_str!("../../sheets/qotd.css"))),
        title: "Question of the Day | RMH Studios",
        description: "One question a day for the RMH Studios community - read everyone’s answers or add your own.",
        script: true,
        parts: &["posts"],
        asks: Some(qotd::asks),
        then: Some(qotd::then),
        data: Some("post-badges"),
        draw: qotd::page,
        ..PAGE
    },
    Page {
        path: "/photo-of-the-day",
        route: "/_site/photo-of-the-day",
        sheet: Some(include_str!("../../sheets/photo.css")),
        title: "Photo of the day | RMH Studios",
        description: "Members nominate one image a day and vote. The winner is featured the next day.",
        script: true,
        parts: &["time"],
        asks: Some(photo::asks),
        draw: photo::page,
        ..PAGE
    },
    Page {
        path: "/study",
        route: "/_site/study/",
        sheet: Some(include_str!("../../sheets/study.css")),
        title: "Flashcards | RMH Studios",
        description: "Build and drill flashcard decks with spaced repetition on RMHStudy.",
        script: true,
        parts: &["study"],
        asks: Some(study::asks),
        member_asks: Some(study::member_asks),
        draw: study::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/study/browse",
        route: "/_site/study/browse",
        sheet: Some(include_str!("../../sheets/study.css")),
        title: "Browse decks | RMH Studios",
        description: "Browse public flashcard decks and clone any of them into your library.",
        script: true,
        parts: &["study"],
        asks: Some(study::browse_asks),
        draw: study::browse,
        early: true,
        ..PAGE
    },
    Page {
        path: "/study/stats",
        route: "/_site/study/stats",
        sheet: Some(include_str!("../../sheets/study.css")),
        title: "Study statistics | RMH Studios",
        description: "Your study statistics, with reviews a day for the last year and the cards due next month.",
        script: true,
        parts: &["study"],
        member_asks: Some(study::stats_asks),
        draw: study::stats,
        early: true,
        ..PAGE
    },
    Page {
        path: "/study/:deckId/practice",
        route: "/_site/study/$deckId_/practice",
        sheet: Some(include_str!("../../sheets/practice.css")),
        title: "Practice test | RMH Studios",
        description: "A practice test made from one of your flashcard decks.",
        script: true,
        parts: &["practice"],
        asks: Some(practice::asks),
        draw: practice::draw,
        ..PAGE
    },
    Page {
        path: "/study/review",
        route: "/_site/study/review",
        sheet: Some(include_str!("../../sheets/review.css")),
        title: "Review all",
        description: "Every flashcard due today, from all of your decks, in one session.",
        script: true,
        parts: &["review"],
        member_asks: Some(review::member_asks),
        draw: review::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/study/:deckId",
        route: "/_site/study/$deckId",
        sheet: Some(concat!(
            include_str!("../../sheets/study.css"),
            include_str!("../../sheets/review.css"),
            include_str!("../../sheets/deck.css")
        )),
        title: "Deck | RMHStudy",
        description: "A flashcard deck on RMHStudy that only its owner can open.",
        script: true,
        parts: &["deck"],
        asks: Some(deck::asks),
        member_asks: Some(deck::member_asks),
        then: Some(deck::then),
        draw: deck::draw,
        ..PAGE
    },
    Page {
        path: "/study/:deckId/edit",
        route: "/_site/study/$deckId_/edit",
        sheet: Some(concat!(
            include_str!("../../sheets/study.css"),
            include_str!("../../sheets/review.css"),
            include_str!("../../sheets/deck.css")
        )),
        title: "Edit deck | RMHStudy",
        parts: &["deck"],
        asks: Some(deck::asks),
        then: Some(deck::then),
        draw: deck::draw_editor,
        ..PAGE
    },
    Page {
        path: "/communities",
        route: "/_site/communities",
        title: "Communities | RMH Studios",
        description: "Find and join public communities: spaces, events and group discussion.",
        // Its search and its dialogs.
        script: true,
        parts: &["communities"],
        sheet: Some(concat!(
            include_str!("../../sheets/communities.css"),
            include_str!("../../sheets/community_tabs.css")
        )),
        asks: Some(communities::asks),
        member_asks: Some(communities_tabs::member_asks),
        draw: communities::communities,
        early: true,
        ..PAGE
    },
    Page {
        path: "/c/:slug/wiki",
        route: "/_site/c/$slug_/wiki/",
        title: "Wiki | RMH Studios",
        description: "The pages a community keeps up together.",
        sheet: Some(include_str!("../../sheets/handbook.css")),
        script: true,
        parts: &["handbook"],
        asks: Some(handbook::wiki_asks),
        draw: handbook::wiki,
        ..PAGE
    },
    Page {
        path: "/c/:slug/wiki/:page",
        route: "/_site/c/$slug_/wiki/$page",
        title: "Wiki | RMH Studios",
        description: "A page a community keeps up together.",
        sheet: Some(include_str!("../../sheets/handbook.css")),
        script: true,
        parts: &["handbook"],
        asks: Some(handbook::wiki_page_asks),
        draw: handbook::wiki_page,
        ..PAGE
    },
    Page {
        path: "/c/:slug/read/:id",
        route: "/_site/c/$slug_/read/$id",
        title: "Read-along | RMH Studios",
        description: "A book a community reads together, a part at a time.",
        sheet: Some(include_str!("../../sheets/handbook.css")),
        script: true,
        parts: &["handbook"],
        asks: Some(handbook::read_asks),
        draw: handbook::read_along,
        ..PAGE
    },
    Page {
        path: "/c/:slug/invite/:code",
        route: "/_site/c/$slug_/invite/$code",
        title: "Community invite | RMH Studios",
        description: "An invite to a private community.",
        sheet: Some(include_str!("../../sheets/handbook.css")),
        script: true,
        parts: &["handbook"],
        asks: Some(handbook::invite_asks),
        draw: handbook::invite,
        ..PAGE
    },
    Page {
        path: "/c/:slug",
        route: "/_site/c/$slug",
        title: "Community | RMH Studios",
        description: "A community on RMH Studios.",
        // Its post cards work in the browser.
        script: true,
        parts: &["posts"],
        sheet: Some(concat!(
            include_str!("../../sheets/communities.css"),
            include_str!("../../sheets/community_mod.css"),
            include_str!("../../sheets/community_tabs.css")
        )),
        asks: Some(community::asks),
        member_asks: Some(community::member_asks),
        data: Some("post-badges"),
        draw: community::community,
        ..PAGE
    },
    Page {
        path: "/sections",
        route: "/_site/sections",
        title: "Sections | RMH Studios",
        description: "Every place on RMH Studios, as one list.",
        script: true,
        draw: |_, _| drawn(view! { <sections::SectionsPage /> }),
        ..PAGE
    },
    Page {
        path: "/elections/calendar",
        route: "/elections/calendar",
        title: "Poll Closings & Calendar | RMH Elections",
        description: "When the last polls close in every state, Eastern time, and every primary, runoff and special election of the year.",
        script: true,
        parts: &["elections"],
        bare: true,
        asks: Some(elections::asks),
        then: Some(elections::calendar_then),
        data: Some("elections"),
        draw: elections::calendar,
        ..PAGE
    },
    Page {
        path: "/elections/methodology",
        route: "/elections/methodology",
        title: "Methodology | RMH Elections",
        description: "Where the numbers come from, how often they refresh, what a call means, how swing and the predictor grade are computed.",
        script: true,
        parts: &["elections"],
        bare: true,
        asks: Some(elections::asks),
        data: Some("elections"),
        draw: elections::methodology,
        ..PAGE
    },
    // The microsite's not-found page; after the pages it has, and None for those React draws.
    Page {
        path: "/elections/:section",
        route: "/elections/404",
        title: "Not found | RMH Elections",
        description: "",
        script: true,
        parts: &["elections"],
        bare: true,
        draw: elections::not_found,
        ..PAGE
    },
    Page {
        path: "/credits",
        route: "/_site/credits",
        title: "Credits | RMH Studios",
        description: "The pictures, fonts, sounds and code by other people that RMH Studios uses, each with its author, licence and source.",
        script: true,
        parts: &["credits"],
        data: Some("credits"),
        draw: credits::draw,
        ..PAGE
    },
    Page {
        path: "/join",
        route: "/join",
        title: "Join a world | RMH Studios",
        description: "Type the join code a friend gave you to get into their world, and add it to your own.",
        script: true,
        parts: &["join"],
        bare: true,
        draw: join::form,
        ..PAGE
    },
    Page {
        path: "/join/:code",
        route: "/join_/$code",
        title: "World invite | RMH Studios",
        description: "An invite to a world in a game.",
        script: true,
        parts: &["join"],
        bare: true,
        asks: Some(join::asks),
        draw: join::invite,
        ..PAGE
    },
    Page {
        path: "/services",
        route: "/_site/services/",
        title: "Services | RMH Studios",
        description: "RMHHomes, RMHLadder, RMH Rideshare, Rebar & Rutabaga, RMH Med Schools, RMH Cars, RMH Fashion and RMexcHange, the services of RMH Studios.",
        // A thing does its trick when a finger scrolls it to the reading height (`browser/scrolled_to.rs`).
        script: true,
        data: Some("services"),
        draw: hubs::services,
        ..PAGE
    },
    Page {
        path: "/ventures",
        route: "/_site/ventures",
        title: "RMH Ventures | RMH Studios",
        description: "RMH Capital, RMH Datacenter, RMH PMC, RMH Research, Adaptive Intelligence, RMH Deeplink and RMH Elections, the brands around RMH Studios.",
        script: true,
        parts: &["drawer"],
        data: Some("ventures"),
        draw: hubs::ventures,
        ..PAGE
    },
    Page {
        path: "/museum",
        route: "/_site/museum",
        title: "Site museum | RMH Studios",
        description: "A timeline of the eras of RMH Studios, with screenshots and what changed in each.",
        script: true,
        asks: Some(museum::asks),
        draw: museum::draw,
        ..PAGE
    },
    Page {
        path: "/security",
        route: "/_site/security",
        title: "Security | RMH Studios",
        description: "How RMH Studios protects you: passkeys and passwordless sign-in, encryption in transit and at rest, PCI-compliant payments via Stripe, SSRF and abuse protection, and privacy by default.",
        kept: Kept::Shortly,
        script: true,
        parts: &["security"],
        data: Some("security"),
        draw: security::draw,
        ..PAGE
    },
    Page {
        path: "/developer",
        route: "/_site/developer/",
        title: "Developer API | RMH Studios",
        description: "Build on RMH Studios: scoped API keys, a documented REST API, webhooks and usage quotas.",
        data: Some("developer"),
        member_asks: Some(developer::member_asks),
        sheet: Some(include_str!("../../sheets/developer.css")),
        script: true,
        draw: developer::draw,
        ..PAGE
    },
    Page {
        path: "/developer/explorer",
        route: "/_site/developer/explorer",
        title: "API Explorer | RMH Studios Developer",
        description: "Browse every endpoint of the RMH Studios API, send a request with your key and copy the curl, JavaScript or Python for it.",
        // Nothing to ask, but it is drawn from its address (`?op=`), so no drawing of it may be kept.
        asks: Some(|_| Vec::new()),
        data: Some("explorer"),
        sheet: Some(include_str!("../../sheets/developer.css")),
        script: true,
        draw: developer_explorer::draw,
        ..PAGE
    },
    Page {
        path: "/developer/webhooks",
        route: "/_site/developer/webhooks",
        title: "Webhooks | RMH Studios",
        description: "Send signed events from RMH Studios to your own server, inspect each delivery and rotate the secret.",
        member_asks: Some(developer_webhooks::member_asks),
        data: Some("developer"),
        sheet: Some(include_str!("../../sheets/developer.css")),
        script: true,
        draw: developer_webhooks::draw,
        ..PAGE
    },
    Page {
        path: "/out",
        route: "/_site/out",
        title: "Leaving RMH Studios | RMH Studios",
        script: true,
        parts: &["out"],
        // Nothing to ask, but it is drawn from its address, so no drawing of it may be kept for the next reader.
        asks: Some(|_| Vec::new()),
        draw: out::draw,
        ..PAGE
    },
    // Joining a world, and the phone as a game's controller (`dh_rooms.rs`).
    Page {
        path: "/im/join",
        route: "/im/join",
        title: "Join a world | RMH Studios",
        description: "Type the join code a friend gave you to get into their Industrial Messiah world.",
        sheet: Some(include_str!("../../../../../components/shell/orbit-stand.css")),
        bare: true,
        script: true,
        parts: &["dh_rooms"],
        draw: dh_rooms::join,
        ..PAGE
    },
    Page {
        path: "/im/join/:code",
        route: "/im/join_/$code",
        title: "World invite | RMH Studios",
        description: "An invite to a world in Industrial Messiah.",
        sheet: Some(include_str!("../../../../../components/shell/orbit-stand.css")),
        bare: true,
        script: true,
        parts: &["dh_rooms"],
        asks: Some(dh_rooms::invite_asks),
        draw: dh_rooms::invite,
        ..PAGE
    },
    Page {
        path: "/controller/:code",
        route: "/controller/$code",
        title: "Phone Controller | RMH Studios",
        description: "Use your phone as a game controller.",
        bare: true,
        script: true,
        hub: true,
        parts: &["dh_rooms"],
        draw: dh_rooms::pad,
        ..PAGE
    },
    // The stage door: signing in and what is round it (`door.rs`). The top-level routes take the site's sheets.
    Page {
        path: "/login",
        route: "/_site/account/connect",
        sheet: Some(include_str!("../../sheets/door.css")),
        script: true,
        parts: &["door"],
        title: "Login | RMH",
        description: "Sign in to RMH Studios, or make an account to post, play and save your progress.",
        asks: Some(door::login_asks),
        data: Some("sign-in"),
        draw: door::login,
        ..PAGE
    },
    Page {
        path: "/reset-password",
        route: "/_site/account/connect",
        sheet: Some(include_str!("../../sheets/door.css")),
        script: true,
        parts: &["door"],
        title: "Reset password | RMH Studios",
        description: "Choose a new password for your RMH Studios account with the link from your email.",
        draw: door::reset,
        ..PAGE
    },
    Page {
        path: "/oauth/consent",
        route: "/_site/account/connect",
        sheet: Some(include_str!("../../sheets/door.css")),
        script: true,
        parts: &["door"],
        title: "Sign in with RMH Studios | RMH Studios",
        description: "A game or app asks to sign you in with your RMH Studios account. See what it gets, then allow it or not.",
        data: Some("sign-in"),
        // Its request is in the address: no drawing of it may be kept for the next reader.
        asks: Some(|_| Vec::new()),
        draw: door::consent,
        ..PAGE
    },
    Page {
        path: "/account/connect",
        route: "/_site/account/connect",
        sheet: Some(include_str!("../../sheets/door.css")),
        script: true,
        parts: &["door"],
        title: "Connect accounts | RMH Studios",
        description: "Join a new sign-in method to the RMH account you already have, after confirming that it is yours.",
        member_asks: Some(door::connect_asks),
        data: Some("sign-in"),
        // Where it leads is in the address.
        asks: Some(|_| Vec::new()),
        draw: door::connect,
        ..PAGE
    },
    Page {
        path: "/history",
        route: "/_site/history",
        title: "History | RMH Studios",
        description: "The things you watched, played and read on RMH Studios, newest first.",
        script: true,
        parts: &["history"],
        asks: Some(history::asks),
        draw: history::draw,
        ..PAGE
    },
    Page {
        path: "/messages",
        route: "/_site/messages/",
        title: "Inbox",
        description: "Your direct messages and group chats on RMH Studios.",
        sheet: Some(include_str!("../../sheets/inbox.css")),
        script: true,
        parts: &["notices", "messages"],
        member_asks: Some(inbox::member_asks),
        data: Some("inbox"),
        draw: inbox::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/messages/requests",
        route: "/_site/messages/requests",
        title: "Message requests",
        description: "First messages from people who cannot message you directly.",
        sheet: Some(include_str!("../../sheets/inbox.css")),
        script: true,
        parts: &["requests_desk"],
        member_asks: Some(requests::asks),
        draw: requests::page,
        ..PAGE
    },
    Page {
        path: "/groups",
        route: "/_site/groups/",
        title: "Group Chats",
        description: "Group chats on RMH Studios. Start one with friends or join a public room.",
        sheet: Some(include_str!("../../sheets/inbox.css")),
        script: true,
        parts: &["messages"],
        member_asks: Some(groups::asks),
        draw: groups::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/groups/:id",
        route: "/_site/groups/$id",
        title: "Group chat",
        description: "A group chat on RMH Studios.",
        sheet: Some(include_str!("../../sheets/inbox.css")),
        script: true,
        parts: &["talk"],
        member_asks: Some(talk::asks),
        draw: talk::page,
        ..PAGE
    },
    Page {
        path: "/groups/join/:code",
        route: "/_site/groups/join/$code",
        title: "Group invite",
        description: "An invitation to a group chat on RMH Studios.",
        sheet: Some(include_str!("../../sheets/inbox.css")),
        script: true,
        parts: &["messages"],
        asks: Some(groups::join_asks),
        draw: groups::join,
        ..PAGE
    },
    Page {
        path: "/messages/:conversationId",
        route: "/_site/messages/$conversationId",
        title: "Conversation",
        description: "A private conversation on RMH Studios.",
        sheet: Some(include_str!("../../sheets/inbox.css")),
        script: true,
        parts: &["talk"],
        member_asks: Some(talk::asks),
        draw: talk::page,
        ..PAGE
    },
    Page {
        path: "/store",
        route: "/_site/store/",
        title: "Store",
        description: "Membership tiers, the cosmetics shop, and the player marketplace — all in one place.",
        sheet: Some(include_str!("../../sheets/store.css")),
        script: true,
        parts: &["store"],
        asks: Some(store::asks),
        member_asks: Some(store::member_asks),
        data: Some("store"),
        draw: store::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/store/:userid",
        route: "/_site/store/$userid",
        title: "Store",
        description: "Things one creator sells for coins on RMH Studios.",
        sheet: Some(include_str!("../../sheets/store.css")),
        script: true,
        parts: &["store"],
        asks: Some(store::asks),
        member_asks: Some(store::member_asks),
        data: Some("store"),
        draw: store::page,
        ..PAGE
    },
    Page {
        path: "/predictions",
        route: "/_site/predictions",
        title: "Predictions | RMH Studios",
        description: "Prediction markets, plus Plinko, Blackjack, Hold’em, Baccarat and Roulette, played with RMH Coins.",
        sheet: Some(concat!(include_str!("../../sheets/predictions.css"), include_str!("../../sheets/casino.css"))),
        script: true,
        parts: &["predictions"],
        asks: Some(predictions::page_asks),
        member_asks: Some(predictions::member_asks),
        draw: predictions::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/tournaments/:id",
        route: "/_site/tournaments/$id",
        title: "Tournament | RMH Studios",
        description: "A tournament on RMH Studios: its bracket, entrants, prize pool and results.",
        sheet: Some(include_str!("../../sheets/tournament.css")),
        script: true,
        parts: &["tournament"],
        asks: Some(tournament::asks),
        draw: tournament::page,
        ..PAGE
    },
    Page {
        path: "/compete",
        route: "/_site/compete",
        title: "Compete | RMH Studios",
        description: "Ranked ladders, coin-prize tournaments, replay-verified speedruns, wager matches and the player leaderboard across every RMH Studios game.",
        sheet: Some(include_str!("../../sheets/arena.css")),
        script: true,
        parts: &["arena"],
        asks: Some(arena::asks),
        member_asks: Some(arena::member_asks),
        data: Some("arena"),
        then: Some(arena::then),
        draw: arena::page,
        ..PAGE
    },
    Page {
        path: "/wager/:id",
        route: "/_site/wager/$id",
        title: "Wager Match | RMH Studios",
        description: "A coin-staked head-to-head match: who is playing, what is in the pot, and who won.",
        sheet: Some(include_str!("../../sheets/arena.css")),
        script: true,
        parts: &["arena"],
        asks: Some(arena::wager_asks),
        member_asks: Some(arena::wager_member_asks),
        draw: arena::wager_page,
        ..PAGE
    },
    Page {
        path: "/jams",
        route: "/_site/jams/",
        title: "Game Jams | RMH Studios",
        description: "Build a game around a secret theme, ship it as a User Build, and get rated by the community.",
        sheet: Some(include_str!("../../sheets/arena.css")),
        script: true,
        parts: &["arena"],
        asks: Some(jams::asks),
        draw: jams::page,
        ..PAGE
    },
    Page {
        path: "/jams/:slug",
        route: "/_site/jams/$slug",
        title: "Game Jam | RMH Studios",
        description: "A community game jam on RMH Studios, with a theme, a deadline and ratings.",
        sheet: Some(include_str!("../../sheets/arena.css")),
        script: true,
        parts: &["arena"],
        asks: Some(jams::one_asks),
        member_asks: Some(jams::one_member_asks),
        draw: jams::one,
        ..PAGE
    },
    Page {
        path: "/wallet",
        route: "/_site/wallet",
        title: "Wallet | RMH Studios",
        description: "Your RMH Coins: savings goals, monthly statements, community goals and gifts.",
        sheet: Some(include_str!("../../sheets/ledger.css")),
        script: true,
        parts: &["ledger"],
        member_asks: Some(wallet::member_asks),
        draw: wallet::page,
        ..PAGE
    },
    Page {
        path: "/progress",
        route: "/_site/progress",
        title: "Progress | RMH Studios",
        description: "Your level, streak and achievements, your week and your year on RMH Studios, and the last 24 hours on the site.",
        sheet: Some(include_str!("../../sheets/ledger.css")),
        script: true,
        parts: &["ledger"],
        asks: Some(progress::asks),
        member_asks: Some(progress::member_asks),
        draw: progress::page,
        ..PAGE
    },
    Page {
        path: "/progress/compare",
        route: "/_site/progress_/compare",
        title: "Compare achievements",
        description: "Your achievements beside another member's, with what each of you has and how rare it is.",
        sheet: Some(include_str!("../../sheets/ledger.css")),
        script: true,
        parts: &["ledger"],
        member_asks: Some(progress::compare_asks),
        draw: progress::compare,
        ..PAGE
    },
    Page {
        path: "/lights-out/boards",
        route: "/_site/lights-out/boards",
        title: "Lights Out Boards | RMH Studios",
        description: "Boards members made for Lights Out. Solve them in the fewest moves, or make one of your own.",
        sheet: Some(include_str!("../../sheets/lights.css")),
        script: true,
        parts: &["lights_out"],
        asks: Some(lights_out::list_asks),
        draw: lights_out::list,
        ..PAGE
    },
    Page {
        path: "/lights-out/new",
        route: "/_site/lights-out/new",
        title: "Make a Lights Out Board | RMH Studios",
        description: "Design a Lights Out board, check that it can be solved, and send it to friends.",
        sheet: Some(include_str!("../../sheets/lights.css")),
        script: true,
        parts: &["lights_out"],
        draw: lights_out::maker,
        ..PAGE
    },
    Page {
        path: "/lights-out/b/:id",
        route: "/_site/lights-out/b/$id",
        title: "Lights Out Board | RMH Studios",
        description: "Solve a member-made Lights Out board in the fewest moves.",
        sheet: Some(include_str!("../../sheets/lights.css")),
        script: true,
        parts: &["lights_out"],
        asks: Some(lights_out::play_asks),
        draw: lights_out::play,
        ..PAGE
    },
    Page {
        path: "/canvas",
        route: "/_site/canvas",
        title: "Community canvas | RMH Studios",
        description: "A shared pixel canvas: everyone places one pixel at a time, with a timelapse when the event ends.",
        sheet: Some(include_str!("../../sheets/canvas.css")),
        script: true,
        parts: &["canvas"],
        asks: Some(canvas::asks),
        draw: canvas::draw,
        ..PAGE
    },
    Page {
        path: "/marathon",
        route: "/_site/marathon/",
        title: "Marathon planner | RMH Studios",
        description: "Build and share a watch list of films, episodes and seasons.",
        sheet: Some(include_str!("../../sheets/marathon.css")),
        script: true,
        parts: &["marathon"],
        member_asks: Some(marathon::member_asks),
        draw: marathon::draw,
        ..PAGE
    },
    Page {
        path: "/marathon/:shareId",
        route: "/_site/marathon/$shareId",
        title: "Shared marathon | RMH Studios",
        description: "A shared watch list and the days it takes to finish it.",
        sheet: Some(include_str!("../../sheets/marathon.css")),
        script: true,
        parts: &["marathon"],
        asks: Some(marathon::shared_asks),
        draw: marathon::shared,
        ..PAGE
    },
    Page {
        path: "/hunt",
        route: "/_site/hunt",
        title: "The hunt | RMH Studios",
        description: "Clues are hidden on pages across the site. Find one, work out the answer and enter it here.",
        sheet: Some(include_str!("../../sheets/hunt.css")),
        script: true,
        parts: &["hunt"],
        draw: hunt::draw,
        ..PAGE
    },
    Page {
        path: "/create",
        route: "/_site/create/",
        title: "Create | RMH Studios",
        description: "Generate shareable pages, browse community builds, craft AI personas.",
        sheet: Some(include_str!("../../sheets/create.css")),
        script: true,
        parts: &["create"],
        asks: Some(create::asks),
        draw: create::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/analytics",
        route: "/_site/analytics",
        title: "Creator Analytics | RMH Studios",
        description: "How your posts are doing on RMH Studios, with impressions, interactions and your top posts.",
        sheet: Some(include_str!("../../sheets/create.css")),
        script: true,
        parts: &["create"],
        member_asks: Some(analytics::member_asks),
        draw: analytics::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/create/builds",
        route: "/_site/create/builds",
        title: "User Builds | RMH Studios",
        description: "Games and apps published by the RMH Studios community.",
        sheet: Some(concat!(include_str!("../../sheets/create.css"), include_str!("../../sheets/studio.css"))),
        script: true,
        parts: &["create"],
        asks: Some(create_builds::asks),
        draw: create_builds::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/create/personas",
        route: "/_site/create/personas",
        title: "AI Personas | RMH Studios",
        description: "Create and customize AI personas to talk with across RMH Studios.",
        sheet: Some(concat!(include_str!("../../sheets/create.css"), include_str!("../../sheets/studio.css"))),
        script: true,
        parts: &["create"],
        asks: Some(create_personas::asks),
        draw: create_personas::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/create/earnings",
        route: "/_site/create/earnings",
        title: "Earnings | RMH Studios",
        description: "Your creator dashboard — views, coins earned, and payouts.",
        sheet: Some(concat!(include_str!("../../sheets/create.css"), include_str!("../../sheets/studio.css"))),
        script: true,
        parts: &["create"],
        member_asks: Some(create_earnings::member_asks),
        draw: create_earnings::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/create/builds/manage",
        route: "/_site/create_/builds/manage",
        title: "Manage builds | RMH Studios",
        description: "Edit, update or delete the builds you have published on RMH Studios.",
        sheet: Some(concat!(include_str!("../../sheets/create.css"), include_str!("../../sheets/office.css"))),
        script: true,
        parts: &["office"],
        member_asks: Some(create_manage::member_asks),
        draw: create_manage::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/create/builds/submit",
        route: "/_site/create_/builds/submit",
        title: "Submit a build | RMH Studios",
        description: "Publish a build on RMH Studios with its title, link and pictures, for anyone to open.",
        sheet: Some(concat!(include_str!("../../sheets/create.css"), include_str!("../../sheets/office.css"))),
        script: true,
        parts: &["office"],
        asks: Some(create_submit::asks),
        member_asks: Some(create_submit::member_asks),
        draw: create_submit::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/create/builds/:slug/insights",
        route: "/_site/create_/builds/$slug/insights",
        title: "Build insights | RMH Studios",
        description: "Views, likes, comments and unlocks of your build, day by day.",
        sheet: Some(concat!(include_str!("../../sheets/create.css"), include_str!("../../sheets/office.css"))),
        script: true,
        parts: &["office"],
        member_asks: Some(create_insights::member_asks),
        draw: create_insights::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/drafts",
        route: "/_site/drafts",
        title: "Drafts | RMH Studios",
        description: "Drafts, scheduled posts and time capsules you have written and not published yet.",
        sheet: Some(concat!(include_str!("../../sheets/create.css"), include_str!("../../sheets/office.css"))),
        script: true,
        parts: &["office"],
        member_asks: Some(drafts::member_asks),
        draw: drafts::page,
        early: true,
        ..PAGE
    },
    // brand: capital. One `brand_capital::NAME,` line a page.
    brand_capital::HOME,
    brand_capital::FIRM,
    brand_capital::BUSINESSES_PAGE,
    brand_capital::DEALS_PAGE,
    brand_capital::PLATFORM,
    brand_capital::TEAM,
    brand_capital::HISTORY,
    brand_capital::INSIGHTS_PAGE,
    brand_capital::CAREERS,
    brand_capital::CONTACT,
    brand_capital::BUSINESS,
    brand_capital::DEAL,
    brand_capital::ARTICLE,
    brand_capital::APPLY_PAGE,
    // brand: datacenter. One `brand_datacenter::NAME,` line a page.
    brand_datacenter::HOME,
    brand_datacenter::FACILITIES,
    brand_datacenter::CAMPUS,
    brand_datacenter::POWER,
    brand_datacenter::COOLING,
    brand_datacenter::NETWORK,
    brand_datacenter::PLATFORM,
    brand_datacenter::SLA,
    brand_datacenter::SUSTAINABILITY,
    brand_datacenter::TOUR,
    brand_datacenter::CONTACT,
    // brand: pmc. One `brand_pmc::NAME,` line a page.
    brand_pmc::HOME,
    brand_pmc::CAPABILITIES,
    brand_pmc::UMBRELLA,
    brand_pmc::CAREERS,
    brand_pmc::COMMAND,
    brand_pmc::CONTACT,
    brand_pmc::OPERATIONS,
    brand_pmc::ARTICLE,
    // brand: deeplink. One `brand_deeplink::NAME,` line a page.
    brand_deeplink::HOME,
    brand_deeplink::OVERVIEW,
    brand_deeplink::CO_SCIENTIST,
    brand_deeplink::INSTRUMENT,
    brand_deeplink::METHODS,
    brand_deeplink::GLOSSARY,
    brand_deeplink::BIBLIOGRAPHY,
    brand_deeplink::OPEN_PROBLEMS,
    brand_deeplink::ETHICS,
    brand_deeplink::CHARTER,
    brand_deeplink::DECODER_DESIGN,
    brand_deeplink::CALIBRATION_DRIFT,
    brand_deeplink::CLOSED_LOOP_SIMULATION,
    brand_deeplink::SIGNAL_QUALITY,
    brand_deeplink::DATASET_AUDIT,
    brand_deeplink::WRITE_UP,
    brand_deeplink::PREFRONTAL,
    brand_deeplink::MOTOR,
    brand_deeplink::SOMATOSENSORY,
    brand_deeplink::VISUAL,
    brand_deeplink::TEMPORAL,
    brand_deeplink::HIPPOCAMPUS,
    brand_deeplink::THALAMUS,
    brand_deeplink::CEREBELLUM,
    brand_deeplink::CAPABILITIES,
    brand_deeplink::ATLAS,
    // brand: rmhtech. One `brand_rmhtech::NAME,` line a page.
    brand_rmhtech::HOME,
    brand_rmhtech::MODELS,
    brand_rmhtech::MODEL,
    brand_rmhtech::SIMULATIONS,
    brand_rmhtech::SIMULATION,
    brand_rmhtech::LEDGER,
    brand_rmhtech::METHOD,
    brand_rmhtech::ETHICS,
    brand_rmhtech::CREDITS,
    brand_rmhtech::CAREERS,
    brand_rmhtech::OPEN_PROBLEMS,
    brand_rmhtech::CONTACT,
    brand_rmhtech::COMPUTE,
    brand_rmhtech::NEUROMORPHIC,
    brand_rmhtech::EMULATOR,
    Page {
        path: "/roadmap",
        route: "/_site/roadmap",
        title: "Roadmap & requests | RMH Studios",
        description: "What is coming, plus a public request board: vote on what is next and read the replies.",
        sheet: Some(include_str!("../../sheets/roadmap.css")),
        script: true,
        parts: &["roadmap"],
        asks: Some(roadmap::asks),
        data: Some("roadmap"),
        early: true,
        draw: roadmap::page,
        ..PAGE
    },
    Page {
        path: "/help",
        route: "/_site/help",
        title: "Help & Concierge | RMH Studios",
        description: "Ask the concierge about games, apps, coins, settings, and where things are.",
        sheet: Some(include_str!("../../sheets/help.css")),
        script: true,
        parts: &["help"],
        draw: help::page,
        ..PAGE
    },
    Page {
        path: "/safety/pile-on",
        route: "/_site/safety/pile-on",
        sheet: Some(include_str!("../../sheets/pile_on.css")),
        script: true,
        parts: &["pile_on"],
        member_asks: Some(pile_on::member_asks),
        draw: pile_on::page,
        ..PAGE
    },
    Page {
        path: "/translate",
        route: "/_site/translate",
        sheet: Some(include_str!("../../sheets/translate.css")),
        script: true,
        parts: &["translate"],
        member_asks: Some(translate::member_asks),
        draw: translate::page,
        early: true,
        ..PAGE
    },
    Page {
        path: "/site-history",
        route: "/_site/site-history",
        title: "Site history | RMH Studios",
        description: "The latest release notes, then every redesign of the RMH Studios homepage and feed and each game and app as it arrived, from the first commit to today.",
        kept: Kept::Shortly,
        script: true,
        parts: &["site_history"],
        asks: Some(site_history::asks),
        data: Some("history"),
        sheet: Some(include_str!("../../sheets/site-history.css")),
        draw: site_history::page,
        ..PAGE
    },
    Page {
        path: "/admin",
        route: "/_site/admin/",
        title: "Admin Dashboard | RMH Studios",
        member_asks: Some(admin::front::member_asks),
        draw: admin::front::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/analytics",
        route: "/_site/admin/analytics",
        title: "Analytics | RMH Studios",
        member_asks: Some(admin::numbers::analytics_asks),
        draw: admin::numbers::analytics,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/appeals",
        route: "/_site/admin/appeals",
        title: "Strike Appeals | RMH Studios",
        member_asks: Some(admin::appeals::member_asks),
        draw: admin::appeals::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/audit",
        route: "/_site/admin/audit",
        title: "Audit Log | RMH Studios",
        member_asks: Some(admin::records::member_asks),
        draw: admin::records::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/canvas",
        route: "/_site/admin/canvas",
        title: "Canvas and context notes | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::ops::canvas_asks),
        draw: admin::ops::canvas,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/deepseek",
        route: "/_site/admin/deepseek",
        title: "DeepSeek Balance | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::ops::deepseek_asks),
        draw: admin::ops::deepseek,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/emoji-packs",
        route: "/_site/admin/emoji-packs",
        title: "Emoji Pack Review | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::play::emoji_asks),
        draw: admin::play::emoji,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/industrial-messiah",
        route: "/_site/admin/industrial-messiah",
        title: "Industrial Messiah | Admin | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::game_reports::member_asks),
        draw: admin::game_reports::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/medschools",
        route: "/_site/admin/medschools",
        title: "Med Schools | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::medschools::member_asks),
        draw: admin::medschools::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/outbox",
        route: "/_site/admin/outbox",
        title: "Outbox | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::ops::outbox_asks),
        draw: admin::ops::outbox,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/predictions",
        route: "/_site/admin/predictions",
        title: "Prediction Markets | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::play::prediction_asks),
        draw: admin::play::predictions,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/slice-it",
        route: "/_site/admin/slice-it",
        title: "Slice It ranked pool | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::play::slice_asks),
        draw: admin::play::slice,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/slice-it-content",
        route: "/_site/admin/slice-it-content",
        title: "Slice It content & storage | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::play::content_asks),
        draw: admin::play::content,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/studio-challenges",
        route: "/_site/admin/studio-challenges",
        title: "Studio sample flip | RMH Studios",
        sheet: Some(admin::ops::SHEET),
        member_asks: Some(admin::ops::studio_asks),
        draw: admin::ops::studio,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/user-builds",
        route: "/_site/admin/user-builds",
        title: "All User Builds | RMH Studios",
        member_asks: Some(admin::builds::asks),
        draw: admin::builds::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/redemptions",
        route: "/_site/admin/redemptions",
        title: "Redemption Queue | RMH Studios",
        member_asks: Some(admin::queues::redemptions_asks),
        draw: admin::queues::redemptions,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/speedruns",
        route: "/_site/admin/speedruns",
        title: "Speedrun review | RMH Studios",
        member_asks: Some(admin::queues::speedruns_asks),
        draw: admin::queues::speedruns,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/rideshare",
        route: "/_site/admin/rideshare",
        title: "Rideshare Applications | RMH Studios",
        member_asks: Some(admin::queues::rideshare_asks),
        draw: admin::queues::rideshare,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/daily-puzzles",
        route: "/_site/admin/daily-puzzles",
        title: "Daily puzzles | RMH Studios",
        member_asks: Some(admin::puzzles::member_asks),
        draw: admin::puzzles::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/sweeps",
        route: "/_site/admin/sweeps",
        title: "Spam sweeps | RMH Studios",
        member_asks: Some(admin::guard::sweeps_asks),
        draw: admin::guard::sweeps,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/webhooks",
        route: "/_site/admin/webhooks",
        title: "Webhooks | RMH Studios",
        member_asks: Some(admin::guard::webhooks_asks),
        draw: admin::guard::webhooks,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/albums",
        route: "/_site/admin/albums/",
        title: "Library Albums | Admin",
        member_asks: Some(admin::pub_albums::member_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_albums::list,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/albums/:id",
        route: "/_site/admin/albums/$id",
        title: "Manage Album | Admin",
        member_asks: Some(admin::pub_albums::member_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_albums::one,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/library",
        route: "/_site/admin/library",
        title: "Library | Admin | RMH Studios",
        member_asks: Some(admin::pub_library::member_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_library::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/blog",
        route: "/_site/admin/blog/",
        title: "Manage Blog Posts | Admin | RMH Studios",
        member_asks: Some(admin::pub_blog::list_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_blog::list,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/blog/new",
        route: "/_site/admin/blog/new",
        title: "Create Blog Post | Admin | RMH Studios",
        member_asks: Some(admin::pub_blog::new_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_blog::new,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/blog/:slug/edit",
        route: "/_site/admin/blog/$slug/edit",
        title: "Edit Blog Post | Admin | RMH Studios",
        member_asks: Some(admin::pub_blog::edit_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_blog::edit,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/email",
        route: "/_site/admin/email",
        title: "Email | RMH Studios",
        member_asks: Some(admin::pub_email::member_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_email::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/patch-notes",
        route: "/_site/admin/patch-notes",
        title: "Patch Notes | Admin | RMH Studios",
        member_asks: Some(admin::pub_notes::patch_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_notes::patch,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/release-notes",
        route: "/_site/admin/release-notes",
        title: "Release notes | Admin | RMH Studios",
        member_asks: Some(admin::pub_notes::release_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_notes::release,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/reading",
        route: "/_site/admin/reading",
        title: "Reading tools | Admin | RMH Studios",
        member_asks: Some(admin::pub_reading::member_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_reading::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/qotd",
        route: "/_site/admin/qotd",
        title: "Question of the Day | Admin | RMH Studios",
        member_asks: Some(admin::pub_notes::qotd_asks),
        sheet: Some(concat!(include_str!("../../sheets/admin.css"), include_str!("../../sheets/admin_publish.css"))),
        draw: admin::pub_notes::qotd,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/api-keys",
        route: "/_site/admin/api-keys",
        title: "API keys | Admin | RMH Studios",
        member_asks: Some(admin::keys::member_asks),
        draw: admin::keys::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/economy",
        route: "/_site/admin/economy",
        title: "Coin Economy | RMH Studios",
        member_asks: Some(admin::money::member_asks),
        draw: admin::money::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/media-sweep",
        route: "/_site/admin/media-sweep",
        title: "Media sweep | Admin | RMH Studios",
        member_asks: Some(admin::media::member_asks),
        draw: admin::media::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/bots",
        route: "/_site/admin/bots",
        title: "AI Bots | Admin | RMH Studios",
        member_asks: Some(admin::bots::member_asks),
        draw: admin::bots::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/delight",
        route: "/_site/admin/delight",
        title: "Delight tools | Admin | RMH Studios",
        member_asks: Some(admin::delight::member_asks),
        draw: admin::delight::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/reports",
        route: "/_site/admin/reports",
        title: "Moderation Queue | RMH Studios",
        member_asks: Some(admin::reports::member_asks),
        draw: admin::reports::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/security-reports",
        route: "/_site/admin/security-reports",
        title: "Security Reports | RMH Studios",
        member_asks: Some(admin::security_reports::member_asks),
        draw: admin::security_reports::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/feedback",
        route: "/_site/admin/feedback",
        title: "Feedback | RMH Studios",
        member_asks: Some(admin::feedback::member_asks),
        draw: admin::feedback::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/market",
        route: "/_site/admin/market",
        title: "Marketplace Review | RMH Studios",
        member_asks: Some(admin::market::member_asks),
        draw: admin::market::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/flags",
        route: "/_site/admin/flags",
        title: "Feature Flags | RMH Studios",
        member_asks: Some(admin::flags::member_asks),
        draw: admin::flags::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/users",
        route: "/_site/admin/users",
        title: "Users | Admin | RMH Studios",
        member_asks: Some(admin::people::member_asks),
        draw: admin::people::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/lookup",
        route: "/_site/admin/lookup",
        title: "Lookup | Admin | RMH Studios",
        member_asks: Some(admin::lookup::member_asks),
        draw: admin::lookup::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/communities",
        route: "/_site/admin/communities",
        title: "Communities | Admin | RMH Studios",
        member_asks: Some(admin::communities::member_asks),
        draw: admin::communities::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/deletions",
        route: "/_site/admin/deletions",
        title: "Account deletions | Admin | RMH Studios",
        member_asks: Some(admin::deletions::member_asks),
        draw: admin::deletions::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/safety",
        route: "/_site/admin/safety",
        title: "Safety Tools | RMH Studios",
        member_asks: Some(admin::safety::member_asks),
        draw: admin::safety::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/alarms",
        route: "/_site/admin/alarms",
        title: "Alarms | RMH Studios",
        member_asks: Some(admin::alarms::member_asks),
        draw: admin::alarms::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/census",
        route: "/_site/admin/census",
        title: "Census | RMH Studios",
        member_asks: Some(admin::census::member_asks),
        draw: admin::census::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/insights",
        route: "/_site/admin/insights",
        title: "Insights | RMH Studios",
        member_asks: Some(admin::insights::member_asks),
        draw: admin::insights::draw,
        data: Some("shell"),
        ..admin::ADMIN
    },
    Page {
        path: "/admin/jobs",
        route: "/_site/admin/jobs",
        title: "Background Jobs | Admin | RMH Studios",
        member_asks: Some(admin::jobs::member_asks),
        draw: admin::jobs::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/admin/performance",
        route: "/_site/admin/performance",
        title: "Performance | RMH Studios",
        member_asks: Some(admin::performance::member_asks),
        draw: admin::performance::draw,
        ..admin::ADMIN
    },
    Page {
        path: "/thread/:rootId",
        route: "/_site/thread/$rootId",
        title: "Thread | RMH Studios",
        description: "A thread on RMH Studios.",
        script: true,
        parts: &["posts"],
        sheet: Some(include_str!("../../sheets/thread.css")),
        asks: Some(thread::asks),
        data: Some("post-badges"),
        draw: thread::page,
        ..PAGE
    },
    Page {
        path: "/moments/:id",
        route: "/_site/moments/$id",
        title: "Moment | RMH Studios",
        description: "A shared moment on RMH Studios.",
        sheet: Some(include_str!("../../sheets/thread.css")),
        asks: Some(moment::asks),
        draw: moment::page,
        ..PAGE
    },
    Page {
        path: "/settings/device",
        route: "/_site/settings/device",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "This device | RMH Studios",
        description: "What RMH Studios keeps on this device, from cached files to Studio projects and samples.",
        script: true,
        parts: &["settings", "device"],
        data: Some("device-data"),
        draw: settings_device::draw,
        ..PAGE
    },
    Page {
        path: "/settings/lists",
        route: "/_site/settings/lists",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Lists you are on | RMH Studios",
        description: "Public and unlisted lists that include you, and how to leave one for good.",
        script: true,
        parts: &["settings", "desk"],
        member_asks: Some(settings_lists::lists_asks),
        draw: settings_lists::lists,
        early: true,
        ..PAGE
    },
    Page {
        path: "/settings/preview",
        route: "/_site/settings/preview",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Profile preview | RMH Studios",
        description: "See your profile as a stranger, a follower or someone signed out sees it.",
        script: true,
        parts: &["settings"],
        member_asks: Some(settings_lists::preview_asks),
        draw: settings_lists::preview,
        early: true,
        ..PAGE
    },
    Page {
        path: "/share",
        route: "/_site/share",
        title: "Share to RMH Studios",
        description: "Post what another app shared with you to RMH Studios.",
        script: true,
        parts: &["share"],
        draw: share::draw,
        ..PAGE
    },
    Page {
        path: "/personas/:id",
        route: "/_site/personas/$id",
        title: "Persona | RMH Studios",
        description: "Chat with an AI persona on RMH Studios.",
        script: true,
        parts: &["persona"],
        sheet: Some(include_str!("../../sheets/persona.css")),
        asks: Some(persona::asks),
        draw: persona::page,
        ..PAGE
    },
    Page {
        path: "/settings/profile",
        route: "/_site/settings/profile",
        sheet: Some(include_str!("../../sheets/settings.css")),
        title: "Profile customization | RMH Studios",
        description: "Customize your RMH Studios profile, from your name, bio and avatar to how the page looks.",
        script: true,
        parts: &["settings", "profile_settings"],
        member_asks: Some(settings_profile::asks),
        data: Some("profile-settings"),
        draw: settings_profile::draw,
        early: true,
        ..PAGE
    },
    Page {
        path: "/advent",
        route: "/_site/advent",
        script: true,
        parts: &["gifting"],
        member_asks: Some(gifting::advent_asks),
        sheet: Some(include_str!("../../sheets/gift.css")),
        draw: gifting::advent,
        ..PAGE
    },
    Page {
        path: "/exchange",
        route: "/_site/exchange/",
        script: true,
        parts: &["gifting"],
        member_asks: Some(gifting::list_asks),
        sheet: Some(include_str!("../../sheets/gift.css")),
        draw: gifting::list,
        ..PAGE
    },
    Page {
        path: "/exchange/:id",
        route: "/_site/exchange/$id",
        script: true,
        parts: &["gifting"],
        member_asks: Some(gifting::one_asks),
        sheet: Some(include_str!("../../sheets/gift.css")),
        draw: gifting::one,
        ..PAGE
    },
    Page {
        path: "/rmexchange/trade/:id",
        route: "/_site/rmexchange/trade/$id",
        script: true,
        parts: &["gifting"],
        asks: Some(trade::asks),
        sheet: Some(include_str!("../../sheets/trade.css")),
        draw: trade::page,
        ..PAGE
    },
    Page {
        path: "/emoji-packs",
        route: "/_site/emoji-packs",
        script: true,
        parts: &["packs"],
        asks: Some(packs::emoji_asks),
        member_asks: Some(packs::emoji_member_asks),
        sheet: Some(include_str!("../../sheets/packs.css")),
        draw: packs::emoji,
        ..PAGE
    },
    Page {
        path: "/rmhbox-packs",
        route: "/_site/rmhbox-packs",
        script: true,
        parts: &["packs"],
        asks: Some(packs::box_asks),
        sheet: Some(include_str!("../../sheets/packs.css")),
        draw: packs::boxes,
        ..PAGE
    },
    // RMH Research (`pages/research/`): sheets of paper in a room of their own, outside the site's frame.
    Page {
        path: "/rmh-research",
        title: "RMH Research | A co-scientist for any field",
        description: "Papers and researchers in every field, free to read and cite, with the r-index to measure how far a result travelled.",
        sheet: Some(research::SHEET_HOME),
        asks: Some(research::home::asks),
        draw: research::home::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/search",
        title: "Search | RMH Research",
        description: "Search papers and the researchers who wrote them, in any field, across OpenAlex, Crossref, PubMed, arXiv and DataCite. Paste a DOI, PMID, arXiv id or ORCID to go straight to it.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/search.css")
        )),
        asks: Some(research::search::asks),
        data: Some("rr-cite"),
        draw: research::search::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/sources",
        title: "Sources and credits | RMH Research",
        description: "The open indexes behind RMH Research, what each one gives, its licence and its state today, and the faces, code and pictures credited on the site.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/sources.css")
        )),
        asks: Some(research::sources::asks),
        draw: research::sources::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/psychology",
        title: "The psychology behind RMH | RMH Research",
        description: "The psychology research behind how RMH Studios works, the people who did it, and the things we choose not to do.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/psychology.css")
        )),
        draw: research::psychology::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/read",
        title: "Read a PDF | RMH Research",
        description: "Open a PDF from your device in the RMH Research reader. The file stays in your browser and is never uploaded.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/reader.css")
        )),
        asks: Some(research::read::asks),
        draw: research::read::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/library",
        title: research::library::TITLE,
        description: research::library::DESCRIPTION,
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/library.css")
        )),
        asks: Some(research::library::asks),
        draw: research::library::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/authors",
        title: "Researchers | RMH Research",
        description: "Find any researcher in any field, and see every researcher whose r-index has been measured here, highest first.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/register.css")
        )),
        asks: Some(research::register::asks),
        draw: research::register::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/authors/:authorId",
        title: "Researcher | RMH Research",
        description: "A researcher on RMH Research: their papers, citations and r-index.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/researcher.css")
        )),
        asks: Some(research::researcher::asks),
        draw: research::researcher::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/authors/:authorId/works",
        title: "A researcher's papers | RMH Research",
        description: "The papers of one researcher, most cited first.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/register.css")
        )),
        asks: Some(research::works::asks),
        draw: research::works::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/fields",
        title: "Fields | RMH Research",
        description: "All 26 fields of science, filed in four domains: physical sciences, life sciences, health sciences and social sciences. Open one to see what it is citing now.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/fields.css")
        )),
        asks: Some(research::fields::index_asks),
        draw: research::fields::index,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/fields/:fieldId",
        title: "Field | RMH Research",
        description: "A field of science on RMH Research.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/fields.css")
        )),
        asks: Some(research::fields::asks),
        draw: research::fields::field,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/topics",
        title: "Papers on a topic | RMH Research",
        description: "Find the papers OpenAlex files under a keyword or topic, in any field.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/topics.css")
        )),
        asks: Some(research::topics::asks),
        member_asks: Some(research::topics::member_asks),
        draw: research::topics::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/r-index",
        title: "The r-index | RMH Research",
        description: "The r-index measures a body of work by resonance: citations that are independent, that were themselves built on, and that crossed into another field. Measure any researcher from live OpenAlex data.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/r-index.css")
        )),
        draw: research::method::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/reports",
        title: "Reports | RMH Research",
        description: "The reports written at RMH Research, with the sources and credits they stand on.",
        sheet: Some(research::SHEET_HOME),
        draw: research::reports::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/reports/feature-leak",
        title: "Feature Leak: The True Origins of X | RMH Research",
        description: "A finding from the RMH Studios Office of Platform Integrity: five facts, a ship-date ledger, and nine departing engineers.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/leak.css")
        )),
        draw: research::leak::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/reports/optimization",
        title: "Speed & Optimization | RMH Research",
        description: "How RMH Studios stays fast, from a server-seeded first paint, intent prefetching, and optimistic writes to a parallel build and deploy, with the numbers before and after.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/optimization.css")
        )),
        draw: research::optimization::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/paper/:paperId",
        title: "Paper | RMH Research",
        description: "A paper on RMH Research: its abstract, citations, references and PDF.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/work.css")
        )),
        asks: Some(research::paper::asks),
        member_asks: Some(research::paper::member_asks),
        then: Some(research::paper::then),
        data: Some("rr-cite"),
        draw: research::paper::draw,
        ..research::BASE
    },
    Page {
        path: "/rmh-research/paper/doi/*doi",
        title: "Paper | RMH Research",
        description: "A paper on RMH Research: its abstract, citations, references and PDF.",
        sheet: Some(concat!(
            include_str!("../../sheets/research.css"),
            include_str!("../../../../../components/rmh-research/pages/work.css")
        )),
        asks: Some(research::paper::asks),
        member_asks: Some(research::paper::member_asks),
        then: Some(research::paper::then),
        data: Some("rr-cite"),
        draw: research::paper::draw,
        ..research::BASE
    },
    // The library's title pages. They come last: `:gameId` would take the other rooms' addresses.
    Page {
        path: "/games/:gameId",
        route: "/_site/tools/",
        sheet: Some(concat!(
            include_str!("../../sheets/steam.css"),
            include_str!("../../sheets/games.css"),
            include_str!("../../sheets/titles.css"),
        )),
        script: true,
        parts: &["games", "titles"],
        title: "Game hub | RMH Studios",
        description: "Player reviews, guides and records for a game on RMH Studios.",
        seo: Some("game-hub"),
        asks: Some(steam::title::asks),
        member_asks: Some(steam::title::member_asks),
        draw: steam::title::page,
        ..PAGE
    },
    Page {
        path: "/games/:gameId/updates",
        route: "/_site/tools/",
        sheet: Some(concat!(
            include_str!("../../sheets/steam.css"),
            include_str!("../../sheets/games.css"),
            include_str!("../../sheets/titles.css"),
        )),
        script: true,
        parts: &["games", "titles"],
        title: "Updates and patch notes | RMH Studios",
        description: "Every update to a game, newest first, with what changed in each version.",
        asks: Some(steam::updates::asks),
        member_asks: Some(steam::title::member_asks),
        draw: steam::updates::page,
        ..PAGE
    },
    Page {
        path: "/games/:gameId/guides/:guideId",
        route: "/_site/tools/",
        sheet: Some(concat!(
            include_str!("../../sheets/steam.css"),
            include_str!("../../sheets/games.css"),
            include_str!("../../sheets/titles.css"),
        )),
        script: true,
        parts: &["games", "titles"],
        title: "Player guide | RMH Studios",
        description: "A player guide on RMH Studios.",
        asks: Some(steam::guide::asks),
        member_asks: Some(steam::title::member_asks),
        draw: steam::guide::page,
        ..PAGE
    },
    Page {
        path: "/games/:gameId/guides/:guideId/history",
        route: "/_site/tools/",
        sheet: Some(concat!(
            include_str!("../../sheets/steam.css"),
            include_str!("../../sheets/games.css"),
            include_str!("../../sheets/titles.css"),
        )),
        script: true,
        parts: &["games", "titles"],
        title: "Guide history | RMH Studios",
        description: "The earlier versions of a player guide.",
        asks: Some(|_| Vec::new()),
        member_asks: Some(steam::history::member_asks),
        then: Some(steam::history::then),
        draw: steam::history::page,
        ..PAGE
    },
];

/// What a page fetches of itself later, drawn here too: the next rows of a feed, another tab. The browser asks for it at
/// its path with the page's language (`browser::part`). It has no head and no frame, and only one reader ever gets it.
pub static PARTS: &[Page] = &[
    Page {
        path: "/api/rs/store-reviews",
        asks: Some(games_store_title::part_asks),
        draw: games_store_title::part,
        ..PAGE
    },
    Page { path: "/api/rs/developer-keys", asks: Some(developer::keys_asks), draw: developer::keys_part, ..PAGE },
    Page {
        path: "/api/rs/developer-recipes",
        asks: Some(developer::recipes_asks),
        draw: developer::recipes_part,
        ..PAGE
    },
    Page { path: "/api/rs/explorer", data: Some("explorer"), draw: developer_explorer::part, ..PAGE },
    Page {
        path: "/api/rs/webhooks",
        asks: Some(developer_webhooks::member_asks),
        draw: developer_webhooks::list_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/webhook",
        asks: Some(developer_webhooks::detail_asks),
        data: Some("developer"),
        draw: developer_webhooks::detail_part,
        ..PAGE
    },
    Page { path: "/api/rs/roadmap-board", asks: Some(roadmap::part_asks), draw: roadmap::part, ..PAGE },
    Page { path: "/api/rs/pile-on", member_asks: Some(pile_on::member_asks), draw: pile_on::part, ..PAGE },
    Page { path: "/api/rs/translate", member_asks: Some(translate::member_asks), draw: translate::part, ..PAGE },
    Page { path: "/api/rs/build-comments", asks: Some(builds::comments_asks), draw: builds::comments_part, ..PAGE },
    Page { path: "/api/rs/build-releases", asks: Some(builds::releases_asks), draw: builds::releases_part, ..PAGE },
    Page { path: "/api/rs/build-issues", asks: Some(build_issues::part_asks), draw: build_issues::part, ..PAGE },
    Page { path: "/api/rs/wiki-history", asks: Some(handbook::history_asks), draw: handbook::history, ..PAGE },
    Page { path: "/api/rs/gift-advent", asks: Some(gifting::advent_asks), draw: gifting::advent_part, ..PAGE },
    Page { path: "/api/rs/gift-exchange", asks: Some(gifting::one_asks), draw: gifting::one_part, ..PAGE },
    Page { path: "/api/rs/packs-emoji", asks: Some(packs::emoji_part_asks), draw: packs::emoji_part, ..PAGE },
    Page { path: "/api/rs/packs-box", asks: Some(packs::box_asks), draw: packs::box_part, ..PAGE },
    Page { path: "/api/rs/card-market", asks: Some(card_market::market_asks), draw: card_market::market_part, ..PAGE },
    Page { path: "/api/rs/card-one", asks: Some(card_market::card_part_asks), draw: card_market::card_part, ..PAGE },
    Page {
        path: "/api/rs/card-inventory",
        member_asks: Some(card_inventory::inventory_asks),
        draw: card_inventory::inventory_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/card-trades",
        member_asks: Some(card_trades::trades_asks),
        draw: card_trades::trades_part,
        ..PAGE
    },
    Page { path: "/api/rs/wallet", member_asks: Some(wallet::member_asks), draw: wallet::part, ..PAGE },
    Page {
        path: "/api/rs/progress",
        asks: Some(progress::asks),
        member_asks: Some(progress::member_asks),
        draw: progress::part,
        ..PAGE
    },
    Page {
        path: "/api/rs/progress-compare",
        member_asks: Some(progress::compare_asks),
        draw: progress::compare_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/desk-blocked",
        asks: Some(settings_people::blocked_asks),
        draw: settings_people::blocked_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/desk-replays",
        asks: Some(settings_people::replays_asks),
        draw: settings_people::replays_part,
        ..PAGE
    },
    Page { path: "/api/rs/desk-privacy", asks: Some(settings_privacy::asks), draw: settings_privacy::part, ..PAGE },
    Page { path: "/api/rs/desk-security", asks: Some(settings_security::asks), draw: settings_security::part, ..PAGE },
    Page {
        path: "/api/rs/desk-lists",
        asks: Some(settings_lists::lists_asks),
        draw: settings_lists::lists_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/profile-owned",
        asks: Some(settings_profile::owned_asks),
        data: Some("profile-settings"),
        draw: settings_profile::owned_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/profile-links",
        asks: Some(settings_profile::links_asks),
        draw: settings_profile::links_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/profile-top-four",
        asks: Some(settings_profile::top_asks),
        data: Some("profile-settings"),
        draw: settings_profile::top_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/profile-stamps",
        asks: Some(settings_profile::stamps_asks),
        draw: settings_profile::stamps,
        ..PAGE
    },
    Page {
        path: "/api/rs/profile-stamps-more",
        asks: Some(settings_profile::gallery_asks),
        draw: settings_profile::stamps_more,
        ..PAGE
    },
    Page { path: "/api/rs/desk-saves", asks: Some(settings_saves::asks), draw: settings_saves::part, ..PAGE },
    Page { path: "/api/rs/desk-trash", asks: Some(settings_trash::asks), draw: settings_trash::part, ..PAGE },
    Page { path: "/api/rs/desk-notifications", asks: Some(settings_tell::asks), draw: settings_tell::part, ..PAGE },
    Page { path: "/api/rs/desk-content", asks: Some(settings_content::asks), draw: settings_content::part, ..PAGE },
    Page { path: "/api/rs/theme-studio", asks: Some(settings_themes::asks), draw: settings_themes::part, ..PAGE },
    Page { path: "/api/rs/vibe-gallery", asks: Some(create::asks), draw: create::part, ..PAGE },
    Page { path: "/api/rs/builds", asks: Some(create_builds::asks), draw: create_builds::part, ..PAGE },
    Page { path: "/api/rs/personas", asks: Some(create_personas::asks), draw: create_personas::part, ..PAGE },
    Page {
        path: "/api/rs/earnings",
        member_asks: Some(create_earnings::member_asks),
        draw: create_earnings::part,
        ..PAGE
    },
    Page { path: "/api/rs/drafts", member_asks: Some(drafts::member_asks), draw: drafts::part, ..PAGE },
    Page { path: "/api/rs/audience", asks: Some(analytics::audience_asks), draw: analytics::audience, ..PAGE },
    Page { path: "/api/rs/tournament/:id", asks: Some(tournament::asks), draw: tournament::part, ..PAGE },
    Page { path: "/api/rs/prediction-talk/:id", asks: Some(predictions::talk_asks), draw: predictions::talk, ..PAGE },
    Page { path: "/api/rs/lights-out-boards", asks: Some(lights_out::list_asks), draw: lights_out::list_part, ..PAGE },
    Page {
        path: "/api/rs/lights-out-fewest/:id",
        asks: Some(lights_out::play_asks),
        draw: lights_out::fewest_part,
        ..PAGE
    },
    Page { path: "/api/rs/predictions", asks: Some(predictions::asks), draw: predictions::part, ..PAGE },
    Page { path: "/api/rs/explore-map", asks: Some(explore_map::modal::asks), draw: explore_map::modal::part, ..PAGE },
    Page { path: "/api/rs/explore-why/:tag", asks: Some(explore_map::why::asks), draw: explore_map::why::part, ..PAGE },
    Page { path: "/api/rs/explore-results", asks: Some(explore::asks), draw: explore::part, ..PAGE },
    Page { path: "/api/rs/tag-more/:tag", asks: Some(tag::asks), data: Some("post-badges"), draw: tag::more, ..PAGE },
    Page { path: "/api/rs/inbox", asks: Some(inbox::part_asks), data: Some("inbox"), draw: inbox::part, ..PAGE },
    Page { path: "/api/rs/talk", asks: Some(talk::asks), draw: talk::part, ..PAGE },
    Page { path: "/api/rs/messages", asks: Some(messages::asks), draw: messages::part, ..PAGE },
    Page { path: "/api/rs/library-collections", asks: Some(library::asks), draw: library::collections_part, ..PAGE },
    Page { path: "/api/rs/photo", asks: Some(photo::asks), draw: photo::redraw, ..PAGE },
    Page { path: "/api/rs/calendar-nights", asks: Some(calendar::nights_asks), draw: calendar::nights_part, ..PAGE },
    Page { path: "/api/rs/study-decks", asks: Some(study::asks), draw: study::part, ..PAGE },
    Page { path: "/api/rs/study-market", asks: Some(study::market_asks), draw: study::market, ..PAGE },
    Page { path: "/api/rs/study-stats", member_asks: Some(study::stats_asks), draw: study::stats_part, ..PAGE },
    Page {
        path: "/api/rs/library-reading",
        asks: Some(library_reading::part_asks),
        draw: library_reading::part,
        ..PAGE
    },
    Page { path: "/api/rs/library-time", asks: Some(library_time::asks), draw: library_time::part, ..PAGE },
    Page { path: "/api/rs/library-books", asks: Some(library::asks), draw: library::books_part, ..PAGE },
    Page {
        path: "/api/rs/library-playlist/:id",
        asks: Some(library_playlist::asks),
        draw: library_playlist::part,
        ..PAGE
    },
    Page { path: "/api/rs/study-deck", asks: Some(deck::asks), then: Some(deck::then), draw: deck::again, ..PAGE },
    Page { path: "/api/rs/qotd", asks: Some(home_mine::question_asks), draw: home_mine::question, ..PAGE },
    Page { path: "/api/rs/news-stories", asks: Some(news_stories::more_asks), draw: news_stories::more, ..PAGE },
    Page {
        path: "/api/rs/feed",
        asks: Some(home::part_asks),
        member_asks: Some(home::member_asks),
        data: Some("feed"),
        draw: home::part,
        ..PAGE
    },
    Page {
        path: "/api/rs/announcement-related/:slug",
        asks: Some(announcement_related::asks),
        draw: announcement_related::draw,
        ..PAGE
    },
    Page { path: "/api/rs/post-history", asks: Some(post_history::asks), draw: post_history::draw, ..PAGE },
    Page { path: "/api/rs/post-poll", asks: Some(post_widgets::poll_asks), draw: post_widgets::poll, ..PAGE },
    Page {
        path: "/api/rs/post-vibe",
        asks: Some(post_widgets::vibe_asks),
        data: Some("vibe-feed"),
        draw: post_widgets::vibe,
        ..PAGE
    },
    Page { path: "/api/rs/post-trade", asks: Some(post_widgets::trade_asks), draw: post_widgets::trade, ..PAGE },
    Page { path: "/api/rs/post-unlocked", asks: Some(post::unlocked_asks), draw: post::unlocked, ..PAGE },
    Page { path: "/api/rs/post-replies", asks: Some(post::replies_asks), draw: post::replies, ..PAGE },
    Page {
        path: "/api/rs/post-related",
        asks: Some(post::related_asks),
        data: Some("post-badges"),
        draw: post::related,
        ..PAGE
    },
    Page {
        path: "/api/rs/profile-rows",
        asks: Some(profile::rows_asks),
        data: Some("post-badges"),
        draw: profile::more,
        ..PAGE
    },
    Page { path: "/api/rs/saves-rows", asks: Some(saves::part_asks), draw: saves::part, ..PAGE },
    Page {
        path: "/api/rs/feed-more",
        asks: Some(feeds::more_asks),
        data: Some("post-badges"),
        draw: feeds::more,
        ..PAGE
    },
    Page { path: "/api/rs/list-more", asks: Some(feeds::list_more_asks), draw: feeds::list_more, ..PAGE },
    Page { path: "/api/rs/connections-board", asks: Some(connections::part_asks), draw: connections::part, ..PAGE },
    Page { path: "/api/rs/follows-rows", asks: Some(follows::part_asks), draw: follows::part, ..PAGE },
    Page { path: "/api/rs/profile-back", asks: Some(profile::back_asks), draw: profile::back_part, ..PAGE },
    Page { path: "/api/rs/profile-kudos", asks: Some(profile::kudos_asks), draw: profile::kudos, ..PAGE },
    Page {
        path: "/api/rs/profile-guestbook",
        asks: Some(profile_guestbook::asks),
        draw: profile_guestbook::part,
        ..PAGE
    },
    Page {
        path: "/api/rs/profile-showcase",
        asks: Some(profile_show::asks),
        data: Some("profile"),
        draw: profile_show::part,
        ..PAGE
    },
    Page { path: "/api/rs/post-author", asks: Some(post::author_asks), draw: post::author, ..PAGE },
    Page {
        path: "/api/rs/store",
        asks: Some(store::asks),
        member_asks: Some(store::member_asks),
        data: Some("store"),
        draw: store::part,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-results",
        asks: Some(research::search::part_asks),
        data: Some("rr-cite"),
        draw: research::search::part,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-library-notices",
        member_asks: Some(research::library_notices::asks),
        draw: research::library_notices::draw,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-rindex",
        asks: Some(research::rindex_panel::part_asks),
        draw: research::rindex_panel::part,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-facts",
        asks: Some(research::researcher::facts_asks),
        draw: research::researcher::facts_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-watches",
        asks: Some(research::topics::member_asks),
        draw: research::topics::watches_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-watch",
        asks: Some(research::topics::member_asks),
        draw: research::topics::watch_part,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-cites",
        asks: Some(research::paper_parts::cites_asks),
        draw: research::paper_parts::cites,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-years",
        asks: Some(research::paper_parts::years_asks),
        draw: research::paper_parts::years,
        ..PAGE
    },
    Page {
        path: "/api/rs/research-neighbours",
        member_asks: Some(research::paper_parts::neighbours_asks),
        draw: research::paper_parts::neighbours,
        ..PAGE
    },
];

pub fn find_part(path: &str, query: Option<&str>) -> Option<(&'static Page, Address)> {
    PARTS.iter().find_map(|part| Address::matched(part.path, path, query).map(|address| (part, address)))
}

/// The /services tabs that once were and the /ventures ones: each now is a place on its page.
const SERVICE_TABS: [&str; 6] = ["homes", "rmhladder", "rideshare", "restaurant", "cars", "fashion"];
const VENTURE_TABS: [&str; 7] =
    ["rmh-capital", "rmh-datacenter", "rmh-pmc", "rmh-research", "adaptive-intelligence", "deeplink", "elections"];

/// A language in the address of a page with one address only: where the page is (the root route's `beforeLoad`, and
/// `stripUrlLocale`, which leaves exactly one slash at the start). A title's own page is React's to judge.
fn without_language(path: &str) -> Option<String> {
    let after = URL_LOCALES.into_iter().find_map(|code| {
        let after = path.strip_prefix('/')?.strip_prefix(code)?;
        (after.is_empty() || after.starts_with('/')).then_some(after)
    })?;
    let page = ["/", after.trim_start_matches(['/', '\\'])].concat();
    let trimmed = match page.trim_end_matches('/') {
        "" => "/",
        trimmed => trimmed,
    };
    (!crate::i18n::is_localized(trimmed) && !trimmed.starts_with("/games/")).then_some(page)
}

/// Where an address that has moved leads, as React's routes redirect it.
pub fn redirect(path: &str, query: Option<&str>) -> Option<(u16, String)> {
    let tab = || {
        let address = Address::matched("/", "/", query)?;
        Some(address.query("tab")?.to_owned())
    };
    let to = |status, to: &str| Some((status, to.to_owned()));
    // Invites that Industrial Messiah 0.5.5 and 0.5.6 hand out (app/routes/im.join_.$code.tsx).
    if let Some(code) = path.strip_prefix("/im/join/").filter(|code| !code.is_empty() && !code.contains('/')) {
        return Some((301, ["/join/", code].concat()));
    }
    if let Some(page) = without_language(path) {
        let had = query.filter(|query| !query.is_empty()).map(|query| ["?", query].concat()).unwrap_or_default();
        return Some((307, [&page, had.as_str()].concat()));
    }
    match path {
        // The page is one of an address: React writes the empty `url` in (app/routes/_site/out.tsx).
        "/out" if !query.unwrap_or_default().split('&').any(|part| part == "url" || part.starts_with("url=")) => {
            let had = query.filter(|query| !query.is_empty()).map(|query| [query, "&"].concat()).unwrap_or_default();
            Some((307, ["/out?", &had, "url="].concat()))
        }
        // Lists moved to /feeds; an old `/saves?tab=lists` link lands there.
        "/saves" if tab().as_deref() == Some("lists") => to(307, "/feeds?tab=lists"),
        // The Arcade's sub-tab, from when it lived on the games page (app/routes/games/_library/index.tsx).
        path if path == "/games"
            || path
                .strip_suffix("/games")
                .is_some_and(|code| URL_LOCALES.iter().any(|known| code.strip_prefix('/') == Some(*known))) =>
        {
            let address = Address::matched("/", "/", query)?;
            match address.query("sub")? {
                "leaderboard" => to(307, "/compete?tab=leaderboard"),
                "challenges" => to(307, "/arcade"),
                _ => None,
            }
        }
        // A member build has one page (`app/routes/_site/user-builds/`); what a link carries goes with it.
        "/user-builds/submit" => {
            let had = query.filter(|query| !query.is_empty()).map(|query| ["?", query].concat()).unwrap_or_default();
            Some((307, ["/create/builds/submit", &had].concat()))
        }
        path if path.strip_prefix("/user-builds/").is_some_and(|slug| !slug.is_empty() && !slug.contains('/')) => {
            Some((307, ["/builds/", &path["/user-builds/".len()..]].concat()))
        }
        // Where typing a code was when only one game had worlds (app/routes/im.join.tsx).
        "/im/join" => to(301, "/join"),
        // A group is a community, and `/c/$slug` its one page (app/routes/games/groups.$slug.tsx).
        path if path.strip_prefix("/games/groups/").is_some_and(|slug| !slug.is_empty() && !slug.contains('/')) => {
            Some((301, ["/c/", &path["/games/groups/".len()..]].concat()))
        }
        "/psychology" => to(307, "/rmh-research/psychology"),
        "/services/fashion" => to(301, "/rmh-fashion"),
        "/services" => {
            let tab = tab().filter(|tab| SERVICE_TABS.contains(&tab.as_str()))?;
            match tab.as_str() {
                "cars" => to(307, "/rmh-cars/models"),
                "fashion" => to(307, "/rmh-fashion"),
                tab => Some((307, ["/services#", tab].concat())),
            }
        }
        "/ventures" => {
            let tab = tab().filter(|tab| VENTURE_TABS.contains(&tab.as_str()))?;
            Some((307, ["/ventures#", &tab].concat()))
        }
        "/create" => {
            let to_path = match tab()?.as_str() {
                "pages" => "/create".to_owned(),
                "user-builds" => "/create/builds".to_owned(),
                "personas" => "/create/personas".to_owned(),
                "earnings" => "/create/earnings".to_owned(),
                "apps" => "/apps".to_owned(),
                // Only the games keep `?sub=`.
                "games" => {
                    let address = Address::matched("/", "/", query)?;
                    crate::address::href("/games", &[("sub", address.query("sub"))])
                }
                _ => return None,
            };
            Some((307, to_path))
        }
        path => brand_deeplink::moved(path).map(|to| (301, to.to_owned())).or_else(|| moved::moved(path, query)),
    }
}

/// The page at a request's path, that address, and the language the path names.
pub fn find(path: &str, query: Option<&str>) -> Option<(&'static Page, Address, Option<&'static str>)> {
    let at = |path: &str, localized: bool| {
        PAGES
            .iter()
            .filter(|page| !localized || page.seo.is_some())
            .find_map(|page| Address::matched(page.path, path, query).map(|address| (page, address)))
    };
    if let Some((page, address)) = at(path, false) {
        return Some((page, address, None));
    }
    URL_LOCALES.into_iter().find_map(|code| {
        let rest = path.strip_prefix('/')?.strip_prefix(code)?;
        // `/es` is the home page.
        let rest = if rest.is_empty() { "/" } else { rest };
        at(rest, true).map(|(page, address)| (page, address, Some(code)))
    })
}

/// The pages the browser may put in place of one another (`crates/client/pages.js`), as `/assets/rs/pages.json` lists
/// them: those with the site's script for everyone, those that have it for members, and those members get from React.
pub fn moves() -> String {
    let (mut pages, mut members, mut visitors) = (Vec::new(), Vec::new(), Vec::new());
    for page in PAGES.iter().filter(|page| !page.bare) {
        // /login is loaded as a document for a visitor: `document.referrer` then names the page they came from, which
        // is where they go back to when the link named nowhere, and no page holds what was typed into it.
        if !page.script || page.path == "/login" {
            members.push(page.path);
        } else if page.visitors_only {
            visitors.push(page.path);
        } else {
            pages.push(page.path);
        }
    }
    let lists = serde_json::json!({
        "pages": pages, "members": members, "visitors": visitors, "languages": URL_LOCALES,
    });
    lists.to_string()
}

/// Who a page is drawn for, and in what language and year.
pub struct Reader {
    pub locale: Locale,
    /// The language the address names.
    pub address: Option<&'static str>,
    pub year: i32,
    pub viewer: Viewer,
}

/// A page's markup, in the site's frame.
pub struct Body {
    pub html: String,
    pub head: Option<Head>,
    pub status: u16,
}

impl Page {
    /// What its head says when it does not depend on what it is drawn from, in the address's language.
    pub fn head(&self, address: &Address, locale: Locale) -> Head {
        let t = locale.t("seo");
        let (title, description) = match self.seo {
            Some(name) => {
                (t.s(&format!("{name}-title"), self.title), t.s(&format!("{name}-description"), self.description))
            }
            None => (self.title, self.description),
        };
        Head {
            title: title.to_owned(),
            description: description.to_owned(),
            path: address.path.to_string(),
            image_alt: self.image_alt.map(str::to_owned),
            ..Head::default()
        }
    }

    /// The page for `reader`, drawn from `answers`. None hands it to React.
    pub fn body(&self, address: &Address, answers: &Answers, reader: Reader) -> Option<Body> {
        self.markup(address, answers, reader, !self.bare, false)
    }

    /// The page before its answers are in: its frame, its title and controls, and still blocks for the rest.
    pub fn early(&self, address: &Address, reader: Reader) -> Option<Body> {
        self.markup(address, &Answers::default(), reader, !self.bare, true)
    }

    /// In place of a page whose answers did not come after its frame had gone.
    pub fn failed(&self, address: &Address, reader: Reader) -> Option<Body> {
        let missing = Page { draw: failed, bare: true, ..PAGE };
        missing.markup(address, &Answers::default(), reader, false, false)
    }

    /// The whole page when it cannot be drawn: the site's frame, a word and "Try again". Its head says nothing of the
    /// page it stands for, so an admin address tells nobody anything.
    pub fn broken(&self, address: &Address, reader: Reader) -> Option<Body> {
        let missing = Page { draw: failed, bare: self.bare, ..PAGE };
        let head = Head {
            title: "Something went wrong | RMH Studios".to_owned(),
            description: "We could not load this page. Try again, or head back home.".to_owned(),
            path: address.path.to_string(),
            noindex: true,
            ..Head::default()
        };
        let body = missing.markup(address, &Answers::default(), reader, !self.bare, false)?;
        Some(Body { head: Some(head), status: 503, ..body })
    }

    /// One of [`PARTS`]: what is drawn and nothing around it.
    pub fn part(&self, address: &Address, answers: &Answers, reader: Reader) -> Option<Body> {
        self.markup(address, answers, reader, false, false)
    }

    /// A page of one thing that is not there (or that this reader may not know is there), where `draw` has no word of
    /// its own for it: the app answered 404 for what the address names, so the page says so, and is not React's. Not
    /// the blog's or studying's, whose own pages decide.
    fn gone(&self, address: &Address, answers: &Answers) -> Option<Drawn> {
        let of_one = self.path.contains("/:") && !self.path.starts_with("/blog/") && !self.path.starts_with("/study/");
        let missing = answers.0.first().is_some_and(|answer| matches!(answer.status, 404 | 410));
        (of_one && missing).then(|| not_there(address))?
    }

    fn markup(&self, address: &Address, answers: &Answers, reader: Reader, framed: bool, early: bool) -> Option<Body> {
        let Reader { locale, address: language, year, viewer } = reader;
        if self.admin && !viewer.user.as_ref().is_some_and(|user| user.is_admin) {
            return None;
        }
        let owner = Owner::new();
        let body = owner.with(|| {
            provide_context(locale);
            provide_context(StoredValue::new(address.clone()));
            provide_context(Year(year));
            provide_context(Scripted(self.script || viewer.user.is_some()));
            provide_context(StoredValue::new(viewer));
            if let Some(code) = language {
                provide_context(AddressLocale(code));
            }
            if early {
                provide_context(Early);
            }
            let drawn = (self.draw)(address, answers).or_else(|| framed.then(|| self.gone(address, answers))?);
            let Drawn { view, head, status } = drawn?;
            let view = if early {
                // Gone from sight as soon as the page is after it (`sheets/ground.css`), and then for good
                // (`browser::start`).
                let loading = use_t("common").s("loading", "Loading…");
                view! {
                    <div class="page-wait" aria-busy="true">
                        <p role="status" class="sr-only">{loading}</p>
                        {view}
                    </div>
                }
                .into_any()
            } else {
                view
            };
            let view = if framed { view! { <SiteShell>{view}</SiteShell> }.into_any() } else { view };
            let html = without_marks(&view.to_html());
            Some(Body { html, head, status })
        });
        owner.unset_with_forced_cleanup();
        body
    }
}

/// Nothing is at this address, or nothing this reader may be told of.
pub(super) fn not_there(address: &Address) -> Option<Drawn> {
    let t = use_t("c-ui");
    let title = t.s("astray-missing-title", "Nothing is at this address");
    let head = Head {
        title: format!("{title} | RMH Studios"),
        path: address.path.to_string(),
        noindex: true,
        ..Head::default()
    };
    let said = t.s("astray-missing-body", "It may have moved or been removed.");
    let view = drawn(crate::ui::astray::astray(crate::ui::astray::Kind::Missing, title, said, None))?;
    Some(view.with_head(head).with_status(404))
}

/// In place of the app's own "not found", for a browser that asked for a page (`Site::answer`). Not in [`PAGES`]: it
/// has no address of its own.
pub static NOWHERE: Page = Page {
    path: "/not-found",
    // Any page in the site's frame: its sheets are the frame's.
    route: "/_site/privacy",
    title: "Page not found | RMH Studios",
    description: "Nothing is at this address. It may have moved or been removed.",
    draw: nowhere,
    ..PAGE
};

fn nowhere(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-ui");
    let head = Head {
        title: NOWHERE.title.to_owned(),
        description: NOWHERE.description.to_owned(),
        path: address.path.to_string(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    Some(
        drawn(crate::ui::astray::astray(
            crate::ui::astray::Kind::Missing,
            t.s("astray-missing-title", "Nothing is at this address"),
            t.s("astray-missing-body", "It may have moved or been removed."),
            None,
        ))?
        .with_head(head)
        .with_status(404),
    )
}

fn failed(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-ui");
    let said = t.s("page-error-description", "We could not load this page. Try again, or head back home.");
    let again = (address.whole(), t.s("page-error-retry", "Try again").to_owned());
    drawn(crate::ui::astray::astray(
        crate::ui::astray::Kind::Broke,
        t.s("page-error-title", "Something went wrong"),
        said,
        Some(again),
    ))
}

/// `html` without the marks Leptos leaves for the script that takes a page over (`<!>`), which only islands need. In
/// text `<` is escaped, so nothing else looks like one.
fn without_marks(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut islands = 0_usize;
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("<leptos-island") {
            islands += 1;
        } else if rest.starts_with("</leptos-island") {
            islands = islands.saturating_sub(1);
        } else if islands == 0
            && let Some(after) = rest.strip_prefix("<!>")
        {
            rest = after;
            continue;
        }
        out.push('<');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_page_with_an_address_per_language_answers_at_one() {
        let at = |path| find(path, None).map(|(page, _, code)| (page.path, code));
        assert_eq!(at("/privacy"), Some(("/privacy", None)));
        assert_eq!(at("/es/privacy"), Some(("/privacy", Some("es"))));
        assert_eq!(at("/es/quotes"), None);
        assert_eq!(at("/privacy/"), None);
        assert_eq!(at("/esprivacy"), None);
        assert_eq!(at("/"), Some(("/", None)));
    }

    /// Nothing of the admin area is drawn for, or told to, somebody who is not an admin: every admin page and part is
    /// locked (`Page::admin`), asks only with the reader's own session, and is kept for nobody.
    #[test]
    fn the_admin_area_is_drawn_for_admins_alone() {
        let admin_address = |path: &str| path == "/admin" || path.starts_with("/admin/");
        let mut pages = 0;
        for page in PAGES.iter().chain(PARTS) {
            let of_admin = admin_address(page.path) || page.path.starts_with("/api/rs/admin");
            // An admin's page and only an admin's page is locked, and nothing else asks the admin API.
            assert_eq!(page.admin, of_admin, "{}", page.path);
            let address = Address::matched(page.path, &page.path.replace(':', ""), None).expect(page.path);
            let asked: Vec<_> = page.asks.into_iter().chain(page.member_asks).flat_map(|asks| asks(&address)).collect();
            if !of_admin {
                assert!(!asked.iter().any(|path| path.starts_with("/api/admin")), "{}", page.path);
                continue;
            }
            pages += 1;
            // (`data` is a list made at build time from the repository, the same for everybody.)
            assert!(page.asks.is_none() && !page.early, "{}", page.path);
            assert!(page.kept == Kept::No && page.seo.is_none(), "{}", page.path);
            // The lock holds whatever the page draws.
            let locked = Page { draw: |_, _| drawn(view! { <p>"for admins"</p> }), bare: true, admin: true, ..PAGE };
            for (who, is_admin, gets) in
                [("nobody", None, false), ("a member", Some(false), false), ("an admin", Some(true), true)]
            {
                let user =
                    is_admin.map(|is_admin| crate::viewer::User { id: "u".into(), is_admin, ..Default::default() });
                let reader = || Reader {
                    locale: Locale::ENGLISH,
                    address: None,
                    year: 2026,
                    viewer: Viewer { user: user.clone(), ..Viewer::default() },
                };
                let body = locked.body(&address, &Answers::default(), reader());
                assert_eq!(body.is_some(), gets, "{} for {who}", page.path);
                if !gets {
                    assert!(page.body(&address, &Answers::default(), reader()).is_none(), "{} for {who}", page.path);
                    assert!(page.part(&address, &Answers::default(), reader()).is_none(), "{} for {who}", page.path);
                }
            }
        }
        assert!(pages > 1, "no admin page was looked at");
    }

    #[test]
    fn a_page_starts_with_parts_that_exist() {
        let lazy = include_str!("../browser/lazy.rs");
        for (page, part) in PAGES.iter().flat_map(|page| page.parts.iter().map(move |part| (page.path, part))) {
            assert!(lazy.contains(&format!("#[wasm_split({part},")), "{page}: {part}");
        }
    }

    #[test]
    fn a_moved_address_leads_where_reacts_does() {
        let to = |path, query| redirect(path, query);
        assert_eq!(to("/out", None), Some((307, "/out?url=".to_owned())));
        assert_eq!(to("/out", Some("x=1")), Some((307, "/out?x=1&url=".to_owned())));
        assert_eq!(to("/out", Some("url=")), None);
        assert_eq!(to("/es/wallet", Some("a=1")), Some((307, "/wallet?a=1".to_owned())));
        assert_eq!(to("/es//evil.com", None), Some((307, "/evil.com".to_owned())));
        assert_eq!(to("/ar/\\evil.com", None), Some((307, "/evil.com".to_owned())));
        assert_eq!(to("/es", None), None);
        assert_eq!(to("/es/privacy/", None), None);
        assert_eq!(to("/es/games/altair", None), None);
        assert_eq!(to("/arcade", None), None);
        assert_eq!(to("/psychology", Some("a=1")), Some((307, "/rmh-research/psychology".to_owned())));
        assert_eq!(to("/services/fashion", None), Some((301, "/rmh-fashion".to_owned())));
        assert_eq!(to("/services", Some("tab=cars")), Some((307, "/rmh-cars/models".to_owned())));
        assert_eq!(to("/services", Some("tab=homes")), Some((307, "/services#homes".to_owned())));
        assert_eq!(to("/ventures", Some("tab=deeplink")), Some((307, "/ventures#deeplink".to_owned())));
        assert_eq!((to("/services", Some("tab=x")), to("/ventures", None)), (None, None));
        let credits = Some((301, "/rmh-research/sources#credits".to_owned()));
        assert_eq!(to("/rmh-research/credits", None), credits);
        assert_eq!(to("/rmh-research/archive", Some("x=1")), Some((301, "/rmh-research/search".to_owned())));
        let asked = Some((301, "/rmh-research/search?q=sleep".to_owned()));
        assert_eq!(to("/rmh-research/archive", Some("q=sleep")), asked);
    }

    #[test]
    fn only_islands_keep_their_marks() {
        let island = r#"<leptos-island><i>a<!>b</i><leptos-island><!></leptos-island><!></leptos-island>"#;
        assert_eq!(without_marks(&format!("x<!>y<b>{island}</b><!>")), format!("xy<b>{island}</b>"));
    }

    #[test]
    fn every_page_draws_its_own_title_once() {
        let html = |page: &Page| {
            let address = Address::matched(page.path, page.path, None).unwrap();
            let reader = Reader { locale: Locale::ENGLISH, address: None, year: 2027, viewer: Viewer::default() };
            page.body(&address, &Answers::default(), reader).unwrap().html
        };
        // A tool's page is drawn from its entry in the catalogue the server is given at start.
        let tools: Vec<_> = PAGES
            .iter()
            .filter_map(|page| page.path.strip_prefix("/tools/"))
            .map(|slug| serde_json::json!({ "slug": slug, "category": "", "name": [slug, slug], "description": [slug, slug], "keywords": "", "icon": "" }))
            .collect();
        tools::provide(serde_json::from_value(serde_json::json!({ "categories": [], "items": tools })).unwrap());
        // A brand site's page for one of many is drawn from its address: its pattern names none of them.
        let written = |page: &&Page| !(page.bare && page.path.contains("/:"));
        for page in
            PAGES.iter().filter(|page| page.asks.is_none() && page.data.is_none() && !page.admin).filter(written)
        {
            let html = html(page);
            // What a `<template>` holds is not in the document: another width's layout, for the script to put in.
            let mut parts = html.split("<template");
            let mut shown = parts.next().unwrap_or_default().to_owned();
            shown.extend(parts.map(|part| part.split_once("</template>").map_or("", |(_, after)| after)));
            assert_eq!(shown.matches("<h1").count(), 1, "{}", page.path);
            assert!(!html.contains("{{"), "{} has an unfilled placeholder", page.path);
        }
        let dated = PAGES.iter().find(|page| page.path == "/copyright").unwrap();
        assert!(html(dated).contains("© 2027"));
    }
}
