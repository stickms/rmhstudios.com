//! How Node's `Intl` writes what the restaurant's pages format, in the languages the site has: kronor, a number with
//! at most one decimal, and "Wednesday 18 March". Read off Node 22; the tests hold them to it.

/// Groups the digits of a whole number: by threes, Hindi by three and then twos.
fn grouped(code: &str, n: u64) -> String {
    let digits = n.to_string();
    let (mark, at_least) = match code {
        "es" => (".", 5),
        "pt" => (".", 4),
        "fr" => ("\u{202f}", 4),
        "ru" => ("\u{a0}", 4),
        _ => (",", 4),
    };
    if digits.len() < at_least {
        return digits;
    }
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        let left = digits.len() - at;
        let breaks = at > 0
            && if code == "hi" { left == 3 || (left > 3 && !left.is_multiple_of(2)) } else { left.is_multiple_of(3) };
        if breaks {
            out.push_str(mark);
        }
        out.push(digit);
    }
    out
}

/// `Intl.NumberFormat(code, { style: 'currency', currency: 'SEK', maximumFractionDigits: 0 })`.
pub fn kronor(code: &str, amount: i64) -> String {
    let number = grouped(code, amount.unsigned_abs());
    let minus = if amount < 0 { "-" } else { "" };
    match code {
        "ar" => {
            let mark = if amount < 0 { "\u{200e}" } else { "" };
            format!("\u{200f}{mark}{minus}{number}\u{a0}SEK")
        }
        "es" | "fr" | "ru" => format!("{minus}{number}\u{a0}SEK"),
        _ => format!("{minus}SEK\u{a0}{number}"),
    }
}

/// `Intl.NumberFormat(code, { maximumFractionDigits: 1 })`, of a number that is not negative.
pub fn one_decimal(code: &str, value: f64) -> String {
    let tenths = (value * 10.0).round() as u64;
    let mut out = grouped(code, tenths / 10);
    if !tenths.is_multiple_of(10) {
        out.push(if matches!(code, "es" | "fr" | "pt" | "ru") { ',' } else { '.' });
        out.push_str(&(tenths % 10).to_string());
    }
    out
}

/// `day_name` as `Intl` writes it for the bare language tag: American order for `en`.
pub fn day_name_plain(code: &str, dow: u32, day: u32, month: u32) -> String {
    if code != "en" {
        return day_name(code, dow, day, month);
    }
    let british = day_name(code, dow, day, month);
    let mut parts = british.split(' ');
    let (weekday, date, month) = (parts.next(), parts.next(), parts.next());
    format!("{}, {} {}", weekday.unwrap_or_default(), month.unwrap_or_default(), date.unwrap_or_default())
}

/// Weekday, day and month of a date (weekday long, day numeric, month long; British order for English).
/// `dow` is 0 for Sunday, `month` 1 to 12.
pub fn day_name(code: &str, dow: u32, day: u32, month: u32) -> String {
    let (pattern, weekdays, months): (&str, [&str; 7], [&str; 12]) = match code {
        "zh" => (
            "{m}月{d}日{w}",
            ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"],
            ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"],
        ),
        "ar" => (
            "{w}، {d} {m}",
            ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
            [
                "يناير",
                "فبراير",
                "مارس",
                "أبريل",
                "مايو",
                "يونيو",
                "يوليو",
                "أغسطس",
                "سبتمبر",
                "أكتوبر",
                "نوفمبر",
                "ديسمبر",
            ],
        ),
        "hi" => (
            "{w}, {d} {m}",
            ["रविवार", "सोमवार", "मंगलवार", "बुधवार", "गुरुवार", "शुक्रवार", "शनिवार"],
            ["जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून", "जुलाई", "अगस्त", "सितंबर", "अक्टूबर", "नवंबर", "दिसंबर"],
        ),
        "es" => (
            "{w}, {d} de {m}",
            ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
            [
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre",
            ],
        ),
        "fr" => (
            "{w} {d} {m}",
            ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
            [
                "janvier",
                "février",
                "mars",
                "avril",
                "mai",
                "juin",
                "juillet",
                "août",
                "septembre",
                "octobre",
                "novembre",
                "décembre",
            ],
        ),
        "pt" => (
            "{w}, {d} de {m}",
            ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"],
            [
                "janeiro",
                "fevereiro",
                "março",
                "abril",
                "maio",
                "junho",
                "julho",
                "agosto",
                "setembro",
                "outubro",
                "novembro",
                "dezembro",
            ],
        ),
        "ru" => (
            "{w}, {d} {m}",
            ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"],
            [
                "января",
                "февраля",
                "марта",
                "апреля",
                "мая",
                "июня",
                "июля",
                "августа",
                "сентября",
                "октября",
                "ноября",
                "декабря",
            ],
        ),
        "ja" => (
            "{m}月{d}日{w}",
            ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"],
            ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"],
        ),
        _ => (
            "{w} {d} {m}",
            ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
            [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
        ),
    };
    pattern
        .replace("{w}", weekdays[(dow % 7) as usize])
        .replace("{m}", months[(month.clamp(1, 12) - 1) as usize])
        .replace("{d}", &day.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kronor_as_node_writes_it() {
        assert_eq!(kronor("en", 1450), "SEK\u{a0}1,450");
        assert_eq!(kronor("zh", 950), "SEK\u{a0}950");
        assert_eq!(kronor("ar", 1450), "\u{200f}1,450\u{a0}SEK");
        assert_eq!(kronor("ar", -1450), "\u{200f}\u{200e}-1,450\u{a0}SEK");
        assert_eq!(kronor("hi", 1_234_567), "SEK\u{a0}12,34,567");
        assert_eq!(kronor("es", 1450), "1450\u{a0}SEK");
        assert_eq!(kronor("es", 14_500), "14.500\u{a0}SEK");
        assert_eq!(kronor("fr", 1450), "1\u{202f}450\u{a0}SEK");
        assert_eq!(kronor("pt", 1450), "SEK\u{a0}1.450");
        assert_eq!(kronor("ru", 1450), "1\u{a0}450\u{a0}SEK");
        assert_eq!(kronor("ja", 0), "SEK\u{a0}0");
    }

    #[test]
    fn numbers_and_days_as_node_writes_them() {
        assert_eq!(one_decimal("en", 90.1), "90.1");
        assert_eq!(one_decimal("fr", 12_345.6), "12\u{202f}345,6");
        assert_eq!(day_name("en", 3, 13, 1), "Wednesday 13 January");
        assert_eq!(day_name_plain("en", 3, 13, 1), "Wednesday, January 13");
        assert_eq!(day_name("zh", 3, 13, 1), "1月13日星期三");
        assert_eq!(day_name("es", 3, 13, 1), "miércoles, 13 de enero");
    }
}
