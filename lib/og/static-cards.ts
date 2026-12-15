/**
 * The static Open Graph cards, and which paths they answer for.
 *
 * Most of the site's pages are section indexes and marketing pages: they have no
 * row in a database to render a card from, and wiring an `image:` into each of
 * them by hand is exactly the kind of per-route bookkeeping that ends up half
 * done — which is how nearly every page on the site came to unfurl as the same
 * one generic image.
 *
 * So the mapping lives here instead, as data. `scripts/gen-og-cards.tsx` renders
 * one PNG per entry into `public/images/og/`, and `buildMeta` in `lib/seo.ts`
 * resolves a path to its card automatically — longest matching prefix wins, so
 * `/games/hearthworks` inherits the games card unless it names its own (it does:
 * a dynamic one).
 *
 * This module is **client-safe** — plain data, no renderer — because `lib/seo`
 * imports it and `buildMeta` runs during SSR of every route.
 */

import { OG_CARD_VERSION, staticCardImageFor } from '@/lib/og/static-card-index';

export interface StaticCard {
  /** Path prefix this card answers for. `/` matches only the home page. */
  path: string;
  /** Basename under `public/images/og/`, without the extension. */
  file: string;
  /** The kicker: what kind of page this is. */
  eyebrow: string;
  title: string;
  subtitle: string;
  /** Optional figures, for sections that have a countable inventory. */
  stats?: {
    value: string;
    label: string;
    lead?: boolean;
  }[];
  /**
   * The section's own picture, a `public/`-relative path, drawn beside the text. Only for a section that belongs to
   * one thing with key art (a game, an app, the TF2 logo): a section about nothing in particular has no picture to
   * show, and a stock one would be worse than the empty pane.
   */
  art?: string;
  /**
   * Draw a few of the catalog's own cards beside the text instead of one picture: four entries with art, picked at
   * random each time the card is rendered (`/api/og/section/$file`), so the apps card shows the apps rather than
   * describing them.
   */
  gallery?: 'apps';
}

/**
 * Ordered longest-path-first at lookup time, not here — keep this list grouped
 * by area so it stays readable.
 */
export const STATIC_CARDS: StaticCard[] = [
  {
    path: '/',
    file: 'default',
    eyebrow: 'The everything platform',
    title: 'Make it, play it, share it.',
    subtitle: 'A social-first home for original games, creative tools, music, learning, and the people making them.',
    stats: [
      {
        value: '23',
        label: 'games',
        lead: true,
      },
      {
        value: '17',
        label: 'apps',
      },
      {
        value: '9',
        label: 'languages',
      },
    ],
  },
  {
    path: '/games',
    file: 'games',
    eyebrow: 'Games',
    title: 'Games, in the browser.',
    subtitle: 'Party games, puzzles, roguelikes and 3D — multiplayer where it matters, no download anywhere.',
    stats: [
      {
        value: '23',
        label: 'to play',
        lead: true,
      },
    ],
  },
  {
    path: '/apps',
    file: 'apps',
    eyebrow: 'Apps',
    title: 'Apps you can just open and use.',
    subtitle: 'Watch videos with friends, learn piano, study, write code.',
    stats: [
      {
        value: '17',
        label: 'apps',
        lead: true,
      },
    ],
    gallery: 'apps',
  },
  {
    path: '/blog',
    file: 'blog',
    eyebrow: 'Devlog',
    title: 'How the site gets built.',
    subtitle: 'Notes on the design language, the physics, the rewrites, and what each one cost.',
  },
  {
    path: '/elections',
    file: 'elections',
    eyebrow: 'Elections',
    title: 'Live results. Your calls.',
    subtitle: 'Every race, every margin, updated every 20 seconds — plus the map you paint yourself.',
    stats: [
      {
        value: '35',
        label: 'Senate',
        lead: true,
      },
      {
        value: '435',
        label: 'House',
      },
      {
        value: '36',
        label: 'governors',
      },
    ],
  },
  {
    path: '/news',
    file: 'news',
    eyebrow: 'News',
    title: 'What changed, and when.',
    subtitle: 'Releases, write-ups and announcements from RMH Studios.',
  },
  {
    path: '/news/stories',
    file: 'news-stories',
    eyebrow: 'News',
    title: 'Stories that keep going.',
    subtitle: 'Related articles kept together on one dated timeline, with a follow for the ones you want to track.',
  },
  {
    path: '/rmhladder',
    file: 'rmhladder',
    eyebrow: 'RMH Ladder',
    title: 'Verified early-career jobs.',
    subtitle: 'Internships and new-grad roles, pulled from company boards, checked for whether they are still open.',
  },
  {
    path: '/library',
    file: 'library',
    eyebrow: 'Library',
    title: 'The reading room.',
    subtitle: 'Books, albums and collections, kept in one place and readable in the browser.',
  },
  {
    path: '/daily',
    file: 'daily',
    eyebrow: 'Daily puzzles',
    title: 'A new set every day.',
    subtitle: 'One run at each, a shared board, and a streak worth keeping.',
  },
  {
    path: '/market',
    file: 'market',
    eyebrow: 'Marketplace',
    title: 'Themes, cosmetics and cards.',
    subtitle: 'Bought with coins you earned, made by people who play here.',
  },
  {
    // `/pricing` is a redirect into this page's default tab now, so the card
    // answers for `/store` — which otherwise fell through to `default.png`.
    path: '/store',
    file: 'pricing',
    eyebrow: 'Membership',
    title: 'Everything, or everything plus.',
    subtitle: 'The whole platform is free. Membership adds coins, cosmetics and the developer API.',
  },
  {
    path: '/leaderboard',
    file: 'leaderboard',
    eyebrow: 'Leaderboards',
    title: 'Who is actually winning.',
    subtitle: 'Ranked ladders, arcade boards and daily streaks, across every game on the site.',
  },
  {
    path: '/rmh-capital',
    file: 'rmh-capital',
    eyebrow: 'RMH Capital',
    title: 'RMH Capital',
    subtitle: 'The investment arm of RMH Studios.',
  },
  {
    path: '/rmh-datacenter',
    file: 'rmh-datacenter',
    eyebrow: 'RMH Datacenter',
    title: 'RMH Datacenter',
    subtitle: 'Six campuses, 148 MW, one backbone.',
  },
  {
    path: '/rmh-research',
    file: 'rmh-research',
    eyebrow: 'RMH Research',
    title: 'Every paper. Every field. One bench.',
    subtitle: 'Look up any paper or researcher, read what is free, measure the r-index.',
  },
  {
    path: '/rmh-pmc',
    file: 'rmh-pmc',
    eyebrow: 'RMH PMC',
    title: 'RMH PMC',
    subtitle: 'Operations, intelligence and capability.',
  },
  {
    path: '/deeplink',
    file: 'deeplink',
    eyebrow: 'RMH Deeplink',
    title: 'Cyberware for sight, thought and strength.',
    subtitle: 'Neural links, optical implants and replacement limbs.',
  },
  {
    path: '/ventures',
    file: 'ventures',
    eyebrow: 'Ventures',
    title: 'The rest of the portfolio.',
    subtitle: 'What RMH Studios runs beyond the platform itself.',
  },
  {
    path: '/med',
    file: 'med',
    eyebrow: 'RMH Med Schools',
    title: 'Med school cycles, reported daily.',
    subtitle: 'Interview invites and decisions by school and day, from CycleTrack, Admit.org and SDN.',
  },
  {
    path: '/med/live',
    file: 'med-live',
    eyebrow: 'RMH Med Schools',
    title: 'Live reported events.',
    subtitle: 'The latest interview invites and decisions reported across schools, with no names.',
  },
  {
    path: '/deadlock',
    file: 'deadlock',
    eyebrow: 'RMH Deadlock',
    title: 'The RMH Stack, game by game.',
    subtitle: 'Win rates, kills, deaths, assists and souls for every member, and a daily briefing on the day.',
  },

  // ── Sections that used to unfurl as the home card ───────────────────────────────────────────────────────────
  // Every entry below answers for a page that had no card of its own, so a link to `/tf2/workshop` and a link to
  // `/communities` and a link to the home page were the same picture. Copy rules (design.md §1): short, literal, the
  // eyebrow says what kind of page it is, the title is a sentence and not a slogan, the subtitle is one line.
  {
    path: '/communities',
    file: 'communities',
    eyebrow: 'Communities',
    title: 'Find your people.',
    subtitle: 'Public communities with their own spaces, events and conversation.',
  },
  {
    path: '/groups',
    file: 'groups',
    eyebrow: 'Group chats',
    title: 'Talk it through.',
    subtitle: 'Start a group chat with friends, or drop into a public room.',
  },
  {
    path: '/create/builds',
    file: 'user-builds',
    eyebrow: 'User builds',
    title: 'Made here, by members.',
    subtitle: 'Games and apps published by the community.',
  },
  {
    path: '/create/personas',
    file: 'personas',
    eyebrow: 'AI personas',
    title: 'Characters you can talk to.',
    subtitle: 'Create a persona, give it a voice, and chat across the site.',
  },
  {
    path: '/create',
    file: 'create',
    eyebrow: 'Create',
    title: 'Make something here.',
    subtitle: 'Shareable pages, community builds and AI personas, in one place.',
  },
  {
    path: '/create/builds',
    file: 'user-builds',
    eyebrow: 'User builds',
    title: 'Made here, by members.',
    subtitle: 'Games and apps published by the community.',
  },
  {
    path: '/builds',
    file: 'user-builds',
    eyebrow: 'User builds',
    title: 'Made here, by members.',
    subtitle: 'Games and apps published by the community.',
  },
  {
    path: '/developer',
    file: 'developer',
    eyebrow: 'Developer API',
    title: 'Build on RMH Studios.',
    subtitle: 'Scoped API keys, a documented REST API, webhooks and quotas.',
  },
  {
    path: '/rmh-research/psychology',
    file: 'psychology',
    eyebrow: 'Psychology',
    title: 'The research behind the site.',
    subtitle: 'What a century of research found, and where you meet it here.',
    // The page's own pictures: four of the portraits it credits (Zeigarnik,
    // Kahneman, Csikszentmihalyi, Jung), composited by hand from
    // public/images/psychology/*.webp.
    art: '/images/psychology/og-art.jpg',
  },
  {
    path: '/site-history',
    file: 'site-history',
    eyebrow: 'Site history',
    title: 'Every version of the site.',
    subtitle: 'Each homepage redesign and each game and app as it arrived, from the first commit to today.',
  },
  {
    path: '/progress',
    file: 'progress',
    eyebrow: 'Progress',
    title: 'Your level, your streak, your year.',
    subtitle: 'Achievements, the weekly recap, Wrapped, and the last 24 hours on RMH Studios.',
  },
  {
    path: '/arcade',
    file: 'arcade',
    eyebrow: 'Arcade',
    title: "Today's challenges and the standings.",
    subtitle: 'Daily challenges, your streak and your ranked standing.',
  },
  {
    path: '/compete',
    file: 'compete',
    eyebrow: 'Compete',
    title: 'Ladders, brackets, records and stakes.',
    subtitle: 'Ranked, tournaments, replay-verified speedruns, wager matches and the player leaderboard.',
  },
  {
    path: '/connections',
    file: 'connections',
    eyebrow: 'Connections grids',
    title: 'Find the four groups of four.',
    subtitle: 'Member-made Connections grids. Solve them, rate them and catch the daily pick.',
  },
  {
    path: '/lights-out/boards',
    file: 'lights-out-boards',
    eyebrow: 'Lights Out boards',
    title: 'Turn every light off.',
    subtitle: 'Boards members made for Lights Out. Solve them in the fewest moves, or make one of your own.',
  },
  {
    path: '/quotes',
    file: 'quotes',
    eyebrow: 'Steve Jobs quotes',
    title: 'Stay hungry. Stay foolish.',
    subtitle: 'Quotes on innovation, design, life and technology.',
  },
  {
    path: '/rmhbox-packs',
    file: 'rmhbox-packs',
    eyebrow: 'RMHBox prompt packs',
    title: 'Write the prompts. Play them tonight.',
    subtitle: 'Community-made Wit-War prompt packs to share by code and play in an RMHBox lobby.',
  },
  {
    path: '/kaikaidebtcounter',
    file: 'kaikaidebtcounter',
    eyebrow: 'Kaikai Debt Counter',
    title: 'Everything Kaikai owes, live.',
    subtitle: 'A compounding, public record. Anyone can add to it. Nobody can pay it down.',
  },
  {
    path: '/explore',
    file: 'explore',
    eyebrow: 'Explore',
    title: 'Find people, posts and places.',
    subtitle: 'Search the feed, communities, games and apps, or ask the feed a question.',
  },
  {
    path: '/sections',
    file: 'sections',
    eyebrow: 'Sections',
    title: 'Every place on RMH Studios.',
    subtitle: 'The feed, games, apps, communities, the store and the rest, as one list.',
  },
  {
    path: '/strategies',
    file: 'strategies',
    eyebrow: 'RMH Strategies',
    title: 'Puzzles, incidents and the sahur clock.',
    subtitle: 'Daily and practice puzzles, live incident reports and the countdown to the next sahur.',
  },
  {
    path: '/controller',
    file: 'controller',
    eyebrow: 'Phone controller',
    title: 'Your phone is the controller.',
    subtitle: 'Join a game on the big screen and play it from the phone in your hand.',
  },
  {
    path: '/help',
    file: 'help',
    eyebrow: 'Help',
    title: 'Ask the concierge.',
    subtitle: 'Games, apps, coins, settings, and where to find them.',
  },
  {
    path: '/roadmap',
    file: 'roadmap',
    eyebrow: 'Roadmap',
    title: 'What is coming next.',
    subtitle: 'Plus a public request board: vote on what you want and read the replies.',
  },
  {
    path: '/jams',
    file: 'jams',
    eyebrow: 'Game jams',
    title: 'One secret theme. One build.',
    subtitle: 'Ship it as a User Build and get rated by the community.',
  },
  {
    path: '/rings',
    file: 'rings',
    eyebrow: 'Webrings',
    title: 'Small circles, on purpose.',
    subtitle: 'Member-run rings, with previous and next on every profile.',
  },
  {
    path: '/rmh-cars',
    file: 'cars',
    eyebrow: 'RMH Cars',
    title: 'The Royal Mews.',
    subtitle: 'Seven coachbuilt bodies and the rideshare they run.',
  },
  {
    path: '/rmh-fashion',
    file: 'fashion',
    eyebrow: 'RMH Fashion',
    title: 'Cut from the body outward.',
    subtitle: 'Four collections, sixteen looks, and a 3D studio for a figure you design.',
  },
  {
    path: '/rebar-rutabaga',
    file: 'rebar-rutabaga',
    eyebrow: 'Restaurant',
    title: 'Rebar & Rutabaga.',
    subtitle: 'Nine spherified courses in a decommissioned Göteborg rebar foundry.',
  },
  {
    path: '/services',
    file: 'services',
    eyebrow: 'Services',
    title: 'Housing, jobs, rides and more.',
    subtitle: 'RMHHomes, RMHLadder, Rideshare, RMH Cars and RMH Fashion.',
  },
  {
    path: '/homes/rent-split',
    file: 'rent-split',
    eyebrow: 'RMHHomes',
    title: 'Split the rent fairly.',
    subtitle: 'By room size and features, with every number explained.',
  },
  {
    path: '/homes',
    file: 'homes',
    eyebrow: 'RMHHomes',
    title: 'Rentals and houses, posted by members.',
    subtitle: 'Search, map every result, save favorites, message the poster.',
  },
  {
    path: '/rmh-cars/rideshare',
    file: 'rideshare',
    eyebrow: 'RMH Rideshare',
    title: 'Request a ride, or drive.',
    subtitle: 'RMH-X, XL, Comfort and more, mapped on OpenStreetMap.',
  },
  {
    path: '/tf2/play',
    file: 'tf2-play',
    eyebrow: 'Team Fortress 2',
    title: 'Play TF2 in your browser.',
    subtitle: 'All nine classes, online or against bots.',
  },
  {
    path: '/tf2/workshop',
    file: 'tf2-workshop',
    eyebrow: 'TF2 Workshop',
    title: 'Community HUDs and loadouts.',
    subtitle: 'Preview, like, and copy them into your own.',
  },
  {
    path: '/tf2/loadout',
    file: 'tf2-loadout',
    eyebrow: 'TF2 Loadout Builder',
    title: 'Plan every class.',
    subtitle: 'Weapons, cosmetics, paints, unusuals and taunts.',
  },
  {
    path: '/tf2/hud-editor',
    file: 'tf2-hud-editor',
    eyebrow: 'TF2 HUD Editor',
    title: 'Build a HUD with a live preview.',
    subtitle: 'Then download it ready to install.',
  },
  {
    path: '/tf2',
    file: 'tf2',
    eyebrow: 'Team Fortress 2',
    title: 'TF2, in your browser.',
    subtitle: 'Play it, edit a HUD, build a loadout, share them in the workshop.',
  },
  {
    path: '/predictions',
    file: 'predictions',
    eyebrow: 'Predictions',
    title: 'Back your call.',
    subtitle: 'Prediction markets, plus casino games, played with RMH Coins.',
  },
  {
    path: '/qotd',
    file: 'qotd',
    eyebrow: 'Question of the day',
    title: 'One question. Everyone answers.',
    subtitle: 'Read the answers, or add your own.',
  },
  {
    path: '/tools',
    file: 'tools',
    eyebrow: 'Toolbox',
    title: 'Twenty tools. Nothing leaves your device.',
    subtitle: 'Text, JSON, regex, hashes, IDs, colours, dates and money, in the browser.',
  },
  {
    path: '/photo-of-the-day',
    file: 'photo-of-the-day',
    eyebrow: 'Photo of the day',
    title: 'Nominate. Vote. Feature.',
    subtitle: 'One image a day, chosen by members.',
  },
  {
    path: '/calendar',
    file: 'calendar',
    eyebrow: 'Calendar',
    title: 'Everything on this week.',
    subtitle: 'Puzzle drops, game nights, tournaments and events.',
  },
  {
    path: '/when',
    file: 'when',
    eyebrow: 'Find a time',
    title: 'Everyone paints when they are free.',
    subtitle: 'In their own timezone. The best slot rises to the top.',
  },
  {
    path: '/canvas',
    file: 'canvas',
    eyebrow: 'Community canvas',
    title: 'One pixel at a time.',
    subtitle: 'A shared canvas, with a timelapse when the event ends.',
  },
  {
    path: '/museum',
    file: 'museum',
    eyebrow: 'Site museum',
    title: 'Every era of RMH Studios.',
    subtitle: 'A timeline, with screenshots and what changed in each.',
  },
  {
    path: '/emoji-packs',
    file: 'emoji-packs',
    eyebrow: 'Emoji & stickers',
    title: 'Packs made by the community.',
    subtitle: 'Install the ones you like, or build your own.',
  },
  {
    path: '/study',
    file: 'study',
    eyebrow: 'RMHStudy',
    title: 'Flashcards that stick.',
    subtitle: 'Spaced repetition, public decks, and synced study rooms.',
    art: '/images/games/rmhstudy.webp',
  },
  {
    path: '/slice-it',
    file: 'slice-it',
    eyebrow: 'Slice It!',
    title: 'Upload a track. Get a chart.',
    subtitle: 'Then race up to eight players.',
    art: '/images/games/slice_it.webp',
  },
  {
    path: '/rmhbox',
    file: 'rmhbox',
    eyebrow: 'RMHbox',
    title: 'Every minigame, in one lobby.',
    subtitle: 'Leaderboards and match history for each.',
    art: '/images/games/rmhbox.webp',
  },
  {
    path: '/rmhcalculator',
    file: 'rmhcalculator',
    eyebrow: 'RMHCalculator',
    title: 'Answers with the working shown.',
    subtitle: 'A scientific and graphing calculator.',
    art: '/images/games/rmhcalculator.webp',
  },
  {
    path: '/dunesday',
    file: 'dunesday',
    eyebrow: 'Dunesday',
    title: 'An MCU and Dune marathon.',
    subtitle: 'Planned night by night, before Doomsday.',
  },
  {
    path: '/design',
    file: 'design',
    eyebrow: 'Design',
    title: 'Spatial minimalism.',
    subtitle: 'Simple color, editorial hierarchy, purposeful motion.',
  },
  // ── Adaptive Intelligence ──────────────────────────────────────────────────────────────────────────────────
  // One card per page, drawn in the microsite's keynote look by `lib/og/ai-card.server.tsx` (its own version,
  // `AI_CARD_VERSION`). The copy is each page's own hero, shortened: the title is the hero line, and a second sentence
  // in it is the hero's grey turn. `art` is the page's photograph or plate (the keynote prints of
  // `components/rmhtech/keynote/PageBand.tsx`, the memorial portrait for the index, the Atkins cyanotype for open
  // problems). The ground each card is drawn on is `AI_CARD_GROUND` in the renderer, held to the page registry by
  // `lib/og/__tests__/ai-card.test.ts`. The models and studies name their own cards from their `$param` routes.
  {
    path: '/adaptive-intelligence',
    file: 'adaptive-intelligence',
    eyebrow: 'A brain-simulation lab',
    title: 'The brain in silico. A spike at a time.',
    subtitle: 'Software that runs nervous systems on computers, and an Emulator that proposes, runs and validates.',
    art: '/adaptive-intelligence/keynote/memorial-900.webp',
  },
  {
    path: '/adaptive-intelligence/fly',
    file: 'ai-fly',
    eyebrow: 'FlyWire connectome',
    title: 'Fly brain. Spiking in your browser.',
    subtitle: 'An adult fruit fly’s wiring, run as spiking neurons that walk, feed, groom and take off.',
  },
  {
    path: '/adaptive-intelligence/lab',
    file: 'ai-lab',
    eyebrow: 'Compose and Evolve',
    title: 'Brain lab. Build a brain, or grow one.',
    subtitle: 'Wire spiking populations by hand, or let selection grow small brains that hunt food and flee.',
  },
  {
    path: '/adaptive-intelligence/models',
    file: 'ai-models',
    eyebrow: 'Neuron models',
    title: 'Every trace is a real run.',
    subtitle: 'Ways to turn a neuron, or a population, into equations, with the assumptions and what a step costs.',
    art: '/adaptive-intelligence/keynote/talk-portrait-2008-960.webp',
  },
  {
    path: '/adaptive-intelligence/models/lif',
    file: 'ai-model-lif',
    eyebrow: 'Neuron model · LIF-01',
    title: 'Leaky integrate-and-fire.',
    subtitle: 'One linear equation and a reset rule, the workhorse of large network simulations.',
    art: '/adaptive-intelligence/keynote/bitmap-1984.webp',
  },
  {
    path: '/adaptive-intelligence/models/izhikevich',
    file: 'ai-model-izhikevich',
    eyebrow: 'Neuron model · IZH-02',
    title: 'Izhikevich. Many firing patterns.',
    subtitle: 'A quadratic membrane equation and a recovery variable, so every cell type costs the same.',
    art: '/adaptive-intelligence/keynote/bitmap-1984.webp',
  },
  {
    path: '/adaptive-intelligence/models/hodgkin-huxley',
    file: 'ai-model-hodgkin-huxley',
    eyebrow: 'Neuron model · HH-03',
    title: 'Hodgkin–Huxley.',
    subtitle: 'Current balance across the membrane, with gates. The template for every conductance-based model.',
    art: '/adaptive-intelligence/keynote/bitmap-1984.webp',
  },
  {
    path: '/adaptive-intelligence/models/multicompartment',
    file: 'ai-model-multicompartment',
    eyebrow: 'Neuron model · MC-04',
    title: 'Multi-compartment.',
    subtitle: 'The cable equation, cut into cylinders. Input far out on a branch arrives smaller and later.',
    art: '/adaptive-intelligence/keynote/bitmap-1984.webp',
  },
  {
    path: '/adaptive-intelligence/models/rate',
    file: 'ai-model-rate',
    eyebrow: 'Neuron model · RM-05',
    title: 'Rate and mean-field.',
    subtitle: 'A population as one equation, so a sweep that would take a cluster takes a laptop.',
    art: '/adaptive-intelligence/keynote/bitmap-1984.webp',
  },
  {
    path: '/adaptive-intelligence/simulations',
    file: 'ai-simulations',
    eyebrow: 'Size against cost',
    title: 'Simulation studies. Every number checkable.',
    subtitle: 'A balanced network, a cortical column, a worm’s wiring diagram, an integrator study and a chip port.',
    art: '/adaptive-intelligence/keynote/wraps-up-2007-1280.webp',
  },
  {
    path: '/adaptive-intelligence/simulations/brunel-2000',
    file: 'ai-sim-brunel-2000',
    eyebrow: 'Spiking network',
    title: 'Which dynamical regime did the network land in?',
    subtitle: 'Is the activity asynchronous and irregular, or locked into synchrony? A run of the Brunel network.',
    art: '/adaptive-intelligence/keynote/leopard-2008-1280.webp',
  },
  {
    path: '/adaptive-intelligence/simulations/potjans-diesmann',
    file: 'ai-sim-potjans-diesmann',
    eyebrow: 'Cortical microcircuit',
    title: 'Cortex, wired from anatomy.',
    subtitle: 'Does the layered microcircuit reproduce the firing statistics it was built to explain at full scale?',
    art: '/adaptive-intelligence/keynote/leopard-2008-1280.webp',
  },
  {
    path: '/adaptive-intelligence/simulations/c-elegans',
    file: 'ai-sim-c-elegans',
    eyebrow: 'Connectome-constrained',
    title: 'A wiring diagram is not yet a model.',
    subtitle: 'How much of a worm’s behaviour is set by the wiring alone, and how much by the parameters left free?',
    art: '/adaptive-intelligence/keynote/leopard-2008-1280.webp',
  },
  {
    path: '/adaptive-intelligence/simulations/hh-dt-study',
    file: 'ai-sim-hh-dt-study',
    eyebrow: 'Numerics',
    title: 'How small must the time step be?',
    subtitle: 'First-spike error against step size for forward Euler and Runge–Kutta on the Hodgkin–Huxley model.',
    art: '/adaptive-intelligence/keynote/leopard-2008-1280.webp',
  },
  {
    path: '/adaptive-intelligence/simulations/neuromorphic-port',
    file: 'ai-sim-neuromorphic-port',
    eyebrow: 'Neuromorphic port',
    title: 'What does a network lose on a chip?',
    subtitle: 'At what weight precision and core mapping does a ported network still match the reference?',
    art: '/adaptive-intelligence/keynote/leopard-2008-1280.webp',
  },
  {
    path: '/adaptive-intelligence/emulator',
    file: 'ai-emulator',
    eyebrow: 'Runs you can repeat',
    title: 'The Emulator. One run, end to end.',
    subtitle: 'A simulation co-scientist. It proposes models, picks integrators and time steps, and logs every run.',
    art: '/adaptive-intelligence/keynote/macworld-2005-960.webp',
  },
  {
    path: '/adaptive-intelligence/method',
    file: 'ai-method',
    eyebrow: 'Method and validation',
    title: 'What it means for a simulation to match.',
    subtitle: 'Which statistics we use, and the ways a simulation can look right and be wrong.',
    art: '/adaptive-intelligence/keynote/wwdc-2007-960.webp',
  },
  {
    path: '/adaptive-intelligence/ledger',
    file: 'ai-ledger',
    eyebrow: 'Append-only record',
    title: 'The Ledger. Every run, chained.',
    subtitle: 'Model version, parameters, seed, integrator, hardware and output hashes. Every figure points back.',
    art: '/adaptive-intelligence/keynote/lasica-2007-1280.webp',
  },
  {
    path: '/adaptive-intelligence/compute',
    file: 'ai-compute',
    eyebrow: 'Compute budget',
    title: 'Size a brain simulation. Before it runs.',
    subtitle: 'Neurons, synapses, rate and time step in. Memory, synaptic events, FLOP and communication out.',
    art: '/adaptive-intelligence/keynote/tablet-2010-960.webp',
  },
  {
    path: '/adaptive-intelligence/neuromorphic',
    file: 'ai-neuromorphic',
    eyebrow: 'Neuromorphic hardware',
    title: 'A different machine. Memory beside the neuron.',
    subtitle: 'Chips that run spiking networks directly, with events instead of a clock and weights of a few bits.',
    art: '/adaptive-intelligence/keynote/gotfryd-1984-960.webp',
  },
  {
    path: '/adaptive-intelligence/ethics',
    file: 'ai-ethics',
    eyebrow: 'Ethics',
    title: 'Claims we do not make. And what we say instead.',
    subtitle: 'How we keep our claims honest, and the questions about simulated minds we do not pretend to answer.',
    art: '/adaptive-intelligence/keynote/headshot-2010-960.webp',
  },
  {
    path: '/adaptive-intelligence/open-problems',
    file: 'ai-open-problems',
    eyebrow: 'Open problems',
    title: 'What is not known, and what has not been done.',
    subtitle: 'What we would want settled before believing a bigger simulation, with an annotated bibliography.',
    art: '/images/adaptive-intelligence/atkins-plate.webp',
  },
  {
    path: '/adaptive-intelligence/careers',
    file: 'ai-careers',
    eyebrow: 'Careers',
    title: 'Founding engineers and scientists.',
    subtitle: 'To build the simulator, the record and the validation behind a brain on a computer.',
    art: '/adaptive-intelligence/keynote/joi-2007-960.webp',
  },
  {
    path: '/adaptive-intelligence/contact',
    file: 'ai-contact',
    eyebrow: 'Early access',
    title: 'Request access to the Emulator.',
    subtitle: 'Open to labs and companies that run spiking-network or compartmental simulations.',
    art: '/adaptive-intelligence/keynote/bitmap-2010.webp',
  },
  {
    path: '/adaptive-intelligence/credits',
    file: 'ai-credits',
    eyebrow: 'Credits',
    title: 'Every picture, and who made it.',
    subtitle: 'The photographs and plates on the site, with where each appears, who made it and its licence.',
  },
];

/** The credits page: the third-party works the site uses, from the records beside them. */
STATIC_CARDS.push({
  path: '/credits',
  file: 'credits',
  eyebrow: 'Credits',
  title: 'Who made what we use.',
  subtitle: 'The authors and licences of the pictures, fonts, sounds and code on RMH Studios.',
});

/** Legal pages share one card — they are the same kind of page. */
const LEGAL_PATHS = ['/terms', '/privacy', '/cookies', '/copyright', '/security'];
for (const path of LEGAL_PATHS) {
  STATIC_CARDS.push({
    path,
    file: 'legal',
    eyebrow: 'Legal',
    title: 'Terms, privacy and policies.',
    subtitle: 'How RMH Studios handles your account, your data and your content.',
  });
}

/** Cheap lookup index, longest path first so the most specific match wins. */
const BY_LENGTH = [...STATIC_CARDS].sort((a, b) => b.path.length - a.path.length);

/**
 * The static card a path should share, or null when nothing matches.
 *
 * `/` is exact-matched: without that, every path on the site would "match" the
 * home card by prefix and nothing else would ever be reached.
 */
export function staticCardFor(path: string): StaticCard | null {
  const clean = path.split(/[?#]/)[0].replace(/\/+$/, '') || '/';
  if (clean === '/') return BY_LENGTH.find((c) => c.path === '/') ?? null;
  return BY_LENGTH.find((c) => c.path !== '/' && (clean === c.path || clean.startsWith(`${c.path}/`))) ?? null;
}

/**
 * Where a card's image lives.
 *
 * Only `default` is a committed PNG now: the site-wide card has to exist as a plain file, because `__root.tsx`
 * advertises it, the legacy `/og.png` aliases it, and it is what every failure falls back to. Every other section
 * card is rendered on request by `/api/og/section/$file` (`lib/og/api/og.section.$file.server.ts`), so the figures on
 * it are read from the catalog when it is drawn and a new section is one entry here, with no PNG to regenerate and
 * commit. (The older section PNGs are still on disk: a link shared before this change still points at them.)
 */
// The card design's version lives with the path → file index the client reads
// (./static-card-index), so there is one definition of it.
export { OG_CARD_VERSION };

export function staticCardImage(card: StaticCard): string {
  return staticCardImageFor(card.file);
}
