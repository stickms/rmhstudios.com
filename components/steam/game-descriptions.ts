/**
 * A game's one-line description in the reader's language: its page's About card, and the localized page's meta
 * description (components/i18n/localized-head.ts).
 *
 * The English lives in the catalog, which is data the extractor cannot read, so each line is repeated here as a literal
 * `t()` call; components/i18n/localized-head.test.ts holds the two equal and the list complete. Covers the games with a URL
 * per language (lib/i18n/localized-paths.ts).
 */
type Translate = (key: string, options: { defaultValue: string }) => string;

const DESCRIPTIONS: Readonly<Record<string, (t: Translate) => string>> = {
  hearthworks: (t) =>
    t('seo:game-description-hearthworks', {
      defaultValue: 'Build a cozy town, farm and forage, cook and sell, in one world you plan from above.',
    }),
  rmhbox: (t) =>
    t('seo:game-description-rmhbox', {
      defaultValue: 'Join a lobby and play 16+ party minigames with friends.',
    }),
  altair: (t) =>
    t('seo:game-description-altair', {
      defaultValue: 'Survive the swarm on a deep-space mining rig, with weapons that fire themselves.',
    }),
  'daily-puzzles': (t) =>
    t('seo:game-description-daily-puzzles', {
      defaultValue: 'Seven daily brain games, fresh at midnight EST: Lights Out, Alibi, Spectrum and more.',
    }),
  versecraft: (t) =>
    t('seo:game-description-versecraft', {
      defaultValue: 'A visual novel that writes a new emotional story every time. Share your seed.',
    }),
  velum2099: (t) =>
    t('seo:game-description-velum2099', {
      defaultValue: 'Run timed deliveries across a neon city and outrun the police.',
    }),
  'synapse-storm': (t) =>
    t('seo:game-description-synapse-storm', {
      defaultValue: 'Juggle a storm of micro-challenges. Stay sharp.',
    }),
  'temple-of-joy': (t) =>
    t('seo:game-description-temple-of-joy', {
      defaultValue: 'A golden idle clicker about building an unreasonable amount of gladness.',
    }),
  'neon-driftway': (t) =>
    t('seo:game-description-neon-driftway', {
      defaultValue: 'A first-person 3D highway racer, steered from the driver’s seat.',
    }),
  'laundry-sort': (t) =>
    t('seo:game-description-laundry-sort', {
      defaultValue: 'Catch simulated cloth garments mid-air and sort them by wash.',
    }),
  'void-breaker': (t) =>
    t('seo:game-description-void-breaker', {
      defaultValue: 'An obsidian-and-gold arena shooter. Collect shards, dash, slow time, detonate.',
    }),
  'kowloon-knockout': (t) =>
    t('seo:game-description-kowloon-knockout', {
      defaultValue: 'A neon 3D brawler in 90s Hong Kong. Combos, and up to 4-player free-for-all or teams.',
    }),
  vega: (t) =>
    t('seo:game-description-vega', {
      defaultValue:
        'A clinical-horror tower defense. Hold the corridor against the specimens, wave by wave, to containment.',
    }),
  'signal-forge': (t) =>
    t('seo:game-description-signal-forge', {
      defaultValue:
        'A rhythmic roguelike deckbuilder. Land your cards on the phrase, bank the heat, fire the Forge Burst.',
    }),
  'cursed-logic': (t) =>
    t('seo:game-description-cursed-logic', {
      defaultValue:
        'A mind-game duel against rogue Protocols that lie. Read their tells, climb nine duels, reach the root.',
    }),
  'house-always-wins': (t) =>
    t('seo:game-description-house-always-wins', {
      defaultValue: 'A dark casino metroidvania. Explore the abandoned Mirage Royale and outwit The House.',
    }),
  'dream-rift': (t) =>
    t('seo:game-description-dream-rift', {
      defaultValue: 'A danmaku bullet hell across three dream worlds, solo or up to 4-player co-op.',
    }),
  'gabriels-horn': (t) =>
    t('seo:game-description-gabriels-horn', {
      defaultValue: 'A bluffing card game where you can’t see your own dice. Spot the liar, hold the fewest cards.',
    }),
  nightrail: (t) =>
    t('seo:game-description-nightrail', {
      defaultValue: 'An on-rails trick racer. Your courier train never slows: drift, land tricks, deliver.',
    }),
  'industrial-messiah': (t) =>
    t('seo:game-description-industrial-messiah', {
      defaultValue:
        'Industrialize paradise, alone or with up to eight. Gather manna, build the factory, ride the serpents.',
    }),
  keelsong: (t) =>
    t('seo:game-description-keelsong', {
      defaultValue: 'Co-op survival on a dried-up sea floor. Cut singing salt, fly mothwings and outrun the keelback.',
    }),
  'rmh-tf2': (t) =>
    t('seo:game-description-rmh-tf2', {
      defaultValue: 'Team Fortress 2 in your browser: all nine classes, online or offline against bots.',
    }),
  'half-life-2': (t) =>
    t('seo:game-description-half-life-2', {
      defaultValue: 'The opening of Half-Life 2, Point Insertion, on a clean-room browser engine.',
    }),
  portal: (t) =>
    t('seo:game-description-portal', {
      defaultValue: 'Portal’s first test chambers, in your browser. Place linked portals and walk through them.',
    }),
  csgo: (t) =>
    t('seo:game-description-csgo', {
      defaultValue:
        'Counter-Strike: Global Offensive in your browser: bomb defusal or deathmatch on Dust II, against bots or friends.',
    }),
};

/** The games with a line here. */
export const DESCRIBED_GAMES: readonly string[] = Object.keys(DESCRIPTIONS);

/** The game's description through `t`, or null for a title with no line here (show the catalog's). */
export function gameDescription(t: Translate, id: string): string | null {
  return Object.hasOwn(DESCRIPTIONS, id) ? DESCRIPTIONS[id](t) : null;
}
