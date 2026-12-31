/**
 * What House Always Wins in Rust takes from the TypeScript game as data (`pnpm games:tables`): the rooms, the
 * objectives, the plaques, the endings, and every beat of the dialogue, made by the TypeScript with marks where a
 * number goes.
 */
import { hawFigures, hawMonotonic, parseHawSave } from '@/lib/house-always-wins/cloud';
import { chooseSave } from '@/lib/game-saves/conflict';
import { mulberry32 } from '@/lib/core/rng';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { AlertTriangle, Check, CloudDownload, Coins, HardDrive, KeyRound, Music, Music2, Target, TrendingDown, Volume2, VolumeX } from 'lucide-react';
import { MenuArt } from '@/components/house-always-wins/game/MainMenu';
import { ENDINGS } from '@/components/house-always-wins/game/EndingOverlay';
import { dealerDebtLine, dealerHintLine, getNpcDialogue, houseShortLine } from '@/lib/house-always-wins/dialogues';
import { HAND_NAMES } from '@/lib/house-always-wins/poker';
import { OBJECTIVES } from '@/lib/house-always-wins/quests';
import { SIGN_TEXT } from '@/lib/house-always-wins/scenes/WorldScene';
import type { DialogueData, NpcId, QuestState } from '@/lib/house-always-wins/types';
import { ROOMS } from '@/lib/house-always-wins/world/rooms';

/** A state of the quest, with numbers that can be found again in the words. */
const state = (over: Partial<QuestState> = {}): QuestState => ({
  flags: { talkedDealer: true },
  abilities: { doubleJump: false, dash: false, wallGrip: false },
  keys: -77,
  chips: 0,
  debt: 0,
  ...over,
});
const moves = (doubleJump: boolean, dash: boolean, wallGrip: boolean) =>
  state({ abilities: { doubleJump, dash, wallGrip } });

/** The sentinels become `@name@`. */
function marked(data: DialogueData, marks: [number, string][] = []): DialogueData {
  let text = JSON.stringify(data);
  for (const [number, name] of marks) text = text.replaceAll(String(number), `@${name}@`);
  return JSON.parse(text) as DialogueData;
}
const say = (id: NpcId, s: QuestState) => getNpcDialogue(id, s);
const has = (flag: string, s: QuestState) => ({ ...s, flags: { ...s.flags, [flag]: true } });

const dialogues: Record<string, DialogueData> = {
  dealerIntro: say('dealer', state({ flags: {} })),
  dealerReady: say('dealer', state({ keys: 3 })),
  // Keys counted, nothing to pay.
  dealerKeys: marked(say('dealer', state()), [[-77, 'keys']]),
  // Keys counted, with a tab that can be paid down.
  dealerKeysPay: marked(say('dealer', state({ debt: 33, chips: 6666 })), [
    [-77, 'keys'],
    [33, 'pay'],
  ]),
  // A large tab, nothing to pay it with.
  dealerDebt: marked(say('dealer', state({ debt: 7777 })), [[7777, 'debt']]),
  dealerDebtPay: marked(say('dealer', state({ debt: 7777, chips: 6666 })), [
    [7777, 'debt'],
    [6666, 'pay'],
  ]),
  hintFirst: dealerHintLine(moves(false, false, false)),
  hintCoin: dealerHintLine(moves(true, false, false)),
  hintDash: dealerHintLine(moves(true, true, false)),
  hintAll: dealerHintLine(moves(true, true, true)),
  debtAnswer: dealerDebtLine(),
  houseShort: houseShortLine(),
  janitorHint: say('janitor', state()),
  janitorDone: say('janitor', has('key:key1', state())),
  witchBefore: say('witch', moves(false, false, false)),
  witchPuzzle: say('witch', moves(false, true, false)),
  witchDone: say('witch', has('key:key2', moves(false, true, false))),
  guardBefore: say('guard', moves(false, false, false)),
  guardAfter: say('guard', moves(false, false, true)),
  guardDone: say('guard', has('key:key3', moves(false, false, true))),
  // The three ways the first of the House's wagers reads.
  houseFree: marked(say('house', state({ debt: 0, chips: 6666 })), [[6666, 'chips']]),
  houseCanPay: marked(say('house', state({ debt: 33, chips: 6666 })), [
    [6666, 'chips'],
    [33, 'debt'],
  ]),
  houseShortOf: marked(say('house', state({ debt: 7777, chips: 6666 })), [
    [6666, 'chips'],
    [7777, 'debt'],
  ]),
};

/**
 * Copies of a run, some of them broken, and what `cloud.ts` makes of them: which parse, what only goes up, and which of
 * two is kept. `tests/cloud.rs` holds the Rust to it; the game does not carry them.
 */
function cases() {
  const rng = mulberry32(2026);
  const chance = (p: number) => rng() < p;
  const int = (n: number) => Math.floor(rng() * n);
  const pick = <T>(from: T[]): T => from[int(from.length)]!;
  const bad = () => pick<unknown>([null, -1, 'x', 1.5, true, [], {}, 3]);
  const map = (names: string[]) => Object.fromEntries(names.filter(() => chance(0.5)).map((n) => [n, chance(0.85)]));
  const spoil = <T extends object>(of: T, p: number): T => {
    const out = { ...of } as Record<string, unknown>;
    if (chance(p)) {
      const key = pick(Object.keys(out));
      if (chance(0.3)) delete out[key];
      else out[key] = bad();
    }
    return out as T;
  };
  const envelope = () =>
    spoil(
      {
        state: spoil(
          {
            debt: int(3) * 20,
            chips: int(3) * 8,
            keys: int(4),
            abilities: map(['doubleJump', 'dash', 'wallGrip']),
            flags: map(['talkedDealer', 'ending']),
            introSeen: chance(0.8),
            checkpointRoom: 'lobby',
            checkpointId: 'spawn',
            deaths: int(5),
            visitedRooms: map(['lobby', 'vault', 'pokerHall']),
          },
          0.1,
        ),
        version: chance(0.95) ? 2 : 1,
      },
      0.05,
    );
  const meta = () =>
    spoil(
      {
        cleared: chance(0.7),
        slot: pick(['main', 'ngplus']),
        seed: int(1e6) - 5e5,
        rule: pick(['fastLasers', 'highStakes']),
        cycles: int(3),
      },
      0.1,
    );
  const save = () =>
    spoil(
      {
        main: chance(0.8) ? envelope() : null,
        ngplus: chance(0.3) ? envelope() : null,
        meta: chance(0.5) ? meta() : null,
        savedAt: chance(0.8) ? 1_700_000_000_000 + int(5) : 0,
        resets: chance(0.2) ? int(3) : 0,
      },
      0.08,
    );
  const read = (raw: unknown) => {
    const parsed = parseHawSave(raw);
    return { raw, parsed, up: parsed && Object.values(hawMonotonic(parsed)), figures: parsed && hawFigures(parsed) };
  };
  return Array.from({ length: 240 }, () => {
    const a = read(save());
    // Often the other is the same run a little further on.
    const b = read(chance(0.3) && a.parsed ? { ...a.parsed, savedAt: 1_700_000_000_000 + int(5) } : save());
    const choice = chooseSave({ local: a.parsed, cloud: b.parsed, monotonic: hawMonotonic, savedAt: (s) => s.savedAt });
    return { a, b, choice: choice.kind === 'resolved' ? choice.origin : choice.kind };
  });
}

/** React 19 asks for a picture ahead of its markup; the page's own `img` does that. */
const markup = (node: ReturnType<typeof createElement>) => renderToStaticMarkup(node).replace(/<link [^>]*>/g, '');
const icon = (of: typeof Music, size: string) => markup(createElement(of, { className: size, 'aria-hidden': true }));

export default {
  art: {
    menu: markup(createElement(MenuArt)),
    music: icon(Music, 'h-4 w-4'),
    musicOff: icon(Music2, 'h-4 w-4'),
    sound: icon(Volume2, 'h-4 w-4'),
    soundOff: icon(VolumeX, 'h-4 w-4'),
    coins: icon(Coins, 'h-3.5 w-3.5'),
    keys: icon(KeyRound, 'h-3.5 w-3.5'),
    debt: icon(TrendingDown, 'h-3.5 w-3.5'),
    target: icon(Target, 'h-3.5 w-3.5 shrink-0 text-[#d4a054]'),
    check: icon(Check, 'h-3 w-3'),
    warning: icon(AlertTriangle, 'h-5 w-5 shrink-0'),
    account: icon(CloudDownload, 'size-4 shrink-0'),
    device: icon(HardDrive, 'size-4 shrink-0'),
  },
  cases: cases(),
  rooms: Object.values(ROOMS),
  words: {
    objectives: OBJECTIVES.map(({ id, text }) => ({ id, text })),
    signs: SIGN_TEXT,
    endings: ENDINGS,
    hands: HAND_NAMES,
  },
  dialogues,
};
