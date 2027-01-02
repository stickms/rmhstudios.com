//! The words and people of the psychology report, taken from `PsychologyPage.tsx` and `lib/psychology/people.ts`.
//! Each string is its catalog key and English (the `psychology` namespace).

type Say = (&'static str, &'static str);

pub struct Group {
    pub id: &'static str,
    pub title: Say,
    pub intro: Say,
    pub items: &'static [Finding],
}

pub struct Finding {
    pub id: &'static str,
    pub people: &'static [&'static str],
    pub title: Say,
    pub body: Say,
    pub place: Say,
    /// Where it leads: address, key, English.
    pub link: Option<(&'static str, &'static str, &'static str)>,
}

pub struct Person {
    pub id: &'static str,
    pub name: &'static str,
    pub years: &'static str,
    pub portrait: Option<Portrait>,
}

pub struct Portrait {
    pub width: u32,
    pub height: u32,
    pub author: &'static str,
    pub license: &'static str,
    pub source: &'static str,
}

pub const CREDIT_CHANGES: &str = "Background removed, converted to greyscale, resized.";

pub const PEOPLE: &[Person] = &[
    Person {
        id: "zeigarnik",
        name: "Bluma Zeigarnik",
        years: "1900–1988",
        portrait: Some(Portrait {
            width: 265,
            height: 360,
            author: "Andrey Zeigarnik",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Bluma_Zeigarnik,_April_3,_1921.jpg",
        }),
    },
    Person {
        id: "kahneman",
        name: "Daniel Kahneman",
        years: "1934–2024",
        portrait: Some(Portrait {
            width: 302,
            height: 360,
            author: "nrkbeta",
            license: "CC BY-SA 2.0",
            source: "https://commons.wikimedia.org/wiki/File:Daniel_Kahneman_(3283955327)_(cropped).jpg",
        }),
    },
    Person {
        id: "deci",
        name: "Edward L. Deci",
        years: "b. 1942",
        portrait: Some(Portrait {
            width: 283,
            height: 360,
            author: "Center for Self-Determination Theory",
            license: "CC BY-SA 4.0",
            source: "https://commons.wikimedia.org/wiki/File:Edward_L_Deci.jpg",
        }),
    },
    Person {
        id: "ryan",
        name: "Richard M. Ryan",
        years: "b. 1953",
        portrait: Some(Portrait {
            width: 415,
            height: 360,
            author: "Center for Self-Determination Theory",
            license: "CC BY-SA 4.0",
            source: "https://commons.wikimedia.org/wiki/File:Richard-ryan-600x400_acu_RT_HiRes.png",
        }),
    },
    Person {
        id: "hull",
        name: "Clark L. Hull",
        years: "1884–1952",
        portrait: Some(Portrait {
            width: 500,
            height: 360,
            author: "Smithsonian Institution",
            license: "No known copyright restrictions",
            source: "https://commons.wikimedia.org/wiki/File:Clark_Leonard_Hull.jpg",
        }),
    },
    Person { id: "nunes", name: "Joseph C. Nunes & Xavier Drèze", years: "2006", portrait: None },
    Person {
        id: "csikszentmihalyi",
        name: "Mihaly Csikszentmihalyi",
        years: "1934–2021",
        portrait: Some(Portrait {
            width: 309,
            height: 360,
            author: "Ehirsh",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Mihaly_Csikszentmihalyi.jpg",
        }),
    },
    Person {
        id: "vygotsky",
        name: "Lev Vygotsky",
        years: "1896–1934",
        portrait: Some(Portrait {
            width: 282,
            height: 360,
            author: "Unknown",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Lev-Semyonovich-Vygotsky-1896-1934.jpg",
        }),
    },
    Person { id: "festinger", name: "Leon Festinger", years: "1919–1989", portrait: None },
    Person { id: "marsh", name: "Herbert W. Marsh", years: "b. 1946", portrait: None },
    Person {
        id: "norton",
        name: "Michael I. Norton",
        years: "b. 1975",
        portrait: Some(Portrait {
            width: 352,
            height: 360,
            author: "PopTech",
            license: "CC BY-SA 2.0",
            source: "https://commons.wikimedia.org/wiki/File:Michael_Norton_Poptech.jpg",
        }),
    },
    Person {
        id: "winnicott",
        name: "Donald Winnicott",
        years: "1896–1971",
        portrait: Some(Portrait {
            width: 262,
            height: 360,
            author: "Wellcome Collection",
            license: "CC BY 4.0",
            source: "https://commons.wikimedia.org/wiki/File:Donald_Woods_Winnicott.jpg",
        }),
    },
    Person {
        id: "seligman",
        name: "Martin Seligman",
        years: "b. 1942",
        portrait: Some(Portrait {
            width: 381,
            height: 360,
            author: "U.S. Department of Defense",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Martin_Seligman_Philadelphia_2009.jpg",
        }),
    },
    Person {
        id: "jung",
        name: "Carl Jung",
        years: "1875–1961",
        portrait: Some(Portrait {
            width: 334,
            height: 360,
            author: "Unknown (ETH-Bibliothek Zürich)",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:ETH-BIB-Jung,_Carl_Gustav_(1875-1961)-Portrait-Portr_14163_(cropped).tif",
        }),
    },
    Person { id: "restorff", name: "Hedwig von Restorff", years: "1906–1962", portrait: None },
    Person {
        id: "wertheimer",
        name: "Max Wertheimer",
        years: "1880–1943",
        portrait: Some(Portrait {
            width: 253,
            height: 360,
            author: "Unknown",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Max_Werheimer_(1880-1943).jpg",
        }),
    },
    Person {
        id: "koffka",
        name: "Kurt Koffka",
        years: "1886–1941",
        portrait: Some(Portrait {
            width: 271,
            height: 360,
            author: "Unknown",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Kurt_Koffka.jpg",
        }),
    },
    Person { id: "hick", name: "William Edmund Hick", years: "1912–1974", portrait: None },
    Person { id: "fitts", name: "Paul Fitts", years: "1912–1965", portrait: None },
    Person { id: "miller", name: "George A. Miller", years: "1920–2012", portrait: None },
    Person {
        id: "weber",
        name: "Ernst Heinrich Weber",
        years: "1795–1878",
        portrait: Some(Portrait {
            width: 254,
            height: 360,
            author: "Unknown",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Ernst_Heinrich_Weber.jpg",
        }),
    },
    Person {
        id: "fechner",
        name: "Gustav Fechner",
        years: "1801–1887",
        portrait: Some(Portrait {
            width: 294,
            height: 360,
            author: "Unknown",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Gustav_Fechner.jpg",
        }),
    },
    Person { id: "doherty", name: "Walter J. Doherty", years: "1982", portrait: None },
    Person {
        id: "ebbinghaus",
        name: "Hermann Ebbinghaus",
        years: "1850–1909",
        portrait: Some(Portrait {
            width: 300,
            height: 360,
            author: "Unknown",
            license: "Public domain",
            source: "https://commons.wikimedia.org/wiki/File:Ebbinghaus2.jpg",
        }),
    },
    Person {
        id: "skinner",
        name: "B. F. Skinner",
        years: "1904–1990",
        portrait: Some(Portrait {
            width: 288,
            height: 360,
            author: "Silly rabbit",
            license: "CC BY 3.0",
            source: "https://commons.wikimedia.org/wiki/File:B.F._Skinner_at_Harvard_circa_1950_(cropped).jpg",
        }),
    },
    Person { id: "tversky", name: "Amos Tversky", years: "1937–1996", portrait: None },
];

pub const GROUPS: &[Group] = &[
    Group {
        id: "psy-play",
        title: ("section-play", "Playing, learning and coming back"),
        intro: ("section-play-intro", "How the site helps you finish things and keeps practice worth doing."),
        items: &[
            Finding {
                id: "zeigarnik",
                people: &["zeigarnik"],
                title: ("zeigarnik-title", "The Zeigarnik effect"),
                body: (
                    "zeigarnik-body",
                    "In 1927 Bluma Zeigarnik noticed that waiters remembered unpaid orders far better than paid ones, and showed in the lab that people recall interrupted tasks about twice as well as finished ones. An unfinished task keeps a small claim on attention until it is done.",
                ),
                place: (
                    "zeigarnik-where",
                    "Where you see it: \"Pick up where you left off\" at the top of the home feed lists up to three unfinished things: a game save, a book, a draft, a deck with cards due.",
                ),
                link: Some(("/", "open-home", "Open the feed")),
            },
            Finding {
                id: "peakend",
                people: &["kahneman"],
                title: ("peakend-title", "The peak-end rule"),
                body: (
                    "peakend-body",
                    "Daniel Kahneman and colleagues found that people judge an experience mostly by its most intense moment and by how it ended, not by its average or its length. The end of a game is the part you carry away, so it should show the best of the run.",
                ),
                place: (
                    "peakend-where",
                    "Where you see it: the game-over screens of Void Breaker, Neon Driftway and Nightrail lead with your best moment of the run, such as your longest combo or closest calls, before the full table of numbers.",
                ),
                link: None,
            },
            Finding {
                id: "sdt",
                people: &["deci", "ryan"],
                title: ("sdt-title", "Self-determination theory"),
                body: (
                    "sdt-body",
                    "Edward Deci and Richard Ryan showed that lasting motivation rests on three needs: autonomy, competence and relatedness. Mark Lepper's overjustification studies added a warning: paying people for something they already enjoy can make them enjoy it less. Feedback that tells you that you got better keeps play its own reward.",
                ),
                place: (
                    "sdt-where",
                    "Where you see it: when a run beats your record, the game-over screen tells you by how much. That line reports your skill; it is not a payout.",
                ),
                link: None,
            },
            Finding {
                id: "goal",
                people: &["hull"],
                title: ("goal-title", "The goal-gradient effect"),
                body: (
                    "goal-body",
                    "In 1932 Clark Hull observed that rats in a maze ran faster the closer they got to the food. People do the same: effort rises as a goal comes into view, so the distance left is the most motivating number to show.",
                ),
                place: (
                    "goal-where",
                    "Where you see it: once a daily or weekly quest is two-thirds done, it says how many are left, such as \"2 to go\", instead of only \"8 / 10\".",
                ),
                link: Some(("/progress", "open-progress", "Open Progress")),
            },
            Finding {
                id: "endowed",
                people: &["nunes"],
                title: ("endowed-title", "Endowed progress"),
                body: (
                    "endowed-body",
                    "Joseph Nunes and Xavier Drèze gave car-wash customers loyalty cards. A card needing eight stamps was finished by 19% of people; a card needing ten with two already stamped, the same eight washes, was finished by 34%. A goal that has visibly begun feels worth completing.",
                ),
                place: (
                    "endowed-where",
                    "Where you see it: the First Week checklist starts with \"Create your account\" already ticked, because you have done it. The credit is real, never invented.",
                ),
                link: None,
            },
            Finding {
                id: "flow",
                people: &["csikszentmihalyi", "vygotsky"],
                title: ("flow-title", "Flow and the zone of proximal development"),
                body: (
                    "flow-body",
                    "Mihaly Csikszentmihalyi described flow, the absorbed state where challenge sits just above skill: too easy is boredom, too hard is anxiety. Lev Vygotsky said the same about learning decades earlier: the useful exercise is the one you can only just do.",
                ),
                place: (
                    "flow-where",
                    "Where you see it: the tap-the-beat lesson in RMHMusic speeds up by 8 BPM after a clean run (90 or more) and slows down after a hard one (under 60), between 64 and 96 BPM.",
                ),
                link: Some(("/rmhmusic", "open-rmhmusic", "Open RMHMusic")),
            },
            Finding {
                id: "spacing",
                people: &["ebbinghaus"],
                title: ("spacing-title", "The forgetting curve and spaced repetition"),
                body: (
                    "spacing-body",
                    "Hermann Ebbinghaus memorised thousands of nonsense syllables and measured how fast he forgot them. Memory fades on a steep curve, and each well-timed review flattens it, so reviews spaced further and further apart keep material with the least effort.",
                ),
                place: (
                    "spacing-where",
                    "Where you see it: RMHStudy decks and RMHMusic practice schedule each card for the moment you are about to forget it.",
                ),
                link: Some(("/study", "open-study", "Open RMHStudy")),
            },
        ],
    },
    Group {
        id: "psy-social",
        title: ("section-social", "Other people"),
        intro: ("section-social-intro", "How the site compares you with others, and the people it creates."),
        items: &[
            Finding {
                id: "comparison",
                people: &["festinger", "marsh"],
                title: ("comparison-title", "Social comparison and the big-fish-little-pond effect"),
                body: (
                    "comparison-body",
                    "Leon Festinger proposed in 1954 that people judge themselves by comparison with others, and most usefully with others close to them. Herbert Marsh found the other side: measured against a field far above them, capable people rate themselves lower and try less. A top 100 you are nowhere near only discourages; the people one place ahead are a goal.",
                ),
                place: (
                    "comparison-where",
                    "Where you see it: if you are outside the top 100 on the leaderboard, \"Around your rank\" shows you with the two players just above and below you.",
                ),
                link: Some(("/arcade", "open-arcade", "Open the Arcade")),
            },
            Finding {
                id: "labor",
                people: &["norton"],
                title: ("labor-title", "The labor illusion and the IKEA effect"),
                body: (
                    "labor-body",
                    "Michael Norton and colleagues found that people value a result more when they can see the work behind it, even when it takes longer, and that people value what they helped build, from flat-pack furniture to origami, more than the same thing made for them. The work shown must be the real work.",
                ),
                place: (
                    "labor-where",
                    "Where you see it: while \"Ask the feed\" works, it says what it is doing (searching public posts and reading up to 60 of them), and afterwards how many posts it read. Profile customisation and User Builds rest on the IKEA effect.",
                ),
                link: None,
            },
            Finding {
                id: "jung",
                people: &["jung"],
                title: ("jung-title", "Archetypes"),
                body: (
                    "jung-body",
                    "Carl Jung described archetypes: recurring figures such as the wise old man, the trickster and the hero that appear in stories everywhere and that people recognise at once. A character built on one reads as a person rather than a list of traits.",
                ),
                place: (
                    "jung-where",
                    "Where you see it: every AI account in the feed is built around one archetype (the Sage, the Trickster, the Hero, the Caregiver, the Child or the Wanderer), which keeps its voice consistent from post to post. AI accounts always carry an Automated badge.",
                ),
                link: None,
            },
            Finding {
                id: "holding",
                people: &["winnicott", "seligman"],
                title: ("holding-title", "The holding environment and learned helplessness"),
                body: (
                    "holding-body",
                    "The psychoanalyst Donald Winnicott wrote about the holding environment: a calm, reliable setting in which a person feels safe enough to try things. Martin Seligman showed the opposite: when nothing a person does seems to matter, they stop trying. A dead end teaches helplessness; a way forward keeps people going.",
                ),
                place: (
                    "holding-where",
                    "Where you see it: error pages never blame you and always offer a next step, such as trying again, going home or exploring. Empty states point somewhere, such as \"Find people\" on an empty friends leaderboard.",
                ),
                link: None,
            },
        ],
    },
    Group {
        id: "psy-design",
        title: ("section-design", "Design and speed"),
        intro: (
            "section-design-intro-site",
            "The perception research behind how the site is laid out and its performance work.",
        ),
        items: &[
            Finding {
                id: "gestalt",
                people: &["wertheimer", "koffka"],
                title: ("gestalt-title", "Gestalt grouping"),
                body: (
                    "gestalt-body",
                    "Max Wertheimer and Kurt Koffka showed that the eye groups what is close together, aligned or enclosed before it reads any detail. Spacing alone says what belongs together; a box around every group is noise.",
                ),
                place: (
                    "gestalt-where-site",
                    "You see it where the site separates things with a thin rule or with space instead of boxes, so groups form by nearness and alignment.",
                ),
                link: None,
            },
            Finding {
                id: "restorff",
                people: &["restorff"],
                title: ("restorff-title", "The isolation effect"),
                body: (
                    "restorff-body",
                    "Hedwig von Restorff found in 1933 that an item that differs from everything around it is the one people remember. One distinct button marks the main action; two distinct buttons cancel each other out.",
                ),
                place: (
                    "restorff-where",
                    "Where you see it: each view has one solid ink button for its main action; everything else is outlined or plain.",
                ),
                link: None,
            },
            Finding {
                id: "hick",
                people: &["hick", "miller"],
                title: ("hick-title", "Hick's law and working memory"),
                body: (
                    "hick-body",
                    "W. E. Hick measured that the time to choose grows with the number of choices. George Miller showed that working memory holds only a handful of items at once; later work puts it nearer four. Fewer, better options are faster to choose from.",
                ),
                place: (
                    "hick-where",
                    "Where you see it: short lists where a choice is made, such as at most three rows in \"Pick up where you left off\" and five rows in \"Around your rank\".",
                ),
                link: None,
            },
            Finding {
                id: "fitts",
                people: &["fitts"],
                title: ("fitts-title", "Fitts's law"),
                body: (
                    "fitts-body",
                    "Paul Fitts showed in 1954 that the time to reach a target grows with its distance and shrinks with its size. Small, far targets are slow to hit.",
                ),
                place: (
                    "fitts-where",
                    "Where you see it: controls are at least 36px high, and 44px on touch screens. The link prefetcher treats every link as 8px wider on each side when predicting where your pointer is heading.",
                ),
                link: None,
            },
            Finding {
                id: "doherty",
                people: &["doherty"],
                title: ("doherty-title", "The Doherty threshold"),
                body: (
                    "doherty-body",
                    "Walter Doherty and Ahrvind Thadani at IBM found in 1982 that people stay engaged and work faster when a computer answers in under about 400 ms. Above it, attention starts to wander.",
                ),
                place: (
                    "doherty-where",
                    "Where you see it: the site starts loading a page while your pointer is still on its way to the link, or when your finger touches it, and only shows a loading skeleton if a page takes longer than 400 ms.",
                ),
                link: None,
            },
            Finding {
                id: "weber",
                people: &["weber", "fechner"],
                title: ("weber-title", "The Weber–Fechner law"),
                body: (
                    "weber-body",
                    "Ernst Weber and Gustav Fechner found that the smallest change people notice is a fixed fraction of what is already there, not a fixed amount. A page that loads 100 ms faster feels very different at 300 ms and not at all at 5 seconds.",
                ),
                place: (
                    "weber-where",
                    "Where you see it: the site's performance budget reports every change as a percentage of the whole page, because the same number of kilobytes matters more on a small page than on a large one.",
                ),
                link: None,
            },
        ],
    },
    Group {
        id: "psy-avoid",
        title: ("section-avoid", "What we choose not to do"),
        intro: (
            "section-avoid-intro",
            "The same research can make a product harder to put down without making it better. These are the techniques we leave out.",
        ),
        items: &[
            Finding {
                id: "skinner",
                people: &["skinner"],
                title: ("skinner-title", "Variable-ratio rewards"),
                body: (
                    "skinner-body",
                    "B. F. Skinner found that rewards delivered at unpredictable intervals produce the most persistent behaviour of any schedule. It is the mechanism of slot machines and endless feeds, which is exactly why we do not spread it through the site.",
                ),
                place: (
                    "skinner-where",
                    "What we do: we add no new random rewards. The spinning wheel and the casino games are the only ones, and they stay where you choose to go to them.",
                ),
                link: None,
            },
            Finding {
                id: "loss",
                people: &["kahneman", "tversky"],
                title: ("loss-title", "Loss aversion"),
                body: (
                    "loss-body",
                    "Daniel Kahneman and Amos Tversky showed that a loss weighs about twice as much as an equal gain. A reminder framed as \"you are about to lose your streak\" is the strongest lever a site has, and it works by making people anxious.",
                ),
                place: (
                    "loss-where",
                    "What we do: the streak reminder states the fact (\"Your 7-day streak continues if you check in today\") with no fire emoji, no countdown and no threat. Freeze tokens cover days you miss.",
                ),
                link: None,
            },
        ],
    },
];
