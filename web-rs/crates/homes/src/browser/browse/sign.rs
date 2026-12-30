//! The yard sign's lettering (`components/homes/submit/YardSign.tsx`), from what the form holds. The server writes it
//! first and the behaviour writes it again as the member types, so both compile this file.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Words {
    pub for_rent: String,
    pub for_sale: String,
    pub per_mo: String,
    pub studio: String,
    pub beds: String,
    pub baths: String,
    pub rooms_blank: String,
    pub place_blank: String,
    pub poster_blank: String,
}

#[derive(Default)]
pub struct Draft<'a> {
    pub rent: bool,
    pub price: &'a str,
    pub beds: &'a str,
    pub baths: &'a str,
    pub city: &'a str,
    pub state: &'a str,
    pub title: &'a str,
    pub poster: &'a str,
}

pub struct Sign {
    pub head: String,
    pub price: String,
    pub has_price: bool,
    pub mo: String,
    pub rooms: String,
    pub no_rooms: bool,
    pub place: String,
    pub title: String,
    pub poster: String,
    /// What a screen reader is told, which is the behaviour's to say.
    #[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
    pub said: String,
}

fn grouped(value: f64) -> String {
    let digits = (value.round().max(0.0) as u64).to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn sign(d: &Draft, w: &Words) -> Sign {
    let price = d.price.trim().parse::<f64>().ok().filter(|p| p.is_finite() && *p > 0.0);
    let head = if d.rent { &w.for_rent } else { &w.for_sale }.clone();
    let beds = match d.beds {
        "" => String::new(),
        "0" => w.studio.clone(),
        n => w.beds.replace("{{n}}", n),
    };
    let baths = if d.baths.is_empty() { String::new() } else { w.baths.replace("{{n}}", d.baths) };
    let join =
        |parts: &[&str], with: &str| parts.iter().copied().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(with);
    let rooms = join(&[&beds, &baths], " / ");
    let place = join(&[d.city, d.state], ", ");
    let money = price.map(|p| format!("${}", grouped(p)));
    let a_month = money.as_ref().map(|m| format!("{m}{}", if d.rent { " a month" } else { "" })).unwrap_or_default();
    let said = join(&[&head.to_lowercase(), &a_month, &beds, &baths, &place], ", ");
    let or = |text: String, blank: &str| if text.is_empty() { blank.to_owned() } else { text };
    Sign {
        head,
        has_price: money.is_some(),
        price: money.unwrap_or_else(|| "$ — — —".to_owned()),
        mo: if d.rent { w.per_mo.clone() } else { String::new() },
        no_rooms: rooms.is_empty(),
        rooms: or(rooms, &w.rooms_blank),
        place: or(place.to_uppercase(), &w.place_blank),
        title: d.title.trim().to_uppercase(),
        poster: or(d.poster.to_uppercase(), &w.poster_blank),
        said,
    }
}
