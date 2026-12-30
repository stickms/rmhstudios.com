//! Placeholder text and made-up records (`lib/toolbox/lorem.ts`). `rand` is `Math.random`'s kind: 0 up to 1.

const WORDS: &str = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua enim ad minim veniam quis nostrud exercitation ullamco laboris nisi aliquip ex ea commodo consequat duis aute irure in reprehenderit voluptate velit esse cillum fugiat nulla pariatur excepteur sint occaecat cupidatat non proident sunt culpa qui officia deserunt mollit anim id est laborum";
const FIRST: &str = "Ada,Grace,Alan,Linus,Margaret,Dennis,Barbara,Ken,Radia,Tim,Hedy,Claude,Katherine,Donald,Sophie,Vint,Edsger,Frances,Guido,Yukihiro,Anita,Bjarne,Lynn,Mae,Niklaus,Shafi,Jean,Ole,Maya,Omar";
const LAST: &str = "Lovelace,Hopper,Turing,Torvalds,Hamilton,Ritchie,Liskov,Thompson,Perlman,Berners-Lee,Lamarr,Shannon,Johnson,Knuth,Wilson,Cerf,Dijkstra,Allen,van Rossum,Matsumoto,Borg,Stroustrup,Conway,Jemison,Wirth,Goldwasser,Sammet,Dahl,Angelou,Khan";
const COMPANY: &str = "Northwind,Acme,Globex,Initech,Umbrella,Hooli,Stark,Wayne,Cyberdyne,Tyrell,Soylent,Vandelay,Pied Piper,Wonka,Oscorp";
const SUFFIX: &str = "Labs,Group,Systems,Works,Partners,Industries,Co,Studio";
const STREET: &str = "Oak,Maple,Cedar,Elm,Pine,Lake,Hill,Park,River,Sunset,Main,Church,Mill,Garden";
const KIND: &str = "Street,Avenue,Road,Lane,Drive,Court,Way";
const CITY: &str =
    "Springfield,Riverton,Fairview,Georgetown,Clinton,Salem,Madison,Franklin,Greenville,Bristol,Ashland,Oxford";
const COUNTRY: &str = "Canada,Germany,Japan,Brazil,Kenya,Norway,India,Mexico,Spain,Australia,Egypt,Chile";
const DOMAIN: &str = "example.com,example.org,example.net";

pub type Rand<'a> = &'a mut dyn FnMut() -> f64;

fn below(rand: Rand, n: usize) -> usize {
    (rand() * n as f64).floor() as usize
}

fn pick(list: &'static str, by: char, rand: Rand) -> &'static str {
    let at = below(rand, list.split(by).count());
    list.split(by).nth(at).unwrap_or_default()
}

fn words(count: usize, rand: Rand) -> Vec<String> {
    (0..count).map(|_| pick(WORDS, ' ', rand).to_owned()).collect()
}

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

fn sentence(rand: Rand) -> String {
    let length = 6 + below(rand, 12);
    let mut words = words(length, rand);
    if length > 9 {
        words[length / 2].push(',');
    }
    capital(&words.join(" ")) + "."
}

fn paragraph(rand: Rand) -> String {
    let n = 3 + below(rand, 4);
    (0..n).map(|_| sentence(rand)).collect::<Vec<_>>().join(" ")
}

const CLASSIC: [&str; 5] = ["lorem", "ipsum", "dolor", "sit", "amet"];

/// `unit` is `words`, `sentences` or `paragraphs`; 1 to 500 of them.
pub fn lorem(unit: &str, count: f64, classic: bool, rand: Rand) -> String {
    let n = count.floor().clamp(1.0, 500.0) as usize;
    if unit == "words" {
        let mut out = words(n, rand);
        if classic {
            out.splice(..n.min(5), CLASSIC[..n.min(5)].iter().map(|&w| w.to_owned()));
        }
        return out.join(" ");
    }
    let out = if unit == "sentences" {
        (0..n).map(|_| sentence(rand)).collect::<Vec<_>>().join(" ")
    } else {
        (0..n).map(|_| paragraph(rand)).collect::<Vec<_>>().join("\n\n")
    };
    if !classic {
        return out;
    }
    let mut words: Vec<String> = out.split(' ').map(str::to_owned).collect();
    let fifth = words.get(4).map_or("", String::as_str);
    let tail = fifth[fifth.trim_end_matches([',', '.']).len()..].to_owned();
    let end = words.len().min(5);
    words.splice(..end, ["Lorem", "ipsum", "dolor", "sit", "amet"].map(str::to_owned));
    words[4].push_str(&tail);
    words.join(" ")
}

pub const FIELDS: [&str; 13] = [
    "id",
    "firstName",
    "lastName",
    "fullName",
    "email",
    "phone",
    "company",
    "address",
    "city",
    "country",
    "date",
    "number",
    "boolean",
];

/// A made-up value: text, or a number or `true`/`false` written bare in JSON.
pub struct Cell {
    pub text: String,
    pub bare: bool,
}

fn hex(rand: Rand, n: usize) -> String {
    (0..n).map(|_| char::from_digit(below(rand, 16) as u32, 16).unwrap_or('0')).collect()
}

fn dotted(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_ascii_lowercase().chars() {
        if c.is_ascii_lowercase() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('.') {
            out.push('.');
        }
    }
    out.trim_end_matches('.').to_owned()
}

fn padded(n: i64, to: usize) -> String {
    let text = n.to_string();
    "0".repeat(to.saturating_sub(text.len())) + &text
}

/// `count` records (1 to 1000), each with the fields asked for, in that order.
pub fn records(count: f64, fields: &[&str], rand: Rand) -> Vec<Vec<Cell>> {
    let n = count.floor().clamp(1.0, 1000.0) as usize;
    (0..n)
        .map(|_| {
            let first = pick(FIRST, ',', rand);
            let last = pick(LAST, ',', rand);
            fields
                .iter()
                .map(|&field| {
                    let mut bare = false;
                    let text = match field {
                        "id" => {
                            let (a, b, c) = (hex(rand, 8), hex(rand, 4), hex(rand, 3));
                            let variant = ["8", "9", "a", "b"][below(rand, 4)];
                            let (d, e) = (hex(rand, 3), hex(rand, 12));
                            [a, b, "4".to_owned() + &c, variant.to_owned() + &d, e].join("-")
                        }
                        "firstName" => first.to_owned(),
                        "lastName" => last.to_owned(),
                        "fullName" => [first, " ", last].concat(),
                        "email" => {
                            let n = below(rand, 90) + 10;
                            let domain = pick(DOMAIN, ',', rand);
                            [&dotted(first), ".", &dotted(last), &n.to_string(), "@", domain].concat()
                        }
                        "phone" => {
                            let (a, b) = (below(rand, 900) + 100, below(rand, 9000) + 1000);
                            ["+1 555 ", &a.to_string(), " ", &b.to_string()].concat()
                        }
                        "company" => {
                            let name = pick(COMPANY, ',', rand);
                            [name, " ", pick(SUFFIX, ',', rand)].concat()
                        }
                        "address" => {
                            let number = (below(rand, 9000) + 100).to_string();
                            let street = pick(STREET, ',', rand);
                            [&number, " ", street, " ", pick(KIND, ',', rand)].concat()
                        }
                        "city" => pick(CITY, ',', rand).to_owned(),
                        "country" => pick(COUNTRY, ',', rand).to_owned(),
                        "date" => {
                            // 1 January 2015 up to 31 December 2026.
                            const FROM: f64 = 1_420_070_400_000.0;
                            const TO: f64 = 1_798_675_200_000.0;
                            let ms = FROM + (rand() * (TO - FROM)).floor();
                            let d = super::time::from_days((ms / 86_400_000.0).floor() as i64);
                            [padded(d.year, 4), padded(d.month, 2), padded(d.day, 2)].join("-")
                        }
                        "number" => {
                            bare = true;
                            below(rand, 10_000).to_string()
                        }
                        _ => {
                            bare = true;
                            (rand() < 0.5).to_string()
                        }
                    };
                    Cell { text, bare }
                })
                .collect()
        })
        .collect()
}
