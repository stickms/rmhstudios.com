//! `lib/toolbox/{health,home,paper,recipe}.ts`.

use super::super::js_space;

/// `Math.round`.
pub fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

pub fn pounds_to_kg(lb: f64) -> f64 {
    lb * 0.453_592_37
}

pub fn inches_to_cm(inches: f64) -> f64 {
    inches * 2.54
}

pub fn bmi(kg: f64, cm: f64) -> f64 {
    let m = cm / 100.0;
    kg / (m * m)
}

/// 0 underweight, 1 healthy, 2 overweight, 3 obese.
pub fn bmi_category(value: f64) -> usize {
    [18.5, 25.0, 30.0].iter().filter(|&&edge| value >= edge).count()
}

pub fn healthy_range(cm: f64) -> (f64, f64) {
    let m2 = (cm / 100.0).powi(2);
    (18.5 * m2, 24.9 * m2)
}

pub fn bmr(male: bool, kg: f64, cm: f64, age: f64) -> f64 {
    10.0 * kg + 6.25 * cm - 5.0 * age + if male { 5.0 } else { -161.0 }
}

pub fn activity_factor(activity: &str) -> f64 {
    match activity {
        "sedentary" => 1.2,
        "moderate" => 1.55,
        "active" => 1.725,
        "very-active" => 1.9,
        _ => 1.375,
    }
}

/// A month's payment on a loan; NaN when it has no months.
pub fn payment(principal: f64, rate: f64, years: f64) -> f64 {
    let n = round(years * 12.0);
    if n <= 0.0 {
        return f64::NAN;
    }
    let r = rate / 100.0 / 12.0;
    if r == 0.0 {
        return principal / n;
    }
    (principal * r) / (1.0 - (1.0 + r).powf(-n))
}

pub struct Afford {
    pub max_payment: f64,
    pub max_loan: f64,
    pub max_price: f64,
    /// Housing at 28% of income is what holds it, not all debt at 36%.
    pub front: bool,
}

/// What a home may cost: `[income, debts, rate, years, down, tax, insurance]`.
pub fn affordability(v: [f64; 7]) -> Afford {
    let [income, debts, rate, years, down, tax, insurance] = v;
    let gross = income / 12.0;
    let front = gross * 28.0 / 100.0;
    let back = gross * 36.0 / 100.0 - debts;
    let max_payment = js_max(0.0, js_min(front, back));
    let k = payment(1.0, rate, years);
    let t = tax / 100.0 / 12.0;
    let loan = (max_payment - insurance - down * t) / (k + t);
    let max_loan = js_max(0.0, loan);
    Afford {
        max_payment,
        max_loan,
        max_price: if max_loan > 0.0 { max_loan + down } else { 0.0 },
        front: front <= back,
    }
}

/// `Math.min`: NaN if either is.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

pub struct RentBuy {
    /// What each year leaves the buyer and the renter with.
    pub years: Vec<(f64, f64)>,
    pub break_even: Option<usize>,
    pub monthly_ownership: f64,
}

/// `[price, down %, rate, loan years, tax %, insurance, appreciation %, rent, return %]` over `horizon` years, with
/// 1% upkeep, 3% to buy, 6% to sell and 3% rent increases.
pub fn rent_vs_buy(v: [f64; 9], horizon: usize) -> RentBuy {
    let [price, down_pct, rate, loan_years, tax, insurance, appreciation, monthly_rent, invest] = v;
    let down = price * down_pct / 100.0;
    let loan = price - down;
    let closing = price * 3.0 / 100.0;
    let pmt = payment(loan, rate, loan_years);
    let monthly_rate = rate / 100.0 / 12.0;
    let invest_rate = (1.0 + invest / 100.0).powf(1.0 / 12.0) - 1.0;
    let growth = (1.0 + appreciation / 100.0).powf(1.0 / 12.0) - 1.0;
    let (mut balance, mut value, mut invested, mut rent) = (loan, price, down + closing, monthly_rent);
    let mut out = RentBuy { years: Vec::new(), break_even: None, monthly_ownership: 0.0 };
    for month in 1..=horizon * 12 {
        let interest = balance * monthly_rate;
        let paid = js_min(balance, pmt - interest);
        balance -= paid;
        value *= 1.0 + growth;
        let own = pmt + value * tax / 100.0 / 12.0 + value * 1.0 / 100.0 / 12.0 + insurance;
        if month == 1 {
            out.monthly_ownership = own;
        }
        invested = invested * (1.0 + invest_rate) + (own - rent);
        if month % 12 == 0 {
            rent *= 1.0 + 3.0 / 100.0;
            let worth = value * (1.0 - 6.0 / 100.0) - balance;
            out.years.push((worth, invested));
            if out.break_even.is_none() && worth >= invested {
                out.break_even = Some(month / 12);
            }
        }
    }
    out
}

/// Each size and its width and height in millimetres.
pub const PAPER_SIZES: [(&str, f64, f64); 14] = [
    ("A0", 841.0, 1189.0),
    ("A1", 594.0, 841.0),
    ("A2", 420.0, 594.0),
    ("A3", 297.0, 420.0),
    ("A4", 210.0, 297.0),
    ("A5", 148.0, 210.0),
    ("A6", 105.0, 148.0),
    ("A7", 74.0, 105.0),
    ("B4", 250.0, 353.0),
    ("B5", 176.0, 250.0),
    ("Letter", 215.9, 279.4),
    ("Legal", 215.9, 355.6),
    ("Tabloid", 279.4, 431.8),
    ("Executive", 184.15, 266.7),
];

pub fn mm_to_inches(mm: f64) -> f64 {
    mm / 25.4
}

pub fn mm_to_pixels(mm: f64, dpi: f64) -> f64 {
    round(mm / 25.4 * dpi)
}

fn gcd(a: f64, b: f64) -> f64 {
    let (mut a, mut b) = (a, b);
    while b != 0.0 {
        (a, b) = (b, a % b);
    }
    a
}

pub fn aspect_ratio(width: f64, height: f64) -> Option<(f64, f64)> {
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return None;
    }
    let whole = width.fract() == 0.0 && height.fract() == 0.0;
    let exact = || {
        let g = gcd(width, height);
        (width / g, height / g)
    };
    if whole {
        let (w, h) = exact();
        if w <= 50.0 && h <= 50.0 {
            return Some((w, h));
        }
    }
    let target = width / height;
    for d in 1..=20 {
        let d = f64::from(d);
        let n = round(target * d);
        if n > 0.0 && (n / d - target).abs() / target <= 0.01 {
            let g = gcd(n, d);
            return Some((n / g, d / g));
        }
    }
    whole.then(exact)
}

/// The quantity a recipe line's number names: `2`, `1.5`, `1/2`, `1 1/2`, `1½`.
pub fn parse_quantity(text: &str) -> Option<f64> {
    let s = text.trim_matches(js_space);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let decimal = |s: &str| match s.split_once('.') {
        Some((a, b)) => digits(a) && digits(b),
        None => digits(s),
    };
    let number = |s: &str| s.parse::<f64>().ok();
    if let Some((top, bottom)) = s.split_once('/') {
        let bottom = digits(bottom).then(|| number(bottom))??;
        let (whole, top) = match top.rfind(js_space) {
            Some(at) => (Some(top[..at].trim_end_matches(js_space)), top[at..].trim_start_matches(js_space)),
            None => (None, top),
        };
        let top = digits(top).then(|| number(top))??;
        return match whole {
            Some(whole) => Some(digits(whole).then(|| number(whole))?? + top / bottom),
            None => (bottom != 0.0).then_some(top / bottom),
        };
    }
    let last = s.chars().next_back()?;
    let vulgar = [
        ('¼', 0.25),
        ('½', 0.5),
        ('¾', 0.75),
        ('⅓', 1.0 / 3.0),
        ('⅔', 2.0 / 3.0),
        ('⅛', 0.125),
        ('⅜', 0.375),
        ('⅝', 0.625),
        ('⅞', 0.875),
    ];
    if let Some((_, part)) = vulgar.iter().find(|(c, _)| *c == last) {
        let whole = s[..s.len() - last.len_utf8()].trim_end_matches(js_space);
        return match whole {
            "" => Some(*part),
            _ => Some(decimal(whole).then(|| number(whole))?? + part),
        };
    }
    decimal(s).then(|| number(s))?
}

/// A quantity as a cook writes it.
pub fn format_quantity(n: f64) -> String {
    if !n.is_finite() || n < 0.0 {
        return match n {
            n if n.is_nan() => "NaN".to_owned(),
            n if n > 0.0 => "Infinity".to_owned(),
            f64::NEG_INFINITY => "-Infinity".to_owned(),
            n => n.to_string(),
        };
    }
    let whole = n.floor();
    let frac = n - whole;
    let nice = [
        (0.0, ""),
        (0.125, "1/8"),
        (0.25, "1/4"),
        (1.0 / 3.0, "1/3"),
        (0.375, "3/8"),
        (0.5, "1/2"),
        (0.625, "5/8"),
        (2.0 / 3.0, "2/3"),
        (0.75, "3/4"),
        (0.875, "7/8"),
        (1.0, ""),
    ];
    let mut best = nice[0];
    for candidate in nice {
        if (candidate.0 - frac).abs() < (best.0 - frac).abs() {
            best = candidate;
        }
    }
    if (best.0 - frac).abs() <= 0.02 {
        let w = whole + if best.0 == 1.0 { 1.0 } else { 0.0 };
        return match best.1 {
            "" => w.to_string(),
            label if w == 0.0 => label.to_owned(),
            label => format!("{w} {label}"),
        };
    }
    let places = if n < 10.0 { 2 } else { 1 };
    format!("{n:.places$}").parse::<f64>().map(|n| n.to_string()).unwrap_or_default()
}
