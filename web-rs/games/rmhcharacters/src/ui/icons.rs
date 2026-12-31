//! The lucide icons the React page draws (written from `lucide-react`, ISC licence).

use maud::{Html, html};

fn icon(class: &str, inner: &'static str) -> Html {
    html! {
        svg class=(class) xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (Html::from_already_escaped(inner.to_owned()))
        }
    }
}

pub fn log_out(class: &str) -> Html {
    icon(
        class,
        r##"<path d="m16 17 5-5-5-5"></path><path d="M21 12H9"></path><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"></path>"##,
    )
}

pub fn alert_triangle(class: &str) -> Html {
    icon(
        class,
        r##"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"></path><path d="M12 9v4"></path><path d="M12 17h.01"></path>"##,
    )
}

pub fn copy(class: &str) -> Html {
    icon(
        class,
        r##"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"></rect><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"></path>"##,
    )
}

pub fn download(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M12 15V3"></path><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path><path d="m7 10 5 5 5-5"></path>"##,
    )
}

pub fn file_up(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"></path><path d="M14 2v5a1 1 0 0 0 1 1h5"></path><path d="M12 12v6"></path><path d="m15 15-3-3-3 3"></path>"##,
    )
}

pub fn plus(class: &str) -> Html {
    icon(class, r##"<path d="M5 12h14"></path><path d="M12 5v14"></path>"##)
}

pub fn trash2(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M10 11v6"></path><path d="M14 11v6"></path><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"></path><path d="M3 6h18"></path><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path>"##,
    )
}

pub fn user_round(class: &str) -> Html {
    icon(class, r##"<circle cx="12" cy="8" r="5"></circle><path d="M20 21a8 8 0 0 0-16 0"></path>"##)
}

pub fn arrow_left(class: &str) -> Html {
    icon(class, r##"<path d="m12 19-7-7 7-7"></path><path d="M19 12H5"></path>"##)
}

pub fn arrow_right(class: &str) -> Html {
    icon(class, r##"<path d="M5 12h14"></path><path d="m12 5 7 7-7 7"></path>"##)
}

pub fn check(class: &str) -> Html {
    icon(class, r##"<path d="M20 6 9 17l-5-5"></path>"##)
}

pub fn cloud_off(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M10.94 5.274A7 7 0 0 1 15.71 10h1.79a4.5 4.5 0 0 1 4.222 6.057"></path><path d="M18.796 18.81A4.5 4.5 0 0 1 17.5 19H9A7 7 0 0 1 5.79 5.78"></path><path d="m2 2 20 20"></path>"##,
    )
}

pub fn loader2(class: &str) -> Html {
    icon(class, r##"<path d="M21 12a9 9 0 1 1-6.219-8.56"></path>"##)
}

pub fn printer(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"></path><path d="M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6"></path><rect x="6" y="14" width="12" height="8" rx="1"></rect>"##,
    )
}

pub fn sparkles(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"></path><path d="M20 2v4"></path><path d="M22 4h-4"></path><circle cx="4" cy="20" r="2"></circle>"##,
    )
}

pub fn minus(class: &str) -> Html {
    icon(class, r##"<path d="M5 12h14"></path>"##)
}

pub fn upload(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M12 3v12"></path><path d="m17 8-5-5-5 5"></path><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path>"##,
    )
}

pub fn image_up(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M10.3 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10l-3.1-3.1a2 2 0 0 0-2.814.014L6 21"></path><path d="m14 19.5 3-3 3 3"></path><path d="M17 22v-5.5"></path><circle cx="9" cy="9" r="2"></circle>"##,
    )
}

pub fn send(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M10.03 15.76a3 3 0 0 0-1.8-1.8l-5.71-2.08a1 1 0 0 1 .1-1.8l17-7a1 1 0 0 1 1.3 1.3l-7 17a1 1 0 0 1-1.86-.04z"></path><path d="M20.7 3.3 9.34 14.66"></path>"##,
    )
}

pub fn chevron_down(class: &str) -> Html {
    icon(class, r##"<path d="m6 9 6 6 6-6"></path>"##)
}

pub fn dices(class: &str) -> Html {
    icon(
        class,
        r##"<rect width="12" height="12" x="2" y="10" rx="2" ry="2"></rect><path d="m17.92 14 3.5-3.5a2.24 2.24 0 0 0 0-3l-5-4.92a2.24 2.24 0 0 0-3 0L10 6"></path><path d="M6 18h.01"></path><path d="M10 14h.01"></path><path d="M15 6h.01"></path><path d="M18 9h.01"></path>"##,
    )
}

pub fn users(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"></path><path d="M16 3.128a4 4 0 0 1 0 7.744"></path><path d="M22 21v-2a4 4 0 0 0-3-3.87"></path><circle cx="9" cy="7" r="4"></circle>"##,
    )
}

pub fn eye(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"></path><circle cx="12" cy="12" r="3"></circle>"##,
    )
}

pub fn refresh_cw(class: &str) -> Html {
    icon(
        class,
        r##"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"></path><path d="M21 3v5h-5"></path><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"></path><path d="M8 16H3v5"></path>"##,
    )
}

pub fn x(class: &str) -> Html {
    icon(class, r##"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"##)
}
