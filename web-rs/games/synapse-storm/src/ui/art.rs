//! The drawings: lucide's icons and the backdrop from the tables, and the shapes of the puzzles.

use kit::js::short;
use kit::{Html, html};

use crate::engine::data::{ART, icon as markup};
use crate::engine::types::Form;

/// One of lucide's, so many pixels wide.
pub fn icon(name: &str, size: u32, class: &str) -> Html {
    let size = ["width=\"", &size.to_string(), "\""].concat();
    let svg = markup(name)
        .replacen("width=\"1em\"", &size, 1)
        .replacen("height=\"1em\"", &size.replace("width", "height"), 1)
        .replacen("class=\"", &["class=\"", class, " "].concat(), 1);
    // From the table, which has no player's words in it.
    Html::from_already_escaped(svg)
}

pub fn backdrop() -> Html {
    Html::from_already_escaped_const(ART.backdrop.0)
}

/// A shape inside an `svg` of `size`.
pub fn shape(form: Form, color: &str, size: i32) -> Html {
    let n = f64::from(size);
    let (half, far) = (short(n / 2.0), short(n - 2.0));
    match form {
        Form::Circle => html! { circle cx=(half) cy=(half) r=(short(n / 2.0 - 2.0)) fill=(color) {} },
        Form::Square => html! { rect x="2" y="2" width=(short(n - 4.0)) height=(short(n - 4.0)) fill=(color) {} },
        Form::Triangle => {
            let points = [&half, ",2 ", &far, ",", &far, " 2,", &far].concat();
            html! { polygon points=(points) fill=(color) {} }
        }
        Form::Diamond => {
            let points = [&half, ",2 ", &far, ",", &half, " ", &half, ",", &far, " 2,", &half].concat();
            html! { polygon points=(points) fill=(color) {} }
        }
        Form::Hexagon => {
            // The corners of one of radius 1, from the top.
            const CORNERS: [(f64, f64); 6] =
                [(0.0, -1.0), (0.866, -0.5), (0.866, 0.5), (0.0, 1.0), (-0.866, 0.5), (-0.866, -0.5)];
            let (mid, r) = (n / 2.0, n / 2.0 - 2.0);
            let points: Vec<String> =
                CORNERS.iter().map(|(x, y)| [short(mid + r * x), short(mid + r * y)].join(",")).collect();
            html! { polygon points=(points.join(" ")) fill=(color) {} }
        }
    }
}

pub fn form(word: &str) -> Option<Form> {
    crate::engine::types::FORMS.into_iter().find(|form| form.word() == word)
}
