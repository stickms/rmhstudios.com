/**
 * What a title's store page (`/games/store/{id}`) says beyond its catalog entry: a note from the developers and the key
 * features. Server-only, because the text of forty titles would otherwise ride with every page that reads the catalog;
 * the loader sends one title's. In English, like the catalog's own descriptions.
 *
 * Every line states something the title does today (the honesty rule of `lib/game-capabilities.ts`). The screenshots are
 * in `store-shots.server.ts`. `lib/games/__tests__/store-pages.test.ts` holds the parity with the catalog.
 */

export type StorePageCopy = {
  /** "From the developers": where to start, or what the title is built around. */
  note: string;
  features: string[];
};

export const STORE_PAGES: Record<string, StorePageCopy> = {
  // ── Games ──
  altair: {
    note: 'Your weapons fire on their own, so the only thing you steer is yourself. Stay alive long enough to evolve one weapon and a run changes shape. Coins you bring back buy upgrades that last.',
    features: [
      'Weapons that fire by themselves and evolve with the right item',
      'Pick one of three upgrades at every level',
      'Eight classes, three of them open from the start',
      'A 20-minute run, or 10 minutes in Double Time',
      'A shop between runs for permanent upgrades, and a bestiary to fill',
      'Play alone, or online with up to four',
    ],
  },
  csgo: {
    note: 'This is Dust II, rebuilt on our own browser engine. Start with offline practice against bots to get a feel for the movement, then sign in to host a match for friends.',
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
      'Five playable dreamers, each with a distinct shot',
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
    note: 'Hearthworks is in early access, so some of it is still rough. Start with one road, a few fields and a kitchen. When the harvest gets too big to pick by hand, let a machine or a hired helper do it.',
    features: [
      'Lay roads and raise cottages and market stalls on a floating island',
      'Plant, harvest, cook and sell to your neighbours',
      'Plan the town from above, or walk through it on foot',
      'Auto-harvesters and hired helpers for the routine work',
      'Build alone or together with friends',
    ],
  },
  'house-always-wins': {
    note: 'The deeper in debt you are, the stranger the casino gets. Pay it down for a steadier world, or leave it and see what changes.',
    features: [
      'Six connected wings, from the Lobby to the Vault',
      'Three abilities to unlock: a double jump, a dash and a wall climb',
      'Levers, pressure plates, lasers and camera cones',
      'Talk to the Dealer, Marlow, Vesper and Chief Doss',
      'Three Vault Keys and more than one ending',
    ],
  },
  'industrial-messiah': {
    note: 'Start by gathering manna by hand, then earn your first harvester. Bring a friend early: any world can be opened to others with a code, and whoever stays keeps it running when you go.',
    features: [
      'Play alone, or with up to eight in a world that passes from host to host',
      'Invite friends with a link or a code, and add a password if you like',
      'Lay out workshops, streams and golden tracks into a factory of your own',
      'Earn the serpents’ trust and ride them, or fight them',
      'Hold off four great houses, and answer a plague now and then',
      'It updates itself, on Windows, macOS and Linux',
    ],
  },
  keelsong: {
    note: 'Everything you do makes noise, and the keelback hunts by sound. Start with one small bloom near the outpost, watch the meter at the bottom of the screen, and walk home before it fills.',
    features: [
      'Play alone, or in a crew of up to eight with a code',
      'Cut salt by hand, or set the rake to work and guard it',
      'Fly a mothwing between the outpost and far blooms',
      'Ring a bell buoy to draw the keelback away',
      'Bank 400 salt to light the great lantern',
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
    note: 'Create a lobby, share the code and let the group vote. Word, trivia, action and creative games are all in the list, so try one of each to find out what your group likes.',
    features: [
      'Word, trivia, action and creative minigames',
      'Join with a code or a link',
      'Vote for what to play next',
      'Live scores, and a history of your matches',
      'Write your own prompt pack and share its code',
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
    note: 'The storm is meant to get ahead of you. Solve the challenge that is about to expire, not the one that looks easy.',
    features: [
      'Reaction, memory, pattern, spatial and math challenges at once',
      'Keep a streak to multiply your score',
      'The storm adapts to how you are doing',
      'Solo, multiplayer or a custom training storm',
    ],
  },
  'temple-of-joy': {
    note: 'The temple keeps going when the tab is shut. Visit once a day or leave it open all afternoon.',
    features: [
      'Twenty-four sources of joy and four hundred trophies',
      'A garden, a market, a choir of saints and a book of prayers',
      'Progress while you are away',
      'Give the temple back for Grace and climb again',
    ],
  },
  vega: {
    note: 'The board waits for you between waves, so take your time placing. Once your corridor holds, calling a wave early is worth points.',
    features: [
      'Eight instruments with three tiers each',
      'Specimens that armour, cloak, shield, split and heal',
      'A boss every fifth wave',
      'Three wards to hold',
      'Overtime to wave 100',
    ],
  },
  velum2099: {
    note: 'The city is generated, and so is the radio. Learn to shake off the police early: get boxed in and you are busted.',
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
    note: 'Set the pace you watch at and the planner lays out the nights. The plan can go to your calendar, an RSS reader or a Discord channel.',
    features: [
      'Every MCU film and series, plus Dune, night by night',
      'Subscribe by calendar, RSS or Discord',
      'Set a heavier or lighter evening for each day of the week',
      'An assistant to talk the plan over with',
    ],
  },
  mjify: {
    note: 'The result is made by moving the pixels of your picture, cell by cell. Bring an image of your own, or start with a preset.',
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
      'A model you can turn and check from every side',
      'All nine classes, with a saved loadout for each',
      'Share your favourites in the TF2 Workshop',
    ],
  },
  rmhcalculator: {
    note: 'The model does the arithmetic and shows its reasoning as it goes. Use Reasoner when the answer matters and Chat when you want it quickly.',
    features: [
      'Scientific and graphing modes',
      'Read the reasoning behind each answer',
      'Graphs plotted point by point',
      'Reasoner for accuracy, Chat for speed',
      'A notebook that works out one line at a time, on your device',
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
    note: 'RMH Code runs in your terminal and works with the AI provider you already use. Sign in with your RMH Studios account, build something, and publish it to User Builds from the same place.',
    features: [
      'A command-line tool for building with an AI assistant',
      'Works with Claude, Codex or Gemini',
      'A tmux workspace for longer sessions',
      'Sign in with your RMH Studios account',
      'Publish to User Builds when you are done',
    ],
  },
  rmhladder: {
    note: 'We read company job boards directly and check that a role is really early-career before it is listed. Save the ones you like and the tracker takes it from there.',
    features: [
      'Official company job boards, checked twice a day',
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
      'Touch-typing lessons for each part of the keyboard',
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
