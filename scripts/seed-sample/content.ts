/**
 * Sample content for scripts/seed-sample.ts: people, posts, books, communities,
 * events, articles and markets. Plain data, no I/O. Everything here is fictional.
 */

export interface SampleUser {
  key: string;
  handle: string;
  name: string;
  bio: string;
  location: string;
  website?: string;
  status?: [string, string];
  verified?: boolean;
  palette: number;
  xp: number;
}

export const USERS: SampleUser[] = [
  { key: 'ada', handle: 'ada_okafor', name: 'Ada Okafor', bio: 'Builds tiny synths and bigger spreadsheets. Weekend modular, weekday data.', location: 'Lagos', website: 'https://example.com/ada', status: ['🎛️', 'patching a new voice'], verified: true, palette: 3, xp: 18_400 },
  { key: 'mika', handle: 'mika_draws', name: 'Mika Tanaka', bio: 'Illustrator. Pixel art, ink, and too many sketchbooks. Commissions open in spring.', location: 'Osaka', website: 'https://example.com/mika', status: ['✏️', 'inking page 12'], verified: true, palette: 2, xp: 24_900 },
  { key: 'jonas', handle: 'jonas_runs', name: 'Jonas Lindqvist', bio: 'Speedrunner, route nerd, splits enjoyer. Any% is a lifestyle.', location: 'Uppsala', palette: 4, xp: 9_800 },
  { key: 'priya', handle: 'priya_reads', name: 'Priya Raman', bio: 'Librarian by day. 52 books a year, give or take a doorstopper.', location: 'Chennai', website: 'https://example.com/priya', status: ['📚', 'reading on the train'], palette: 11, xp: 14_200 },
  { key: 'leo', handle: 'leo_cooks', name: 'Léo Moreau', bio: 'Home cook, film photographer, eternal sourdough apprentice.', location: 'Lyon', palette: 8, xp: 6_300 },
  { key: 'sam', handle: 'sam_ships', name: 'Sam Rivera', bio: 'Indie dev shipping a cozy farming game one bug at a time.', location: 'Austin', website: 'https://example.com/sam', verified: true, palette: 0, xp: 31_500 },
  { key: 'noor', handle: 'noor_stars', name: 'Noor Haddad', bio: 'أراقب النجوم من سطح البيت. Amateur astronomer and telescope tinkerer.', location: 'Amman', status: ['🔭', 'clear skies tonight'], palette: 10, xp: 11_700 },
  { key: 'wren', handle: 'wren_plays', name: 'Wren Calloway', bio: 'Folk songs, loop pedals and the occasional sea shanty.', location: 'Halifax', palette: 7, xp: 4_100 },
];

/** Who follows whom (follower -> followed). */
export const FOLLOWS: [string, string][] = [
  ['ada', 'mika'], ['ada', 'sam'], ['ada', 'noor'], ['ada', 'wren'],
  ['mika', 'ada'], ['mika', 'sam'], ['mika', 'priya'], ['mika', 'leo'],
  ['jonas', 'sam'], ['jonas', 'mika'], ['jonas', 'ada'],
  ['priya', 'mika'], ['priya', 'noor'], ['priya', 'leo'], ['priya', 'wren'],
  ['leo', 'priya'], ['leo', 'mika'],
  ['sam', 'ada'], ['sam', 'mika'], ['sam', 'jonas'], ['sam', 'noor'],
  ['noor', 'ada'], ['noor', 'priya'], ['noor', 'sam'],
  ['wren', 'leo'], ['wren', 'mika'], ['wren', 'ada'],
];

export type ImageKind = 'landscape' | 'blobs' | 'orbits' | 'grid' | 'waves';

export interface SamplePost {
  author: string;
  text: string;
  hoursAgo: number;
  /** Image styles and aspect for each attached picture (1–4). */
  images?: { style: ImageKind; w: number; h: number; alt: string }[];
  community?: string;
  quoteOf?: number;
  poll?: { question: string; options: string[]; votes: number[] };
  cw?: string;
}

export const POSTS: SamplePost[] = [
  { author: 'sam', hoursAgo: 1, text: 'Day 214 of the farming game: the scarecrows now wave back. Nobody asked for this, everybody will love it. #gamedev #indiedev', images: [{ style: 'grid', w: 1200, h: 900, alt: 'A grid of colourful crop tiles from the game' }] },
  { author: 'mika', hoursAgo: 2, text: 'New palette study. Six colours, one lighthouse, too many hours. #pixelart', images: [{ style: 'landscape', w: 1200, h: 1200, alt: 'A pixel lighthouse at dusk' }] },
  { author: 'noor', hoursAgo: 3, text: 'Saturn is low on the horizon this week, best around 9pm. If you have any telescope at all, go look. The rings never stop being unreal. #astronomy', images: [{ style: 'orbits', w: 1200, h: 800, alt: 'An illustration of planetary orbits' }] },
  { author: 'priya', hoursAgo: 4, text: 'Finished "The Lantern Archive" on the train and missed my stop. Worth it. Full thoughts in the #bookclub thread tonight. #reading' },
  { author: 'leo', hoursAgo: 5, text: 'Sunday loaf, 78% hydration, finally an open crumb I am not embarrassed by. #cooking #sourdough', images: [{ style: 'blobs', w: 1200, h: 900, alt: 'A warm-toned abstract that looks like a crusty loaf' }, { style: 'waves', w: 1200, h: 900, alt: 'Close-up of the crumb' }] },
  { author: 'jonas', hoursAgo: 6, text: 'New PB in Void Breaker any%: 14:02.37. The wall clip on stage 3 finally went first try. Splits below. #speedrun' },
  { author: 'ada', hoursAgo: 7, text: 'Patched a little FM voice that sounds like a glass harmonica falling down the stairs. In a good way. #synth #music', images: [{ style: 'waves', w: 1200, h: 675, alt: 'Abstract waveform shapes in teal' }] },
  { author: 'wren', hoursAgo: 8, text: 'Recorded a four-part shanty with nothing but a loop pedal and a very patient cat. Up on my profile later. #music' },
  { author: 'mika', hoursAgo: 10, text: 'Sketchbook dump from the week. Trams, cats, and one very judgmental pigeon. #illustration', images: [{ style: 'blobs', w: 900, h: 1200, alt: 'Sketch one' }, { style: 'grid', w: 900, h: 1200, alt: 'Sketch two' }, { style: 'landscape', w: 900, h: 1200, alt: 'Sketch three' }, { style: 'waves', w: 900, h: 1200, alt: 'Sketch four' }] },
  { author: 'sam', hoursAgo: 12, text: 'Poll for the farming game: what should the first festival be?', poll: { question: 'First festival?', options: ['Harvest moon', 'Lantern night', 'Frog races', 'Pie contest'], votes: [3, 2, 4, 1] } },
  { author: 'priya', hoursAgo: 14, text: 'A reading list for long winter evenings, built from the library shelf: https://example.com/winter-list #reading #bookclub' },
  { author: 'noor', hoursAgo: 16, text: 'Built a dew shield out of a yoga mat. It is ugly. It works. #astronomy #diy', images: [{ style: 'orbits', w: 1080, h: 1350, alt: 'A starfield' }, { style: 'landscape', w: 1080, h: 1350, alt: 'A rooftop at night' }] },
  { author: 'ada', hoursAgo: 18, text: 'This is the energy I want for my week. Delete more, ship more.', quoteOf: 25 },
  { author: 'leo', hoursAgo: 20, text: 'Shot a roll of expired film at the market this morning. The colours went wonderfully strange. #photography #film', images: [{ style: 'landscape', w: 1200, h: 800, alt: 'Market stalls in faded colours' }, { style: 'landscape', w: 1200, h: 800, alt: 'Fruit crates' }, { style: 'blobs', w: 1200, h: 800, alt: 'Blurred lights' }] },
  { author: 'jonas', hoursAgo: 22, text: 'Routing question for the Nightrail category: is the tunnel skip worth the risk if your reset rate is above 30%? Asking for me.', community: 'speedrunning' },
  { author: 'wren', hoursAgo: 25, text: 'Open mic next Thursday in the Folk Corner space. Bring a song, a poem, or just your ears. #music' },
  { author: 'mika', hoursAgo: 27, text: 'Tiny tutorial: dithering a sunset in 4 colours. Thread in the replies. #pixelart #tutorial', community: 'pixel-artists', images: [{ style: 'waves', w: 1200, h: 900, alt: 'A dithered gradient sunset' }] },
  { author: 'sam', hoursAgo: 30, text: 'Shipped the save-file migration without losing a single farm. Celebrating with exactly one cookie. #gamedev' },
  { author: 'priya', hoursAgo: 33, text: 'This month the Book Club reads "Salt and Starlight". Discussion opens on the 20th, spoilers behind content warnings please.', community: 'book-club' },
  { author: 'noor', hoursAgo: 36, text: 'Clear sky, no moon, 212 meteors counted over two hours. My neck has filed a complaint. #astronomy #geminids', community: 'night-sky', images: [{ style: 'orbits', w: 1200, h: 900, alt: 'Streaks across a dark sky' }] },
  { author: 'leo', hoursAgo: 40, text: 'Recipe card: brown butter miso cookies. Ratio in the alt text, love in the dough. #cooking', community: 'home-cooks', images: [{ style: 'blobs', w: 1080, h: 1080, alt: 'Cookies: 115g butter, 1 tbsp white miso, 150g brown sugar' }] },
  { author: 'ada', hoursAgo: 44, text: 'Reminder that the modular meetup is this weekend. Bring patch cables, leave expectations at the door. #synth' },
  { author: 'jonas', hoursAgo: 48, text: 'Marathon schedule is up. Six runs, two races, zero sleep. #speedrun', images: [{ style: 'grid', w: 1600, h: 900, alt: 'A colourful schedule grid' }] },
  { author: 'mika', hoursAgo: 52, text: 'The judgmental pigeon got its own sticker. You may have one, if you are worthy. #illustration' },
  { author: 'wren', hoursAgo: 56, text: 'Saw is the only correct answer. Fight me (gently).', quoteOf: 29 },
  { author: 'sam', hoursAgo: 60, text: 'Devlog: how we cut load times by 40% by doing less. Spoiler: the fastest code is the code you delete. https://example.com/devlog-12 #gamedev #indiedev' },
  { author: 'priya', hoursAgo: 66, text: 'Library tip: the collections on /library are hand-picked shelves. The "Cozy Mysteries" one is mine and I am very proud of it. #reading' },
  { author: 'noor', hoursAgo: 72, text: 'الليلة صافية والسماء جميلة. Jupiter and its four moons, lined up like beads. #astronomy', images: [{ style: 'orbits', w: 1200, h: 1200, alt: 'Jupiter with four moons in a line' }] },
  { author: 'leo', hoursAgo: 80, text: 'Unpopular opinion: a good tomato with salt is a complete meal. #cooking' },
  { author: 'ada', hoursAgo: 90, text: 'Which oscillator shape are you?', poll: { question: 'Pick your waveform', options: ['Sine', 'Square', 'Saw', 'Triangle'], votes: [2, 1, 3, 2] } },
  { author: 'jonas', hoursAgo: 100, text: 'Spoiler-free race recap: we tied. To the millisecond. The universe has a sense of humour. #speedrun', cw: 'Race results' },
  { author: 'mika', hoursAgo: 110, text: 'Commission sheet for spring is live. Four slots, so be quick! #illustration #pixelart', images: [{ style: 'grid', w: 1200, h: 1500, alt: 'Commission price sheet' }] },
  { author: 'sam', hoursAgo: 120, text: 'Playtest feedback, ranked: 1) more frogs 2) more frogs 3) the bridge is confusing. Noted on all three. #gamedev' },
  { author: 'wren', hoursAgo: 130, text: 'Rainy day in Halifax. Kettle on, guitar out, new tune called "Harbour Lights" coming along.', images: [{ style: 'waves', w: 1200, h: 800, alt: 'Rain on a harbour' }] },
  { author: 'priya', hoursAgo: 140, text: 'Year-end reading stats: 48 books, 14,206 pages, 3 that made me cry on public transport. #reading' },
  { author: 'noor', hoursAgo: 150, text: 'Started a beginner observing guide in the Night Sky community wiki. Corrections welcome! #astronomy', community: 'night-sky' },
  { author: 'leo', hoursAgo: 165, text: 'First attempt at hand-pulled noodles. Shape: abstract. Taste: excellent. #cooking', images: [{ style: 'blobs', w: 1200, h: 900, alt: 'A bowl of noodles' }, { style: 'waves', w: 1200, h: 900, alt: 'Noodles being pulled' }] },
  { author: 'ada', hoursAgo: 180, text: 'Wrote up the build notes for the glass-harmonica voice: https://example.com/fm-notes #synth #music' },
  { author: 'jonas', hoursAgo: 200, text: 'Today I learned the frame-perfect jump is actually a two-frame window. Life is good. #speedrun', community: 'speedrunning' },
  { author: 'mika', hoursAgo: 230, text: 'Ink only, no undo. Scary and freeing. #illustration', images: [{ style: 'landscape', w: 1200, h: 900, alt: 'An ink landscape' }] },
];

export const COMMENTS: { post: number; author: string; text: string; replyTo?: number }[] = [
  { post: 0, author: 'mika', text: 'The waving scarecrows are canon now. No take-backs.' },
  { post: 0, author: 'jonas', text: 'Can I clip through them? Asking for a route.', },
  { post: 0, author: 'sam', text: 'Absolutely not. (Probably yes.)', replyTo: 1 },
  { post: 1, author: 'ada', text: 'That orange against the teal is perfect.' },
  { post: 1, author: 'priya', text: 'I want this as a bookmark.' },
  { post: 2, author: 'priya', text: 'Went out last night because of this post. Saw the rings! Thank you!' },
  { post: 2, author: 'noor', text: 'Yay! First time is always the best.', replyTo: 5 },
  { post: 3, author: 'leo', text: 'Adding it to my list. Was the ending as good as everyone says?' },
  { post: 3, author: 'priya', text: 'Better. No spoilers, but bring tissues.', replyTo: 7 },
  { post: 4, author: 'wren', text: 'That crumb! Teach me your ways.' },
  { post: 4, author: 'mika', text: 'Bread photography is an art form and you are an artist.' },
  { post: 5, author: 'sam', text: 'GG, that wall clip is brutal.' },
  { post: 6, author: 'wren', text: 'I would put this in a song immediately.' },
  { post: 8, author: 'noor', text: 'The pigeon. The pigeon is everything.' },
  { post: 8, author: 'leo', text: 'Second page tram is my favourite.' },
  { post: 9, author: 'jonas', text: 'Frog races, obviously. Speedrunnable festivals only.' },
  { post: 9, author: 'priya', text: 'Lantern night sounds so cozy.' },
  { post: 11, author: 'ada', text: 'Ugly and works is the best kind of engineering.' },
  { post: 13, author: 'priya', text: 'Expired film colours are the best colours.' },
  { post: 16, author: 'sam', text: 'Bookmarked. Dithering is black magic.' },
  { post: 19, author: 'jonas', text: '212!? I saw nine and a plane.' },
  { post: 20, author: 'mika', text: 'Miso in cookies changed my life.' },
  { post: 25, author: 'ada', text: 'Deleting code is the best feeling in software.' },
  { post: 27, author: 'priya', text: 'Beautiful. Lined up like beads is exactly right.' },
  { post: 28, author: 'mika', text: 'Correct opinion, actually.' },
  { post: 31, author: 'leo', text: 'Booking a slot right now.' },
  { post: 33, author: 'noor', text: 'Harbour Lights is such a good title.' },
  { post: 34, author: 'wren', text: 'Three crying-on-the-bus books is a very good year.' },
  { post: 36, author: 'sam', text: 'Abstract noodles are still noodles.' },
  { post: 39, author: 'wren', text: 'No undo is how I play guitar too.' },
];

export interface SampleCommunity {
  slug: string;
  name: string;
  description: string;
  icon: string;
  color: string;
  owner: string;
  members: string[];
}

export const COMMUNITIES: SampleCommunity[] = [
  { slug: 'pixel-artists', name: 'Pixel Artists', description: 'Palettes, dithering, critique threads and the weekly 16x16 challenge.', icon: '🎨', color: '#ff77a8', owner: 'mika', members: ['ada', 'sam', 'priya', 'jonas', 'wren'] },
  { slug: 'book-club', name: 'Book Club', description: 'One book a month, read together. Spoilers behind content warnings.', icon: '📚', color: '#b08968', owner: 'priya', members: ['leo', 'noor', 'mika', 'wren'] },
  { slug: 'night-sky', name: 'Night Sky', description: 'Amateur astronomy: what is up tonight, gear help, and astrophotography.', icon: '🔭', color: '#5bc0be', owner: 'noor', members: ['ada', 'priya', 'sam', 'jonas'] },
  { slug: 'speedrunning', name: 'Speedrunning', description: 'Routes, splits, races and the endless pursuit of a faster reset.', icon: '⏱️', color: '#29adff', owner: 'jonas', members: ['sam', 'mika', 'ada'] },
  { slug: 'home-cooks', name: 'Home Cooks', description: 'Weeknight dinners, weekend projects and the occasional bread emergency.', icon: '🍳', color: '#e76f51', owner: 'leo', members: ['priya', 'wren', 'mika', 'noor', 'sam'] },
];

export interface SampleBook {
  title: string;
  author: string;
  description: string;
  uploader?: string;
  official?: boolean;
}

export const BOOKS: SampleBook[] = [
  { title: 'The Lantern Archive', author: 'Imogen Hale', description: 'A night archivist discovers that the letters she catalogues are still being written. A quiet, luminous mystery about memory and the people who keep it.', official: true },
  { title: 'Salt and Starlight', author: 'Tomas Ferreira', description: 'Two lighthouse keepers on opposite coasts trade messages by signal lamp across a winter that will not end.', official: true },
  { title: 'A Field Guide to Small Machines', author: 'Ruth Achebe', description: 'Essays on clocks, music boxes and the joy of things with exactly one job.', official: true },
  { title: 'The Cartographer of Rain', author: 'Lena Sato', description: 'A mapmaker charts the weather of a city where it has rained for a hundred years, and finds a dry street that should not exist.', official: true },
  { title: 'Orbit of the Paper Moon', author: 'Daniel Okoye', description: 'A children\'s astronomer builds a moon out of paper for a town that has never seen the real one.', official: true },
  { title: 'Kitchen Notes', author: 'Léo Moreau', description: 'Recipes, ratios and stained-page wisdom from a home cook\'s notebook.', uploader: 'leo' },
  { title: 'Routes and Resets', author: 'Jonas Lindqvist', description: 'A friendly introduction to speedrunning: routing, practice and keeping it fun.', uploader: 'jonas' },
  { title: 'Sixteen Colours', author: 'Mika Tanaka', description: 'A pocket guide to limited palettes, dithering and drawing with constraints.', uploader: 'mika' },
  { title: 'The Quiet Orchard', author: 'Beatrix Lowe', description: 'A cozy mystery in a village where the apples are always one short.', official: true },
  { title: 'Signals from the Shallows', author: 'Priya Raman', description: 'Short stories about tide pools, radio hobbyists and the small hours.', uploader: 'priya' },
  { title: 'Modular Thinking', author: 'Ada Okafor', description: 'How patch cables taught me to think in systems. Notes on synthesis, spreadsheets and play.', uploader: 'ada' },
  { title: 'Winter at the Observatory', author: 'Noor Haddad', description: 'A season of cold nights, warm tea and the slow wheel of the constellations.', uploader: 'noor' },
];

export const COLLECTIONS: { slug: string; title: string; description: string; owner?: string; books: number[] }[] = [
  { slug: 'staff-picks', title: 'Staff Picks', description: 'Books the team keeps pressing into people\'s hands.', books: [0, 1, 3, 8] },
  { slug: 'cozy-mysteries', title: 'Cozy Mysteries', description: 'Tea, rain and a puzzle that is never quite what it seems.', owner: 'priya', books: [0, 8, 3] },
  { slug: 'makers-shelf', title: 'The Maker\'s Shelf', description: 'For people who like to build things, from synths to sourdough.', owner: 'ada', books: [2, 10, 5, 7] },
];

export const PARAGRAPHS = [
  'The rain had been falling since before anyone could remember, and the city had long since stopped minding it. Gutters sang, awnings drummed, and the old canals rose and fell like the breathing of a sleeping animal.',
  'She kept the ledger open on the table, its pages soft from years of careful turning. Every entry was a small promise: this happened, someone saw it, and now it would not be forgotten.',
  'There is a particular silence that belongs to workshops after midnight. The tools hang in their outlines on the wall, the solder has cooled, and the only sound is the clock you finished building three winters ago.',
  'They traded signals across the dark water every evening at nine. Long, short, long. It was not quite a language, but it was more than enough.',
  'By the time the kettle boiled, the stars had shifted half a hand to the west. She wrote the time in the margin, drew a small circle for the planet, and poured the tea.',
  'Nothing in the orchard was ever counted twice by the same person. That was the rule, and like all good rules it had been broken exactly once, on the night everything began.',
  'A map is an argument about what matters. This one argued, quietly and persistently, that there was a dry street somewhere in the city, and that someone had walked it recently.',
  'He played the tune again, slower this time, listening for the place where the melody wanted to turn. Songs, he had learned, will tell you where they are going if you let them.',
];

export interface SampleEvent {
  title: string;
  description: string;
  daysFromNow: number;
  hour: number;
  durationH: number;
  host?: string;
  community?: string;
  venue: 'URL' | 'IRL';
  venueRef: string;
  capacity?: number;
  rsvps: string[];
}

export const EVENTS: SampleEvent[] = [
  { title: 'Weekly 16x16 Pixel Challenge', description: 'This week\'s theme: lighthouses. Post your piece in the community before Sunday.', daysFromNow: 2, hour: 18, durationH: 2, community: 'pixel-artists', venue: 'URL', venueRef: 'https://example.com/pixel-challenge', rsvps: ['ada', 'sam', 'mika', 'wren'] },
  { title: 'Book Club: Salt and Starlight', description: 'Monthly discussion. We cover chapters 1 to 12. Snacks encouraged, spoilers tagged.', daysFromNow: 5, hour: 19, durationH: 1.5, community: 'book-club', venue: 'URL', venueRef: 'https://example.com/book-club-call', capacity: 20, rsvps: ['priya', 'leo', 'noor', 'mika'] },
  { title: 'Geminids Watch Party', description: 'Rooftop meteor watching with hot chocolate. Bring a blanket and a red flashlight.', daysFromNow: 1, hour: 22, durationH: 3, host: 'noor', venue: 'IRL', venueRef: 'Rooftop garden, Amman', capacity: 15, rsvps: ['noor', 'ada', 'priya'] },
  { title: 'Speedrun Marathon: Winter Warmup', description: 'Six runs, two races and a lot of resets. Come cheer in chat.', daysFromNow: 8, hour: 15, durationH: 6, community: 'speedrunning', venue: 'URL', venueRef: 'https://example.com/marathon', rsvps: ['jonas', 'sam', 'mika'] },
  { title: 'Sourdough Clinic', description: 'Bring your starter questions. Leo answers everything, including the embarrassing ones.', daysFromNow: 4, hour: 11, durationH: 1, host: 'leo', venue: 'URL', venueRef: 'https://example.com/sourdough', capacity: 30, rsvps: ['wren', 'priya'] },
  { title: 'Open Mic: Folk Corner', description: 'Songs, poems and stories. Sign up for a five-minute slot or just listen.', daysFromNow: 10, hour: 20, durationH: 2, host: 'wren', venue: 'URL', venueRef: 'https://example.com/open-mic', rsvps: ['wren', 'ada', 'leo', 'noor', 'mika'] },
];

export const BLOG_POSTS = [
  { slug: 'sample-a-winter-of-small-updates', title: 'A winter of small updates', description: 'Fifty little fixes that add up to a calmer, faster site.', tags: ['updates', 'site'], daysAgo: 3, body: 'Some months are about big launches. This one was about the small stuff: faster pages, kinder empty states and a hundred papercuts sanded down.\n\n## What changed\n\n- The library loads covers at shelf size first.\n- Explore shows trending tags as they happen.\n- Wallet statements are easier to read.\n\n## What is next\n\nMore of the same, honestly. Small, steady and in the open.' },
  { slug: 'sample-behind-the-library', title: 'Behind the library shelf', description: 'How books, collections and reading progress fit together.', tags: ['library', 'reading'], daysAgo: 9, body: 'The library started as a single shelf of PDFs. Today it has collections, reading goals and highlights.\n\n## Collections\n\nAnyone can make a collection: a hand-picked shelf with a title and a story. The best ones get featured.\n\n## Reading goals\n\nSet a yearly target in books or pages and watch the bar fill as you read.' },
  { slug: 'sample-community-spotlight-night-sky', title: 'Community spotlight: Night Sky', description: 'Meet the people counting meteors on rooftops.', tags: ['community', 'spotlight'], daysAgo: 16, body: 'Night Sky began with one post about Saturn and a borrowed telescope. It is now one of the friendliest corners of the site.\n\n> Clear skies are a gift. Sharing them is the point.\n\nIf you have ever wondered what that bright dot is, this is your place.' },
  { slug: 'sample-creator-storefronts', title: 'Creator storefronts are here', description: 'Sell digital goods for coins, straight from your profile.', tags: ['creators', 'store'], daysAgo: 24, body: 'Storefronts let creators sell digital goods for coins: palettes, presets, sheet music, recipes.\n\n## How it works\n\nAdd a product, set a price and share the link. Buyers get the deliverable instantly.' },
];

export const NEWS = [
  { title: 'Astronomers map a stellar nursery in unprecedented detail', category: 'Space', description: 'A new survey reveals thousands of young stars forming inside a nearby molecular cloud.', publisher: 'Sample Science Desk', featured: true, hoursAgo: 2, style: 'orbits' as const },
  { title: 'Indie game sales surge during winter festival', category: 'Gaming', description: 'Small studios report record weekends as players hunt for cozy titles.', publisher: 'Sample Games Wire', hoursAgo: 5, style: 'grid' as const },
  { title: 'City libraries extend evening hours for the holidays', category: 'World', description: 'Reading rooms will stay open late through January, with free hot drinks on weekends.', publisher: 'Sample Daily', hoursAgo: 9, style: 'landscape' as const },
  { title: 'New battery chemistry promises cheaper grid storage', category: 'Technology', description: 'Researchers report a sodium-based cell that keeps 90% of its capacity after 5,000 cycles.', publisher: 'Sample Tech Review', hoursAgo: 14, style: 'waves' as const },
  { title: 'Coastal wetlands are recovering faster than expected', category: 'Climate', description: 'Restoration projects show seagrass returning within three seasons.', publisher: 'Sample Earth Report', hoursAgo: 20, style: 'landscape' as const },
  { title: 'Small study links daily walks to better sleep', category: 'Health', description: 'Participants who walked 30 minutes a day reported falling asleep faster.', publisher: 'Sample Health Journal', hoursAgo: 28, style: 'blobs' as const },
];

export const PREDICTIONS = [
  { title: 'Will the farming game hit 1.0 before summer?', description: 'Resolves YES if Sam ships version 1.0 before June 21.', status: 'OPEN' as const, pYes: 0.62, closesInDays: 120, creator: 'jonas', volume: 4200 },
  { title: 'Will the Book Club finish "Salt and Starlight" on schedule?', description: 'Resolves YES if the final discussion happens by the end of the month.', status: 'OPEN' as const, pYes: 0.78, closesInDays: 18, creator: 'priya', volume: 1800 },
  { title: 'Will Jonas break 14:00 in Void Breaker any% this month?', description: 'Resolves YES on a verified run under 14:00.000.', status: 'OPEN' as const, pYes: 0.35, closesInDays: 20, creator: 'sam', volume: 6100 },
  { title: 'Will it snow in Lyon on Christmas Day?', description: 'Resolves using the city weather station report.', status: 'OPEN' as const, pYes: 0.18, closesInDays: 11, creator: 'leo', volume: 950 },
  { title: 'Did the Geminids exceed 150 meteors per hour this year?', description: 'Resolved from the Night Sky community count.', status: 'RESOLVED_YES' as const, pYes: 0.9, closesInDays: -2, creator: 'noor', volume: 3300 },
  { title: 'Will the pixel challenge get 50 entries in a week?', description: 'Resolved after the challenge closed with 41 entries.', status: 'RESOLVED_NO' as const, pYes: 0.2, closesInDays: -6, creator: 'mika', volume: 2100 },
];

export const PRODUCTS = [
  { seller: 'mika', title: 'Sixteen-colour palette pack', description: 'Eight hand-tuned limited palettes in .hex and .gpl formats.', price: 120, sales: 34 },
  { seller: 'ada', title: 'FM glass-harmonica patch', description: 'The patch from the post, with notes on every operator.', price: 80, sales: 12 },
  { seller: 'leo', title: 'Weeknight recipe cards', description: 'Twenty printable cards for dinners under 30 minutes.', price: 60, sales: 21 },
  { seller: 'wren', title: 'Harbour Lights: sheet music', description: 'Lead sheet and guitar tab for the new tune.', price: 45, sales: 8 },
  { seller: 'sam', title: 'Farming game soundtrack demo', description: 'Six early tracks from the game, as high-quality downloads.', price: 150, sales: 40 },
  { seller: 'jonas', title: 'Void Breaker route notes', description: 'A full annotated any% route with practice tips.', price: 90, sales: 17 },
];

/** Cosmetic resale listings: seller, catalog item id, price. */
export const COSMETIC_LISTINGS: [string, string, number][] = [
  ['mika', 'frame.neon', 900],
  ['sam', 'badge.crown', 1500],
  ['ada', 'color.ocean', 400],
  ['noor', 'banner.galaxy', 1200],
  ['jonas', 'frame.fire', 950],
  ['priya', 'badge.heart', 320],
];

/** Owned cosmetics per user; the first of each is equipped. */
export const INVENTORY: Record<string, string[]> = {
  ada: ['color.mint', 'badge.bolt', 'color.ocean'],
  mika: ['frame.gold', 'color.sunset', 'frame.neon'],
  jonas: ['badge.fire', 'frame.fire'],
  priya: ['color.violet', 'badge.heart'],
  leo: ['badge.star'],
  sam: ['frame.rainbow', 'badge.crown', 'color.gold'],
  noor: ['color.x.teal', 'banner.galaxy'],
  wren: ['badge.newcomer'],
};

export const ACHIEVEMENTS = [
  'social.first_post', 'social.posts_10', 'social.first_follower', 'social.first_like_given', 'social.first_comment',
  'social.profile_complete', 'economy.first_purchase', 'economy.first_tip_sent', 'economy.first_tip_received',
  'economy.coins_1000', 'special.streak_7', 'special.streak_30',
];

export const GUESTBOOK: [string, string, string][] = [
  ['mika', 'ada', 'Your synth posts are the best part of my feed. Keep patching!'],
  ['mika', 'priya', 'Thanks for the book recs. The lighthouse one made me cry.'],
  ['mika', 'leo', 'Stopping by to say the cookie recipe worked first try.'],
  ['ada', 'sam', 'Frog races forever.'],
  ['ada', 'noor', 'Saw Saturn because of you. Thank you!'],
  ['noor', 'priya', 'Clear skies and good books, always.'],
  ['sam', 'jonas', 'Can I speedrun your guestbook?'],
  ['priya', 'wren', 'Harbour Lights is stuck in my head in the best way.'],
];

export const KUDOS: [string, string, string][] = [
  ['ada', 'mika', 'Helped me pick a palette for my synth panel'],
  ['sam', 'jonas', 'Found three sequence breaks in my game before launch'],
  ['priya', 'noor', 'Ran a wonderful beginner stargazing night'],
  ['leo', 'wren', 'Played at our dinner party, everyone sang along'],
  ['mika', 'priya', 'Curated the best cozy reading list'],
  ['noor', 'ada', 'Built a light-pollution calculator for the community'],
];

export const VIBES = [
  { slug: 'sample-lava-lamp', title: 'Lava Lamp', prompt: 'A relaxing lava lamp with drifting blobs', owner: 'ada', hue: 18 },
  { slug: 'sample-pocket-garden', title: 'Pocket Garden', prompt: 'A tiny garden that grows when you click', owner: 'leo', hue: 120 },
  { slug: 'sample-star-sketcher', title: 'Star Sketcher', prompt: 'Draw your own constellations on a night sky', owner: 'noor', hue: 230 },
  { slug: 'sample-pixel-pond', title: 'Pixel Pond', prompt: 'A pixel art pond with ripples and frogs', owner: 'mika', hue: 190 },
  { slug: 'sample-split-timer', title: 'Split Timer', prompt: 'A speedrun timer with splits and a personal best', owner: 'jonas', hue: 280 },
];

export const DM_SCRIPT: [string, string][] = [
  ['ada', 'Did you see the pixel challenge theme? Lighthouses!'],
  ['mika', 'Yes!! Already have three thumbnails sketched.'],
  ['ada', 'Can I use one as a synth panel graphic if it wins?'],
  ['mika', 'Only if I get a copy of the patch 😄'],
  ['ada', 'Deal. Sending it over tonight.'],
];
