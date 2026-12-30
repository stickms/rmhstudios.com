//! `/rmh-fashion/appointments`, "The salon clocks" (`AppointmentsPage.tsx`). The clocks stand at opening time until
//! the script reads the salons' own time.

use std::f64::consts::PI;
use std::fmt::Write;

use site_ui::i18n::{Locale, use_t};

use crate::html::e;
use crate::salons::{SALONS, Salon};

struct Words {
    name: &'static str,
    city: &'static str,
    body: &'static str,
    hours: &'static str,
}

fn words(id: &str) -> Words {
    let t = use_t("c-rmhfashion");
    match id {
        "galerie" => Words {
            name: t.s("salon.galerie.name", "Salon de la Galerie"),
            city: t.s("salon.galerie.city", "Paris"),
            body: t.s(
                "salon.galerie.body",
                "Seven mirrored arches around one fitting platform, so you see a look from every side at once. The Galerie des Glaces collection is kept here in cloth.",
            ),
            hours: t.s("salon.galerie.hours", "Tuesday to Saturday, 10:00–19:00"),
        },
        "trianon" => Words {
            name: t.s("salon.trianon.name", "Salon du Trianon"),
            city: t.s("salon.trianon.city", "Göteborg"),
            body: t.s(
                "salon.trianon.body",
                "A low, light room over a garden, with the whole dye book hung as cloth swatches. The place for made-to-measure: we take the three numbers and cut from them.",
            ),
            hours: t.s("salon.trianon.hours", "Wednesday to Sunday, 11:00–18:00"),
        },
        _ => Words {
            name: t.s("salon.orangerie.name", "Salon de l’Orangerie"),
            city: t.s("salon.orangerie.city", "London"),
            body: t.s(
                "salon.orangerie.body",
                "A glasshouse kept at twenty degrees all winter, for trying the heaviest pieces in the house. Studio walkthroughs run here every hour on the hour.",
            ),
            hours: t.s("salon.orangerie.hours", "Monday to Saturday, 09:00–20:00"),
        },
    }
}

/// The weekdays in the page's language, Sunday first, as `Intl` writes them.
fn weekdays() -> [&'static str; 7] {
    match Locale::current().code {
        "zh" => ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"],
        "ar" => ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
        "hi" => ["रविवार", "सोमवार", "मंगलवार", "बुधवार", "गुरुवार", "शुक्रवार", "शनिवार"],
        "es" => ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
        "fr" => ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
        "pt" => ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"],
        "ru" => ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"],
        "ja" => ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"],
        _ => ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    }
}

/// An analogue face: sixty ticks, four numerals, an hour and a minute hand.
fn dial(minutes: u32) -> String {
    let hour = ((f64::from(minutes) / 60.0) % 12.0) * 30.0;
    let minute = (minutes % 60) * 6;
    let ticks: String = (0..60u32)
        .map(|i| {
            let long = i % 5 == 0;
            let a = (f64::from(i * 6) * PI) / 180.0;
            let (r1, r2) = (88.0, if long { 76.0 } else { 83.0 });
            format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke-width=\"{}\"></line>",
                100.0 + a.sin() * r1,
                100.0 - a.cos() * r1,
                100.0 + a.sin() * r2,
                100.0 - a.cos() * r2,
                if long { "3" } else { "1.2" }
            )
        })
        .collect();
    let nums: String = [(12, 100, 62), (3, 142, 107), (6, 100, 152), (9, 58, 107)]
        .iter()
        .map(|(n, x, y)| format!("<text x=\"{x}\" y=\"{y}\" text-anchor=\"middle\" class=\"ap-dial-num\">{n}</text>"))
        .collect();
    format!(
        "<svg class=\"ap-dial\" viewBox=\"0 0 200 200\" aria-hidden=\"true\" focusable=\"false\">\
         <circle cx=\"100\" cy=\"100\" r=\"97\" class=\"ap-dial-rim\"></circle><circle cx=\"100\" cy=\"100\" r=\"92\" class=\"ap-dial-face\"></circle>\
         <g class=\"ap-dial-ticks\" stroke-linecap=\"butt\">{ticks}</g>{nums}\
         <g class=\"ap-hand ap-hand-h\" style=\"transform:rotate({hour}deg)\"><path d=\"M100 118V58\" stroke-width=\"6.5\" stroke-linecap=\"round\"></path></g>\
         <g class=\"ap-hand ap-hand-m\" style=\"transform:rotate({minute}deg)\"><path d=\"M100 122V28\" stroke-width=\"4\" stroke-linecap=\"round\"></path></g>\
         <circle cx=\"100\" cy=\"100\" r=\"6\" class=\"ap-dial-pin\"></circle></svg>"
    )
}

pub fn draw(salon: Option<&str>) -> String {
    let t = use_t("c-rmhfashion");
    let chosen = SALONS.iter().map(|s| s.id).find(|id| Some(*id) == salon).unwrap_or("galerie");
    let on = |s: &Salon, mark: &'static str| if s.id == chosen { mark } else { "" };
    let choose = t.s("book.clock.choose", "Book at this salon");
    let chosen_words = t.s("book.clock.chosen", "✓ Chosen for the form below");
    let clocks: String = SALONS
        .iter()
        .map(|s| {
            let w = words(s.id);
            let days: Vec<String> = s.days.iter().map(u32::to_string).collect();
            format!(
                "<li class=\"ap-clock\" data-salon=\"{}\" data-zone=\"{}\" data-days=\"{}\" data-hours=\"{},{}\"{}>\
                 <div class=\"ap-clock-face\">{}</div><div class=\"ap-card\"><p class=\"fx-caps ap-city\">{}</p>\
                 <h3 class=\"ap-name\">{}</h3><p class=\"ap-state\" role=\"status\">{}</p><p class=\"ap-body\">{}</p>\
                 <button type=\"button\" class=\"ap-choose\" aria-pressed=\"{}\">{}</button></div></li>",
                s.id,
                s.zone,
                days.join(","),
                s.open,
                s.close,
                on(s, " data-on=\"true\""),
                dial(s.open * 60),
                e(w.city),
                e(w.name),
                e(w.hours),
                e(w.body),
                s.id == chosen,
                e(if s.id == chosen { chosen_words } else { choose })
            )
        })
        .collect();
    let heads: String = SALONS
        .iter()
        .map(|s| {
            format!(
                "<th scope=\"col\" data-salon=\"{}\"{}>{}{}</th>",
                s.id,
                on(s, " data-on=\"true\""),
                on(s, "<span aria-hidden=\"true\">✓ </span>"),
                e(words(s.id).city)
            )
        })
        .collect();
    let days = weekdays();
    let closed = t.s("book.week-closed", "Closed");
    let rows: String = [1u32, 2, 3, 4, 5, 6, 0]
        .iter()
        .map(|&d| {
            let cells: String = SALONS
                .iter()
                .map(|s| {
                    let open = s.days.contains(&d);
                    let text = if open {
                        t.with(
                            "book.week-hours",
                            "{{open}}–{{close}}",
                            &[("open", &format!("{:02}", s.open)), ("close", &format!("{:02}", s.close))],
                        )
                    } else {
                        closed.into()
                    };
                    format!(
                        "<td data-salon=\"{}\"{}{}>{}</td>",
                        s.id,
                        on(s, " data-on=\"true\""),
                        if open { "" } else { " data-closed=\"true\"" },
                        e(text)
                    )
                })
                .collect();
            format!("<tr data-day=\"{d}\"><th scope=\"row\">{}</th>{cells}</tr>", e(days[d as usize]))
        })
        .collect();
    let options: String = SALONS
        .iter()
        .map(|s| {
            let w = words(s.id);
            format!(
                "<option value=\"{}\" data-name=\"{}\"{}>{}</option>",
                s.id,
                e(w.name),
                on(s, " selected"),
                e(t.with("book.salon-option", "{{name}}, {{city}}", &[("name", &w.name), ("city", &w.city)]))
            )
        })
        .collect();
    let kinds: String = [
        ("fitting", t.s("book.kind-fitting", "A fitting of a collection look")),
        ("measure", t.s("book.kind-measure", "A made-to-measure consultation")),
        ("walkthrough", t.s("book.kind-walkthrough", "A walkthrough of the 3D studio")),
    ]
    .iter()
    .enumerate()
    .map(|(i, (k, label))| {
        format!(
            "<label class=\"ap-choice\"><input type=\"radio\" name=\"kind\" value=\"{k}\"{}><span>{}</span></label>",
            if i == 0 { " checked" } else { "" },
            e(label)
        )
    })
    .collect();
    // The words the script writes, with their `{{…}}` still in them.
    let said = [
        ("open", t.s("book.clock.open", "● Open now, closes {{time}}")),
        ("today", t.s("book.clock.opens-today", "○ Closed, opens today at {{time}}")),
        ("closed", t.s("book.clock.closed", "○ Closed, opens {{day}} at {{time}}")),
        ("choose", choose),
        ("chosen", chosen_words),
        ("done-title", t.s("book.done-title", "Your request is written in the book, {{name}}.")),
        (
            "done-body",
            t.s(
                "book.done-body",
                "{{kind}} at the {{salon}} on {{date}}. Nothing was sent: this booking exists only on this page.",
            ),
        ),
        ("again", t.s("book.again", "Make another request")),
        (
            "date-closed",
            t.s("book.date-closed", "✕ That salon is closed that day. Its open days are in the table above."),
        ),
    ];
    let mut data_words = format!(" data-say-weekdays=\"{}\"", e(days.join("|")));
    for (name, text) in said {
        let _ = write!(data_words, " data-say-{name}=\"{}\"", e(text));
    }
    let mut out = format!(
        "<div class=\"ap\"{data_words}><header class=\"ap-head fx-wrap\"><h1 class=\"ap-title\">{}</h1><p class=\"ap-lede\">{}</p></header>\
         <section class=\"ap-clocks fx-wrap\" aria-labelledby=\"rmhf-salons\"><h2 id=\"rmhf-salons\" class=\"ap-h2\">{}</h2>\
         <ul class=\"ap-clock-list\">{clocks}</ul></section>",
        e(t.s("book.heading", "Fittings by appointment.")),
        e(t.s(
            "book.lede",
            "Three salons, each with a fitting room, the dye book in cloth and a studio screen. Ask for a fitting, a made-to-measure consultation or a walkthrough of the studio."
        )),
        e(t.s("book.salons-title", "The salons")),
    );
    let _ = write!(
        out,
        "<section class=\"ap-week fx-wrap\" aria-labelledby=\"rmhf-week\"><h2 id=\"rmhf-week\" class=\"ap-h2\">{}</h2>\
         <table class=\"ap-table\"><caption class=\"ap-cap\">{}</caption><thead><tr><th scope=\"col\"><span class=\"ap-vh\">{}</span></th>\
         {heads}</tr></thead><tbody>{rows}</tbody></table></section>",
        e(t.s("book.week-title", "The week at a glance")),
        e(t.s("book.week-caption", "Opening hours, 24-hour clock, each on its own salon’s time.")),
        e(t.s("book.week-day", "Day")),
    );
    let field =
        |label: &str, control: &str| format!("<label class=\"ap-field\"><span>{}</span>{control}</label>", e(label));
    let _ = write!(
        out,
        "<section class=\"ap-book fx-wrap\" aria-labelledby=\"rmhf-book\"><div class=\"ap-book-intro\">\
         <h2 id=\"rmhf-book\" class=\"ap-h2\">{}</h2><p class=\"ap-body\">{}</p></div><div class=\"ap-paper\">\
         <form class=\"ap-form\" novalidate>{}{}{}<fieldset class=\"ap-field ap-set\"><legend>{}</legend>{kinds}</fieldset>{}{}\
         <button type=\"submit\" class=\"ap-btn\">{}</button></form></div></section></div>",
        e(t.s("book.form-title", "Request an appointment")),
        e(t.s("book.form-note-v2", "This form checks what you enter and confirms here. It sends nothing anywhere.")),
        field(t.s("book.name", "Your name"), "<input name=\"name\" required autocomplete=\"name\">"),
        field(t.s("book.email", "Email"), "<input name=\"email\" type=\"email\" required autocomplete=\"email\">"),
        field(t.s("book.salon", "Salon"), &format!("<select name=\"salon\">{options}</select>")),
        e(t.s("book.kind", "What it is for")),
        field(t.s("book.date", "Preferred date"), "<input name=\"date\" type=\"date\" required>"),
        field(
            t.s("book.notes", "Anything we should know (optional)"),
            "<textarea name=\"notes\" rows=\"3\"></textarea>"
        ),
        e(t.s("book.submit", "Write it in the book")),
    );
    out
}
