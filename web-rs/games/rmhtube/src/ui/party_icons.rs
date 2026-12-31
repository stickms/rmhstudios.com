//! The icons the watch party draws besides the app's own (lucide-react's nodes).

use kit::{Html, html};

pub fn icon(name: &str, class: &str) -> Html {
    let body: &'static str = match name {
        "party-popper" => {
            r#"<path d="M10 2.015a3 3 0 0 1 .836 3.216"></path><path d="M14.53 8.849c0-.798.37-1.596 1.755-1.596 1.126 0 1.855-.515 1.855-1.684C18.153 2.948 20.6 2 22 2"></path><path d="M15 2h.01"></path><path d="M21 16h.01"></path><path d="M22 11.764a3 3 0 0 0-4.246.247"></path><path d="M22 7h.01"></path><path d="M3.828 15.828 8.13 20.13"></path><path d="m5.46 11.462 7.001 7"></path><path d="M6 3h.01"></path><path d="M6.591 8.465a1 1 0 0 1 1.585-.249l7.595 7.454a1 1 0 0 1-.341 1.646l-12.134 4.68A1 1 0 0 1 2 20.713L6.54 8.579z"></path>"#
        }
        "swords" => {
            r#"<path d="m13 19 6-6"></path><path d="M14.5 17.5 3.586 6.586A2 2 0 0 1 3 5.172V3h2.172a2 2 0 0 1 1.414.586L17.5 14.5"></path><path d="m14.828 6.172 2.586-2.586A2 2 0 0 1 18.828 3H21v2.172a2 2 0 0 1-.586 1.414l-2.586 2.586"></path><path d="m16 16 4 4"></path><path d="m19 21 2-2"></path><path d="m5 14 4 4"></path><path d="m5 21-2-2"></path><path d="M7.5 16.5 4 20"></path>"#
        }
        "grid-3x3" => {
            r#"<rect width="18" height="18" x="3" y="3" rx="2"></rect><path d="M3 9h18"></path><path d="M3 15h18"></path><path d="M9 3v18"></path><path d="M15 3v18"></path>"#
        }
        "bookmark" => {
            r#"<path d="M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z"></path>"#
        }
        "message-square-text" => {
            r#"<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z"></path><path d="M7 11h10"></path><path d="M7 15h6"></path><path d="M7 7h8"></path>"#
        }
        "mic" => {
            r#"<path d="M12 19v3"></path><path d="M19 10v2a7 7 0 0 1-14 0v-2"></path><rect x="9" y="2" width="6" height="13" rx="3"></rect>"#
        }
        "plus" => r#"<path d="M5 12h14"></path><path d="M12 5v14"></path>"#,
        "trash-2" => {
            r#"<path d="M10 11v6"></path><path d="M14 11v6"></path><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"></path><path d="M3 6h18"></path><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path>"#
        }
        "check" => r#"<path d="M20 6 9 17l-5-5"></path>"#,
        "link-2" => {
            r#"<path d="M9 17H7A5 5 0 0 1 7 7h2"></path><path d="M15 7h2a5 5 0 1 1 0 10h-2"></path><line x1="8" x2="16" y1="12" y2="12"></line>"#
        }
        "calendar-plus" => {
            r#"<path d="M16 18h6"></path><path d="M16 2v3"></path><path d="M19 15v6"></path><path d="M21 11.5V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h8.3"></path><path d="M3 9h18"></path><path d="M8 2v3"></path>"#
        }
        "flag" => {
            r#"<path d="M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528"></path>"#
        }
        _ => return super::icons::icon(name, class),
    };
    let class = ["lucide lucide-", name, " ", class].concat();
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=(class)
            aria-hidden="true" { (Html::from_already_escaped_const(body)) }
    }
}
