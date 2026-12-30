//! The pieces every board screen draws: Lucide's icons and the React `Button`'s classes.

use kit::{Html, html};

/// A Lucide icon. `shapes` is what stands inside its `svg`.
fn lucide(class: &str, shapes: Html) -> Html {
    html! {
        svg class=(class) viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { (shapes) }
    }
}

macro_rules! icons {
    ($($name:ident => [$($d:literal),+])+) => {
        $(pub fn $name(class: &str) -> Html { lucide(class, html! { $(path d=($d) {})+ }) })+
    };
}

icons! {
    flame => ["M12 3q1 4 4 6.5t3 5.5a1 1 0 0 1-14 0 5 5 0 0 1 1-3 1 1 0 0 0 5 0c0-2-1.5-3-1.5-5q0-2 2.5-4"]
    ghost => ["M15 10v1", "M7.528 20.472a1.6 1.6 0 0 1 2.277 0l1.057 1.056a1.6 1.6 0 0 0 2.276 0l1.057-1.056a1.6 1.6 0 0 1 2.277 0l1.114 1.114a1.4 1.4 0 0 0 2.414-1V10a8 8 0 0 0-16 0v10.586a1.4 1.4 0 0 0 2.414 1z", "M9 10v1"]
    refresh => ["M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8", "M21 3v5h-5", "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16", "M8 16H3v5"]
    rotate_ccw => ["M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "M3 3v5h5"]
    layers => ["M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z", "M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12", "M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17"]
    heart_pulse => ["M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5", "M3.22 13H9.5l.5-1 2 4.5 2-7 1.5 3.5h5.27"]
    heart => ["M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5"]
    loader => ["M21 12a9 9 0 1 1-6.219-8.56"]
    play => ["M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"]
    volume_x => ["M11 4.702a.7.7 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.7.7 0 0 0 11 19.298z", "m16.5 14.5 5-5", "m16.5 9.5 5 5"]
    trophy => ["M10 14.66V17a1 1 0 0 1-1 1 2 2 0 0 0-2 2v2", "M14 14.66V17a1 1 0 0 0 1 1 2 2 0 0 1 2 2v2", "M17.916 10H19.5A2.5 2.5 0 0 0 22 7.5V5a1 1 0 0 0-1-1h-3", "M4 22h16", "M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z", "M6.084 10H4.5A2.5 2.5 0 0 1 2 7.5V5a1 1 0 0 1 1-1h3"]
    chevron_up => ["m18 15-6-6-6 6"]
    chevron_down => ["m6 9 6 6 6-6"]
    list_music => ["M16 5H3", "M11 12H3", "M11 19H3", "M21 16V5", "M21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0"]
    plus => ["M5 12h14", "M12 5v14"]
    search => ["m21 21-4.34-4.34", "M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0"]
    swords => ["m13 19 6-6", "M14.5 17.5 3.586 6.586A2 2 0 0 1 3 5.172V3h2.172a2 2 0 0 1 1.414.586L17.5 14.5", "m14.828 6.172 2.586-2.586A2 2 0 0 1 18.828 3H21v2.172a2 2 0 0 1-.586 1.414l-2.586 2.586", "m16 16 4 4", "m19 21 2-2", "m5 14 4 4", "m5 21-2-2", "M7.5 16.5 4 20"]
    trash => ["M10 11v6", "M14 11v6", "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6", "M3 6h18", "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"]
    bomb => ["M20 13a9 9 0 1 1-18 0 9 9 0 0 1 18 0", "M14.35 4.65 16.3 2.7a2.41 2.41 0 0 1 3.4 0l1.6 1.6a2.4 2.4 0 0 1 0 3.4l-1.95 1.95", "m22 2-1.5 1.5"]
    crosshair => ["M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0", "M22 12h-4", "M6 12H2", "M12 6V2", "M12 22v-4"]
    circle_play => ["M9 9.003a1 1 0 0 1 1.517-.859l4.997 2.997a1 1 0 0 1 0 1.718l-4.997 2.997A1 1 0 0 1 9 14.996z", "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0"]
    calendar => ["M8 2v3", "M16 2v3", "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2", "M3 9h18", "M8 13h.01", "M12 13h.01", "M16 13h.01", "M8 17h.01", "M12 17h.01", "M16 17h.01"]
    pause => ["M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1", "M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1"]
}

const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger";

/// The `Button` of `components/ui`, its default look.
pub const DEFAULT: &str = "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3";
/// Its ghost look, at the default or the small size.
pub const GHOST: &str = "text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3";
/// Its ghost look as an icon.
pub const GHOST_ICON: &str = "text-site-text hover:bg-site-bg-subtle size-9 pointer-coarse:size-11";

/// What two classes must share for the later one to take the earlier one's place, as `cn` does it.
fn group(class: &str) -> Option<&str> {
    let (variant, name) = class.rsplit_once(':').unwrap_or(("", class));
    let kind = ["rounded", "px-", "py-", "h-", "w-", "gap-", "bg-", "font-", "opacity-", "size-"];
    let found = kind.iter().find(|kind| name.starts_with(**kind)).copied().or_else(|| {
        if name.starts_with("text-slice")
            || name.starts_with("text-site")
            || name.starts_with("text-white")
            || name.starts_with("text-red")
            || name.starts_with("text-blue")
        {
            Some("ink")
        } else if ["text-xs", "text-sm", "text-base", "text-[11px]"].contains(&name) {
            Some("size of text")
        } else {
            None
        }
    })?;
    Some(if variant.is_empty() { found } else { &class[..class.len() - name.len() + found.len().min(name.len())] })
}

/// The classes of a `Button` with a `className` of its own.
pub fn button(look: &str, own: &str) -> String {
    let taken: Vec<&str> = own.split(' ').filter_map(group).collect();
    let kept = [BUTTON, look].into_iter().flat_map(|list| list.split(' '));
    let kept = kept.filter(|class| group(class).is_none_or(|had| !taken.contains(&had)));
    kept.chain(own.split(' ')).collect::<Vec<_>>().join(" ")
}
