//! The pictures, footnotes and catalogue of `HomePage.tsx`, as data.

use site_ui::i18n::T;

pub struct Pic {
    pub name: &'static str,
    /// Widths written by the recipe, smallest first.
    pub widths: &'static [u32],
    pub w: u32,
    pub h: u32,
    /// Already cut out (alpha): no mask needed.
    pub cut: bool,
}

const fn pic(name: &'static str, widths: &'static [u32], w: u32, h: u32, cut: bool) -> Pic {
    Pic { name, widths, w, h, cut }
}

pub const WAVE: Pic = pic("wave", &[640, 960, 1280], 1280, 959, false);
pub const BESSEMER: Pic = pic("bessemer", &[400, 800], 800, 1013, false);
pub const SLAG: Pic = pic("slag", &[320, 640], 640, 707, false);
pub const NAVET: Pic = pic("navet-jaune", &[260], 260, 456, true);
pub const EYE_RING: Pic = pic("eye-miniature", &[200, 400], 400, 440, true);
pub const EYE_PLATE: Pic = pic("eye-plate", &[480, 960], 960, 350, false);
pub const LADYBIRD: Pic = pic("ladybird", &[240, 480], 480, 273, true);
pub const STAG: Pic = pic("stag-beetle", &[260, 520], 520, 604, true);
pub const CARVED: Pic = pic("cabbage-beetle", &[260, 520], 520, 723, true);
pub const SECTION: Pic = pic("cabbage-section", &[360, 720], 720, 1113, false);
pub const INSECTS: Pic = pic("insects", &[480, 960], 960, 533, false);
pub const MARKET: Pic = pic("goteborg-market", &[320, 640], 640, 627, false);
pub const SCREEN: Pic = pic("four-seasons", &[480, 960], 960, 649, false);
pub const NAUTILUS: Pic = pic("nautilus", &[220, 440], 440, 599, true);
pub const OCTOPUS: Pic = pic("octopus", &[320, 640], 640, 782, false);
pub const CRYSTAL: Pic = pic("rock-crystal", &[180, 360], 360, 733, true);
pub const G_CELESTIAL: Pic = pic("bg-celestial", &[640, 1280], 1280, 1492, false);
pub const G_BOATS: Pic = pic("bg-boats", &[640, 1280], 1280, 988, false);
pub const G_LOCOMOTION: Pic = pic("bg-locomotion", &[640, 1280], 1280, 692, false);
pub const G_TRAINS: Pic = pic("bg-trains", &[640, 1280], 1280, 644, false);
pub const G_LOBSTERPOTS: Pic = pic("bg-lobsterpots", &[640, 1280], 1280, 510, false);
pub const G_MUSHROOMERS: Pic = pic("bg-mushroomers", &[640, 1280], 1280, 459, false);
pub const G_SAMPLER: Pic = pic("bg-sampler", &[640, 1280], 1280, 1524, false);
pub const G_INSECTS6: Pic = pic("bg-insects6", &[640, 1280], 1280, 823, false);
pub const G_ANATOMY: Pic = pic("bg-anatomy", &[640, 1280], 1280, 1918, false);
pub const G_NEEDLEWORK: Pic = pic("bg-needlework", &[640, 1280], 1280, 1040, false);
pub const G_MARBLED: Pic = pic("bg-marbled", &[640, 1280], 1280, 1707, false);
pub const G_LEDGER: Pic = pic("bg-ledger", &[640, 1280], 1280, 2027, false);
pub const G_CRAB: Pic = pic("bg-crab", &[640, 1280], 1280, 1280, false);
pub const G_SATURN: Pic = pic("bg-saturn", &[640, 1280], 1280, 469, false);
pub const SEAWEED: Pic = pic("seaweed", &[640, 1280], 1280, 1022, false);
pub const PLANTSPEC: Pic = pic("plantspec", &[640, 1280], 1280, 1561, false);
pub const BASS: Pic = pic("bass", &[640, 1280], 1280, 852, false);
pub const TEAPOT: Pic = pic("teapot", &[180, 360], 360, 258, true);
pub const CANDLESTICK: Pic = pic("candlestick", &[180, 360], 360, 540, true);
pub const CHAIR: Pic = pic("chair", &[180, 360], 360, 452, true);
pub const SCARAB: Pic = pic("scarab", &[180, 360], 360, 313, true);
pub const SPOON: Pic = pic("spoon", &[180, 360], 360, 480, true);
pub const HANDS: Pic = pic("hands", &[180, 360], 360, 246, true);
pub const LOBSTERCUP: Pic = pic("lobstercup", &[180, 360], 360, 415, false);
pub const DRAGONBOWL: Pic = pic("dragonbowl", &[180, 360], 360, 206, true);
pub const OYSTERPLATE: Pic = pic("oysterplate", &[180, 360], 360, 242, true);
pub const MIRROR: Pic = pic("mirror", &[180, 360], 360, 450, true);
pub const TORTOISE: Pic = pic("tortoise", &[180, 360], 360, 447, true);
pub const DOORKEY: Pic = pic("doorkey", &[180, 360], 360, 1286, true);
pub const SHRIKE: Pic = pic("shrike", &[360, 720], 720, 873, false);
pub const DUCK: Pic = pic("duck", &[360, 720], 720, 421, false);
pub const DEER: Pic = pic("deer", &[360, 720], 720, 443, false);
pub const RADISH: Pic = pic("radish", &[360, 720], 720, 955, false);
pub const MUSHROOMS: Pic = pic("mushrooms", &[360, 720], 720, 987, false);
pub const SPACEWALK: Pic = pic("spacewalk", &[360, 720], 720, 540, false);
pub const WATCH: Pic = pic("watch", &[360, 720], 720, 592, false);
pub const STEELWORKER: Pic = pic("steelworker", &[360, 720], 720, 979, false);
pub const WINEGLASS: Pic = pic("wineglass", &[360, 720], 720, 1270, false);

/// The footnotes under the page, by their number.
pub fn footnotes(t: T) -> [(u32, &'static str); 18] {
    [
        (5, t.s("home.max.note5", "Two stars. The first came in 2023, the second in 2025, and the inspector’s only note was about the chairs.")),
        (6, t.s("home.max.note6", "Wednesday to Saturday, doors at 17:15 and 20:30. Tuesdays the hall is booked for private dining; on Sunday and Monday it is dark. Closed all July, the week of midsummer and 22 December to 7 January.")),
        (7, t.s("home.max.note7", "The menu is 1,450 kronor a guest. The wine pairing is 950 more and the juice pairing 650.")),
        (8, t.s("home.max.note8", "The foundry cut and bent reinforcing bar from 1963 to 1998, thirty-five years, then stood empty for twenty-one before it opened as a dining room in 2021.")),
        (9, t.s("home.max.note9", "Spherification was documented by Unilever in the 1950s and taken into modern kitchens by Ferran and Albert Adrià’s team at El Bulli.")),
        (10, t.s("home.max.note10", "In direct spherification the skin keeps thickening inward until the whole ball is jelly, which is why a sphere is eaten at once. Reverse spheres keep for hours.")),
        (11, t.s("home.max.note11", "Diameters as served, across the sphere. The rail draws them at 3.78 screen pixels to the millimetre, the 96 dpi reference pixel, so on most screens they are life size.")),
        (12, t.s("home.max.note12", "Sizes of the bodies are mean diameters, twice the mean radius in NASA JPL’s tables of planets and satellites. Every pair agrees with its two spheres to within half a per cent. The pictures are not to scale with one another.")),
        (13, t.s("home.max.note13", "The hall measures thirty-one by fourteen metres under one crane rail, which carries nothing now.")),
        (14, t.s("home.max.note14", "Nine cooks for twenty-two guests is a cook for every two and a half chairs.")),
        (15, t.s("home.max.note15", "The oil store sits below the hall floor, where the foundry kept the oil for its bending machines.")),
        (16, t.s("home.max.note16", "Seatings at 17:30 and 20:45, each two hours and fifty minutes at the table.")),
        (17, t.s("home.max.note17", "So tables for March open on 1 January at 09:00 Stockholm time, and tables for April on 1 February.")),
        (18, t.s("home.max.note18", "Every picture on this page is in the public domain or is NASA media. Each is listed below with its maker and its museum.")),
        (19, t.s("home.max.note19", "Astronomical seasons, from the instants of the equinoxes and solstices by Jean Meeus’s formulas in Astronomical Algorithms, to within the hour.")),
        (20, t.s("home.max.note20", "Sunrise to sunset at Gustaf Adolfs torg, by the solar position method the US NOAA publishes, with the sun’s upper edge and refraction counted.")),
        (21, t.s("home.max.note21", "The Moon’s mean age since the new moon of 6 January 2000, over a mean month of 29.53 days. The real Moon can run half a day either side.")),
        (22, t.s("home.max.note22", "From Wikipedia’s articles Rutabaga and Kålrot, and Merriam-Webster for the first English use. The cross of cabbage and turnip is the Triangle of U, published by Woo Jang-choon in 1935.")),
    ]
}

/// One entry of the catalogue of pictures.
pub struct Item {
    pub src: String,
    pub srcset: Option<String>,
    pub w: u32,
    pub h: u32,
    pub cut: bool,
    pub text: &'static str,
}

const DIR: &str = "/rebar-rutabaga/collage/index";

pub fn src_of(p: &Pic, w: u32) -> String {
    if p.widths.len() > 1 { format!("{DIR}/{}-{w}.webp", p.name) } else { format!("{DIR}/{}.webp", p.name) }
}

pub fn srcset_of(p: &Pic) -> Option<String> {
    (p.widths.len() > 1)
        .then(|| p.widths.iter().map(|&w| format!("{} {w}w", src_of(p, w))).collect::<Vec<_>>().join(", "))
}

fn at(p: &Pic, text: &'static str) -> Item {
    Item { src: src_of(p, p.widths[0]), srcset: srcset_of(p), w: p.w, h: p.h, cut: p.cut, text }
}

fn file(src: &str, srcset: Option<&str>, w: u32, h: u32, text: &'static str) -> Item {
    Item { src: src.to_string(), srcset: srcset.map(str::to_string), w, h, cut: false, text }
}

pub fn catalogue(t: T) -> Vec<Item> {
    vec![
        at(&WAVE, t.s("home.max.picWave", "Katsushika Hokusai, Under the Wave off Kanagawa, woodblock print, about 1830 to 1832. The Metropolitan Museum of Art.")),
        at(&BESSEMER, t.s("home.max.picBessemer", "Alfred T. Palmer, a Bessemer converter blowing iron into steel, Republic Steel, Youngstown, Ohio, November 1941. Library of Congress.")),
        at(&SLAG, t.s("home.max.picSlag", "Alfred T. Palmer, slag run off an open-hearth furnace, Republic Steel, Youngstown. Library of Congress.")),
        at(&NAVET, t.s("home.max.picNavet", "Adolphe Millot, navet jaune, the yellow turnip, from the Larousse pour tous. Wikimedia Commons.")),
        at(&EYE_RING, t.s("home.max.picEyeRing", "A lover’s eye, a British eye miniature painted on ivory. The Metropolitan Museum of Art.")),
        at(&EYE_PLATE, t.s("home.max.picEyePlate", "Johann Georg Heck, plate 131 of the Iconographic Encyclopaedia, the anatomy of the eye. Wikimedia Commons.")),
        at(&LADYBIRD, t.s("home.max.picLadybird", "House of Fabergé, workmaster Mikhail Perkhin, ladybird pillbox in gold, enamel and diamonds, St Petersburg, 1896 to 1903. Cleveland Museum of Art.")),
        at(&STAG, t.s("home.max.picStag", "Pierre Joseph Redouté, A Stag Beetle, watercolour on vellum. The Metropolitan Museum of Art.")),
        at(&CARVED, t.s("home.max.picCarved", "Cabbage and Beetle, carved wood, China, Qing dynasty, mid-1700s. Cleveland Museum of Art.")),
        at(&SECTION, t.s("home.max.picSection", "Cross section of a red cabbage with a beetle and a caterpillar, from a French florilegium of 1608. Cleveland Museum of Art.")),
        at(&INSECTS, t.s("home.max.picInsects", "Johannes Bronckhorst, Studies of Insects, watercolour, the Netherlands, about 1665 to 1727. Cleveland Museum of Art.")),
        at(&MARKET, t.s("home.max.picMarket", "Keystone View Company, The central market at Gothenburg, Sweden, stereograph, 1906. Library of Congress.")),
        at(&SCREEN, t.s("home.max.picScreen", "Flowering Plants and Vegetables of the Four Seasons, a pair of six-panel screens, Japan, early 1700s. The Metropolitan Museum of Art.")),
        at(&NAUTILUS, t.s("home.max.picNautilus", "Franchi and Son, a nautilus shell in gilt mounts, 1800s, after an original of the early 1600s. The Metropolitan Museum of Art.")),
        at(&OCTOPUS, t.s("home.max.picOctopus", "Red-figure fish plate with octopi, mullet and bream, Paestum, South Italy, about 340 to 330 BCE. Cleveland Museum of Art.")),
        at(&CRYSTAL, t.s("home.max.picCrystal", "Mounted rock crystal in gold with almandine, Byzantium, 500s to 600s. Cleveland Museum of Art.")),
        at(&G_CELESTIAL, t.s("home.max.picCelestial", "Albrecht Dürer, Celestial Map of the Northern Sky with the Twelve Zodiac Signs, woodcut, 1515. Art Institute of Chicago.")),
        at(&G_BOATS, t.s("home.max.picBoats", "J. M. W. Turner, Fishing Boats with Hucksters Bargaining for Fish, oil on canvas, 1837 to 1838. Art Institute of Chicago.")),
        at(&PLANTSPEC, t.s("home.max.picPlantspec", "William Henry Fox Talbot, Two Plant Specimens, 1839. Art Institute of Chicago.")),
        at(&G_MUSHROOMERS, t.s("home.max.picMushroomers", "Alphonse Legros, The Mushroom Gatherers, about 1900. Art Institute of Chicago.")),
        at(&G_LOBSTERPOTS, t.s("home.max.picLobsterpots", "James McNeill Whistler, Lobster Pots, Selsea Bill, 1880 or 1881. Art Institute of Chicago.")),
        at(&G_SAMPLER, t.s("home.max.picSampler", "A sampler embroidered with a map, England, about 1800. Art Institute of Chicago.")),
        at(&G_TRAINS, t.s("home.max.picTrains", "Utagawa Yoshitora, Picture of Steam Locomotives Traveling, woodblock print, 1870. Art Institute of Chicago.")),
        at(&G_LOCOMOTION, t.s("home.max.picLocomotion", "Eadweard Muybridge, Animal Locomotion, plate 758, 1887. Art Institute of Chicago.")),
        at(&G_SATURN, t.s("home.max.picSaturn", "Saturn and its rings, a mosaic by the Cassini spacecraft. NASA, JPL and the Space Science Institute.")),
        at(&G_ANATOMY, t.s("home.max.picAnatomy", "Peter Paul Rubens, A Sheet of Anatomical Studies, 1600 to 1610. Art Institute of Chicago.")),
        at(&G_CRAB, t.s("home.max.picCrab", "The Crab Nebula, by the Hubble Space Telescope. NASA, ESA, JPL and Arizona State University.")),
        at(&G_MARBLED, t.s("home.max.picMarbled", "A folio with marbled decoration, 1800s. The Metropolitan Museum of Art.")),
        at(&G_INSECTS6, t.s("home.max.picInsects6", "Wenceslaus Hollar, Six Insects, a Caterpillar and a Snail, etching, after 1644. Art Institute of Chicago.")),
        at(&G_NEEDLEWORK, t.s("home.max.picNeedlework", "A needlework picture of the five senses, England, 1601 to 1625. Art Institute of Chicago.")),
        at(&G_LEDGER, t.s("home.max.picLedger", "John Carlin, an account book, 1835 to 1856. The Metropolitan Museum of Art.")),
        at(&SEAWEED, t.s("home.max.picSeaweed", "Jean-François Millet, The Seaweed Gatherers, about 1847. Art Institute of Chicago.")),
        at(&BASS, t.s("home.max.picBass", "Winslow Homer, Life-Size Black Bass, watercolour, 1904. Art Institute of Chicago.")),
        at(&SHRIKE, t.s("home.max.picShrike", "Robert Havell after John James Audubon, Great American Shrike, 1834. Art Institute of Chicago.")),
        at(&DUCK, t.s("home.max.picDuck", "Robert Havell after John James Audubon, Harlequin Duck, 1826 to 1839. Art Institute of Chicago.")),
        at(&DEER, t.s("home.max.picDeer", "John Woodhouse Audubon, Cervus virginianus, the white-tailed deer, 1848. Art Institute of Chicago.")),
        at(&RADISH, t.s("home.max.picRadish", "Utagawa Hiroshige, Mice and Radish, woodblock print, 1840s. Art Institute of Chicago.")),
        at(&MUSHROOMS, t.s("home.max.picMushrooms", "Shibata Zeshin, Mushrooms, Meiji period, 1868 to 1912. Art Institute of Chicago.")),
        at(&WATCH, t.s("home.max.picWatch", "Utagawa Hiroshige, Pocket Watch, a surimono print, about 1823. Art Institute of Chicago.")),
        at(&SPACEWALK, t.s("home.max.picSpacewalk", "The NASA astronaut Scott Tingle on a spacewalk outside the International Space Station, 2018. NASA.")),
        at(&STEELWORKER, t.s("home.max.picSteelworker", "Arthur Rothstein, a steel worker in a Pittsburgh mill. Library of Congress.")),
        at(&WINEGLASS, t.s("home.max.picWineglass", "A wine glass, England, about 1720. Art Institute of Chicago.")),
        at(&TEAPOT, t.s("home.max.picTeapot", "Royal Worcester Porcelain Factory, a teapot, 1882. Art Institute of Chicago.")),
        at(&CANDLESTICK, t.s("home.max.picCandlestick", "A candlestick, Rome, 1765 or 1766. Art Institute of Chicago.")),
        at(&CHAIR, t.s("home.max.picChair", "A high-back Windsor chair, America, about 1760. Art Institute of Chicago.")),
        at(&SCARAB, t.s("home.max.picScarab", "A scarab amulet, Egypt, Ptolemaic period, 332 to 30 BCE. Art Institute of Chicago.")),
        at(&SPOON, t.s("home.max.picSpoon", "Jacob Boelen I, a spoon, about 1696. Art Institute of Chicago.")),
        at(&HANDS, t.s("home.max.picHands", "Leonard Wells Volk, life cast of the hands of Abraham Lincoln, plaster 1860, bronze by 1888. Art Institute of Chicago.")),
        at(&LOBSTERCUP, t.s("home.max.picLobstercup", "A Nazca cup painted with rows of lobsters or crayfish, Peru, 180 BCE to 500 CE. Art Institute of Chicago.")),
        at(&DRAGONBOWL, t.s("home.max.picDragonbowl", "A bowl with dragons, peony scrolls and lingzhi mushrooms, China, Ming dynasty, 1522 to 1566. Art Institute of Chicago.")),
        at(&OYSTERPLATE, t.s("home.max.picOysterplate", "Theodore Russell Davis, an oyster plate, designed 1879. Art Institute of Chicago.")),
        at(&MIRROR, t.s("home.max.picMirror", "A hand mirror, Egypt, New Kingdom, about 1550 to 1295 BCE. Art Institute of Chicago.")),
        at(&TORTOISE, t.s("home.max.picTortoise", "A tortoise shell painted with the arms of the Behaim family, Nuremberg, late 1500s or later. Art Institute of Chicago.")),
        at(&DOORKEY, t.s("home.max.picDoorkey", "A door key with a flintlock pistol in it, Italy, 1600 to 1700. Art Institute of Chicago.")),
        file("/rebar-rutabaga/collage/index/paper-letter-light-480.webp", None, 480, 346, t.s("home.max.picPapers", "The papers behind the words are James McNeill Whistler’s Butterfly, Jean-François Millet’s Various Sketches, Nakajima Raisho’s surimono with a kite, and José Guadalupe Posada’s The Snail. Art Institute of Chicago.")),
        file("/rebar-rutabaga/collage/index/io-180.webp", Some("/rebar-rutabaga/collage/index/io-180.webp 180w, /rebar-rutabaga/collage/index/io-360.webp 360w"), 180, 180, t.s("home.max.picPlanets", "Mimas and Titan by Cassini, Enceladus and Uranus by Voyager 2, Pluto by New Horizons, Earth by the EPIC camera on DSCOVR, and the Moon, Europa and Io by Galileo. NASA.")),
        file("/images/rebar-rutabaga/hall-1600.webp", None, 1600, 900, t.s("home.max.picHall", "The hall, a fabrication hall with an overhead crane, standing in for ours.")),
    ]
}
