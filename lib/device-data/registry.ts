/**
 * Every place this site writes to the visitor's own browser, in one list (sprint 07, feature 03).
 *
 * Client-safe and import-free on purpose: it names the stores, it never imports them, so the settings page, the
 * sign-out helper and the tests can read it without pulling a game or an editor in. The list is held by a source scan
 * (`components/settings/__tests__/device-registry.test.ts`): a file under `lib/`, `features/`, `components/`, `hooks/` or `stores/` that
 * opens an IndexedDB database, or names a Web Storage key, that no line here covers fails the test, and so does a line
 * here that nothing uses. A new store needs a line here, and the line decides how the device page lists it, what
 * "Clear" removes and whether signing out may remove it.
 *
 * `personal` means the member's own content or progress (recordings, book pages, drafts, saves). The rest is site
 * preference (theme, language, a dismissed tip, a volume) or a technical cache. Clearing "personal data" on sign-out or
 * after an account deletion removes the first kind and keeps the second; only "Clear everything" removes both.
 *
 * `unsent` marks work that may exist only on this device (Studio projects and samples, unsent drafts). Nothing here
 * may delete it without the keep-or-delete question, so the automatic clears skip it unless the member says delete.
 */

export type DeviceStoreKind = 'indexeddb' | 'localstorage-prefix' | 'cache-prefix';

/** The two kinds of work that can exist only on this device (see `unsent`). */
export type UnsentKind = 'studio' | 'drafts';

export interface DeviceStore {
  /** Stable id; the labels in `components/settings/device-data-labels.ts` are keyed by it. */
  id: string;
  kind: DeviceStoreKind;
  /**
   * `indexeddb`: exact database names. `localstorage-prefix`: key names or prefixes, matched with `startsWith`, in
   * both localStorage and sessionStorage. `cache-prefix`: Cache Storage name prefixes.
   */
  names: readonly string[];
  /** Holds the member's own content or progress, as opposed to site preferences and static caches. */
  personal: boolean;
  /** Work that may exist nowhere else; never cleared without the keep-or-delete question. */
  unsent?: UnsentKind;
}

export const DEVICE_STORES: readonly DeviceStore[] = [
  // ── IndexedDB ──
  {
    id: 'studio',
    kind: 'indexeddb',
    names: ['rmh-studio-db'],
    personal: true,
    unsent: 'studio',
  },
  {
    id: 'drafts',
    kind: 'indexeddb',
    names: ['rmh-drafts'],
    personal: true,
    unsent: 'drafts',
  },
  {
    id: 'library-reader',
    kind: 'indexeddb',
    // The places, bookmarks and notes, and the measured pages of the EPUBs opened here.
    names: ['rmh-library-reader', 'rmh-library-layout'],
    personal: true,
  },
  {
    id: 'tf2-hud-drafts',
    kind: 'indexeddb',
    names: ['rmh-tf2-hud'],
    personal: true,
  },
  {
    id: 'balatro-runs',
    kind: 'indexeddb',
    names: ['rmh-balatro-mp', 'rmh-balatro-replays'],
    personal: true,
  },
  {
    id: 'balatro-packs',
    kind: 'indexeddb',
    names: ['rmh-balatro'],
    personal: false,
  },
  {
    id: 'hearthworks-saves',
    kind: 'indexeddb',
    names: ['hearthworks'],
    personal: true,
  },
  {
    id: 'mjify-presets',
    kind: 'indexeddb',
    names: ['mjify'],
    personal: true,
  },

  // ── Cache Storage (the service worker) ──
  {
    id: 'offline-caches',
    kind: 'cache-prefix',
    names: ['rmh-static-', 'rmh-images-'],
    personal: false,
  },

  // ── Web Storage: unsent writing ──
  {
    id: 'draft-keys',
    kind: 'localstorage-prefix',
    names: [
      'rmh-compose-draft',
      'rmh-tf2-loadout-drafts',
      'rmh-tf2-loadout-presets',
      'rmh-wiki-draft:',
      'dl-build-draft',
    ],
    personal: true,
    unsent: 'drafts',
  },

  // ── Web Storage: the member's own markers and caches ──
  {
    id: 'account-markers',
    kind: 'localstorage-prefix',
    names: [
      'rmh-auth-user',
      'rmh-explorer-key',
      'account-merge:',
      'rmh-recents',
      // Whether this member has library recents and follows anyone: the /games pending view's hints (steam/library-hints).
      'rmh-games-has-recents',
      'rmh-games-follows-anyone',
      // Which loading shape /library reserves for this member: the reading goal's (form or progress) and whether the
      // Continue reading row has books (components/reading/ChallengeSkeleton.tsx, components/library/ContinueReading.tsx).
      'rmh-reading-goal-shape',
      'rmh-continue-reading',
      // The rows /daily's Connections tab reserves while its lists load (components/party/connections-shape.ts), and
      // the rows the margin's lists reserve from the first frame (lib/prepaint/margin-lists.ts).
      'rmh-connections-shape',
      'rmh-margin-lists',
      'rmh-resume-hidden',
      'rmh:feed:seen-through:',
      'rmh-streak-last-checkin',
      'rmh-emoji-frequent',
      'reading-notebook',
      'rmh-library-favorites',
      'rmh-elections-picks:',
      'rmh-puzzle-history',
      'rmh-daily-puzzle',
      'blocked-muted',
      'rmh.toolbox.',
      'rmh-music-tap-beat-bpm',
      'rmh-studio-cloud-links:',
    ],
    personal: true,
  },

  // ── Web Storage: game saves and progress ──
  {
    id: 'game-saves',
    kind: 'localstorage-prefix',
    names: [
      'dr.hi.',
      'dr.practice',
      'dr:room:',
      'voidbreaker-save',
      'vb-meta',
      'vb-boss-rush',
      'nightrail.unlocks',
      'neon-driftway.unlocks',
      'ndw.livery',
      'ndw-ghost-mode',
      'temple_of_joy_save',
      'velum2099_story_save',
      'neurodrive_best',
      'haw-meta',
      // The House Always Wins run: the classic slot, the New Game+ slot, and the owner stamp beside the classic one
      // (`haw-save-v2::meta`). They were never listed; `haw-meta` above covers `haw-meta-v1`.
      'haw-save-v2',
      'haw-ngplus-v1',
      'versecraft-save-',
      'rmh-globeset-run',
      'rmh-globeset-stats',
      'lightsout-discord-',
      'dunesday:',
      'rmh-balatro-mp-history',
      'rmh-balatro-mp-rejoin',
      'rmh-balatro-mp-settings',
      'ss_mp_',
      'synapse-storm',
      'rmh-offline-best',
      'rmh-homes-',
      'rmh-tf2-game-hud',
      'rmh-tf2-loadout-class',
      'rmh:tf2-game:',
      'rmh:sp-game:save:',
      'rmhcharacters:roster',
      'rmhcalc:model',
      'rmhtube:',
      'gh:table-code',
      'velum.playerName',
      'rmh-kaikai-debt',
      // Cursed Logic: an unfinished run and the training-duel flag; the retired fragment wallet is removed on load.
      'rmh:cursed-logic:run',
      'rmh:cursed-logic:tutorial-done',
      'cursed-logic-shop',
      // Project Vega: the run saved between waves, the tutorial flag and the specimens this device has catalogued.
      'rmh:vega:run',
      'rmh:vega:tutorial-done',
      'rmh:vega:catalogued',
      // Signal Forge: this device's copy of the progression (ascension, wins) and the tutorial flag.
      'rmh:signal-forge:meta',
      'rmh:signal-forge:tutorial-done',
    ],
    personal: true,
  },

  // ── Web Storage: preferences (stay on a personal-only clear) ──
  {
    id: 'site-preferences',
    kind: 'localstorage-prefix',
    names: [
      'rmh-access',
      'rmh-quiet-hours',
      'rmh-color-vision',
      'rmh-density',
      'rmh-font-scale',
      'rmh-readable-font',
      'rmh-jelly-motion',
      // The reader's fonts (rmh-font-main/-reading/-mono) and this device's appearance sync switch and last change.
      'rmh-font-',
      'rmh-appearance-',
      'rmh-style',
      'rmh-user-theme',
      'rmh-lang-picked',
      'rmh-data-saver',
      'rmh-cookie-consent',
      'rmh-shake-ok',
      'rmh-motion-ok',
      'rmh-soft-render',
      // Which headings are folded in the /games sidebar (components/steam/LibraryList.tsx).
      'rmh-library-folds',
      'rmh-layout-',
      'rmh:haptics:',
      'rmh:keyboard-prefs',
      'rmh-tab-badge',
      'rmh-delight-cfg',
      'rmh-fools',
      'rmh-welcome-seen',
      'rmh-whatsnew-seen',
      'rmh-freemonth-snooze',
      'rmh-sitewide-announcements-seen',
      'rmh:patch-seen:',
      'rmh:stale-build',
      'rmh:route-error-retry-at',
      'better-auth.message',
      'community-onboarding-dismissed:',
      'qotd-dismissed:',
      'rmh.bracket.view',
      'rmh-reading-ruler',
      'rmh-reader-sync-off',
      'rmh-epub-theme',
      'rmh-reader-look',
      'rmh-tf2-ctrlw-hint',
      'rmh-device-clear-on-sign-out',
      'rmhmusic-mode',
      'rmh-medschool-mode',
      // RMH Med Schools: this device's remembered filters (programs, states, "My schools", the rail's own).
      'rmh-medschool-filters',
      // RMH Med Schools: this device's CycleTrack / Admit.org choice for the totals (only `admit` is stored).
      'rmh-medschool-source',
      'rmhtype-settings',
      'rmhmusic-practice-mode',
      'rmh-elections-split',
      'rmh-elections-room',
      'rmh-elections-alerts',
      // RMH Med Schools: this device's "Think it through" choice on the Ask page.
      'rmh-medschool-ask-think',
      // The login painting shown on the last visit, so the next visit picks a different one.
      'rmh-login-art',
      // RMexcHange: whether Esc asks before cancelling every open order in the symbol.
      'rmexchange.escConfirm',
      // RMexcHange: the chart interval last picked on this device (Tick, 1s ... 1D).
      'rmexchange.chartInterval',
      // RMexcHange: the chart's indicator settings.
      'rmexchange.indicators',
    ],
    personal: false,
  },
  {
    id: 'game-preferences',
    kind: 'localstorage-prefix',
    names: [
      'vb-',
      'rmh:vega:audio',
      'haw-music-',
      'haw-sfx-',
      'kk-',
      'neon-driftway.vr',
      'neurodrive_settings',
      'neurodrive_minimap_pos',
      'dr.',
      'rmh-globeset-shapes',
      'rmh-globeset-view',
      'synapse-storm-settings',
      'rmh:cursed-logic:settings',
      // Signal Forge: sound on/off and the rhythm mode (Timed or Steady).
      'rmh:signal-forge:muted',
      'rmh:signal-forge:mode',
      'rmh:tf2-game:settings:',
    ],
    personal: false,
  },
  {
    id: 'mjify-prefs',
    kind: 'localstorage-prefix',
    names: ['rmh-idle-mjify', 'rmh-mjify-once'],
    personal: false,
  },

  // Sprint 11
  // s11-02 character-rolls
  {
    id: 'character-rolls',
    kind: 'localstorage-prefix',
    names: ['rmhcharacters:rolls:'],
    personal: true,
  },
  // s11-11 type-layouts
  {
    id: 'rmhtype-layout',
    kind: 'localstorage-prefix',
    names: ['rmh:rmhtype:layout'],
    personal: false,
  },
  // s11-16 rmhtube-subtitles
  {
    id: 'rmhtube-subtitles',
    kind: 'localstorage-prefix',
    names: ['rmh:rmhtube:subtitles'],
    personal: false,
  },
  // s11-17 card-listen
  {
    id: 'card-listen',
    kind: 'localstorage-prefix',
    names: ['rmh:study:listen'],
    personal: false,
  },
  // The reviewer's answers that have not reached the server (web-rs `browser/outbox.rs`): card ids and grades.
  {
    id: 'study-outbox',
    kind: 'localstorage-prefix',
    names: ['rmh:study:outbox'],
    personal: false,
  },

  // Sprint 12
  // s12-03 friend-ghosts
  {
    id: 'ndw-ghost-friend',
    kind: 'localstorage-prefix',
    names: ['ndw-ghost-friend'],
    personal: true,
  },

  // s12-10 homes-compare
  {
    id: 'homes-compare-place',
    kind: 'localstorage-prefix',
    names: ['rmh:homes:compare-place'],
    personal: true,
  },
  // RMexcHange: the lines and notes drawn on each symbol's chart (one key per symbol). The member's own work.
  {
    id: 'rmexchange-drawings',
    kind: 'localstorage-prefix',
    names: ['rmexchange.drawings.'],
    personal: true,
  },
  // RMH Research's reader: the page reached in each paper (one key per paper, which is reading history, so personal),
  // and the citation style last chosen. `rr-lately` is the six sheets held lately, the row under the room's ring and every
  // sheet's foot (`components/rmh-research/paper/lately.ts`).
  {
    id: 'research-reader',
    kind: 'localstorage-prefix',
    names: ['rr-read:', 'rr-cite-style', 'rr-lately'],
    personal: true,
  },
  // RMH Research's room: the place each history entry's leaf was opened from, and where it was left (session storage
  // only, one key per history entry, `components/rmh-research/silo/Room.tsx`). Reading history, so personal.
  {
    id: 'research-silo-from',
    kind: 'localstorage-prefix',
    names: ['silo-from:'],
    personal: true,
  },
  // RMH Research's keeps without an account: papers kept in this browser with their status, note, tags and page
  // (`lib/rmh-research/browser-keeps.ts`). Merged into the library on sign-in, then cleared. The member's own shelf.
  {
    id: 'research-kept',
    kind: 'localstorage-prefix',
    names: ['rr-kept'],
    personal: true,
  },
  // The toolbox: the tools pinned to the top of the hub (`components/toolbox/use-pinned-tools.ts`), and the file tools'
  // settings, comforts and last-chosen format per kind of file (`components/toolbox/convert/use-file-queue.ts`), and the
  // language image to text reads (`components/toolbox/ocr/use-ocr-language.ts`).
  // Preferences, not the member's content: the files themselves never leave the page's memory.
  {
    id: 'toolbox',
    kind: 'localstorage-prefix',
    names: ['rmh-toolbox-pins', 'rmh-filetools-', 'rmh-ocr-language'],
    personal: false,
  },
];

/** The Web Storage key every sign-out path reads: "clear this device when I sign out". A per-device choice. */
export const CLEAR_ON_SIGN_OUT_KEY = 'rmh-device-clear-on-sign-out';

export function storeById(id: string): DeviceStore | undefined {
  return DEVICE_STORES.find((s) => s.id === id);
}

/** The registry line that covers a Web Storage key, if any (longest matching name wins). */
export function storeForKey(key: string): DeviceStore | undefined {
  let best: DeviceStore | undefined;
  let bestLen = -1;
  for (const s of DEVICE_STORES) {
    if (s.kind !== 'localstorage-prefix') continue;
    for (const n of s.names) {
      if (key.startsWith(n) && n.length > bestLen) {
        best = s;
        bestLen = n.length;
      }
    }
  }
  return best;
}
