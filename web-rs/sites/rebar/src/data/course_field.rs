//! `lib/rebar-rutabaga/course-field.ts`: what is true and what is computed about each course's field notes.
//! The words are the course page's.

use std::f64::consts::PI;

#[derive(Clone, Copy)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

/// Verkstadsgatan, Göteborg.
pub const HOUSE: LatLon = LatLon { lat: 57.7089, lon: 11.9746 };

/// Mean Earth radius (IUGG), km.
const EARTH_KM: f64 = 6371.0088;

fn rad(degrees: f64) -> f64 {
    degrees * PI / 180.0
}

/// Great-circle distance in km, by the haversine formula.
pub fn great_circle_km(a: LatLon, b: LatLon) -> f64 {
    let d_lat = rad(b.lat - a.lat);
    let d_lon = rad(b.lon - a.lon);
    let h = (d_lat / 2.0).sin().powi(2) + rad(a.lat).cos() * rad(b.lat).cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * EARTH_KM * h.sqrt().min(1.0).asin()
}

/// Initial great-circle bearing from `a` to `b`, degrees clockwise from north, 0 to 360.
pub fn bearing_deg(a: LatLon, b: LatLon) -> f64 {
    let y = rad(b.lon - a.lon).sin() * rad(b.lat).cos();
    let x = rad(a.lat).cos() * rad(b.lat).sin() - rad(a.lat).sin() * rad(b.lat).cos() * rad(b.lon - a.lon).cos();
    (y.atan2(x) * 180.0 / PI + 360.0) % 360.0
}

/// The sixteen-point compass name of a bearing.
pub fn compass(deg: f64) -> &'static str {
    const NAMES: [&str; 16] =
        ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
    NAMES[(((deg % 360.0 + 360.0) % 360.0) / 22.5).round() as usize % 16]
}

/// Kilometres along a meridian per degree of latitude (mean).
pub const KM_PER_DEGREE_LAT: f64 = 111.195;

/// Whether `month` (1 to 12) is one of the months, and if not, how many months until the next one.
pub fn season_now(months: &[u32], month: u32) -> (bool, u32) {
    if months.contains(&month) {
        return (true, 0);
    }
    (1..=12).find(|k| months.contains(&((month - 1 + k) % 12 + 1))).map_or((false, 12), |k| (false, k))
}

/// One picture of a course's world.
#[derive(Clone, Copy)]
pub struct WorldPicture {
    pub name: &'static str,
    pub w: u32,
    pub h: u32,
    /// A cut-out floats on its own alpha; everything else is masked to a blob by the page.
    pub cut: bool,
    /// Written at one width only.
    pub single: bool,
    /// The small width it is written at (the large is twice it).
    pub base: u32,
}

#[derive(Clone, Copy)]
pub struct MuseumObject {
    /// The collection's own object page.
    pub url: &'static str,
    /// Small width and its height; the large file is twice the width.
    pub w: u32,
    pub h: u32,
    pub cut: bool,
}

pub struct CourseField {
    /// The producer the road distance is read from.
    pub producer: &'static str,
    /// The kitchen's road distance, `producers.ts`.
    pub road_km: u32,
    pub from: LatLon,
    /// The ingredient's months, 1 to 12.
    pub months: &'static [u32],
    pub pictures: &'static [WorldPicture],
    pub museum: MuseumObject,
}

pub struct CourseLayers {
    pub back: &'static [WorldPicture],
    pub papers: [&'static str; 2],
    pub more: &'static [WorldPicture],
}

const fn p(name: &'static str, w: u32, h: u32) -> WorldPicture {
    WorldPicture { name, w, h, cut: false, single: false, base: 320 }
}
const fn cut(name: &'static str, w: u32, h: u32) -> WorldPicture {
    WorldPicture { cut: true, ..p(name, w, h) }
}
const fn one(name: &'static str, w: u32, h: u32) -> WorldPicture {
    WorldPicture { single: true, ..p(name, w, h) }
}
const fn b(name: &'static str, w: u32, h: u32) -> WorldPicture {
    WorldPicture { base: 640, ..p(name, w, h) }
}
const fn c(name: &'static str, w: u32, h: u32) -> WorldPicture {
    WorldPicture { cut: true, single: true, ..p(name, w, h) }
}

/// `COURSE_FIELD[id]`; `id` is one of the nine.
pub fn field(id: &str) -> &'static CourseField {
    match id {
        "birch-caviar" => {
            const {
                &CourseField {
                    producer: "birch",
                    road_km: 45,
                    from: LatLon { lat: 57.9303, lon: 12.5334 },
                    months: &[4],
                    pictures: &[
                        cut("birch", 320, 555),
                        p("sturgeon", 320, 164),
                        cut("beetle", 320, 359),
                        p("aurora", 320, 374),
                        p("ice", 320, 300),
                        cut("spoon", 320, 1232),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/327551",
                        w: 400,
                        h: 534,
                        cut: true,
                    },
                }
            }
        }
        "rye-espuma" => {
            const {
                &CourseField {
                    producer: "rye",
                    road_km: 110,
                    from: LatLon { lat: 58.25, lon: 13.35 },
                    months: &[9, 10],
                    pictures: &[
                        p("bubbles", 320, 258),
                        cut("churn", 320, 328),
                        p("nebula", 320, 387),
                        p("windmill", 320, 328),
                        cut("stamp", 320, 286),
                        p("churner", 320, 435),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/435809",
                        w: 480,
                        h: 354,
                        cut: false,
                    },
                }
            }
        }
        "oyster-reverse" => {
            const {
                &CourseField {
                    producer: "oyster",
                    road_km: 150,
                    from: LatLon { lat: 58.6913, lon: 11.2525 },
                    months: &[10, 11, 12, 1, 2, 3, 4],
                    pictures: &[
                        p("wave", 320, 284),
                        p("jelly", 320, 222),
                        cut("oyster", 320, 291),
                        cut("nautilus", 320, 421),
                        p("lighthouse", 320, 605),
                        p("glint", 320, 178),
                        cut("plate", 320, 240),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/436636",
                        w: 400,
                        h: 524,
                        cut: false,
                    },
                }
            }
        }
        "rutabaga-400" => {
            const {
                &CourseField {
                    producer: "swede",
                    road_km: 75,
                    from: LatLon { lat: 57.1056, lon: 12.2508 },
                    months: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
                    pictures: &[
                        cut("salt", 320, 303),
                        cut("astrolabe", 320, 427),
                        cut("ox", 320, 213),
                        cut("saltcellar", 320, 253),
                        p("flare", 320, 540),
                        p("calendar", 320, 480),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/50327",
                        w: 400,
                        h: 300,
                        cut: true,
                    },
                }
            }
        }
        "cod-nitro" => {
            const {
                &CourseField {
                    producer: "cod",
                    road_km: 2,
                    from: LatLon { lat: 57.7089, lon: 11.9443 },
                    months: &[1, 2, 3, 4, 5],
                    pictures: &[
                        cut("cod", 320, 139),
                        p("codcard", 320, 138),
                        cut("netsuke", 320, 213),
                        cut("netsuke2", 320, 213),
                        one("pluto", 320, 324),
                        cut("gull", 320, 436),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/12747",
                        w: 480,
                        h: 324,
                        cut: false,
                    },
                }
            }
        }
        "marrow-pearls" => {
            const {
                &CourseField {
                    producer: "marrow",
                    road_km: 90,
                    from: LatLon { lat: 57.056, lon: 12.54 },
                    months: &[8, 9],
                    pictures: &[
                        cut("lingon", 320, 515),
                        p("flayed", 320, 369),
                        p("lingonstudy", 320, 427),
                        cut("jujube", 320, 279),
                        p("skeletons", 320, 292),
                        p("mars", 320, 358),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/210295",
                        w: 400,
                        h: 182,
                        cut: true,
                    },
                }
            }
        }
        "reindeer-smoke" => {
            const {
                &CourseField {
                    producer: "reindeer",
                    road_km: 1100,
                    from: LatLon { lat: 67.05, lon: 17.55 },
                    months: &[9, 10, 11, 12],
                    pictures: &[
                        p("reindeer", 320, 182),
                        cut("juniper", 320, 593),
                        p("firemen", 320, 203),
                        p("volcano", 320, 427),
                        cut("sled", 320, 236),
                        cut("agni", 320, 697),
                        cut("flamepot", 320, 367),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/409881",
                        w: 360,
                        h: 631,
                        cut: false,
                    },
                }
            }
        }
        "cloudberry-frozen" => {
            const {
                &CourseField {
                    producer: "cloud",
                    road_km: 1000,
                    from: LatLon { lat: 65.6, lon: 20.3 },
                    months: &[8, 9],
                    pictures: &[
                        cut("cloud", 320, 498),
                        p("snow", 320, 304),
                        one("seaice", 320, 192),
                        cut("goggles", 320, 250),
                        p("sledge", 320, 216),
                        p("aurora", 320, 549),
                    ],
                    museum: MuseumObject { url: "https://clevelandart.org/art/1942.1321", w: 480, h: 313, cut: false },
                }
            }
        }
        _ => {
            const {
                &CourseField {
                    producer: "beer",
                    road_km: 30,
                    from: LatLon { lat: 57.7089, lon: 11.9746 },
                    months: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
                    pictures: &[
                        p("aerogel", 320, 296),
                        p("mars", 320, 283),
                        cut("cacao", 320, 466),
                        cut("jasper", 320, 400),
                        cut("coffeepot", 320, 427),
                        cut("amethyst", 320, 322),
                        cut("service", 320, 240),
                    ],
                    museum: MuseumObject {
                        url: "https://www.metmuseum.org/art/collection/search/199382",
                        w: 400,
                        h: 468,
                        cut: true,
                    },
                }
            }
        }
    }
}

/// `COURSE_LAYERS[id]`.
pub fn layers(id: &str) -> &'static CourseLayers {
    match id {
        "birch-caviar" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 683), b("bg2", 640, 508), b("bg3", 640, 704)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        c("netsukeseal", 360, 240),
                        c("bluebottle", 360, 540),
                        c("snuffbook", 360, 215),
                        p("skating", 320, 228),
                        c("watch", 360, 336),
                        p("kingfisher", 320, 569),
                        c("bishop", 360, 590),
                        c("fishhead", 360, 240),
                        p("plovers", 320, 212),
                        p("akabane", 320, 213),
                    ],
                }
            }
        }
        "rye-espuma" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 269), b("bg2", 640, 451), b("bg3", 640, 265)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        p("loaf", 320, 270),
                        c("buttermold", 360, 443),
                        p("sickle", 320, 541),
                        p("soapboy", 320, 290),
                        c("cow", 360, 250),
                        c("clock", 360, 458),
                        c("trumpet", 360, 270),
                        p("whisk", 320, 621),
                        p("harvest", 320, 254),
                        p("breadprint", 320, 176),
                    ],
                }
            }
        }
        "oyster-reverse" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 446), b("bg2", 640, 372), b("bg3", 640, 477)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        c("oysterplate", 360, 270),
                        c("crab", 360, 184),
                        p("ship", 320, 421),
                        p("seaweed", 320, 425),
                        c("anchor", 360, 199),
                        c("conch", 360, 540),
                        c("nautcup", 360, 470),
                        p("omori", 320, 221),
                        p("stowing", 320, 203),
                        c("horn", 360, 297),
                    ],
                }
            }
        }
        "rutabaga-400" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 375), b("bg2", 640, 416), b("bg3", 640, 501)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        p("scraper", 320, 369),
                        p("wasp", 320, 216),
                        p("vanitas", 320, 241),
                        c("picklejar", 360, 480),
                        p("rockcrystal", 320, 441),
                        c("turnipdish", 360, 270),
                        c("globetable", 360, 565),
                        c("candlestick", 360, 451),
                        c("tureen", 360, 330),
                        p("digger", 320, 389),
                    ],
                }
            }
        }
        "cod-nitro" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 509), b("bg2", 640, 307), b("bg3", 640, 396)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        p("bass", 320, 213),
                        c("bronzehook", 360, 360),
                        c("lobstercup", 360, 415),
                        c("sake", 360, 480),
                        p("thermo", 320, 362),
                        p("lobsterpots", 320, 170),
                        c("hook", 360, 386),
                        p("hucksters", 320, 247),
                        c("riceserver", 360, 270),
                        p("pipe", 320, 357),
                    ],
                }
            }
        }
        "marrow-pearls" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 945), b("bg2", 640, 393), b("bg3", 640, 406)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        p("skull", 320, 435),
                        c("cowamulet", 360, 298),
                        c("bonecarving", 360, 480),
                        c("dragonjar", 360, 421),
                        c("redring", 360, 372),
                        c("marrowspoon", 360, 110),
                        c("berrybowl", 360, 288),
                        p("cherrygirl", 320, 377),
                        p("cowcalf", 320, 213),
                        c("bracelet", 360, 284),
                    ],
                }
            }
        }
        "reindeer-smoke" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 528), b("bg2", 640, 295), b("bg3", 640, 480)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        p("deermandala", 320, 558),
                        p("eskimosled", 320, 192),
                        c("sheath", 360, 480),
                        p("wolf", 320, 222),
                        c("firescreen", 360, 448),
                        p("prairie", 320, 231),
                        c("toysled", 360, 195),
                        p("daruma", 320, 454),
                        c("sheath2", 360, 257),
                        p("snowtree", 320, 383),
                    ],
                }
            }
        }
        "cloudberry-frozen" => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 342), b("bg2", 640, 467), b("bg3", 640, 766)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        c("skates", 360, 162),
                        c("icecream", 360, 242),
                        p("polarbear", 320, 248),
                        c("jampots", 360, 200),
                        c("burden", 360, 270),
                        c("mitten", 360, 240),
                        c("vulture", 360, 466),
                        c("amber", 360, 389),
                        p("coin", 320, 320),
                        c("wedding", 360, 272),
                    ],
                }
            }
        }
        _ => {
            const {
                &CourseLayers {
                    back: &[b("bg1", 640, 397), b("bg2", 640, 510), b("bg3", 640, 416)],
                    papers: ["paper1", "paper2"],
                    more: &[
                        c("chocpot", 360, 409),
                        c("chocjar", 360, 385),
                        c("cacaoservice", 360, 270),
                        c("teacups", 360, 237),
                        c("pebble", 360, 367),
                        p("pebble2", 320, 372),
                        c("bottle", 360, 593),
                        c("fossilpot", 360, 360),
                        c("grinder", 360, 240),
                        p("monuments", 320, 229),
                    ],
                }
            }
        }
    }
}

/// Where a course's pictures are served from.
pub fn picture_src(id: &str, name: &str, w: u32, single: bool) -> String {
    if single {
        format!("/rebar-rutabaga/collage/course/{id}/{name}.webp")
    } else {
        format!("/rebar-rutabaga/collage/course/{id}/{name}-{w}.webp")
    }
}

/// The gravel's beans: the nearest a cacao bean can have started is this far south, along the meridian.
pub fn km_to_cacao_belt() -> i64 {
    ((HOUSE.lat - 20.0) * KM_PER_DEGREE_LAT).round() as i64
}
