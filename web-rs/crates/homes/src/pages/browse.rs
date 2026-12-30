//! RMHHomes: browse (/homes), a listing, the post form and "your homes" (`app/routes/homes/`,
//! `components/homes/`). `browser/browse.rs` works what they draw.

use site_ui::pages::{PAGE, Page};

mod format;
mod index;
mod listing;
mod manage;
mod submit;

// The calculator's arithmetic is the behaviour's; its tests run with the server's.
#[cfg(test)]
#[path = "../browser/browse/split_math.rs"]
#[allow(dead_code)] // The behaviour reads the rest.
mod split_math;

/// `components/ui/input.tsx`, `textarea.tsx` and the trigger of `select.tsx`, as React computes them.
pub const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted \
    aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
pub const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base \
    sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] \
    placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
pub const SELECT: &str = "w-full cursor-pointer rounded-site border border-site-border bg-site-surface text-site-text text-base \
    sm:text-sm aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 h-10 px-3 py-2";
pub const SELECT_SM: &str = "w-full cursor-pointer rounded-site border border-site-border bg-site-surface text-site-text \
    text-base sm:text-sm aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 h-9 px-3 py-1";
pub const CHECKBOX: &str = "size-4 shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5 rounded-site-sm";

pub static PAGES: &[Page] = &[
    Page {
        path: "/homes",
        route: "/homes/",
        title: "RMHHomes",
        description: "Rentals and houses posted by RMH members. Search, map, save, message the poster.",
        script: true,
        bare: true,
        parts: &["homes_shell", "homes_browse"],
        asks: Some(index::asks),
        data: Some("homes-plat"),
        draw: index::draw,
        ..PAGE
    },
    Page {
        path: "/homes/listing/:id",
        route: "/homes/listing",
        title: "Listing | RMHHomes",
        description: "A home posted on RMHHomes.",
        script: true,
        bare: true,
        parts: &["homes_shell", "homes_browse"],
        asks: Some(listing::asks),
        member_asks: Some(listing::member_asks),
        data: Some("homes-plat"),
        draw: listing::draw,
        ..PAGE
    },
    Page {
        path: "/homes/submit",
        route: "/homes/submit",
        title: "Post a listing | RMHHomes",
        description: "Post a home on RMHHomes with a title, a price, its city and at least one photo.",
        script: true,
        bare: true,
        parts: &["homes_shell", "homes_browse"],
        member_asks: Some(submit::member_asks),
        draw: submit::draw,
        ..PAGE
    },
    Page {
        path: "/homes/manage",
        route: "/homes/manage",
        title: "Your homes | RMHHomes",
        description: "The homes you listed, the ones you saved and the alerts you set on RMHHomes.",
        script: true,
        bare: true,
        parts: &["homes_shell", "homes_browse"],
        member_asks: Some(manage::member_asks),
        draw: manage::draw,
        ..PAGE
    },
];
