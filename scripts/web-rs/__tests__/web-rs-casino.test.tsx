// @vitest-environment node
/**
 * The Rust casino (web-rs/crates/ui/src/calc/casino) is held to the React one here. Seeded sequences of the hub's events
 * go through the real Zustand stores; after each the real table is rendered and every button it offers is pressed. What
 * the store holds, what is on screen and what a press sends are hashed into `casino-traces.json`, which
 * `cargo test -p site-ui casino` replays through the Rust code. A change to a casino screen or store changes the file:
 * write it again with `CASINO_TRACES=write pnpm test scripts/web-rs/__tests__/web-rs-casino.test.tsx`, then make Rust
 * say the same. `CASINO_TRACES=<folder>` also writes each step's text there, to compare by eye.
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createElement, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import i18next from "i18next";
import { initReactI18next } from "react-i18next";
import { beforeAll, describe, expect, it, vi } from "vitest";
import { simulateFull } from "@/lib/plinko-physics";
import { BlackjackGame } from "@features/casino/ui/BlackjackGame";
import { HoldemGame } from "@features/casino/ui/HoldemGame";
import { BaccaratGame } from "@features/casino/ui/BaccaratGame";
import { RouletteGame } from "@features/casino/ui/RouletteGame";
import { useBlackjackStore } from "@features/casino/engine/blackjack/store";
import { useHoldemStore } from "@features/casino/engine/holdem/store";
import { useBaccaratStore } from "@features/casino/engine/baccarat/store";
import { useRouletteStore } from "@features/casino/engine/roulette/store";

const seen = vi.hoisted(() => ({
  sent: [] as [string, unknown][],
  presses: [] as ((event: unknown) => void)[],
}));

/** Every `<button onClick>` made during a render is numbered, so that it can be found in the markup and pressed. */
function numbered(
  real: (
    type: unknown,
    props: Record<string, unknown>,
    ...rest: unknown[]
  ) => unknown,
) {
  return (
    type: unknown,
    props: Record<string, unknown>,
    ...rest: unknown[]
  ) => {
    if (type === "button" && typeof props?.onClick === "function") {
      const press =
        seen.presses.push(props.onClick as (event: unknown) => void) - 1;
      return real(type, { ...props, "data-press": press }, ...rest);
    }
    return real(type, props, ...rest);
  };
}
vi.mock("react/jsx-runtime", async (original) => {
  const real = await original<typeof import("react/jsx-runtime")>();
  return {
    ...real,
    jsx: numbered(real.jsx as never),
    jsxs: numbered(real.jsxs as never),
  };
});
vi.mock("react/jsx-dev-runtime", async (original) => {
  const real = await original<typeof import("react/jsx-dev-runtime")>();
  return { ...real, jsxDEV: numbered(real.jsxDEV as never) };
});

const hub = vi.hoisted(() => () => ({
  emit: (event: string, payload?: unknown) =>
    void seen.sent.push([event, payload ?? null]),
}));
const table = vi.hoisted(() => async () => ({
  connect: async () => undefined,
  disconnect: () => {},
}));
vi.mock("@features/casino/engine/blackjack/socket", async () => ({
  connectToBlackjack: (await table()).connect,
  disconnectFromBlackjack: () => {},
  getBlackjackSocket: hub,
  onBalanceUpdate: () => () => {},
}));
vi.mock("@features/casino/engine/holdem/socket", () => ({
  connectToHoldem: async () => undefined,
  disconnectFromHoldem: () => {},
  getHoldemSocket: hub,
  onHoldemBalanceUpdate: () => () => {},
}));
vi.mock("@features/casino/engine/baccarat/socket", () => ({
  connectToBaccarat: async () => undefined,
  disconnectFromBaccarat: () => {},
  getBaccaratSocket: hub,
  onBaccaratBalanceUpdate: () => () => {},
}));
vi.mock("@features/casino/engine/roulette/socket", () => ({
  connectToRoulette: async () => undefined,
  disconnectFromRoulette: () => {},
  getRouletteSocket: hub,
  onRouletteBalanceUpdate: () => () => {},
}));
// The server render reads a Zustand store as it began; these read it as it is.
vi.mock("zustand", async () => {
  const { createStore } = await import("zustand/vanilla");
  return {
    create: (make: never) => {
      const api = createStore(make);
      return Object.assign(
        (select: (s: unknown) => unknown = (s) => s) => select(api.getState()),
        api,
      );
    },
  };
});
vi.mock("@tanstack/react-router", () => ({
  useSearch: () => ({}),
  useNavigate: () => () => {},
}));
vi.mock("@/hooks/useRiskSurfacesHidden", () => ({
  useRiskSurfacesHidden: () => false,
}));
vi.mock("@/components/ui/copy-button", () => ({
  CopyButton: () => createElement("copy-invite"),
}));

beforeAll(async () => {
  await i18next
    .use(initReactI18next)
    .init({ lng: "en", resources: {}, interpolation: { escapeValue: false } });
});

// ── Seeded events ────────────────────────────────────────────────

function random(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type Rng = () => number;
const int = (r: Rng, n: number) => Math.floor(r() * n);
const one = <T,>(r: Rng, list: readonly T[]) => list[int(r, list.length)];
const some = <T,>(r: Rng, max: number, make: () => T) =>
  Array.from({ length: int(r, max + 1) }, make);
const chance = (r: Rng, p: number) => r() < p;

const PEOPLE = [
  ["me", "Mira"],
  ["u2", 'Kaikai <b>&"'],
  ["u3", "ليلى"],
  ["u4", "Sam"],
] as const;

const card = (r: Rng) => ({
  suit: one(r, ["H", "D", "C", "S"]),
  rank: one(r, ["2", "3", "5", "8", "9", "10", "J", "Q", "K", "A", "A", "8"]),
});
const cards = (r: Rng, max: number) => some(r, max, () => card(r));

const roomInfo = (r: Rng) => ({
  roomId: "r1",
  name: one(r, ["Table <one>", "A very long room name that goes on and on"]),
  ownerId: "u2",
  ownerName: "Kaikai",
  maxPlayers: one(r, [2, 6]),
  smallBlind: 5,
  bigBlind: 10,
  buyIn: one(r, [100, 200]),
  privacy: "public",
  joinCode: one(r, ["AB12C", ""]),
});

const listed = (r: Rng) => ({
  roomId: `r${int(r, 4)}`,
  name: one(r, ["Night table", "طاولة"]),
  ownerName: one(r, PEOPLE)[1],
  playerCount: int(r, 7),
  maxPlayers: one(r, [2, 6]),
  smallBlind: 5,
  bigBlind: 10,
  inProgress: chance(r, 0.5),
});

const someone = (r: Rng) => one(r, PEOPLE);
const turnUser = (r: Rng) =>
  chance(r, 0.6) ? "me" : one(r, ["u2", "u3", "gone", null]);
const seats = <T,>(
  r: Rng,
  make: (id: string, name: string, seat: number) => T,
) =>
  PEOPLE.filter(([id]) => chance(r, id === "me" ? 0.85 : 0.4))
    .map(([id, name]) => make(id, name, int(r, 6)))
    .filter((_, i, all) => i < all.length);

const amount = (r: Rng) => one(r, [0, 0, 1, 5, 25, 101]);

const bjSeat =
  (r: Rng) => (userId: string, userName: string, seatIndex: number) => {
    const hand = cards(r, 3);
    const split = chance(r, 0.25)
      ? Array.from({ length: 1 + int(r, 3) }, () => ({
          hand: cards(r, 3),
          bet: amount(r),
          status: one(r, ["playing", "standing", "busted"]),
          handValue: 12,
          result: one(r, [null, "win", "lose", "push", "blackjack"]),
          payout: amount(r),
        }))
      : [];
    return {
      userId,
      userName,
      avatarUrl: chance(r, 0.2) ? "/a.png" : null,
      seatIndex,
      hand,
      bet: amount(r),
      status: one(r, [
        "waiting",
        "betting",
        "playing",
        "playing",
        "standing",
        "busted",
        "blackjack",
        "done",
      ]),
      handValue: hand.length ? 11 : null,
      result: one(r, [null, null, "win", "lose", "push", "blackjack"]),
      payout: amount(r),
      insuranceBet: one(r, [0, 0, 0, 2]),
      insuranceResult: one(r, [null, "won", "lost"]),
      sessionStats: {
        totalBet: amount(r),
        totalWon: amount(r),
        handsPlayed: int(r, 3),
        handsWon: int(r, 2),
        blackjacks: int(r, 2),
      },
      hasSplit: split.length > 0,
      activeSplitIndex: split.length ? int(r, split.length + 1) - 1 : -1,
      splitHands: split,
    };
  };

const holdemSeat =
  (r: Rng) => (userId: string, userName: string, seatIndex: number) => ({
    userId,
    userName,
    avatarUrl: chance(r, 0.2) ? "/a.png" : null,
    seatIndex,
    holeCards: one(r, [
      null,
      [null, null],
      [card(r), card(r)],
      [card(r), null],
    ]),
    currentBet: amount(r),
    totalChips: one(r, [0, 3, 40, 200, 1000]),
    folded: chance(r, 0.2),
    allIn: chance(r, 0.15),
    lastAction: one(r, [null, "fold", "check", "call", "raise", "all_in"]),
    sittingOut: chance(r, 0.25),
    isDealer: chance(r, 0.3),
    isSmallBlind: chance(r, 0.3),
    isBigBlind: chance(r, 0.3),
    sessionStats: {
      totalBuyIn: 200,
      totalCashOut: 0,
      handsPlayed: int(r, 3),
      handsWon: int(r, 2),
      biggestPot: 0,
    },
  });

const bets = (r: Rng) => ({
  player: amount(r),
  banker: amount(r),
  tie: chance(r, 0.3) ? 5 : 0,
  playerPair: 0,
  bankerPair: chance(r, 0.2) ? 1 : 0,
  playerDragon: chance(r, 0.2) ? 25 : 0,
  bankerDragon: 0,
});
const baccSeat =
  (r: Rng) => (userId: string, userName: string, seatIndex: number) => ({
    userId,
    userName,
    avatarUrl: chance(r, 0.2) ? "/a.png" : null,
    seatIndex,
    bets: bets(r),
    totalBetThisRound: amount(r),
    lastPayout: amount(r),
    sessionStats: { totalBet: 0, totalWon: 0, roundsPlayed: 0 },
  });

const number = (r: Rng) => int(r, 38) - 1;
const rouletteBet = (r: Rng) =>
  one(r, [
    { type: "straight", numbers: [number(r)], amount: 5 },
    { type: "split", numbers: [1, 2], amount: 25 },
    { type: "split", numbers: [4, 7], amount: 1 },
    { type: "corner", numbers: [1, 2, 4, 5], amount: 5 },
    { type: "street", numbers: [7, 8, 9], amount: 5 },
    { type: "line", numbers: [1, 2, 3, 4, 5, 6], amount: 5 },
    { type: "topline", numbers: [0, -1, 1, 2, 3], amount: 1 },
    {
      type: "column2",
      numbers: [2, 5, 8, 11, 14, 17, 20, 23, 26, 29, 32, 35],
      amount: 5,
    },
  ]);
const rouletteSeat =
  (r: Rng) => (userId: string, userName: string, seatIndex: number) => ({
    userId,
    userName,
    avatarUrl: chance(r, 0.2) ? "/a.png" : null,
    seatIndex,
    bets: some(r, 3, () => rouletteBet(r)),
    totalBetThisRound: amount(r),
    lastPayout: amount(r),
    sessionStats: { totalBet: 0, totalWon: 0, roundsPlayed: 0 },
  });

const joined = (r: Rng) => {
  const [userId, userName] = someone(r);
  return { userId, userName, avatarUrl: null, seatIndex: int(r, 6) };
};
const left = (r: Rng) => ({ userId: someone(r)[0], seatIndex: 0 });

const common = (prefix: string) =>
  [
    [
      3,
      `${prefix}:room_list`,
      (r: Rng) => ({ rooms: some(r, 3, () => listed(r)) }),
    ],
    [3, `${prefix}:room_joined`, roomInfo],
    [1, `${prefix}:room_left`, () => ({})],
    [
      1,
      `${prefix}:room_updated`,
      (r: Rng) => ({ maxPlayers: one(r, [2, 6]), name: "Renamed" }),
    ],
    [2, `${prefix}:player_joined`, joined],
    [1, `${prefix}:player_left`, left],
    [1, `${prefix}:error`, () => ({ message: "Not enough <coins>." })],
  ] as const;

type Vocabulary = readonly (readonly [number, string, (r: Rng) => unknown])[];

/** What the harness asks of a store: each event is one of its calls. */
interface Held {
  getState: () => Record<string, unknown>;
  setState: (state: Record<string, unknown>) => void;
}
type Call = (data?: unknown) => void;
type Screen = ComponentType<{
  coins: number;
  setCoins: (coins: number) => void;
}>;

const GAMES: Record<string, { store: Held; game: Screen; events: Vocabulary }> =
  {
    blackjack: {
      store: useBlackjackStore as unknown as Held,
      game: BlackjackGame,
      events: [
        ...common("bj"),
        [
          14,
          "bj:table_state",
          (r) => ({
            phase: one(r, [
              "idle",
              "betting",
              "betting",
              "insurance",
              "insurance",
              "dealing",
              "player_turns",
              "player_turns",
              "player_turns",
              "dealer_turn",
              "payout",
              "results",
              "results",
            ]),
            roundNumber: int(r, 9),
            players: seats(r, bjSeat(r)),
            dealerHand: cards(r, 3),
            dealerValue: one(r, [null, 17, 22]),
            currentTurnUserId: turnUser(r),
            bettingCountdown: one(r, [null, 3, 12]),
            turnTimeout: one(r, [null, 4, 20]),
          }),
        ],
        [
          2,
          "bj:betting_phase",
          (r) => ({ countdown: 10, roundNumber: int(r, 9) }),
        ],
        [2, "bj:turn", (r) => ({ userId: turnUser(r), timeoutSeconds: 15 })],
        [
          3,
          "bj:card_dealt",
          (r) => ({
            target: one(r, ["dealer", "player"]),
            userId: someone(r)[0],
            card: card(r),
            handValue: 14,
          }),
        ],
        [
          1,
          "bj:dealer_reveal",
          (r) => ({ dealerHand: cards(r, 4), dealerValue: 19 }),
        ],
        [1, "bj:round_results", () => ({ results: [], dealerValue: 18 })],
        [1, "bj:insurance_offer", () => ({ timeoutSeconds: 8 })],
        [1, "bj:insurance_resolved", () => ({})],
      ],
    },
    holdem: {
      store: useHoldemStore as unknown as Held,
      game: HoldemGame,
      events: [
        ...common("holdem"),
        [
          18,
          "holdem:table_state",
          (r) => ({
            phase: one(r, [
              "waiting",
              "preflop",
              "preflop",
              "flop",
              "flop",
              "turn",
              "river",
              "showdown",
              "results",
              "results",
            ]),
            handNumber: int(r, 9),
            players: seats(r, holdemSeat(r)),
            communityCards: one(r, [
              [],
              [card(r), card(r), card(r)],
              [card(r), card(r), card(r), card(r), card(r)],
            ]),
            pot: one(r, [0, 7, 40, 333]),
            sidePots: [],
            currentTurnUserId: turnUser(r),
            currentBet: one(r, [0, 10, 40]),
            minRaise: one(r, [10, 40]),
            turnTimeout: one(r, [null, 4, 30]),
            resultsCountdown: one(r, [null, 0, 6]),
          }),
        ],
        [1, "holdem:new_hand", (r) => ({ handNumber: int(r, 9) })],
        [
          2,
          "holdem:turn",
          (r) => ({ userId: turnUser(r), timeoutSeconds: 15 }),
        ],
        [
          2,
          "holdem:community_cards",
          (r) => ({
            communityCards: [card(r), card(r), card(r), card(r)],
            phase: "turn",
          }),
        ],
        [
          3,
          "holdem:hand_result",
          (r) => ({
            pot: 80,
            results: some(r, 3, () => ({
              userId: someone(r)[0],
              payout: amount(r),
              netGain: one(r, [-40, 0, 40]),
              handRank: one(r, [null, "pair", "full_house", "royal_flush"]),
              bestHand: null,
              holeCards: [null, null],
            })),
          }),
        ],
      ],
    },
    baccarat: {
      store: useBaccaratStore as unknown as Held,
      game: BaccaratGame,
      events: [
        ...common("bacc"),
        [
          12,
          "bacc:table_state",
          (r) => ({
            phase: one(r, [
              "idle",
              "betting",
              "betting",
              "betting",
              "dealing",
              "drawing",
              "results",
              "results",
            ]),
            roundNumber: int(r, 9),
            players: seats(r, baccSeat(r)),
            playerHand: cards(r, 3),
            bankerHand: cards(r, 3),
            bettingCountdown: one(r, [null, 3, 12]),
            history: some(r, 40, () => one(r, ["player", "banker", "tie"])),
          }),
        ],
        [
          2,
          "bacc:betting_phase",
          (r) => ({ countdown: 10, roundNumber: int(r, 9) }),
        ],
        [
          3,
          "bacc:card_reveal",
          (r) => ({
            target: one(r, ["player", "banker"]),
            card: card(r),
            cardIndex: int(r, 3),
          }),
        ],
        [
          3,
          "bacc:round_result",
          (r) => ({
            result: one(r, ["player", "banker", "tie"]),
            playerHand: [card(r), card(r)],
            bankerHand: [card(r), card(r), card(r)],
            playerValue: 8,
            bankerValue: 4,
            isNatural: chance(r, 0.5),
            sideBets: {
              playerPair: false,
              bankerPair: false,
              playerDragonBonus: 0,
              bankerDragonBonus: 0,
            },
          }),
        ],
      ],
    },
    roulette: {
      store: useRouletteStore as unknown as Held,
      game: RouletteGame,
      events: [
        ...common("rl"),
        [
          12,
          "rl:table_state",
          (r) => ({
            phase: one(r, [
              "idle",
              "betting",
              "betting",
              "betting",
              "spinning",
              "results",
              "results",
            ]),
            roundNumber: int(r, 9),
            players: seats(r, rouletteSeat(r)),
            bettingCountdown: one(r, [null, 3, 12]),
            lastResult: one(r, [null, -1, 0, 1, 2, 17, 36]),
            history: some(r, 20, () => number(r)),
          }),
        ],
        [
          2,
          "rl:betting_phase",
          (r) => ({ countdown: 10, roundNumber: int(r, 9) }),
        ],
        [2, "rl:spin_result", (r) => ({ result: number(r) })],
        [
          3,
          "rl:round_result",
          (r) => ({
            result: number(r),
            payouts: some(r, 3, () => ({
              userId: someone(r)[0],
              payout: amount(r),
              netGain: one(r, [-5, 0, 175]),
            })),
          }),
        ],
        // Not from the hub: a chip the reader put down.
        [6, "local:stage", (r) => rouletteBet(r)],
      ],
    },
  };

/** `bindTable` and each game's `bind` (`features/casino/engine/`): which store call an event becomes. */
function hear(store: Held, event: string, data: unknown) {
  const s = store.getState() as Record<string, Call>;
  const fields = data as { rooms?: unknown; message?: string };
  const name = event.split(":")[1];
  const calls: Record<string, () => void> = {
    room_list: () => s.setRoomList(fields.rooms),
    room_joined: () => s.setRoomJoined(data),
    room_left: () => s.setRoomLeft(),
    room_updated: () => s.setRoomUpdated(data),
    table_state: () => s.setTableState(data),
    player_joined: () => s.handlePlayerJoined(data),
    player_left: () => s.handlePlayerLeft(data),
    error: () => s.setError(fields.message),
    betting_phase: () => s.handleBettingPhase(data),
    turn: () => s.handleTurn(data),
    card_dealt: () => s.handleCardDealt(data),
    dealer_reveal: () => s.handleDealerReveal(data),
    round_results: () => s.handleRoundResults(data),
    insurance_offer: () => s.handleInsuranceOffer(data),
    insurance_resolved: () => s.handleInsuranceResolved(),
    new_hand: () => s.handleNewHand(data),
    community_cards: () => s.handleCommunityCards(data),
    hand_result: () => s.handleHandResult(data),
    card_reveal: () => s.handleCardReveal(data),
    round_result: () => s.handleRoundResult(data),
    spin_result: () => s.handleSpinResult(data),
    stage: () => s.addStagedBet(data),
  };
  calls[name]();
}

// ── What is compared ─────────────────────────────────────────────

const KEPT = [
  "class",
  "disabled",
  "type",
  "value",
  "placeholder",
  "min",
  "max",
  "maxLength",
  "maxlength",
  "aria-label",
  "aria-pressed",
  "title",
  "src",
  "selected",
];

const unescape = (text: string) =>
  text.replace(
    /&(#x27|#39|quot|lt|gt|amp);/g,
    (_, e) =>
      ({ "#x27": "'", "#39": "'", quot: '"', lt: "<", gt: ">", amp: "&" })[
        e as string
      ]!,
  );

/** The markup as a list of its elements and texts: what both sides must say, however they write it. */
function canonical(html: string): string {
  const out: string[] = [];
  let text = "";
  const flush = () => {
    const said = unescape(text).replace(/\s+/g, " ").trim();
    if (said) out.push(said);
    text = "";
  };
  // React's server render asks for each picture ahead with a `<link>`.
  const source = html
    .replace(/<!--.*?-->/g, "")
    .replace(/<link\b[^>]*>/g, "")
    .replace(/<svg\b[\s\S]*?<\/svg>/g, "<icon></icon>");
  for (const part of source.split(/(<[^>]*>)/)) {
    if (!part.startsWith("<")) {
      text += part;
      continue;
    }
    flush();
    const tag = /^<\/?([\w-]+)/.exec(part)![1];
    if (part.startsWith("</")) {
      out.push(`/${tag}`);
      continue;
    }
    const attributes: string[] = [];
    for (const [, name, value = ""] of part
      .slice(tag.length + 1)
      .matchAll(/\s([\w-]+)(?:="([^"]*)")?/g)) {
      if (!KEPT.includes(name) || (tag === "button" && name === "type"))
        continue;
      // The Rust tables are mirrored in Arabic: their columns are aligned to the start and the end.
      const said =
        name === "class"
          ? unescape(value)
              .replace(/\btext-left(?= )|\btext-left$/g, "text-start")
              .replace(/\btext-right\b/g, "text-end")
              .split(/\s+/)
              .filter(Boolean)
              .sort()
              .join(" ")
          : unescape(value);
      if (name === "class" && !said) continue;
      attributes.push(`${name.toLowerCase()}=${said}`);
    }
    out.push([tag, ...attributes.sort()].join("|"));
    if (part.endsWith("/>") || tag === "img" || tag === "input" || tag === "br")
      out.push(`/${tag}`);
  }
  flush();
  return out.join("\n");
}

/** JSON with its keys in order, as Rust writes a map. */
const ordered = (value: unknown): string => {
  if (Array.isArray(value)) return `[${value.map(ordered).join(",")}]`;
  if (value && typeof value === "object") {
    const entries = Object.entries(value).filter(
      ([, v]) => v !== undefined && typeof v !== "function",
    );
    entries.sort(([a], [b]) => (a < b ? -1 : 1));
    return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${ordered(v)}`).join(",")}}`;
  }
  return JSON.stringify(value);
};

/** FNV-1a, 64 bits, as the Rust test counts it. */
const hash = (text: string) =>
  Buffer.from(text)
    .reduce(
      (h, byte) => BigInt.asUintN(64, (h ^ BigInt(byte)) * 0x100000001b3n),
      0xcbf29ce484222325n,
    )
    .toString(16)
    .padStart(16, "0");

const SEEDS = 8;
const STEPS = 30;
const FILE = join(
  import.meta.dirname,
  "../../../web-rs/crates/ui/src/calc/casino/casino-traces.json",
);

function run(name: string, seed: number, folder?: string) {
  const { store, game, events } = GAMES[name];
  const r = random(seed * 7919 + name.length);
  const call = (name: string, value?: unknown) =>
    (store.getState()[name] as Call)(value);
  call("reset");
  call("setConnectionStatus", seed % 8 === 7 ? "reconnecting" : "connected");
  call("setMyUserId", "me");
  const weights = events.reduce((sum, [w]) => sum + w, 0);
  const steps = [];
  for (let step = 0; step < STEPS; step++) {
    let pick = int(r, weights);
    let found = events[0];
    for (const event of events) {
      if (pick < event[0]) {
        found = event;
        break;
      }
      pick -= event[0];
    }
    // A table is mostly seen from a seat: sit down early.
    if (step === 1) found = events[1];
    const event = found[1];
    const data = found[2](r);
    const coins = one(r, [0, 3, 30, 5000]);
    hear(store, event, structuredClone(data));

    seen.presses.length = 0;
    seen.sent.length = 0;
    // Two of the tables sort the store's own list as they draw.
    const pristine = JSON.parse(JSON.stringify(store.getState())) as Record<
      string,
      unknown
    >;
    const html = renderToStaticMarkup(
      createElement(game, { coins, setCoins: () => {} }),
    );
    store.setState(pristine);
    const kept = store.getState();
    const state: Record<string, unknown> = JSON.parse(
      JSON.stringify(kept),
    ) as Record<string, unknown>;
    const pressed: string[] = [];
    for (const [, attributes] of html.matchAll(/<button([^>]*)>/g)) {
      const press = /data-press="(\d+)"/.exec(attributes);
      if (/\sdisabled=""/.test(attributes) || !press) {
        pressed.push("-");
        continue;
      }
      seen.sent.length = 0;
      seen.presses[Number(press[1])]({
        stopPropagation() {},
        preventDefault() {},
      });
      pressed.push(ordered(seen.sent));
      // A chip laid by this press is taken up again.
      store.setState(
        JSON.parse(JSON.stringify(state)) as Record<string, unknown>,
      );
    }
    const screen = canonical(html);
    const sends = pressed.join("\n");
    if (folder) {
      writeFileSync(
        join(folder, `${name}-${seed}-${step}.txt`),
        `${ordered(state)}\n\n${screen}\n\n${sends}\n`,
      );
    }
    steps.push({
      event,
      data,
      coins,
      state: hash(ordered(state)),
      screen: hash(screen),
      sends: hash(sends),
    });
  }
  return steps;
}

describe("web-rs casino", () => {
  it("replays the traces React gives", () => {
    const wanted = process.env.CASINO_TRACES;
    const folder = wanted && wanted !== "write" ? wanted : undefined;
    if (folder) mkdirSync(folder, { recursive: true });
    const tables = Object.fromEntries(
      Object.keys(GAMES).map((name) => [
        name,
        Array.from({ length: SEEDS }, (_, seed) => run(name, seed, folder)),
      ]),
    );
    // Plinko's ball: from where it starts, the bin and the steps it takes.
    const r = random(42);
    const plinko = Array.from({ length: 400 }, () => {
      const x = 8 + r() * 374;
      const fell = simulateFull(x);
      return [x, fell.landedBin, fell.totalTicks];
    });
    const traces = { tables, plinko };
    const written = `${JSON.stringify(traces)}\n`;
    if (wanted) writeFileSync(FILE, written);
    expect(written).toBe(readFileSync(FILE, "utf8"));
  });
});
