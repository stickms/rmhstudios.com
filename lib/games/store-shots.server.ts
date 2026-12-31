/**
 * The screenshots on a title's store page (`/games/store/{id}`), as what each one shows. Shot `n` (counted from 1) of a
 * title is `public/images/screens/<id>/<n>.webp`, with a small copy for the strip at `<n>-s.webp`; both are written by
 * `scripts/game-art/store-shots.mjs`. The text is the picture's alt text, so it says what is in the picture.
 *
 * In English, like the catalog's descriptions. Server-only: the loader sends one title's.
 */

import type { StoreShot } from '@/lib/games/store-types';

const SHOTS: Record<string, readonly string[]> = {
  // ── Games ──
  altair: [
    'A dark station floor seen from above, with enemies closing in on the player and weapons firing',
    'The start of a run: health, level, timer and empty weapon slots along the top',
    'The class select screen, with three classes open and the rest locked',
  ],
  csgo: [
    'The start of a round on Dust II with a rifle drawn and teammates by the wall',
    'Teammates heading down the street at the start of a round on Dust II',
    'The menu, set to bomb defusal practice against bots on Dust II',
  ],
  'cursed-logic': [
    'A duel with a rogue Protocol: its face and integrity at the top, a choice of three stances below',
    'The same duel two rounds later, with the result of the last exchange and a log',
  ],
  'daily-puzzles': [
    'Lights Out: a small pyramid of tiles, some lit and some dark',
    'GlobeSet: cards of coloured shapes laid out on a globe',
    'The list of today’s puzzles, with how many are finished',
    'The instructions for Alibi, with a button to start today’s puzzle',
  ],
  'dream-rift': [
    'A boss fight: red, orange and blue bullets falling through a purple night sky',
    'A stage in play, with the score, lives and bombs in the panel on the right',
    'The choice of five dreamers and four difficulties',
  ],
  'gabriels-horn': [
    'A hand of four cards at the table, with the buttons to roll the dice or sound the horn',
    'Three players claim what was rolled; each claim can be called true or a lie',
    'The title screen: a horn, dice and purple cards beside the buttons to find or host a table',
  ],
  'half-life-2': [
    'A citizen stands in the train carriage on the way into City 17, with a caption below',
    'Red seats in the empty train carriage, with the dark station outside',
  ],
  hearthworks: [
    'A fountain in the town square, seen while walking on foot',
    'The town from above with its budget panel open and the building tools along the bottom',
    'The title screen: small houses on islands floating over clouds',
  ],
  'house-always-wins': [
    'A wing of the casino in pixel art, with platforms, slot machines and a door to reach',
    'The Dealer speaking to the player at the start of the game',
  ],
  'industrial-messiah': [
    'A harvester gathers manna on a hillside',
    'Goods float down a stream between the workshops',
    'Riding a serpent across the land',
    'Four houses send their knights against the factory',
  ],
  keelsong: [
    'A diver on the outpost’s coral between two winged mothwings, with the rake ahead and the workshop’s prices listed',
    'Cutting a bloom of pale green salt on the open sand, with the noise meter starting to move',
    'Flying a yellow mothwing low over the dunes toward the next bloom',
  ],
  'kowloon-knockout': [
    'Two fighters trade blows in the training room, with frame data listed on the right',
    'The title screen over a pixel-art Kowloon at night, with the main menu',
  ],
  'laundry-sort': [
    'A yellow checked cloth over four bins marked reds, blues, golds and greens',
    'The setup screen, with round length, difficulty and the choice of a solo run or a lobby',
  ],
  'neon-driftway': [
    'The view from the cockpit on Sunset Freeway, with a pink city and a low sun ahead',
    'Further along the freeway in the cockpit, with the score and speed at the top',
  ],
  nightrail: [
    'Running along the top of a train past orange towers at dusk',
    'A gap in the train ahead, with the speed and score at the top of the screen',
    'The choice of lines, with Harbor Line open and the others still locked',
  ],
  portal: [
    'A white test chamber with an open portal, and a caption of the announcer’s warning',
    'The same test chamber as a portal opens in the far wall',
  ],
  'rmh-tf2': [
    'A Soldier with a rocket launcher runs through a tiled base while the kill feed scrolls',
    'The class select screen with the Heavy picked and nine classes along the top',
  ],
  rmhbox: [
    'A round of Rhyme Time: rhyme with “back” before the clock runs out',
    'The list of minigames, each with its type and number of players',
    'The home screen, with buttons to create or join a lobby and a list of public lobbies',
  ],
  'signal-forge': [
    'A battle against a Slag Hound, with a hand of five waveform cards below the signal',
    'The map of the first act, The Foundry Floor, with its branching paths',
    'A turn later in the same battle, with a new phrase to match and damage taken',
  ],
  'slice-it': [
    'Blue and pink beats slide along two lanes toward the hit markers',
    'More beats on the two lanes a few seconds later, with the progress bar at the top',
  ],
  'synapse-storm': [
    'Math and pattern challenges pile up on top of each other, each with its own timer',
    'Three math challenges open at the same time',
    'The title screen, with solo, multiplayer and training modes and the global leaderboard',
  ],
  'temple-of-joy': [
    'The temple’s globe and joy counter, with the list of sources to buy',
    'The title screen: a golden statue and a ticket that reads “Enter the Temple”',
  ],
  vega: [
    'Specimens crawl along a red corridor past two instruments',
    'The board between waves, with three instruments placed beside the corridor',
    'The choice of three wards to hold, beside a specimen in a jar',
  ],
  velum2099: [
    'A car speeds down a neon street at night toward a pick-up 270 metres away',
    'The car at a standstill beside glowing blocks, with a map in the corner',
    'The boot screen, with green and magenta text on black',
  ],
  versecraft: [
    'A blonde girl in a classroom speaks while a silver-haired girl looks on',
    'The cast of a story called The Undercoat, with a portrait and a note for each',
    'The title screen: two people under a full moon on a purple evening',
  ],
  'void-breaker': [
    'A ship fires at enemies in the dark while city lights glow along the top',
    'The setup screen, with the choice of ship, weapon and modifiers',
  ],

  // ── Apps ──
  dunesday: [
    'A desktop in the style of an old operating system, with a welcome window and gadgets',
    'The planner, with dates, a daily pace and a chart of where the hours go',
    'The schedule, with tonight’s films listed in order',
  ],
  mjify: [
    'A picture half taken apart, its pixels moving into place',
    'The start of a change, with the Altair card loaded as the preset',
  ],
  'rmh-strategies': [
    'The dashboard, with cards for puzzles, the Safehouse and other areas',
    'The puzzle leaderboards, with a tab for each game',
  ],
  'rmh-tf2-hud': [
    'The editor: files on the left, a preview of the health panel in the middle and its code on the right',
    'The landing page, headed “Build your TF2 HUD”',
  ],
  'rmh-tf2-loadout': [
    'The Scout in a loadout, with the weapons chosen for each slot',
    'The Heavy beside a grid of cosmetics to search and wear',
  ],
  rmhcalculator: [
    'The scientific mode, with a keypad and a panel for the reasoning',
    'The graphing mode, with a function typed in and an empty plot',
    'The notebook, with one calculation to a line and the results on the right',
  ],
  rmhcharacters: [
    'The build tab for a dwarf soldier, with ability scores on the right',
    'The sheet of a level 1 dwarf fighter called Brannoch Vale, with rolls for each ability',
  ],
  rmhcode: [
    'The installation steps, with the command to copy',
    'The list of features and the commands to start with',
    'The table of AI providers and the flag for each',
  ],
  rmhladder: [
    'The landing page, headed “Every rung, verified”, with a countdown to the next check',
    'A list of verified jobs, with filters on the left and a button to apply on each',
  ],
  rmhmusic: [
    'A lesson on reading a staff, with one note shown and the keys to answer with',
    'The home page for learning piano, with sight-reading, tuner, songs and practice history',
  ],
  rmhstudy: [
    'A study room with a focus timer at 24:57, a task list and chat',
    'The home page, with flashcards, the exam planner and buttons to create or join a room',
  ],
  rmhtube: [
    'A room before the first video, with the queue below and chat on the right',
    'The window for adding a video, from a link or from a playlist',
  ],
  rmhtype: [
    'A passage half typed, at 109 words a minute',
    'The list of touch-typing lessons, starting with the home row',
  ],
  studio: [
    'A drum pattern in the step sequencer, with the mixer below',
    'The arrangement view with one MIDI track and the mixer below',
  ],
};

/** A title's screenshots in order, or an empty list for a title with none. */
export function storeShots(id: string): StoreShot[] {
  return (Object.hasOwn(SHOTS, id) ? SHOTS[id]! : []).map((alt, i) => ({
    src: `/images/screens/${id}/${i + 1}.webp`,
    thumb: `/images/screens/${id}/${i + 1}-s.webp`,
    alt,
  }));
}

/** Every title that has screenshots, for the parity test. */
export const STORE_SHOT_IDS = Object.keys(SHOTS);
