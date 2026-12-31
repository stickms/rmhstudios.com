//! The wardrobe as far as the drawn plates and the pages need it (`lib/fashion/`): the collections and their looks,
//! each garment's thickness, places and dye, and the few outfit rules.

/// `lib/fashion/palette.ts`.
pub const SWATCHES: [&str; 12] =
    ["ink", "bone", "slate", "sand", "clay", "moss", "sky", "indigo", "plum", "rose", "ochre", "accent"];

/// `FIGURE_LIMITS.height` (`lib/fashion/figure.ts`), in metres.
pub const HEIGHT_MIN: f64 = 1.45;
pub const HEIGHT_MAX: f64 = 2.05;

#[derive(Clone, Copy)]
pub struct Figure {
    pub height: f64,
    pub build: f64,
    pub taper: f64,
}

/// `DEFAULT_FIGURE`.
pub const DEFAULT_FIGURE: Figure = Figure { height: 1.75, build: 0.5, taper: 0.5 };

#[derive(Clone, Copy)]
pub struct Garment {
    pub id: &'static str,
    /// The places on the body it claims, separated by spaces.
    pub slots: &'static str,
    /// Its thickness in metres.
    pub offset: f64,
    pub swatch: &'static str,
}

const fn g(id: &'static str, slots: &'static str, offset: f64, swatch: &'static str) -> Garment {
    Garment { id, slots, offset, swatch }
}

/// `GARMENTS` (`lib/fashion/garments.ts`), in its order.
pub const GARMENTS: [Garment; 49] = [
    g("cap", "head", 0.012, "ink"),
    g("beanie", "head", 0.016, "moss"),
    g("bucket-hat", "head", 0.014, "sand"),
    g("headband", "head", 0.01, "rose"),
    g("hood", "head", 0.03, "slate"),
    g("glasses", "eyes", 0.008, "ink"),
    g("sunglasses", "eyes", 0.008, "ink"),
    g("face-mask", "face", 0.01, "bone"),
    g("scarf", "neck", 0.028, "clay"),
    g("necklace", "neck", 0.012, "ochre"),
    g("chain", "neck", 0.012, "bone"),
    g("tank-top", "base", 0.01, "bone"),
    g("t-shirt", "base", 0.012, "bone"),
    g("long-sleeve-tee", "base", 0.012, "slate"),
    g("polo-shirt", "base", 0.013, "moss"),
    g("shirt", "base", 0.015, "sky"),
    g("blouse", "base", 0.015, "rose"),
    g("jumper", "mid", 0.026, "clay"),
    g("hoodie", "mid", 0.03, "slate"),
    g("cardigan", "mid", 0.028, "sand"),
    g("sweatshirt", "mid", 0.026, "plum"),
    g("jacket", "outer", 0.042, "ink"),
    g("blazer", "outer", 0.038, "indigo"),
    g("coat", "outer", 0.046, "clay"),
    g("parka", "outer", 0.055, "moss"),
    g("raincoat", "outer", 0.05, "ochre"),
    g("gilet", "outer", 0.04, "sand"),
    g("trousers", "legs", 0.016, "ink"),
    g("jeans", "legs", 0.018, "indigo"),
    g("joggers", "legs", 0.022, "slate"),
    g("shorts", "legs", 0.018, "sand"),
    g("skirt", "legs", 0.02, "plum"),
    g("leggings", "legs", 0.008, "ink"),
    g("dress", "base legs", 0.018, "rose"),
    g("jumpsuit", "base legs", 0.018, "moss"),
    g("socks", "socks", 0.006, "bone"),
    g("trainers", "feet", 0.016, "bone"),
    g("boots", "feet", 0.018, "clay"),
    g("dress-shoes", "feet", 0.012, "ink"),
    g("sandals", "feet", 0.008, "sand"),
    g("gloves", "hands", 0.008, "ink"),
    g("watch", "wrist", 0.01, "ochre"),
    g("bracelet", "wrist", 0.008, "bone"),
    g("belt", "waist", 0.02, "clay"),
    g("backpack", "bag", 0.06, "moss"),
    g("tote-bag", "bag", 0.05, "sand"),
    g("crossbody-bag", "bag", 0.045, "ink"),
    g("earrings", "ears", 0.006, "ochre"),
    g("ring", "fingers", 0.004, "ochre"),
];

pub fn garment(id: &str) -> Option<&'static Garment> {
    GARMENTS.iter().find(|g| g.id == id)
}

/// `Math.round`.
pub fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

/// A garment's thickness in millimetres.
pub fn mm(id: &str) -> u32 {
    round(garment(id).map_or(0.0, |g| g.offset) * 1000.0) as u32
}

#[derive(Clone)]
pub struct Outfit {
    pub figure: Figure,
    pub tone: &'static str,
    /// `(garment, swatch)`.
    pub worn: Vec<(&'static str, &'static str)>,
}

/// `defaultOutfit()` (`lib/fashion/wardrobe.ts`).
pub fn default_outfit() -> Outfit {
    Outfit {
        figure: DEFAULT_FIGURE,
        tone: "slate",
        worn: vec![("t-shirt", "bone"), ("jeans", "indigo"), ("trainers", "bone")],
    }
}

/// `PRESETS`.
pub const PRESETS: [(&str, &[&str]); 5] = [
    ("everyday", &["t-shirt", "jeans", "trainers"]),
    ("layered", &["long-sleeve-tee", "jumper", "jacket", "trousers", "boots", "beanie"]),
    ("formal", &["shirt", "blazer", "trousers", "dress-shoes", "watch"]),
    ("summer", &["tank-top", "shorts", "sandals", "sunglasses", "bucket-hat"]),
    ("winter", &["long-sleeve-tee", "jumper", "parka", "jeans", "boots", "scarf", "beanie", "gloves"]),
];

impl Outfit {
    /// Put a garment on, taking off whatever held any place it needs; wearing what is worn takes it off.
    pub fn wear(mut self, id: &str) -> Self {
        let Some(new) = garment(id) else { return self };
        if self.worn.iter().any(|(g, _)| *g == id) {
            self.worn.retain(|(g, _)| *g != id);
            return self;
        }
        self.worn.retain(|(worn, _)| {
            !garment(worn).is_some_and(|g| g.slots.split(' ').any(|s| new.slots.split(' ').any(|c| c == s)))
        });
        self.worn.push((new.id, new.swatch));
        self
    }

    pub fn dye(mut self, id: &str, swatch: &'static str) -> Self {
        for worn in self.worn.iter_mut().filter(|(g, _)| *g == id) {
            worn.1 = swatch;
        }
        self
    }

    /// Innermost first: sorted by thickness.
    pub fn layered(&self) -> Vec<(&'static str, &'static str, &'static Garment)> {
        let mut all: Vec<_> = self.worn.iter().filter_map(|&(id, s)| garment(id).map(|g| (id, s, g))).collect();
        all.sort_by(|a, b| a.2.offset.total_cmp(&b.2.offset));
        all
    }
}

pub struct Look {
    pub id: &'static str,
    figure: (f64, f64, f64),
    tone: &'static str,
    worn: &'static [(&'static str, &'static str)],
}

impl Look {
    pub fn outfit(&self) -> Outfit {
        let (height, build, taper) = self.figure;
        Outfit { figure: Figure { height, build, taper }, tone: self.tone, worn: self.worn.to_vec() }
    }

    pub fn height(&self) -> f64 {
        self.figure.0
    }
}

pub struct Collection {
    pub id: &'static str,
    pub looks: [Look; 4],
}

const fn l(
    id: &'static str,
    figure: (f64, f64, f64),
    tone: &'static str,
    worn: &'static [(&'static str, &'static str)],
) -> Look {
    Look { id, figure, tone, worn }
}

/// The look an id names.
pub fn find_look(id: &str) -> Option<&'static Look> {
    COLLECTIONS.iter().flat_map(|c| &c.looks).find(|l| l.id == id)
}

/// The outfit of a look. Every id asked for here is one of the table's.
pub fn outfit(look: &str) -> Outfit {
    let found = COLLECTIONS.iter().flat_map(|c| &c.looks).find(|l| l.id == look);
    found.unwrap_or(&COLLECTIONS[0].looks[0]).outfit()
}

/// `COLLECTIONS` (`lib/fashion/collections.ts`).
pub const COLLECTIONS: [Collection; 4] = [
    Collection {
        id: "galerie-des-glaces",
        looks: [
            l(
                "glaces-01",
                (1.7, 0.4, 0.6),
                "sand",
                &[
                    ("blouse", "bone"),
                    ("skirt", "rose"),
                    ("belt", "ochre"),
                    ("dress-shoes", "bone"),
                    ("earrings", "ochre"),
                    ("necklace", "ochre"),
                ],
            ),
            l(
                "glaces-02",
                (1.82, 0.5, 0.55),
                "clay",
                &[
                    ("shirt", "bone"),
                    ("blazer", "sky"),
                    ("trousers", "bone"),
                    ("dress-shoes", "ink"),
                    ("watch", "ochre"),
                    ("ring", "ochre"),
                ],
            ),
            l(
                "glaces-03",
                (1.66, 0.45, 0.5),
                "bone",
                &[
                    ("dress", "rose"),
                    ("cardigan", "bone"),
                    ("sandals", "bone"),
                    ("bracelet", "ochre"),
                    ("earrings", "ochre"),
                ],
            ),
            l(
                "glaces-04",
                (1.74, 0.5, 0.5),
                "ochre",
                &[
                    ("blouse", "sky"),
                    ("coat", "bone"),
                    ("skirt", "bone"),
                    ("boots", "ochre"),
                    ("gloves", "bone"),
                    ("earrings", "ochre"),
                ],
            ),
        ],
    },
    Collection {
        id: "petit-trianon",
        looks: [
            l(
                "trianon-01",
                (1.68, 0.45, 0.45),
                "sand",
                &[
                    ("dress", "bone"),
                    ("belt", "rose"),
                    ("sandals", "sand"),
                    ("bucket-hat", "sand"),
                    ("tote-bag", "moss"),
                ],
            ),
            l(
                "trianon-02",
                (1.8, 0.55, 0.5),
                "clay",
                &[("shirt", "bone"), ("gilet", "moss"), ("trousers", "sand"), ("boots", "clay"), ("scarf", "rose")],
            ),
            l(
                "trianon-03",
                (1.62, 0.4, 0.55),
                "bone",
                &[
                    ("t-shirt", "bone"),
                    ("cardigan", "rose"),
                    ("skirt", "sand"),
                    ("trainers", "bone"),
                    ("headband", "moss"),
                    ("crossbody-bag", "clay"),
                ],
            ),
            l(
                "trianon-04",
                (1.77, 0.5, 0.5),
                "ochre",
                &[
                    ("polo-shirt", "sky"),
                    ("shorts", "sand"),
                    ("socks", "bone"),
                    ("trainers", "bone"),
                    ("glasses", "ink"),
                    ("backpack", "moss"),
                ],
            ),
        ],
    },
    Collection {
        id: "fetes-de-nuit",
        looks: [
            l(
                "nuit-01",
                (1.72, 0.45, 0.6),
                "clay",
                &[
                    ("dress", "plum"),
                    ("coat", "ink"),
                    ("gloves", "ink"),
                    ("dress-shoes", "ink"),
                    ("earrings", "ochre"),
                    ("necklace", "ochre"),
                ],
            ),
            l(
                "nuit-02",
                (1.85, 0.55, 0.6),
                "sand",
                &[
                    ("shirt", "bone"),
                    ("blazer", "ink"),
                    ("trousers", "ink"),
                    ("dress-shoes", "ink"),
                    ("face-mask", "plum"),
                    ("ring", "ochre"),
                    ("watch", "ochre"),
                ],
            ),
            l(
                "nuit-03",
                (1.69, 0.4, 0.55),
                "ink",
                &[
                    ("jumpsuit", "indigo"),
                    ("belt", "ochre"),
                    ("bracelet", "ochre"),
                    ("earrings", "ochre"),
                    ("dress-shoes", "ink"),
                ],
            ),
            l(
                "nuit-04",
                (1.75, 0.5, 0.5),
                "slate",
                &[("blouse", "plum"), ("raincoat", "indigo"), ("skirt", "ink"), ("boots", "ink"), ("ring", "ochre")],
            ),
        ],
    },
    Collection {
        id: "orangerie",
        looks: [
            l(
                "orangerie-01",
                (1.78, 0.55, 0.5),
                "bone",
                &[
                    ("long-sleeve-tee", "bone"),
                    ("jumper", "ochre"),
                    ("parka", "moss"),
                    ("jeans", "indigo"),
                    ("boots", "clay"),
                    ("beanie", "ochre"),
                    ("scarf", "sand"),
                    ("gloves", "clay"),
                ],
            ),
            l(
                "orangerie-02",
                (1.7, 0.5, 0.45),
                "sand",
                &[
                    ("shirt", "sand"),
                    ("jumper", "bone"),
                    ("coat", "clay"),
                    ("trousers", "moss"),
                    ("dress-shoes", "clay"),
                    ("scarf", "ochre"),
                ],
            ),
            l(
                "orangerie-03",
                (1.64, 0.4, 0.5),
                "clay",
                &[
                    ("tank-top", "bone"),
                    ("jacket", "ochre"),
                    ("leggings", "ink"),
                    ("trainers", "bone"),
                    ("cap", "moss"),
                    ("chain", "ochre"),
                ],
            ),
            l(
                "orangerie-04",
                (1.88, 0.6, 0.55),
                "ochre",
                &[
                    ("long-sleeve-tee", "sand"),
                    ("gilet", "ochre"),
                    ("joggers", "moss"),
                    ("trainers", "sand"),
                    ("sunglasses", "ink"),
                    ("tote-bag", "sand"),
                ],
            ),
        ],
    },
];
