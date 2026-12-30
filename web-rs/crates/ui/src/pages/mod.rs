//! Every page the Rust server draws.

mod ai_practices;
mod analytics;
mod announcement_related;
mod communities;
mod community;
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
mod developer;
mod drafts;
mod explore;
mod explore_map;
mod follows;
pub mod games;
mod games_member;
mod groups;
mod history;
mod home;
mod home_mine;
mod hubs;
mod inbox;
mod legal;
mod library;
mod messages;
mod museum;
mod news;
mod news_article;
mod news_picture;
mod news_stories;
mod office;
mod out;
mod page;
mod post;
mod post_history;
mod predictions;
mod privacy;
mod profile;
mod quotes;
mod requests;
mod sections;
mod security;
mod settings;
mod settings_acts;
mod settings_appearance;
mod settings_content;
mod settings_keys;
mod settings_people;
mod settings_saves;
mod settings_sidebar;
mod settings_tell;
mod settings_themes;
mod settings_trash;
mod store;
mod store_daily;
mod store_lists;
mod store_market;
mod store_member;
mod store_seller;
mod tag;
mod talk;
mod talk_rich;
mod terms;
mod tool;
mod tool_forms;
pub mod tools;

use leptos::prelude::*;

pub use page::{Answer, Answers, Drawn, Head, Image, Kept, PAGE, Page, Said, drawn};

use crate::address::Address;
use crate::i18n::{Locale, URL_LOCALES, use_t};
pub use crate::i18n::{is_localized, with_locale};
use crate::layout::Early;
use crate::link::AddressLocale;
use crate::shell::SiteShell;
use crate::ui::{ButtonLink, EmptyState};
use crate::viewer::{Scripted, Viewer};

/// The year a page says it is, handed in so that a page kept in memory is redrawn when it changes.
#[derive(Clone, Copy)]
pub struct Year(pub i32);

pub static PAGES: &[Page] = &[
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
        full_pictures: true,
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
        data: Some("post-badges"),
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
    // Wire articles only: an editorial body has the reading tools, which are React's.
    Page {
        path: "/news/:slug",
        route: "/_site/news/$slug",
        kept: Kept::Article,
        script: true,
        parts: &["reading"],
        asks: Some(news_article::asks),
        sheet: Some(include_str!("../../sheets/news.css")),
        draw: news_article::article,
        ..PAGE
    },
    Page {
        path: "/games",
        // A page of the site, on the site's sheets.
        route: "/_site/tools/",
        sheet: Some(include_str!("../../sheets/games.css")),
        title: "Games and apps | RMH Studios",
        description: "Every game and app made at RMH Studios: party games, puzzles, city builders, racers, multiplayer arenas, and tools to watch, listen, study, type and code. Free to play in the browser, no install.",
        seo: Some("games"),
        kept: Kept::Shortly,
        script: true,
        parts: &["games"],
        full_pictures: true,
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
        sheet: Some(concat!(include_str!("../../sheets/tool.css"), include_str!("../../sheets/tool_pictures.css"), include_str!("../../sheets/tool_downloader.css"))),
        script: true,
        parts: &["tool_downloader"],
        draw: |_, _| tool::frame("downloader", "tool_downloader", tool_forms::downloader::downloader),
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
        draw: library::draw,
        early: true,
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
        sheet: Some(include_str!("../../sheets/communities.css")),
        asks: Some(communities::asks),
        draw: communities::communities,
        early: true,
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
        sheet: Some(include_str!("../../sheets/communities.css")),
        asks: Some(community::asks),
        data: Some("post-badges"),
        visitors_only: true,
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
        script: true,
        draw: developer::draw,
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
        sheet: Some(include_str!("../../sheets/predictions.css")),
        script: true,
        parts: &["predictions"],
        asks: Some(predictions::asks),
        member_asks: Some(predictions::member_asks),
        draw: predictions::page,
        early: true,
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
];

/// What a page fetches of itself later, drawn here too: the next rows of a feed, another tab. The browser asks for it at
/// its path with the page's language (`browser::part`). It has no head and no frame, and only one reader ever gets it.
pub static PARTS: &[Page] = &[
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
    Page { path: "/api/rs/prediction-talk/:id", asks: Some(predictions::talk_asks), draw: predictions::talk, ..PAGE },
    Page { path: "/api/rs/predictions", asks: Some(predictions::asks), draw: predictions::part, ..PAGE },
    Page { path: "/api/rs/explore-map", asks: Some(explore_map::modal::asks), draw: explore_map::modal::part, ..PAGE },
    Page { path: "/api/rs/explore-why/:tag", asks: Some(explore_map::why::asks), draw: explore_map::why::part, ..PAGE },
    Page { path: "/api/rs/explore-results", asks: Some(explore::asks), draw: explore::part, ..PAGE },
    Page { path: "/api/rs/tag-more/:tag", asks: Some(tag::asks), data: Some("post-badges"), draw: tag::more, ..PAGE },
    Page { path: "/api/rs/inbox", asks: Some(inbox::part_asks), data: Some("inbox"), draw: inbox::part, ..PAGE },
    Page { path: "/api/rs/talk", asks: Some(talk::asks), draw: talk::part, ..PAGE },
    Page { path: "/api/rs/messages", asks: Some(messages::asks), draw: messages::part, ..PAGE },
    Page { path: "/api/rs/library-collections", asks: Some(library::asks), draw: library::collections_part, ..PAGE },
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
    Page { path: "/api/rs/follows-rows", asks: Some(follows::part_asks), draw: follows::part, ..PAGE },
    Page { path: "/api/rs/profile-back", asks: Some(profile::back_asks), draw: profile::back_part, ..PAGE },
    Page { path: "/api/rs/profile-kudos", asks: Some(profile::kudos_asks), draw: profile::kudos, ..PAGE },
    Page { path: "/api/rs/post-author", asks: Some(post::author_asks), draw: post::author, ..PAGE },
    Page {
        path: "/api/rs/store",
        asks: Some(store::asks),
        member_asks: Some(store::member_asks),
        data: Some("store"),
        draw: store::part,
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

/// Where an address that has moved leads, as React's routes redirect it.
pub fn redirect(path: &str, query: Option<&str>) -> Option<(u16, String)> {
    let tab = || {
        let address = Address::matched("/", "/", query)?;
        Some(address.query("tab")?.to_owned())
    };
    let to = |status, to: &str| Some((status, to.to_owned()));
    match path {
        // The page is one of an address: React writes the empty `url` in (app/routes/_site/out.tsx).
        "/out" if !query.unwrap_or_default().split('&').any(|part| part == "url" || part.starts_with("url=")) => {
            let had = query.filter(|query| !query.is_empty()).map(|query| [query, "&"].concat()).unwrap_or_default();
            Some((307, ["/out?", &had, "url="].concat()))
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
        _ => None,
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
        if !page.script {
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
            ..Head::default()
        }
    }

    /// The page for `reader`, drawn from `answers`. None hands it to React.
    pub fn body(&self, address: &Address, answers: &Answers, reader: Reader) -> Option<Body> {
        self.markup(address, answers, reader, !self.bare, false)
    }

    /// The page before its answers are in: its frame, its title and controls, and still blocks for the rest.
    pub fn early(&self, address: &Address, reader: Reader) -> Option<Body> {
        self.markup(address, &Answers::default(), reader, true, true)
    }

    /// In place of a page whose answers did not come after its frame had gone.
    pub fn failed(&self, address: &Address, reader: Reader) -> Option<Body> {
        let missing = Page { draw: failed, bare: true, ..PAGE };
        missing.markup(address, &Answers::default(), reader, false, false)
    }

    /// One of [`PARTS`]: what is drawn and nothing around it.
    pub fn part(&self, address: &Address, answers: &Answers, reader: Reader) -> Option<Body> {
        self.markup(address, answers, reader, false, false)
    }

    fn markup(&self, address: &Address, answers: &Answers, reader: Reader, framed: bool, early: bool) -> Option<Body> {
        let Reader { locale, address: language, year, viewer } = reader;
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
            let Drawn { view, head, status } = (self.draw)(address, answers)?;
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

fn failed(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-ui");
    let again = address.whole();
    drawn(view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            <EmptyState
                title=t.s("page-error-title", "Something went wrong")
                description=t
                    .s("page-error-description", "We could not load this page. Try again, or head back home.")
                    .to_owned()
            >
                <ButtonLink to=again>{t.s("page-error-retry", "Try again")}</ButtonLink>
            </EmptyState>
        </div>
    })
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
        assert_eq!(to("/psychology", Some("a=1")), Some((307, "/rmh-research/psychology".to_owned())));
        assert_eq!(to("/services/fashion", None), Some((301, "/rmh-fashion".to_owned())));
        assert_eq!(to("/services", Some("tab=cars")), Some((307, "/rmh-cars/models".to_owned())));
        assert_eq!(to("/services", Some("tab=homes")), Some((307, "/services#homes".to_owned())));
        assert_eq!(to("/ventures", Some("tab=deeplink")), Some((307, "/ventures#deeplink".to_owned())));
        assert_eq!((to("/services", Some("tab=x")), to("/ventures", None)), (None, None));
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
        for page in PAGES.iter().filter(|page| page.asks.is_none() && page.data.is_none()) {
            let html = html(page);
            assert_eq!(html.matches("<h1").count(), 1, "{}", page.path);
            assert!(!html.contains("{{"), "{} has an unfilled placeholder", page.path);
        }
        assert!(html(&PAGES[3]).contains("© 2027"));
    }
}
