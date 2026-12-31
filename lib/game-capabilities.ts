/**
 * What each game in `lib/catalog` actually *is*, as opposed to how it is sold.
 *
 * `GameInfo` is a marketing card — title, blurb, gradient, icon, free-text
 * `tags`. Nothing in it answers the questions a player asks before spending a
 * download: can I play this on my phone, does it need a keyboard, is it
 * multiplayer, will it eat twenty minutes or two, does my progress follow my
 * account, does it flash. Steam and itch.io have answered all of those in
 * structured fields for a decade and use them as browse facets; this module is
 * the equivalent.
 *
 * ## Why a separate registry instead of fields on `GameInfo`
 *
 * Same reason `lib/achievements/catalog.ts` and `lib/wager/eligible-games.ts`
 * are separate: `games.ts` is edited when a game's *presentation* changes and
 * this is edited when its *behaviour* changes, and they are reviewed by
 * different eyes. `lib/__tests__/game-capabilities.test.ts` holds the two to
 * exact key parity, so a new game cannot ship without an entry here — the
 * enforcement the co-located version would have given is kept, without doubling
 * the length of the catalog file.
 *
 * ## The honesty rule
 *
 * Every field here is a claim about code that exists **today**. Where a claim is
 * mechanically checkable it IS checked in the test file (save scope against
 * `SHARED_SAVE_GAMES`, touch support against the presence of touch handling,
 * multiplayer against a realtime module). Where it is a judgement — genre,
 * session length — keep it honest rather than flattering: this metadata's only
 * value is that a player can trust it. `accessibility` in particular is empty
 * for almost every game, and that is not an oversight; the cross-game assist
 * layer has not been built (see docs/plans/2026-08-04-competitive-feature-gaps.md
 * §A3). Do not populate it aspirationally.
 */

export type GameGenre =
  | 'action'
  | 'arcade'
  | 'card'
  | 'fighting'
  | 'idle'
  | 'narrative'
  | 'party'
  | 'platformer'
  | 'puzzle'
  | 'racing'
  | 'rhythm'
  | 'shooter'
  | 'simulation'
  | 'strategy';

export type PlayerMode =
  /** Playable alone, start to finish. */
  | 'single'
  /** Real-time online play against other people. */
  | 'online-versus'
  /** Real-time online play alongside other people. */
  | 'online-coop'
  /** Compete through a leaderboard rather than a shared session. */
  | 'async-leaderboard';

export type InputMethod = 'keyboard' | 'mouse' | 'touch' | 'gamepad' | 'gyro';

/**
 * Where a player's progress lives.
 *
 * `shared-table` is the allowlist in `lib/game-saves/registry.ts`; `own-table`
 * is a game that keeps its own model and route (that file's doc comment names
 * both sets, and is the source used here); `local-only` is `localStorage` and
 * dies with the browser profile; `none` is a game with no progress to keep.
 */
export type SaveScope = 'shared-table' | 'own-table' | 'local-only' | 'none';

/**
 * Accessibility features a game actually implements. Deliberately sparse — see
 * the honesty rule above.
 */
export type AccessibilityFeature =
  | 'remappable-input'
  | 'assist-mode'
  | 'reduced-flashing'
  | 'colorblind-safe'
  | 'subtitles'
  | 'no-timed-input';

/**
 * Honest warnings. `flashing` is the load-bearing one: it gates the
 * photosensitivity interstitial and is a WCAG 2.3.1 (Level A) concern, so mark
 * it whenever a renderer strobes, even if it feels mild.
 */
export type ContentDescriptor =
  'flashing' | 'gambling-themes' | 'violence' | 'user-content' | 'ai-generated';

export interface GameCapabilities {
  genre: readonly GameGenre[];
  players: readonly PlayerMode[];
  /** Players in one online session. Omit for single-player-only games. */
  maxPlayers?: number;
  input: {
    /** Everything the game can be played with. */
    readonly supported: readonly InputMethod[];
    /** Without one of these the game is unplayable — drives the device badge. */
    readonly required: readonly InputMethod[];
  };
  /** Typical single sitting, in minutes: [floor, ceiling]. */
  sessionMinutes: readonly [number, number];
  /** `native`: downloaded, not played in the browser (`downloads` in the catalog). */
  engine: '2d-canvas' | 'webgl' | 'dom' | 'native';
  /**
   * Needs more than a low-end device to hold a playable frame rate.
   * `lib/low-end.ts` is a binary capability signal, so this is binary too.
   */
  demanding: boolean;
  save: SaveScope;
  accessibility: readonly AccessibilityFeature[];
  descriptors?: readonly ContentDescriptor[];
  /**
   * The party system can seat a whole party into this game in one step (P1).
   *
   * Subject to the honesty rule like everything else here, and mechanically
   * checked: `game-capabilities.test.ts` reads the `registerPartyGame(...)`
   * calls out of `server/socket-server/handlers/**` and holds this field to
   * exactly that set. It cannot be set aspirationally — a game claiming it
   * without a registry entry fails the build, and a game that registers
   * without claiming it fails too, so the badge can never drift from the code.
   */
  partyCapable?: true;
}

/** Keyed by `GameInfo.id`. Held to exact parity with `games` by the test file. */
export const GAME_CAPABILITIES: Record<string, GameCapabilities> = {
  hearthworks: {
    genre: ['simulation', 'strategy'],
    // Co-op over WebRTC: the host's browser runs the world (host-authoritative, signalled by the games hub, which
    // never carries game state) and hands it to another player when it leaves. features/hearthworks/engine/net.
    players: ['single', 'online-coop'],
    maxPlayers: 8, // features/hearthworks/engine/net/events.ts: HW_LIMITS.MAX_PLAYERS
    input: { supported: ['mouse', 'touch'], required: [] },
    sessionMinutes: [20, 90],
    engine: 'webgl',
    demanding: true,
    save: 'shared-table',
    accessibility: [],
  },
  rmhbox: {
    genre: ['party', 'puzzle'],
    players: ['online-versus', 'online-coop'],
    maxPlayers: 16, // server: ABSOLUTE_MAX_PLAYERS
    input: { supported: ['mouse', 'touch', 'keyboard'], required: [] },
    sessionMinutes: [10, 30],
    engine: 'dom',
    demanding: false,
    save: 'none',
    accessibility: [],
  },
  altair: {
    genre: ['strategy', 'narrative'],
    players: ['single', 'online-coop'],
    maxPlayers: 4,
    input: { supported: ['mouse', 'touch', 'keyboard'], required: [] },
    sessionMinutes: [20, 60],
    engine: 'webgl',
    demanding: true,
    // AltairMetaProgress, written by features/altair/api/altair.meta.server.ts.
    save: 'own-table',
    accessibility: [],
  },
  'daily-puzzles': {
    genre: ['puzzle'],
    players: ['single', 'async-leaderboard'],
    input: { supported: ['mouse', 'touch', 'keyboard'], required: [] },
    sessionMinutes: [3, 15],
    engine: 'webgl',
    demanding: false,
    save: 'own-table',
    accessibility: ['no-timed-input'],
  },
  versecraft: {
    genre: ['narrative'],
    players: ['single'],
    input: { supported: ['mouse', 'touch', 'keyboard'], required: [] },
    sessionMinutes: [20, 60],
    engine: 'dom',
    demanding: false,
    save: 'own-table',
    accessibility: ['no-timed-input'],
    descriptors: ['ai-generated'],
  },
  'slice-it': {
    genre: ['rhythm', 'arcade'],
    players: ['single', 'online-versus', 'async-leaderboard'],
    // Server declares no lobby cap; omitted rather than invented.
    input: { supported: ['keyboard', 'touch', 'gamepad'], required: [] },
    sessionMinutes: [3, 20],
    engine: '2d-canvas',
    demanding: false,
    save: 'none',
    // The only game wired to a gamepad today (features/slice-it/ui/GameCanvas.tsx).
    //
    // A1-A9: assist mode and no-fail (both unranked, both worth no score
    // bonus), colour-blind-safe lane palettes, a photosensitivity mode that is
    // independent of the performance tier, per-effect intensity, adjustable
    // judgement windows, one-handed play, and haptic hit feedback.
    accessibility: ['assist-mode', 'reduced-flashing', 'colorblind-safe', 'remappable-input'],
    descriptors: ['flashing', 'user-content'],
  },
  velum2099: {
    genre: ['racing', 'simulation'],
    players: ['single', 'online-versus'],
    // Server declares no lobby cap; omitted rather than invented.
    input: { supported: ['keyboard', 'touch'], required: [] },
    sessionMinutes: [10, 40],
    engine: 'webgl',
    demanding: true,
    save: 'local-only',
    accessibility: [],
    descriptors: ['flashing'],
  },
  'synapse-storm': {
    genre: ['action', 'puzzle'],
    // `online-versus` added 2026-09-19 (P1). The entry claimed single-player
    // plus a leaderboard, which understated the game: it ships a lobby client
    // (features/synapse-storm/ui/Lobby.tsx, MultiplayerMenu.tsx, MultiplayerGame.tsx
    // over features/synapse-storm/engine/multiplayerClient.ts) against an 8-seat server
    // handler with its own SSLobby/SSMatch models. The existing realtime check
    // is one-directional — it catches a game CLAIMING online play without a
    // module, not one hiding the module it has — so this sat unflagged.
    players: ['single', 'online-versus', 'async-leaderboard'],
    maxPlayers: 8, // server: MAX_SS_PLAYERS
    input: { supported: ['mouse', 'touch', 'keyboard'], required: [] },
    sessionMinutes: [3, 10],
    engine: 'dom',
    demanding: false,
    // SynapseStormPlayer is a score row (lib/game/adapters.server.ts), not progress.
    save: 'none',
    accessibility: ['assist-mode', 'reduced-flashing', 'colorblind-safe', 'no-timed-input'],
    descriptors: ['flashing'],
    partyCapable: true,
  },
  'temple-of-joy': {
    genre: ['idle'],
    players: ['single'],
    input: { supported: ['mouse', 'touch'], required: [] },
    sessionMinutes: [5, 60],
    engine: 'webgl',
    demanding: false,
    save: 'own-table',
    accessibility: ['no-timed-input'],
  },
  // Half-Life 2 demo / Portal: First Slice on the browser engine (lib/sp-game, lib/tf2-game/client).
  // Saves are level starts in localStorage (lib/sp-game/client/sp-save.ts); captions are the
  // games' own closed captions; keys are rebindable (lib/tf2-game/client/settings.ts).
  'half-life-2': {
    genre: ['shooter', 'narrative'],
    players: ['single'],
    input: { supported: ['keyboard', 'mouse', 'gamepad', 'touch'], required: [] },
    sessionMinutes: [10, 40],
    engine: 'webgl',
    demanding: true,
    save: 'local-only',
    accessibility: ['remappable-input', 'subtitles', 'reduced-flashing'],
    descriptors: ['violence'],
  },
  portal: {
    genre: ['puzzle', 'shooter'],
    players: ['single'],
    input: { supported: ['keyboard', 'mouse', 'gamepad', 'touch'], required: [] },
    sessionMinutes: [10, 60],
    engine: 'webgl',
    demanding: true,
    save: 'local-only',
    accessibility: ['remappable-input', 'subtitles', 'reduced-flashing'],
  },
  // CS:GO (de_dust2) on the same engine (lib/csgo-game, lib/tf2-game/client): offline against bots, or
  // a peer-to-peer listen server (≤ 12 players, lib/tf2-game/net/events.ts P2P_MAX_PLAYERS).
  csgo: {
    genre: ['shooter'],
    players: ['single', 'online-versus'],
    maxPlayers: 12,
    input: { supported: ['keyboard', 'mouse', 'gamepad', 'touch'], required: [] },
    sessionMinutes: [10, 45],
    engine: 'webgl',
    demanding: true,
    save: 'none',
    accessibility: ['remappable-input'],
    descriptors: ['violence'],
  },
  // Team Fortress 2 (lib/tf2-game): games-hub rooms, a member-hosted room, or offline against bots.
  'rmh-tf2': {
    genre: ['shooter'],
    players: ['single', 'online-versus'],
    input: { supported: ['keyboard', 'mouse', 'gamepad', 'touch'], required: [] },
    sessionMinutes: [10, 45],
    engine: 'webgl',
    demanding: true,
    save: 'none',
    accessibility: ['remappable-input'],
    descriptors: ['violence'],
  },
  'neon-driftway': {
    genre: ['racing', 'arcade'],
    players: ['single', 'online-versus'],
    maxPlayers: 6, // server: MAX_NDW_PLAYERS
    input: { supported: ['keyboard', 'touch', 'gyro'], required: [] },
    sessionMinutes: [5, 20],
    engine: 'webgl',
    demanding: true,
    save: 'shared-table',
    // Solo honours calm visuals, colour-safe and the speed floor (assist-profile.ts); online races
    // apply only calm visuals and colour-safe, locally. Assisted runs stay off the board. The
    // default experience still flashes, so the descriptor stays.
    accessibility: ['assist-mode', 'reduced-flashing', 'colorblind-safe'],
    descriptors: ['flashing'],
  },
  'laundry-sort': {
    genre: ['arcade', 'puzzle'],
    players: ['single', 'online-versus'],
    maxPlayers: 8, // features/laundry-sort/engine/constants.ts: MAX_LOBBY_PLAYERS
    input: { supported: ['mouse', 'touch'], required: [] },
    sessionMinutes: [3, 10],
    engine: 'webgl',
    demanding: true,
    save: 'none',
    // Colour-safe pattern glyphs on garments and bins, and an untimed solo match ended with
    // "Finish" (engine/assist-profile.ts). Online versus applies colour-safe only. No flash or
    // shake exists to remove and there is no quick-tap input, so no reduced-flashing entry.
    accessibility: ['assist-mode', 'colorblind-safe', 'no-timed-input'],
    partyCapable: true,
  },
  'void-breaker': {
    genre: ['shooter', 'arcade'],
    players: ['single', 'async-leaderboard'],
    input: { supported: ['keyboard', 'mouse', 'touch'], required: [] },
    sessionMinutes: [5, 25],
    engine: 'webgl',
    demanding: true,
    save: 'shared-table',
    accessibility: ['assist-mode', 'reduced-flashing', 'colorblind-safe', 'no-timed-input'],
    descriptors: ['flashing'],
  },
  'kowloon-knockout': {
    genre: ['fighting', 'action'],
    players: ['single', 'online-versus'],
    maxPlayers: 4,
    input: { supported: ['keyboard', 'touch'], required: [] },
    sessionMinutes: [5, 20],
    engine: 'webgl',
    demanding: true,
    save: 'none',
    accessibility: [],
    descriptors: ['violence'],
    partyCapable: true,
  },
  'house-always-wins': {
    genre: ['platformer', 'narrative'],
    players: ['single'],
    // Precision platforming with no touch handling in the source.
    input: { supported: ['keyboard'], required: ['keyboard'] },
    sessionMinutes: [20, 90],
    engine: '2d-canvas',
    demanding: false,
    // The run (classic and New Game+) is one row on the shared table; the local copy stays first
    // (`lib/house-always-wins/cloud.ts`). A guest's run stays on the device until they sign in.
    save: 'shared-table',
    accessibility: [],
    // Depicts a casino; no real staking. Distinct from the coin-staked surfaces.
    descriptors: ['gambling-themes'],
  },
  'dream-rift': {
    genre: ['shooter', 'arcade'],
    players: ['single', 'online-coop'],
    maxPlayers: 4,
    input: { supported: ['keyboard', 'touch'], required: [] },
    sessionMinutes: [10, 30],
    engine: '2d-canvas',
    demanding: false,
    // Score-attack: DreamRiftPlayer holds high scores, there is no run to resume.
    save: 'none',
    // Solo, practice and the seeded daily honour all five assists (assist-profile.ts); co-op
    // applies only calm visuals and colour-safe, locally. Assisted runs stay off every board.
    accessibility: ['assist-mode', 'reduced-flashing', 'colorblind-safe', 'no-timed-input'],
    descriptors: ['flashing'],
  },
  'gabriels-horn': {
    genre: ['card', 'party'],
    players: ['online-versus'],
    maxPlayers: 6,
    input: { supported: ['mouse', 'touch'], required: [] },
    sessionMinutes: [10, 30],
    engine: 'dom',
    demanding: false,
    save: 'none',
    accessibility: ['no-timed-input'],
    partyCapable: true,
  },
  // Its source is in a repository of its own (rmhstudios/industrial-messiah), so the tests here cannot read it.
  'industrial-messiah': {
    genre: ['simulation', 'strategy', 'action'],
    players: ['single', 'online-coop'],
    maxPlayers: 8,
    // Keys and mouse together, or a controller alone.
    input: { supported: ['keyboard', 'mouse', 'gamepad'], required: [] },
    sessionMinutes: [30, 180],
    engine: 'native',
    demanding: true,
    save: 'local-only',
    accessibility: [],
    descriptors: ['violence'],
  },
  keelsong: {
    genre: ['action', 'simulation'],
    players: ['single', 'online-coop'],
    maxPlayers: 8,
    // Keys with drag-to-look, or the on-screen pads, each cover every control.
    input: { supported: ['keyboard', 'mouse', 'touch'], required: [] },
    sessionMinutes: [10, 40],
    engine: 'webgl',
    demanding: true,
    // An expedition lives in the hub's memory (or the tab, alone) and ends with the room.
    save: 'none',
    accessibility: [],
    descriptors: ['violence'],
  },
  nightrail: {
    genre: ['racing', 'arcade'],
    // No shared session — the competition is the leaderboard, not other trains.
    players: ['single', 'async-leaderboard'],
    // Keyboard, touch and gamepad each cover the whole control set on their
    // own, so nothing is strictly required. Mouse is listed because a drag is
    // the desktop way to throw the four diagonal tricks a keyboard can't
    // express, not because the game can be played with it alone.
    input: { supported: ['keyboard', 'mouse', 'touch', 'gamepad'], required: [] },
    // A single delivery is about a minute; a sitting is a few attempts at one
    // line, or a run at all five.
    sessionMinutes: [5, 20],
    engine: 'webgl',
    demanding: true,
    // The opened lines are one row on the shared table, merged as a union across devices
    // (`features/nightrail/engine/cloud.ts`); the local copy under `nightrail.unlocks` stays first. The
    // `NightrailPlayer` row is still only a leaderboard record, not progress the game reads back.
    save: 'shared-table',
    accessibility: ['assist-mode', 'reduced-flashing', 'colorblind-safe', 'no-timed-input'],
    // Neon signage, bloom, drift sparks and the crash burst all strobe.
    descriptors: ['flashing'],
  },
  // The three former Vault games (design: docs/superpowers/specs/2026-11-23-vault-games-migration-design.md). These are
  // the stub claims of the migration plumbing, true of the code today; each game's own build revisits them.
  vega: {
    genre: ['strategy'],
    players: ['single', 'async-leaderboard'],
    // Pointer events place and select (a touch previews on the first tap and places on the second); the whole
    // game is also playable from the keyboard alone (board cursor, digits, Space), so no one input is required.
    input: { supported: ['keyboard', 'mouse', 'touch'], required: [] },
    // A run to containment (wave 40) is 30-60 minutes; a lost run is often 10-20.
    sessionMinutes: [15, 60],
    engine: '2d-canvas',
    demanding: false,
    // Best score and wave ride the player's own VegaPlayer row; the run in progress is kept in localStorage
    // between waves (resume from the menu).
    save: 'own-table',
    // Shared assists (features/vega/engine/assist-profile.ts): a slower run clock, calm visuals (no leak flash,
    // stains or muzzle flashes), a colour-safe palette with an outline glyph per specimen, and a paused run
    // that can still place, sell and upgrade. An assisted run stays off the board.
    accessibility: ['assist-mode', 'reduced-flashing', 'colorblind-safe', 'no-timed-input'],
    // Clinical body horror: specimens burst and stain the board when they die.
    descriptors: ['violence'],
  },
  'signal-forge': {
    genre: ['card', 'strategy'],
    players: ['single', 'async-leaderboard'],
    // DOM buttons and SVG (the 2026-11-23 rework): click, tap or keys (1-9, V, E, Q, Tab/Enter) all play.
    input: { supported: ['keyboard', 'mouse', 'touch'], required: [] },
    sessionMinutes: [20, 50],
    engine: 'dom',
    demanding: false,
    // Cloud saves of a run in progress and the ascension progress, on the game's own table and routes.
    save: 'own-table',
    // Steady mode removes the beat: every on-phrase card counts as Good, no timed input anywhere. Waveforms are
    // shape-coded glyphs as well as colours. Nothing strobes (the old canvas title and glow effects are gone).
    accessibility: ['no-timed-input', 'colorblind-safe'],
  },
  'cursed-logic': {
    genre: ['strategy', 'card'],
    players: ['single'],
    // Turn-based with tap targets of 44 px+; the clash minigames take a tap or a hold, and can be turned off.
    input: { supported: ['keyboard', 'mouse', 'touch'], required: [] },
    sessionMinutes: [8, 25],
    engine: 'dom',
    demanding: false,
    // An unfinished run and the tutorial flag live in localStorage; scores go to the board through the score route.
    save: 'local-only',
    // Turn-based throughout; the only timed inputs are the clash minigames, which the menu turns off.
    accessibility: ['no-timed-input'],
  },
};

export function capabilitiesFor(gameId: string): GameCapabilities | undefined {
  return GAME_CAPABILITIES[gameId];
}

/**
 * Whether a game is playable on the device asking, from the capability data
 * alone. `coarsePointer` is a touch device; `lowEnd` is the low-end capability signal from
 * `lib/low-end.ts`. Returns a reason so the UI can say *why* rather than just
 * greying a card out.
 */
export function playabilityFor(
  caps: GameCapabilities,
  device: { coarsePointer: boolean; lowEnd: boolean },
): { playable: boolean; reason?: 'needs-keyboard' | 'needs-pointer' | 'too-demanding' } {
  const { required, supported } = caps.input;

  // A touch device can't offer a keyboard or a real pointer; a desktop can't
  // offer touch. Only `required` blocks — `supported` is a nice-to-have.
  if (device.coarsePointer) {
    if (required.includes('keyboard')) return { playable: false, reason: 'needs-keyboard' };
    if (required.includes('mouse')) return { playable: false, reason: 'needs-pointer' };
    // Nothing required, but nothing touch-shaped supported either.
    if (!supported.includes('touch') && !supported.includes('gyro')) {
      return { playable: false, reason: 'needs-pointer' };
    }
  }

  if (device.lowEnd && caps.demanding) return { playable: false, reason: 'too-demanding' };
  return { playable: true };
}

// ── Game state on `<html>` (Plasmatic Jelly R16) ─────────────────────────────

/**
 * Per-document count of live runs. A count rather than a flag because two
 * sessions can overlap for a frame (a route swap mounts the next game before
 * the last one's cleanup runs), and the attribute must not be cleared by the
 * one that is leaving while the other is still playing.
 */
const playingRuns = new WeakMap<Document, number>();

/**
 * Stamp `html[data-game-state="playing"]` for the duration of a run and return
 * the release. While it is set the jelly material stops everything that moves
 * on its own — the woken haze, click arcs, the soft body's springs — so
 * nothing competes with the play-field for the frame or the eye
 * (`lib/jelly/tiers.ts` `gamePlaying()` / `GAME_PLAYING_BUDGET`,
 * `app/jelly-material.css` §6, `app/jelly-arcs.css`). Menus, pause screens and
 * results are not a run, so they keep their jelly.
 *
 * `hooks/useGameSession.ts` calls this whenever `active` is true, which is how
 * every catalog game reaches it; a game that cannot mount that hook may call it
 * from its own effect. The release is idempotent. No document (SSR) → no-op.
 */
export function markGamePlaying(doc: Document | undefined = globalThis.document): () => void {
  if (!doc) return () => {};
  const root = doc.documentElement;
  playingRuns.set(doc, (playingRuns.get(doc) ?? 0) + 1);
  root.setAttribute('data-game-state', 'playing');
  let released = false;
  return () => {
    if (released) return;
    released = true;
    const left = Math.max(0, (playingRuns.get(doc) ?? 1) - 1);
    playingRuns.set(doc, left);
    if (left === 0) root.removeAttribute('data-game-state');
  };
}
