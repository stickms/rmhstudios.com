//! `DuskBackdrop.tsx`: the dusk behind the menu and the saves (`VersecraftMenu.css`).

use kit::{Html, T, html};

/// Across (%), size, seconds a fall, delay, drift (px), where it rests when still (vh), colour.
const PETALS: [[i16; 7]; 10] = [
    [6, 14, 26, -4, 60, 18, 0],
    [17, 10, 31, -19, -40, 62, 1],
    [29, 16, 28, -11, 80, 36, 0],
    [41, 9, 34, -26, -55, 78, 2],
    [53, 13, 27, -8, 50, 24, 1],
    [64, 11, 33, -22, -70, 55, 0],
    [74, 15, 29, -15, 45, 70, 2],
    [83, 10, 35, -30, -35, 12, 1],
    [92, 13, 30, -2, -60, 44, 0],
    [47, 12, 32, -17, 70, 88, 2],
];

/// All of it is decoration. `verses` are the lines that fade in and out.
pub fn dusk(t: &T, verses: bool) -> Html {
    html! {
        div class="vc-backdrop" aria-hidden="true" {
            div class="vc-backdrop__stars" {}
            div class="vc-moon" {}
            div class="vc-petals" {
                @for [x, size, dur, delay, drift, rest, hue] in PETALS {
                    span class={ "vc-petal vc-petal--" (hue) }
                        style={ "left:" (x) "%;width:" (size) "px;height:" (kit::js::short(f64::from(size) * 1.25))
                            "px;--dur:" (dur) "s;--delay:" (delay) "s;--drift:" (drift) "px;--rest:" (rest) "vh" } {}
                }
            }
            @if verses {
                p class="vc-verse vc-verse--a" { (t.s("verse-poem-for-you", "a poem for you")) }
                p class="vc-verse vc-verse--b" { (t.s("verse-once-upon-a-spring", "once upon a spring")) }
                p class="vc-verse vc-verse--c" { (t.s("verse-the-page-remembers", "the page remembers")) }
            }
            svg class="vc-hill" viewBox="0 0 400 120" preserveAspectRatio="xMaxYMax slice" focusable="false" {
                path d="M0 120V84C40 74 78 70 118 76C150 81 168 72 200 66C236 60 268 70 306 78C342 86 372 78 400 70V120Z" {}
                g class="vc-figures" {
                    g transform="translate(290 17)" {
                        circle cx="0" cy="0" r="5.4" {}
                        path d="M-9 9.5Q0 5.500 9 9.500L10.500 38H-10.500Z" {}
                        path d="M-8.500 38H-0.800V62H-7ZM0.800 38H8.500L7 62H0.800Z" {}
                        path d="M9 12L17 29" class="vc-arm" {}
                    }
                    g transform="translate(309 24)" {
                        circle cx="0" cy="0" r="4.900" {}
                        path d="M-5.500 -1Q-8.500 12 -5.500 21H5.500Q8.500 12 5.500 -1Z" {}
                        path d="M-6 8.500Q0 5 6 8.500L13 46H-13Z" {}
                        path d="M-4 46H-1.500V56H-4ZM1.500 46H4V56H1.500Z" {}
                        path d="M-6 12L-14 28" class="vc-arm" {}
                    }
                }
            }
            div class="vc-grain" {}
            div class="vc-backdrop__vignette" {}
        }
    }
}
