/**
 * DRAFT, not used by any page yet: the text for a store page per title (a note from the developers and the key
 * features). Server-only, because the text of forty titles would otherwise ride with every page that reads the catalog.
 *
 * Not checked in full against the code. Known to need support or removal before anything shows it: RMH Box on a shared
 * screen, Altair's memories and cryo-sickness, and Studio's drum machine. The honesty rule of
 * `lib/game-capabilities.ts` applies: every line has to state something the title does today.
 */

export type StorePageCopy = {
  /** "From the developers": where to start, or what the title is built around. */
  note: string;
  features: string[];
};

export const STORE_PAGES: Record<string, StorePageCopy> = {
  // ── Games ──
  altair: {
    note: 'Altair is a story told through a deck. The memories you recover on Outpost 13 are the cards you play, so the choices about what to keep and what to leave behind are the plot as much as the strategy.',
    features: [
      'Explore Outpost 13, a mining station overrun by Echoes',
      'Build a deck from the memories you recover',
      'Watch your cryo-sickness: staying longer finds more and costs more',
      'Play alone, or with up to four people online',
    ],
  },
  csgo: {
    note: 'This is Dust II, rebuilt on our own browser engine. Start with offline practice against bots to get a feel for the movement, then host a match and send friends the link.',
    features: [
      'Bomb defusal with freeze time, a buy period and the money system, first to 16',
      'Deathmatch with instant respawns and free weapons',
      'Offline practice against bots at the difficulty you choose',
      'Peer-to-peer matches that carry on if the host leaves',
      'Keyboard and mouse, gamepad or touch',
    ],
  },
  'cursed-logic': {
    note: 'Every Protocol has a tell, and one of them lies. Take the training duel first: it teaches the stances and commands before anything is at stake.',
    features: [
      'Seven rogue Protocols, each with its own habits',
      'Pick a stance and a command while your opponent commits in secret',
      'Nine duels across five sectors on one pool of Integrity',
      'Scripts, a black market and round mutations that change the rules',
      'Optional Pacts that make a run harder and worth more',
    ],
  },
  'daily-puzzles': {
    note: 'Seven short puzzles a day, the same for everyone, so a score means something when you share it. Most take a few minutes.',
    features: [
      'Lights Out, Alibi, Spectrum, Outcast, Chainlink, Impostor and GlobeSet',
      'New puzzles every day',
      'A shareable result for each one',
      'Compare your best scores with friends',
    ],
  },
  'dream-rift': {
    note: 'Your hitbox is one small point. Once you trust that, the curtains stop looking impossible. Spell practice lets you repeat one pattern until you can read it.',
    features: [
      'Four playable dreamers, each with a distinct shot',
      'Three stages with mid-bosses, bosses and spell cards to capture',
      'Graze bullets for score and bomb when you have to',
      'Online co-op for up to four, where lag never costs you a life',
      'Spell practice for single patterns',
    ],
  },
  'gabriels-horn': {
    note: 'Everyone can see your dice except you. The rules take a minute to read, and the rest is deciding who at the table you believe.',
    features: [
      'Call each claim about your roll: truth or lie',
      'Wrong calls cost you cards, and so does playing one',
      'Four colours of effect, and sevens that swap whole hands',
      'Sound the horn when you think you are lowest',
      'Played online with other people',
    ],
  },
  'half-life-2': {
    note: 'These are the demo’s two Point Insertion maps on our own browser engine. We rebuilt the movement to match the original, so if you know how it should feel, it should feel right.',
    features: [
      'The arrival in City 17, from the train to the plaza',
      'Physics objects you can pick up, stack and throw',
      'Scripted sequences, soundscapes and closed captions',
      'Progress saved at the start of each level',
      'Keyboard and mouse, gamepad or touch',
    ],
  },
  hearthworks: {
    note: 'Hearthworks is in early access. Planning a town from above works today; walking it on foot, machines and hired helpers are what we are building next.',
    features: [
      'Lay roads and raise cottages and market stalls on a floating island',
      'Plant, harvest, cook and sell to your neighbours',
      'Plan everything from a bird’s-eye view',
      'Build alone or together with friends',
    ],
  },
  'house-always-wins': {
    note: 'The deeper in debt you are, the stranger the casino gets. That is the difficulty setting: pay it down for a steadier world, or leave it and see what changes.',
    features: [
      'Six connected wings, from the Lobby to the Vault',
      'Three abilities to unlock: a double jump, a dash and a wall climb',
      'Levers, pressure plates, lasers and camera cones',
      'Talk to the Dealer, Marlow, Vesper and Chief Doss',
      'Three Vault Keys and more than one ending',
    ],
  },
  'kowloon-knockout': {
    note: 'Try training first and pick a class by how it moves, not how it looks: every look fights with the same animations, so the class is what changes.',
    features: [
      'Nine fighter classes with combos and counters',
      'A 3D arena over 1997 Kowloon with a pixel filter',
      'Fight the CPU, or up to four players online',
      'Free-for-all and two against two',
      'Touch controls built for phones',
    ],
  },
  'laundry-sort': {
    note: 'Every garment is simulated cloth, so throwing works. A sock you flick across the room is often faster than one you carry.',
    features: [
      'Shirts, towels and socks that drape, fold and tumble',
      'Solo rounds against the clock',
      'Races for up to eight on the same laundry',
      'One fixed frame, so nobody sees more than anyone else',
    ],
  },
  'neon-driftway': {
    note: 'You drive from inside the cockpit. On a phone, turn motion on and look into the bend. On a desktop the camera stays put and the game plays the same.',
    features: [
      'Three levels: Sunset Freeway, Rainline and Night Circuit',
      'Close passes build your multiplier',
      'Grip that changes in the rain',
      'Look around with your phone’s motion sensor',
      'A side-by-side view for cardboard viewers',
    ],
  },
  nightrail: {
    note: 'The train is never going to slow down for you. Learn to drift the bends first, because every one you miss takes speed you have to earn back.',
    features: [
      'Drift, switch rails and jump gaps at full speed',
      'Eight tricks to flick through in the air',
      'Grind the edge rails to hold a combo together',
      'Five runs, from the harbor at dusk to the tunnels',
      'A trick of the week, picked from players’ runs',
    ],
  },
  portal: {
    note: 'Test chambers 00 to 10, on our own browser engine. Portals keep your momentum, so the way across a wide gap is usually a long way down.',
    features: [
      'Chambers 00 to 10 from the original game',
      'Look through a portal and see where it goes',
      'Cubes, buttons and energy balls',
      'Continue from the last chamber you reached',
      'Keyboard and mouse, gamepad or touch',
    ],
  },
  'rmh-tf2': {
    note: 'All nine classes on our own browser engine. Offline practice runs the bots on your own machine, so it is the quickest way to try a class before you join a server.',
    features: [
      'Nine classes with the stock weapons',
      'The classic maps',
      'Join a server, or host a room with bots',
      'Offline practice against bots',
      'Play with a HUD you made in TF2 HUD Editor',
    ],
  },
  rmhbox: {
    note: 'Open it on a shared screen and let everyone join from their phone. The minigames are short, so a round is a good way to find out which kind your group likes.',
    features: [
      'More than sixteen minigames: word, trivia, action and creative',
      'Join with a code or a link',
      'Vote for what to play next',
      'Live scores, and a history of your matches',
      'Prompt packs made by other players',
    ],
  },
  'signal-forge': {
    note: 'Play to the phrase. Cards that land on the signal hit harder, and finishing it sets off a burst that hits the whole room. Steady mode takes the clock away while you learn.',
    features: [
      'Over a hundred waveform cards',
      'Three acts with elites and two bosses each',
      'Bank Heat for a bigger burst, or vent it for Block',
      'Timed mode to a beat, or Steady mode at your pace',
      'Ten Ascension levels',
    ],
  },
  'slice-it': {
    note: 'Start with a song you already know: the cuts follow the music, and it is much easier to read a pattern you can hear coming.',
    features: [
      'Slice through beats and dodge what is in the way',
      'Upload your own tracks and play them',
      'Multiplayer lobbies',
      'Leaderboards for every song',
    ],
  },
  'synapse-storm': {
    note: 'Cards arrive faster than you can finish them, on purpose. Solve the one that is about to expire, not the one that looks easy.',
    features: [
      'Reaction, memory, pattern, spatial and math challenges at once',
      'Keep a streak to multiply your score',
      'The storm adapts to how you are doing',
      'Solo, multiplayer or a custom training storm',
    ],
  },
  'temple-of-joy': {
    note: 'The temple keeps going when the tab is shut. Check in once a day or leave it open all afternoon; both are good ways to play.',
    features: [
      'Twenty-four sources of joy and four hundred trophies',
      'A garden, a market, a choir of saints and a book of prayers',
      'Progress while you are away',
      'Give the temple back for Grace and climb again',
    ],
  },
  vega: {
    note: 'Place the Synapse and the Suppressor early and save the expensive instruments for the boss waves. Calling a wave early is worth points once your corridor holds.',
    features: [
      'Eight instruments with three tiers each',
      'Specimens that armour, cloak, shield, split and heal',
      'A boss every fifth wave',
      'Three wards to hold',
      'Overtime to wave 100',
    ],
  },
  velum2099: {
    note: 'The city is different every time. Learn to lose the police first: a delivery you finish with a tail is one you will not get paid for.',
    features: [
      'Courier runs through a generated city',
      'Drift physics and a combo multiplier for quick drops',
      'Police chases you can shake off',
      'A story mode as well as free driving',
      'Generated radio, rain and a VHS picture',
    ],
  },
  versecraft: {
    note: 'Tell it what kind of story you want, or roll the dice. If you like the one you get, share the seed: whoever opens it meets the same cast.',
    features: [
      'A new cast, setting and story from every seed',
      'Write poems that change how the cast see you',
      'Choices that carry across several acts',
      'Share a seed so others can play your version',
    ],
  },
  'void-breaker': {
    note: 'The shards around you are your shield and your score, and spending them is your best attack. The whole game is choosing when.',
    features: [
      'Collect shards that orbit you as a shield',
      'Slow time with Focus and dash through gaps',
      'Detonate the ring in a Void Burst',
      'A boss every five waves, and a boss rush',
    ],
  },

  // ── Apps ──
  dunesday: {
    note: 'Pick how many nights a week you have, and the planner does the arithmetic. Your calendar can subscribe to the schedule, so it updates when you move a night.',
    features: [
      'Every MCU film and series, plus Dune, night by night',
      'Subscribe by calendar, RSS or Discord',
      'Move a night and the rest follows',
      'An assistant to talk the plan over with',
    ],
  },
  mjify: {
    note: 'Nothing is painted over: the picture you get is made only of the pixels you put in. High-contrast images come out best.',
    features: [
      'Rearrange any picture into Marlon Jack',
      'Play the change forwards or in reverse',
      'Draw into the picture while it moves',
      'Save the result as a GIF',
    ],
  },
  'rmh-strategies': {
    note: 'This is where your progress across RMH Studios adds up. Open the dashboard to see what counts today.',
    features: [
      'One XP level across RMH products',
      'Puzzle leaderboards for Alibi, Spectrum, Outcast, Chainlink and Impostor',
      'Safehouse reading that opens as you level up',
      'Sahur Mode at 3 AM, with triple XP',
    ],
  },
  'rmh-tf2-hud': {
    note: 'Start from the default HUD and change one thing. The preview shows where each panel lands at your resolution, so you find out before the game does.',
    features: [
      'Edit every .res file, by code or by hand',
      'Preview at your resolution with any health, ammo or class',
      'Check fonts, colours and textures for mistakes',
      'Run the game with your HUD on it',
      'Download a zip that is ready to install',
    ],
  },
  'rmh-tf2-loadout': {
    note: 'Pick a class, dress it and turn it around. The item list refreshes itself when the game updates, so new items show up without a new version from us.',
    features: [
      'Weapons, cosmetics, paints, unusual effects and taunts',
      'A 3D model you can turn',
      'All nine classes, with a saved loadout for each',
      'Share a loadout with a link',
    ],
  },
  rmhcalculator: {
    note: 'The model does the arithmetic and shows its reasoning as it goes. Use Reasoner when the answer matters and Chat when you want it quickly.',
    features: [
      'Scientific and graphing modes',
      'Read the reasoning behind each answer',
      'Graphs plotted point by point',
      'Reasoner for accuracy, Chat for speed',
    ],
  },
  rmhcharacters: {
    note: 'Every number on the sheet is worked out from the rules, so you can check where it came from. The rules used are the 2024 D&D 5e rules and the Pathfinder 2e Remaster.',
    features: [
      'Character creation, step by step, for both games',
      'Track hit points, slots and conditions at the table',
      'See what a level gives you before you take it',
      'Import from and export to Foundry VTT, Pathbuilder 2e and D&D Beyond',
      'Print a PDF sheet',
    ],
  },
  rmhcode: {
    note: 'RMH Code runs in your terminal. Sign in with your RMH Studios account, build something, and publish it to User Builds from the same place.',
    features: [
      'A command-line tool for building with an AI assistant',
      'Sign in with your RMH Studios account',
      'Publish to User Builds when you are done',
    ],
  },
  rmhladder: {
    note: 'We read company job boards directly and check that a role is really early-career before it is listed. Save the ones you like and the tracker takes it from there.',
    features: [
      'Official company job boards, checked every four hours',
      'Filters for verified early-career roles',
      'Track each application',
      'Compare your resume with a job',
    ],
  },
  rmhmusic: {
    note: 'Play into a microphone, a MIDI keyboard or the keys on your screen. The app measures the delay of your setup first, so its timing is fair. It is a Beta, and more lessons are on the way.',
    features: [
      'Piano and guitar from the first note',
      'Flashcards for reading music that come back when you need them',
      'Ear training for intervals and chords',
      'Rhythm practice with a metronome',
      'A path that keeps your progress',
    ],
  },
  rmhstudy: {
    note: 'It is easier to keep going when someone else is. Open a room, share the link, and everyone’s timer starts together.',
    features: [
      'Study rooms on one shared timer',
      'Session goals and focus time',
      'Flashcard decks',
      'An AI tutor for solo sessions',
      'A study leaderboard',
    ],
  },
  rmhtube: {
    note: 'Paste a link, share the room, and everyone sees the same frame. If someone falls behind, the room catches them up.',
    features: [
      'Watch YouTube, Twitch or a direct video in sync',
      'A shared queue with votes to skip',
      'Live chat and reactions',
      'Rooms you join with a code',
    ],
  },
  rmhtype: {
    note: 'Practise alone until the passage feels slow, then open a room. In a race everyone gets the same text, so the only difference is you.',
    features: [
      'Solo practice with your speed and accuracy',
      'Races on the same passage',
      'A leaderboard for everyone',
      'Your progress over time',
    ],
  },
  studio: {
    note: 'Start with the drum machine and four bars. Everything you add after that is another track, and nothing needs installing.',
    features: [
      'Multi-track arrangement in your browser',
      'Built-in synths, drum machines, effects and samples',
      'Record audio and edit MIDI',
      'Mix and export',
    ],
  },
};
