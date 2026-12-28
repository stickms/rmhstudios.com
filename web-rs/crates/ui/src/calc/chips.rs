//! The classes of a filter chip (`components/ui/filter-chips.tsx`), for the page that draws it and the script that
//! chooses another.

/// A chip's classes: the chosen one and the others.
pub const CHIP_ON: &str = "inline-flex min-h-11 min-w-11 shrink-0 items-center justify-center gap-1.5 rounded-full px-3.5 text-sm whitespace-nowrap transition-[color] duration-(--m8) ease-(--m4-curve) bg-(--lq-pool-2) font-semibold text-site-text";
pub const CHIP_OFF: &str = "inline-flex min-h-11 min-w-11 shrink-0 items-center justify-center gap-1.5 rounded-full px-3.5 text-sm whitespace-nowrap transition-[color] duration-(--m8) ease-(--m4-curve) font-medium text-site-text-muted hover:text-site-text";
