//! Which fields each kind of file offers and how they are arranged (`lib/toolbox/metadata/fields.ts`), with each
//! field's name and set answers (`components/toolbox/metadata/copy.ts`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Audio,
    Video,
    Image,
    Book,
    Comic,
    Document,
}

impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Family::Audio => "audio",
            Family::Video => "video",
            Family::Image => "image",
            Family::Book => "book",
            Family::Comic => "comic",
            Family::Document => "document",
        }
    }

    /// The key of the kind's own name.
    pub fn label(self) -> String {
        ["md-family-", self.name()].concat()
    }

    /// The counted phrase for its files.
    pub fn counted(self) -> &'static str {
        match self {
            Family::Audio => "md-count-tracks",
            Family::Video => "md-count-videos",
            Family::Image => "md-count-pictures",
            Family::Book => "md-count-books",
            Family::Comic => "md-count-comics",
            Family::Document => "md-count-documents",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Text,
    Long,
    Number,
    Date,
    List,
    Genre,
    Place,
    Choice,
}

pub fn input_of(field: &str) -> Input {
    match field {
        "description" | "longDescription" | "comment" | "lyrics" => Input::Long,
        "date" | "originalDate" | "modified" => Input::Date,
        "genre" => Input::Genre,
        "keywords" | "artist" | "composer" => Input::List,
        "gps" => Input::Place,
        "track" | "trackTotal" | "disc" | "discTotal" | "season" | "episode" | "bpm" | "issueCount" | "volume" => {
            Input::Number
        }
        "compilation" | "rating" | "mediaKind" | "ageRating" | "manga" => Input::Choice,
        _ => Input::Text,
    }
}

/// The key of a field's name, in the words its kind of file uses: the same tag is a track's artist and a book's author.
pub fn label_key(field: &str, family: Family) -> &'static str {
    use Family::*;
    match (field, family) {
        ("artist", Audio) => "md-f-artist",
        ("artist", Video) => "md-f-cast",
        ("artist", Image) => "md-f-photographer",
        ("artist", Comic) => "md-f-writer",
        ("artist", _) => "md-f-author",
        ("date", Audio | Video) => "md-f-released",
        ("date", Image) => "md-f-taken",
        ("date", Document) => "md-f-created",
        ("date", _) => "md-f-published",
        ("publisher", Audio) => "md-f-label",
        ("seriesIndex", Comic) => "md-f-issue",
        _ => LABELS.iter().find(|(id, _)| *id == field).map_or("md-f-title", |(_, key)| key),
    }
}

/// Every field, and the key of its plain name.
pub const LABELS: &[(&str, &str)] = &[
    ("title", "md-f-title"),
    ("genre", "md-f-genre"),
    ("description", "md-f-description"),
    ("longDescription", "md-f-long-description"),
    ("comment", "md-f-comment"),
    ("copyright", "md-f-copyright"),
    ("publisher", "md-f-publisher"),
    ("language", "md-f-language"),
    ("keywords", "md-f-keywords"),
    ("titleSort", "md-f-title-sort"),
    ("rating", "md-f-rating"),
    ("url", "md-f-url"),
    ("album", "md-f-album"),
    ("albumArtist", "md-f-album-artist"),
    ("track", "md-f-track"),
    ("trackTotal", "md-f-track-total"),
    ("disc", "md-f-disc"),
    ("discTotal", "md-f-disc-total"),
    ("discSubtitle", "md-f-disc-subtitle"),
    ("composer", "md-f-composer"),
    ("lyricist", "md-f-lyricist"),
    ("conductor", "md-f-conductor"),
    ("remixer", "md-f-remixer"),
    ("grouping", "md-f-grouping"),
    ("bpm", "md-f-bpm"),
    ("key", "md-f-key"),
    ("mood", "md-f-mood"),
    ("catalog", "md-f-catalog"),
    ("isrc", "md-f-isrc"),
    ("barcode", "md-f-barcode"),
    ("encodedBy", "md-f-encoded-by"),
    ("lyrics", "md-f-lyrics"),
    ("compilation", "md-f-compilation"),
    ("originalDate", "md-f-original-date"),
    ("artistSort", "md-f-artist-sort"),
    ("albumSort", "md-f-album-sort"),
    ("albumArtistSort", "md-f-album-artist-sort"),
    ("composerSort", "md-f-composer-sort"),
    ("narrator", "md-f-narrator"),
    ("series", "md-f-series"),
    ("seriesIndex", "md-f-series-index"),
    ("show", "md-f-show"),
    ("season", "md-f-season"),
    ("episode", "md-f-episode"),
    ("network", "md-f-network"),
    ("director", "md-f-director"),
    ("mediaKind", "md-f-media-kind"),
    ("authorSort", "md-f-author-sort"),
    ("isbn", "md-f-isbn"),
    ("translator", "md-f-translator"),
    ("illustrator", "md-f-illustrator"),
    ("volume", "md-f-volume"),
    ("issueCount", "md-f-issue-count"),
    ("penciller", "md-f-penciller"),
    ("inker", "md-f-inker"),
    ("colorist", "md-f-colorist"),
    ("letterer", "md-f-letterer"),
    ("coverArtist", "md-f-cover-artist"),
    ("editor", "md-f-editor"),
    ("ageRating", "md-f-age-rating"),
    ("manga", "md-f-manga"),
    ("subject", "md-f-subject"),
    ("category", "md-f-category"),
    ("company", "md-f-company"),
    ("manager", "md-f-manager"),
    ("lastModifiedBy", "md-f-last-modified-by"),
    ("modified", "md-f-modified"),
    ("software", "md-f-software"),
    ("producer", "md-f-producer"),
    ("make", "md-f-make"),
    ("model", "md-f-model"),
    ("lens", "md-f-lens"),
    ("gps", "md-f-gps"),
    ("altitude", "md-f-altitude"),
];

/// What a set answer is called: the catalog's key, or the word itself (the age ratings are ComicInfo's own names).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Name {
    Key(&'static str),
    /// A counted phrase, of this many.
    Stars(u8),
    Own(&'static str),
}

/// What a field with set answers can hold, empty for one that takes text.
pub fn choices(field: &str) -> Vec<(&'static str, Name)> {
    use Name::*;
    match field {
        "compilation" => vec![("1", Key("md-yes"))],
        "rating" => ["1", "2", "3", "4", "5"].into_iter().zip(1..).map(|(v, n)| (v, Stars(n))).collect(),
        "mediaKind" => vec![
            ("9", Key("md-kind-movie")),
            ("10", Key("md-kind-tv")),
            ("6", Key("md-kind-music-video")),
            ("1", Key("md-kind-music")),
            ("2", Key("md-kind-audiobook")),
            ("21", Key("md-kind-podcast")),
            ("0", Key("md-kind-home")),
        ],
        "manga" => vec![("Yes", Key("md-yes")), ("YesAndRightToLeft", Key("md-manga-rtl")), ("No", Key("md-no"))],
        "ageRating" => [
            "Everyone",
            "Everyone 10+",
            "Teen",
            "Mature 17+",
            "Adults Only 18+",
            "G",
            "PG",
            "MA15+",
            "M",
            "R18+",
            "X18+",
            "Kids to Adults",
            "Early Childhood",
            "Rating Pending",
        ]
        .into_iter()
        .map(|v| (v, Own(v)))
        .collect(),
        _ => Vec::new(),
    }
}

/// Picture types, in ID3's numbers.
pub const PICTURE_TYPES: &[(u8, &str)] = &[
    (3, "md-pic-front"),
    (4, "md-pic-back"),
    (5, "md-pic-leaflet"),
    (6, "md-pic-media"),
    (8, "md-pic-artist"),
    (0, "md-pic-other"),
];

pub struct Layout {
    /// Fields a group usually has in common, offered for all its files at once.
    pub shared: &'static [&'static str],
    /// The number that orders a group's files.
    pub order: Option<&'static str>,
    /// The order's total, and the part it restarts in (a disc).
    pub total: Option<&'static str>,
    pub part: Option<&'static str>,
    pub part_total: Option<&'static str>,
    /// Fields edited in the file's own row.
    pub row: &'static [&'static str],
    pub main: &'static [&'static str],
    /// Behind "More fields".
    pub more: &'static [&'static str],
}

const AUDIO: Layout = Layout {
    shared: &["album", "albumArtist", "date", "genre"],
    order: Some("track"),
    total: Some("trackTotal"),
    part: Some("disc"),
    part_total: Some("discTotal"),
    row: &["title", "artist"],
    main: &["composer", "comment", "lyrics", "rating"],
    more: &[
        "compilation",
        "publisher",
        "catalog",
        "barcode",
        "isrc",
        "copyright",
        "originalDate",
        "discSubtitle",
        "lyricist",
        "conductor",
        "remixer",
        "grouping",
        "bpm",
        "key",
        "mood",
        "language",
        "narrator",
        "series",
        "seriesIndex",
        "titleSort",
        "artistSort",
        "albumSort",
        "albumArtistSort",
        "composerSort",
        "encodedBy",
        "url",
        "description",
        "longDescription",
    ],
};

const VIDEO: Layout = Layout {
    shared: &["show", "season", "date", "genre"],
    order: Some("episode"),
    total: None,
    part: None,
    part_total: None,
    row: &["title"],
    main: &["description", "artist", "director", "gps"],
    more: &[
        "longDescription",
        "network",
        "mediaKind",
        "comment",
        "copyright",
        "keywords",
        "publisher",
        "titleSort",
        "composer",
        "album",
        "make",
        "model",
        "software",
        "encodedBy",
    ],
};

const IMAGE: Layout = Layout {
    shared: &["artist", "copyright", "keywords", "gps"],
    order: None,
    total: None,
    part: None,
    part_total: None,
    row: &["title"],
    main: &["description", "date", "rating"],
    more: &["comment", "make", "model", "lens", "altitude", "software"],
};

const BOOK: Layout = Layout {
    shared: &["artist", "series", "publisher", "language"],
    order: Some("seriesIndex"),
    total: None,
    part: None,
    part_total: None,
    row: &["title"],
    main: &["date", "keywords", "description", "isbn"],
    more: &["authorSort", "titleSort", "translator", "illustrator", "editor", "copyright"],
};

const COMIC: Layout = Layout {
    shared: &["series", "volume", "publisher", "artist"],
    order: Some("seriesIndex"),
    total: Some("issueCount"),
    part: None,
    part_total: None,
    row: &["title"],
    main: &["date", "genre", "description", "penciller"],
    more: &[
        "inker",
        "colorist",
        "letterer",
        "coverArtist",
        "editor",
        "translator",
        "keywords",
        "language",
        "ageRating",
        "manga",
        "url",
        "comment",
    ],
};

const DOCUMENT: Layout = Layout {
    shared: &["artist", "company", "keywords", "category"],
    order: None,
    total: None,
    part: None,
    part_total: None,
    row: &["title"],
    main: &["subject", "comment", "date", "modified"],
    more: &["lastModifiedBy", "manager", "language", "copyright", "software", "producer"],
};

pub fn layout(family: Family) -> &'static Layout {
    match family {
        Family::Audio => &AUDIO,
        Family::Video => &VIDEO,
        Family::Image => &IMAGE,
        Family::Book => &BOOK,
        Family::Comic => &COMIC,
        Family::Document => &DOCUMENT,
    }
}

/// Every field of a family that `supported` holds, in the order an editor lists them.
pub fn family_fields(family: Family, supported: impl Fn(&str) -> bool) -> (Vec<&'static str>, Vec<&'static str>) {
    let l = layout(family);
    let order = [l.order, l.total, l.part, l.part_total].into_iter().flatten();
    let main = l.row.iter().chain(l.shared).copied().chain(order).chain(l.main.iter().copied());
    (main.filter(|f| supported(f)).collect(), l.more.iter().copied().filter(|f| supported(f)).collect())
}

/// Reads `n` digits.
fn digits<'a>(text: &'a str, n: usize) -> Option<(u32, &'a str)> {
    let head = text.get(..n)?;
    head.bytes().all(|b| b.is_ascii_digit()).then(|| Some((head.parse().ok()?, &text[n..])))?
}

/// A year, a month, a day or a day and time: what every format here can hold.
pub fn valid_date(value: &str) -> bool {
    let run = || -> Option<bool> {
        let (_, rest) = digits(value, 4)?;
        if rest.is_empty() {
            return Some(true);
        }
        let (month, rest) = digits(rest.strip_prefix('-')?, 2)?;
        if !(1..=12).contains(&month) {
            return Some(false);
        }
        if rest.is_empty() {
            return Some(true);
        }
        let (day, rest) = digits(rest.strip_prefix('-')?, 2)?;
        if !(1..=31).contains(&day) {
            return Some(false);
        }
        if rest.is_empty() {
            return Some(true);
        }
        let (_, rest) = digits(rest.strip_prefix('T').or_else(|| rest.strip_prefix(' '))?, 2)?;
        let (_, mut rest) = digits(rest.strip_prefix(':')?, 2)?;
        if let Some(after) = rest.strip_prefix(':') {
            rest = digits(after, 2)?.1;
            if let Some(after) = rest.strip_prefix('.') {
                let left = after.trim_start_matches(|c: char| c.is_ascii_digit());
                if left.len() == after.len() {
                    return Some(false);
                }
                rest = left;
            }
        }
        if rest.is_empty() || rest == "Z" {
            return Some(true);
        }
        let (_, rest) = digits(rest.strip_prefix('+').or_else(|| rest.strip_prefix('-'))?, 2)?;
        let (_, rest) = digits(rest.strip_prefix(':').unwrap_or(rest), 2)?;
        Some(rest.is_empty())
    };
    run().unwrap_or(false)
}

/// Whether the text is a latitude and a longitude (`lib/toolbox/metadata/geo.ts`), as a map copies them.
pub fn valid_place(text: &str) -> bool {
    fn number(text: &str) -> Option<(f64, &str)> {
        let signed = text.strip_prefix(['+', '-']).unwrap_or(text);
        let mut rest = signed.trim_start_matches(|c: char| c.is_ascii_digit());
        if rest.len() == signed.len() {
            return None;
        }
        if let Some(after) = rest.strip_prefix('.') {
            let left = after.trim_start_matches(|c: char| c.is_ascii_digit());
            if left.len() < after.len() {
                rest = left;
            }
        }
        let value = text[..text.len() - rest.len()].parse().ok()?;
        Some((value, rest))
    }
    fn side(text: &str, letters: [char; 4]) -> &str {
        let mark = text.trim_start();
        let after = mark.strip_prefix('°').map(str::trim_start).unwrap_or(mark);
        after.strip_prefix(letters).unwrap_or(after)
    }
    let run = || -> Option<bool> {
        let (lat, rest) = number(text.trim())?;
        let after_side = side(rest, ['N', 'S', 'n', 's']);
        let spaced = after_side.trim_start();
        // A comma, a semicolon or a space has to part the two.
        let parted =
            spaced.len() < after_side.len() || rest[..rest.len() - after_side.len()].ends_with(char::is_whitespace);
        let next = match spaced.strip_prefix([',', ';']) {
            Some(after) => after.trim_start(),
            None if parted => spaced,
            None => return Some(false),
        };
        let (lon, rest) = number(next)?;
        let rest = side(rest, ['E', 'W', 'e', 'w']);
        Some(rest.trim().is_empty() && lat.abs() <= 90.0 && lon.abs() <= 180.0)
    };
    run().unwrap_or(false)
}

/// The numbered genres of ID3v1 with Winamp's additions (`lib/toolbox/metadata/genres.ts`), offered as one types.
pub const GENRES: &str = "Blues|Classic Rock|Country|Dance|Disco|Funk|Grunge|Hip-Hop|Jazz|Metal|New Age|Oldies|Other|Pop|R&B|Rap|Reggae|Rock|Techno|Industrial|Alternative|Ska|Death Metal|Pranks|Soundtrack|Euro-Techno|Ambient|Trip-Hop|Vocal|Jazz+Funk|Fusion|Trance|Classical|Instrumental|Acid|House|Game|Sound Clip|Gospel|Noise|Alternative Rock|Bass|Soul|Punk|Space|Meditative|Instrumental Pop|Instrumental Rock|Ethnic|Gothic|Darkwave|Techno-Industrial|Electronic|Pop-Folk|Eurodance|Dream|Southern Rock|Comedy|Cult|Gangsta|Top 40|Christian Rap|Pop/Funk|Jungle|Native American|Cabaret|New Wave|Psychedelic|Rave|Showtunes|Trailer|Lo-Fi|Tribal|Acid Punk|Acid Jazz|Polka|Retro|Musical|Rock & Roll|Hard Rock|Folk|Folk-Rock|National Folk|Swing|Fast Fusion|Bebop|Latin|Revival|Celtic|Bluegrass|Avantgarde|Gothic Rock|Progressive Rock|Psychedelic Rock|Symphonic Rock|Slow Rock|Big Band|Chorus|Easy Listening|Acoustic|Humour|Speech|Chanson|Opera|Chamber Music|Sonata|Symphony|Booty Bass|Primus|Porn Groove|Satire|Slow Jam|Club|Tango|Samba|Folklore|Ballad|Power Ballad|Rhythmic Soul|Freestyle|Duet|Punk Rock|Drum Solo|A Cappella|Euro-House|Dance Hall|Goa|Drum & Bass|Club-House|Hardcore|Terror|Indie|BritPop|Afro-Punk|Polsk Punk|Beat|Christian Gangsta Rap|Heavy Metal|Black Metal|Crossover|Contemporary Christian|Christian Rock|Merengue|Salsa|Thrash Metal|Anime|JPop|Synthpop|Abstract|Art Rock|Baroque|Bhangra|Big Beat|Breakbeat|Chillout|Downtempo|Dub|EBM|Eclectic|Electro|Electroclash|Emo|Experimental|Garage|Global|IDM|Illbient|Industro-Goth|Jam Band|Krautrock|Leftfield|Lounge|Math Rock|New Romantic|Nu-Breakz|Post-Punk|Post-Rock|Psytrance|Shoegaze|Space Rock|Trop Rock|World Music|Neoclassical|Audiobook|Audio Theatre|Neue Deutsche Welle|Podcast|Indie Rock|G-Funk|Dubstep|Garage Rock|Psybient";

/// The file picker's filter. A name not on it can still be dropped, and is then looked at by its content.
pub fn accept() -> String {
    let kinds = "audio/*,video/*,image/jpeg,image/png,image/webp,image/heic,image/heif,image/avif,application/pdf,application/epub+zip";
    let ends = "mp3 aac flac ogg oga opus m4a m4b m4r wav aif aiff ape wv mpc tta mp4 m4v mov 3gp mkv mka webm jpg jpeg png webp heic heif avif epub cbz pdf docx docm dotx xlsx xlsm pptx pptm odt ods odp odg zip 7z rar tar tgz tbz2 txz gz bz2 xz";
    ends.split(' ').fold(kinds.to_owned(), |all, end| all + ",." + end)
}
