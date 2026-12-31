//! `lib/rebar-rutabaga/menu.ts`: the tasting menu as data. Only what is true about a course; every word about it is
//! the page's, keyed by [`Course::id`].

pub use super::prices::{JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK};

/// The hydrocolloid technique a course is built with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Technique {
    Direct,
    Reverse,
    FrozenReverse,
    FluidGel,
    Espuma,
    Aerogel,
}

impl Technique {
    /// The name the TypeScript has for it (class names, attributes and keys use it).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Reverse => "reverse",
            Self::FrozenReverse => "frozen-reverse",
            Self::FluidGel => "fluid-gel",
            Self::Espuma => "espuma",
            Self::Aerogel => "aerogel",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Course {
    /// Stable key fragment: the i18n key stem.
    pub id: &'static str,
    /// 1-based running order.
    pub no: u32,
    pub technique: Technique,
    /// Finished sphere diameter in millimetres.
    pub diameter_mm: i32,
    /// Serve temperature in degrees Celsius.
    pub temp_c: i32,
    /// Seconds in the bath; 0 for a course set by cold or folded.
    pub bath_sec: u32,
    /// The one on the sign.
    pub signature: bool,
}

const fn course(
    id: &'static str,
    no: u32,
    technique: Technique,
    diameter_mm: i32,
    temp_c: i32,
    bath_sec: u32,
) -> Course {
    Course { id, no, technique, diameter_mm, temp_c, bath_sec, signature: false }
}

pub const COURSES: [Course; 9] = [
    course("birch-caviar", 1, Technique::Direct, 2, 4, 45),
    course("rye-espuma", 2, Technique::Espuma, 26, 52, 90),
    course("oyster-reverse", 3, Technique::Reverse, 22, 10, 90),
    Course { signature: true, ..course("rutabaga-400", 4, Technique::Reverse, 38, 62, 180) },
    course("cod-nitro", 5, Technique::FrozenReverse, 30, 48, 20),
    course("marrow-pearls", 6, Technique::FluidGel, 6, 66, 0),
    course("reindeer-smoke", 7, Technique::Reverse, 34, 56, 120),
    course("cloudberry-frozen", 8, Technique::FrozenReverse, 28, 2, 180),
    course("gravel", 9, Technique::Aerogel, 8, 18, 0),
];

/// Millimetres of the smallest and largest sphere on the menu.
pub const MIN_DIAMETER_MM: i32 = 2;
pub const MAX_DIAMETER_MM: i32 = 38;

/// The serving-temperature axis of the thermometers and the plate, in degrees Celsius.
pub const TEMP_AXIS_C_MIN: i32 = -20;
pub const TEMP_AXIS_C_MAX: i32 = 70;

/// The course with this id.
pub fn by_id(id: &str) -> Option<&'static Course> {
    COURSES.iter().find(|course| course.id == id)
}
