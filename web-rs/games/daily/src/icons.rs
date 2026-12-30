//! The lucide drawings the daily pages use, written from `node_modules/lucide-react`.

use kit::{Html, html};

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Share,
    Check,
    Trophy,
    Lightbulb,
    Search,
    Clock,
    Alert,
    Eye,
    Lock,
    Plus,
    X,
    Send,
    Link,
    CircleAlert,
    Calendar,
    ChevronDown,
    ChevronUp,
    Play,
    CircleCheck,
    Sparkles,
    Restart,
    Undo,
    Flag,
}

impl Icon {
    fn body(self) -> &'static str {
        match self {
            Self::ArrowLeft => r#"<path d="m12 19-7-7 7-7"></path><path d="M19 12H5"></path>"#,
            Self::ArrowRight => r#"<path d="M5 12h14"></path><path d="m12 5 7 7-7 7"></path>"#,
            Self::ArrowUp => r#"<path d="m5 12 7-7 7 7"></path><path d="M12 19V5"></path>"#,
            Self::ArrowDown => r#"<path d="M12 5v14"></path><path d="m19 12-7 7-7-7"></path>"#,
            Self::Share => {
                r#"<circle cx="18" cy="5" r="3"></circle><circle cx="6" cy="12" r="3"></circle><circle cx="18" cy="19" r="3"></circle><line x1="8.59" x2="15.42" y1="13.51" y2="17.49"></line><line x1="15.41" x2="8.59" y1="6.51" y2="10.49"></line>"#
            }
            Self::Check => r#"<path d="M20 6 9 17l-5-5"></path>"#,
            Self::Trophy => {
                r#"<path d="M10 14.66V17a1 1 0 0 1-1 1 2 2 0 0 0-2 2v2"></path><path d="M14 14.66V17a1 1 0 0 0 1 1 2 2 0 0 1 2 2v2"></path><path d="M17.916 10H19.5A2.5 2.5 0 0 0 22 7.5V5a1 1 0 0 0-1-1h-3"></path><path d="M4 22h16"></path><path d="M6 9a6 6 0 0 0 12 0V3a1 1 0 0 0-1-1H7a1 1 0 0 0-1 1z"></path><path d="M6.084 10H4.5A2.5 2.5 0 0 1 2 7.5V5a1 1 0 0 1 1-1h3"></path>"#
            }
            Self::Lightbulb => {
                r#"<path d="M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"></path><path d="M9 18h6"></path><path d="M10 22h4"></path>"#
            }
            Self::Search => r#"<path d="m21 21-4.34-4.34"></path><circle cx="11" cy="11" r="8"></circle>"#,
            Self::Clock => r#"<circle cx="12" cy="12" r="10"></circle><path d="M12 6v6l4 2"></path>"#,
            Self::Alert => {
                r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"></path><path d="M12 9v4"></path><path d="M12 17h.01"></path>"#
            }
            Self::Eye => {
                r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"></path><circle cx="12" cy="12" r="3"></circle>"#
            }
            Self::Lock => {
                r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"></rect><path d="M7 11V7a5 5 0 0 1 10 0v4"></path>"#
            }
            Self::Plus => r#"<path d="M5 12h14"></path><path d="M12 5v14"></path>"#,
            Self::X => r#"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"#,
            Self::Send => {
                r#"<path d="M10.03 15.76a3 3 0 0 0-1.8-1.8l-5.71-2.08a1 1 0 0 1 .1-1.8l17-7a1 1 0 0 1 1.3 1.3l-7 17a1 1 0 0 1-1.86-.04z"></path><path d="M20.7 3.3 9.34 14.66"></path>"#
            }
            Self::Link => {
                r#"<path d="M9 17H7A5 5 0 0 1 7 7h2"></path><path d="M15 7h2a5 5 0 1 1 0 10h-2"></path><line x1="8" x2="16" y1="12" y2="12"></line>"#
            }
            Self::CircleAlert => {
                r#"<circle cx="12" cy="12" r="10"></circle><line x1="12" x2="12" y1="8" y2="12"></line><line x1="12" x2="12.01" y1="16" y2="16"></line>"#
            }
            Self::Calendar => {
                r#"<path d="M8 2v3"></path><path d="M16 2v3"></path><rect x="3" y="3" width="18" height="18" rx="2"></rect><path d="M3 9h18"></path>"#
            }
            Self::ChevronDown => r#"<path d="m6 9 6 6 6-6"></path>"#,
            Self::ChevronUp => r#"<path d="m18 15-6-6-6 6"></path>"#,
            Self::Play => {
                r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"></path>"#
            }
            Self::CircleCheck => r#"<circle cx="12" cy="12" r="10"></circle><path d="m16 9-5.5 5.5L8 12"></path>"#,
            Self::Sparkles => {
                r#"<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"></path><path d="M20 2v4"></path><path d="M22 4h-4"></path><circle cx="4" cy="20" r="2"></circle>"#
            }
            Self::Restart => {
                r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"></path><path d="M3 3v5h5"></path>"#
            }
            Self::Undo => {
                r#"<path d="M9 14 4 9l5-5"></path><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11"></path>"#
            }
            Self::Flag => {
                r#"<path d="M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528"></path>"#
            }
        }
    }

    pub fn draw(self, class: &str) -> Html {
        html! {
            svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"
                stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
                class=(class) aria-hidden="true" { (maud::Html::from_already_escaped_const(self.body())) }
        }
    }
}
