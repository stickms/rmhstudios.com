/**
 * Games of House Always Wins played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`).
 * The player is put beside whatever a room holds (a door, a speaker, a lever, a plate, a chip, the table) and then
 * moves, jumps, dashes and presses E at random, so that pickups, puzzles, deaths, dialogues, poker and every ending
 * come up. Two of three runs begin with moves, keys and chips already held; one of four is a New Game+ run.
 *
 * What the engine does besides changing its state (sounds, bursts, toasts, saves) is part of each state.
 */
import type { QuestState, RoomId } from '@/lib/house-always-wins/types';

// The store and the New Game+ record read `localStorage` (the store through `window`) as they are imported.
const kept = new Map<string, string>();
const localStorage = {
  getItem: (key: string) => kept.get(key) ?? null,
  setItem: (key: string, value: string) => void kept.set(key, value),
  removeItem: (key: string) => void kept.delete(key),
};
Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: localStorage });
Object.defineProperty(globalThis, 'window', { configurable: true, value: { localStorage } });

const { GameEngine } = await import('@/lib/house-always-wins/engine/GameEngine');
const { IntroScene } = await import('@/lib/house-always-wins/scenes/IntroScene');
const { WorldScene } = await import('@/lib/house-always-wins/scenes/WorldScene');
const { useHouseAlwaysWinsStore: store, setHawSaveListener } = await import('@/lib/store/houseAlwaysWinsStore');
const { Input } = await import('@/lib/house-always-wins/input');
const { Particles } = await import('@/lib/house-always-wins/sprites/effects');
const { SfxManager } = await import('@/lib/house-always-wins/sfx');
const { ROOMS } = await import('@/lib/house-always-wins/world/rooms');
const { readMeta } = await import('@/lib/house-always-wins/ngplus');
const poker = await import('@/lib/house-always-wins/poker');
const { mulberry32 } = await import('@/lib/core/rng');

type Event = { k: string; t?: string; c?: string; n?: number[] };
let events: Event[] = [];
const say = (k: string, t?: string) => events.push({ k, t });

SfxManager.play = (name) => void say('sfx', name);
Particles.prototype.burst = function (x, y, count, c, o = {}) {
  events.push({ k: 'burst', c, n: [x, y, count, o.speed ?? 80, o.gravity ?? 200, o.life ?? 0.5, o.size ?? 2] });
};
Particles.prototype.trail = function (x, y, c) {
  events.push({ k: 'trail', c, n: [x, y] });
};
Particles.prototype.dust = function (x, y, way) {
  events.push({ k: 'dust', n: [x, y, way] });
};
const clearHeld = Input.clearHeld.bind(Input);
Input.clearHeld = () => {
  clearHeld();
  say('clear');
};

type Phase = 'stake' | 'draw' | 'showdown';
type Card = { rank: number; suit: number };
interface Table {
  phase: Phase;
  stake: number;
  player: Card[];
  ai: Card[];
  hold: boolean[];
  deck: Card[];
  outcome?: 'win' | 'lose' | 'tie';
  playerRank: number;
  aiRank: number;
  message: string;
}
const newTable = (): Table => ({
  phase: 'stake',
  stake: 10,
  player: [],
  ai: [],
  hold: [false, false, false, false, false],
  deck: [],
  playerRank: 0,
  aiRank: 0,
  message: '',
});

type Act =
  | { frame: { held: string[]; pressed: string[]; dt: number } }
  | { choice: string }
  | { warp: { x: number; y: number } }
  | { deal: { stake: number; seed: number } }
  | { hold: number }
  | 'draw'
  | 'again'
  | 'leave';

/* eslint-disable @typescript-eslint/no-explicit-any -- the scenes' private fields are what is compared */
let engine: any;
let world: any;
let intro: any;
let table: Table | null = null;

function begin(): void {
  const canvas = { width: 0, height: 0, getContext: () => ({}) } as unknown as HTMLCanvasElement;
  const get = store.getState;
  engine = new GameEngine(canvas, {
    getDebt: () => get().debt,
    addDebt: (n) => get().addDebt(n),
    payDebt: (n) => get().payDebt(n),
    getChips: () => get().chips,
    addChips: (n) => get().addChips(n),
    spendChips: (n) => get().spendChips(n),
    getKeys: () => get().keys,
    addKey: () => get().addKey(),
    hasAbility: (id) => get().hasAbility(id),
    grantAbility: (id) => get().grantAbility(id),
    getFlag: (k) => get().getFlag(k),
    setFlag: (k, v) => get().setFlag(k, v),
    markVisited: (r) => get().markVisited(r),
    getCheckpoint: () => ({ room: get().checkpointRoom, id: get().checkpointId }),
    setCheckpoint: (r, id) => get().setCheckpoint(r, id),
    registerDeath: () => get().registerDeath(),
    getQuestState: (): QuestState => get().getQuestState(),
  });
  engine.onToast = (toast: { text: string; color: string }) => events.push({ k: 'toast', t: toast.text, c: toast.color });
  engine.onAreaLabelChange = (label: string) => say('area', label);
  engine.onMusicChange = (key: string) => say('music', key);
  engine.onEnding = (id: string) => say('ending', id);
  engine.onOpenPoker = () => say('poker');
  intro = new IntroScene(engine);
  world = new WorldScene(engine);
  engine.registerScene('intro', intro);
  engine.registerScene('world', world);
  table = null;
}

function snapshot() {
  const s = store.getState();
  const w = world;
  const p = w.player;
  const entered = Boolean(w.room);
  return {
    save: {
      debt: s.debt,
      chips: s.chips,
      keys: s.keys,
      abilities: s.abilities,
      flags: s.flags,
      introSeen: s.introSeen,
      checkpointRoom: s.checkpointRoom,
      checkpointId: s.checkpointId,
      deaths: s.deaths,
      visitedRooms: s.visitedRooms,
    },
    meta: { ...readMeta() },
    scene: engine.currentScene?.name ?? null,
    intro: { t: intro.t, phase: intro.phase, landed: intro.landed, leaveTimer: intro.leaveTimer },
    world: {
      roomId: entered ? w.roomId : '',
      grid: w.grid,
      player: {
        x: p.x,
        y: p.y,
        vx: p.vx,
        vy: p.vy,
        grounded: p.grounded,
        facing: p.facing,
        coyote: p.coyote,
        jumpBuffer: p.jumpBuffer,
        airJumps: p.airJumps,
        dashTimer: p.dashTimer,
        dashCooldown: p.dashCooldown,
        dashDirX: p.dashDirX,
        dashDirY: p.dashDirY,
        wallDir: p.wallDir,
        wallStick: p.wallStick,
        wallJumpLock: p.wallJumpLock,
        invuln: p.invuln,
        frozen: p.frozen,
        anim: p.anim,
        animTime: p.animTime,
        spinTimer: p.spinTimer,
      },
      // The camera creeps towards its place for ever; only drawing reads it.
      camX: Math.floor(w.camX * 1000 + 0.5) / 1000,
      camY: Math.floor(w.camY * 1000 + 0.5) / 1000,
      worldW: w.worldW,
      worldH: w.worldH,
      ents: w.ents.map((e: any) => ({
        id: e.spec.id,
        col: e.spec.col,
        row: e.spec.row,
        phase: e.spec.phase,
        taken: e.taken,
        on: e.on,
        pressed: e.pressed,
        lit: e.lit,
        sym: e.sym,
        x: e.x,
        y: e.y,
        px: e.px,
        py: e.py,
        t: e.t,
        dir: e.dir,
      })),
      npcs: w.npcs.map((n: any) => ({ id: n.id, facing: n.facing })),
      entrySpawn: entered ? w.entrySpawn : { x: 0, y: 0, facing: 0 },
      crumble: [...w.crumble].map(([key, state]: [string, object]) => [key, state]),
      seq: w.seq,
      activeDialogue: w.activeDialogue,
      dialogueLine: w.dialogueLine,
      dialogueNpc: w.dialogueNpc,
      prompt: w.prompt,
      interactLock: w.interactLock,
      fade: w.fade,
      fadeDir: w.fadeDir,
      ended: w.ended,
      time: w.time,
    },
    fadeAlpha: engine.fadeAlpha,
    fading: engine.fading,
    fadeTimer: engine.fadeTimer,
    pending: engine.pendingSwitch?.to ?? null,
    poker: table,
    events,
  };
}

/** Does `act` in the TypeScript game. */
function apply(act: Act): void {
  events = [];
  if (typeof act === 'string') {
    if (!table) return;
    if (act === 'leave') table = null;
    else if (act === 'again') table = { ...table, phase: 'stake' };
    else {
      const player = poker.drawReplacements(table.player, table.hold, table.deck);
      const ai = poker.drawReplacements(table.ai, poker.aiHold(table.ai), table.deck);
      const result = poker.showdown(player, ai);
      SfxManager.play(result.outcome === 'win' ? 'win' : result.outcome === 'lose' ? 'lose' : 'ui');
      const s = store.getState();
      const next = poker.settleStake(result.outcome, table.stake, s.debt, s.chips);
      store.setState({ debt: next.debt, chips: next.chips });
      table = {
        ...table,
        phase: 'showdown',
        player,
        ai,
        outcome: result.outcome,
        playerRank: result.playerValue.rank,
        aiRank: result.aiValue.rank,
        message: next.message,
      };
    }
  } else if ('frame' in act) {
    const { held, pressed, dt } = act.frame;
    clearHeld();
    for (const code of held) if (!pressed.includes(code)) Input.press(code);
    Input.endFrame();
    for (const code of pressed) Input.press(code);
    for (const code of pressed) if (!held.includes(code)) Input.release(code);
    // Dust falls one frame in three; the page draws that, not the rules.
    const random = Math.random;
    Math.random = () => 0;
    engine.update(Math.min(dt, 0.04));
    Math.random = random;
    Input.endFrame();
    if (events.some((e) => e.k === 'poker')) table = newTable();
  } else if ('choice' in act) {
    world.handleDialogueChoice(act.choice);
  } else if ('warp' in act) {
    Object.assign(world.player, { x: act.warp.x, y: act.warp.y, vx: 0, vy: 0 });
  } else if ('deal' in act) {
    const random = Math.random;
    Math.random = mulberry32(act.deal.seed);
    const deck = poker.makeDeck();
    Math.random = random;
    const five = () => [deck.pop()!, deck.pop()!, deck.pop()!, deck.pop()!, deck.pop()!];
    const player = five();
    table = { ...newTable(), phase: 'draw', stake: act.deal.stake, player, ai: five(), deck };
    SfxManager.play('deal');
  } else {
    table!.hold = table!.hold.map((held, i) => (i === act.hold ? !held : held));
  }
}

const ACTS = 420;
const MOVES = ['KeyA', 'KeyD', 'ArrowLeft', 'ArrowRight', 'Space', 'KeyK', 'ArrowUp', 'ShiftLeft', 'KeyJ', 'KeyS'];
const DTS = [1 / 60, 1 / 60, 1 / 60, 1 / 30, 0.04, 0.008, 0.05];
const roomIds = Object.keys(ROOMS) as RoomId[];

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const rng = mulberry32(seed * 7919);
  const chance = (p: number) => rng() < p;
  const int = (n: number) => Math.floor(rng() * n);
  const pick = <T>(from: readonly T[]): T => from[int(from.length)]!;

  kept.clear();
  if (seed % 4 === 0) {
    const meta = { cleared: true, slot: 'ngplus', seed: int(1e9) - (chance(0.3) ? 2e9 : 0), cycles: 1 };
    kept.set('haw-meta-v1', JSON.stringify({ ...meta, rule: chance(0.5) ? 'fastLasers' : 'highStakes' }));
  }
  begin();
  setHawSaveListener((event) => say('save', event === 'room' ? 'room' : 'point'));
  events = [];
  store.setState(store.getInitialState());
  const strong = seed % 3 !== 0;
  const room = pick(roomIds);
  const spots = [...ROOMS[room].doors.map((d) => d.id), ...ROOMS[room].entities.filter((e) => e.kind === 'save').map((e) => e.id)];
  const flags: Record<string, boolean> = {};
  for (const flag of ['talkedDealer', 'key:key1', 'key:key2', 'key:key3', 'puzzle:pokerSeq'])
    if (strong && chance(0.35)) flags[flag] = true;
  store.setState({
    introSeen: seed % 10 !== 5,
    checkpointRoom: room,
    checkpointId: chance(0.05) ? 'nowhere' : pick(spots),
    ...(strong && {
      abilities: { doubleJump: chance(0.6), dash: chance(0.6), wallGrip: chance(0.6) },
      keys: int(4),
      chips: chance(0.3) ? 0 : int(160),
      debt: chance(0.3) ? 0 : int(140),
      flags,
    }),
  });
  // `engine.start`, without its loop.
  events = [];
  const seen = store.getState().introSeen;
  store.setState({ introSeen: true });
  engine.switchScene(seen ? 'world' : 'intro');
  yield [snapshot()];

  let held: string[] = [];
  let lasting = 0;
  const frame = (pressed: string[] = []): Act => ({
    frame: { held: [...new Set([...held, ...pressed])], pressed, dt: pick(DTS) },
  });
  const queue: Act[] = [];
  const wait = (frames: number) => {
    for (let i = 0; i < frames; i++) queue.push({ frame: { held: [], pressed: [], dt: 0.04 } });
  };

  function visit(): void {
    const data = ROOMS[world.roomId as RoomId];
    const at = (col: number, row: number) => ({ warp: { x: col * 16 + 3, y: row * 16 + 2 } });
    const press: Act = { frame: { held: ['KeyE'], pressed: ['KeyE'], dt: 1 / 60 } };
    const roll = rng();
    if (roll < 0.25 && data.doors.length) {
      const door = pick(data.doors);
      queue.push(at(door.col, door.row + 1), press);
      wait(chance(0.7) ? 18 : 3);
    } else if (roll < 0.4 && data.npcs.length) {
      const npc = pick(data.npcs);
      queue.push(at(npc.col, npc.row + 1));
      wait(8);
      queue.push(press);
    } else if (roll < 0.5) {
      // The plates, mostly in their order.
      const plates = world.ents.filter((e: any) => e.spec.kind === 'plate');
      for (const plate of chance(0.7) ? plates : [...plates].reverse()) {
        queue.push(at(plate.spec.col, plate.spec.row));
        wait(2);
        queue.push({ warp: { x: 48, y: 48 } });
        wait(1);
      }
    } else if (roll < 0.62 && world.roomId === 'slotVault') {
      // Two pulls each: three bells.
      for (const lever of world.ents.filter((e: any) => e.spec.kind === 'lever')) {
        queue.push(at(lever.spec.col, lever.spec.row));
        wait(8);
        queue.push(press);
        wait(1);
        if (chance(0.95)) queue.push(press);
        wait(1);
      }
    } else if (world.ents.length) {
      const reels = world.ents.filter((e: any) => e.spec.kind === 'lever');
      const spec = chance(0.5) && reels.length ? pick<any>(reels).spec : pick<any>(world.ents).spec;
      queue.push(at(spec.col, spec.row));
      wait(chance(0.5) ? 8 : 1);
      queue.push(press);
      if (spec.kind === 'lever' && chance(0.6)) {
        wait(1);
        queue.push(press);
      }
    }
  }

  for (let i = 0; i < ACTS; i++) {
    let act: Act;
    const line = world.activeDialogue?.lines[world.dialogueLine];
    if (table) {
      if (chance(0.06)) act = 'leave';
      else if (table.phase === 'stake') act = { deal: { stake: pick([10, 25, 50]), seed: int(2 ** 31) } };
      else if (table.phase === 'draw') act = chance(0.45) ? { hold: int(5) } : 'draw';
      else act = 'again';
    } else if (engine.currentScene === intro) {
      act = frame(chance(0.08) ? [pick(['Space', 'KeyE', 'KeyK', 'ArrowUp'])] : []);
    } else if (line?.choices && chance(0.4)) {
      act = { choice: pick<any>(line.choices).action };
    } else if (queue.length) {
      act = queue.shift()!;
    } else if (line) {
      act = frame(chance(0.3) ? [pick(['KeyE', 'Space', 'ArrowDown'])] : []);
    } else if (chance(0.05)) {
      visit();
      act = queue.shift() ?? frame();
    } else {
      if (lasting-- <= 0) {
        lasting = int(25);
        held = MOVES.filter(() => chance(0.18));
      }
      const pressed = held.filter(() => chance(0.12));
      if (chance(0.03)) pressed.push('KeyE');
      act = frame(pressed);
    }
    apply(act);
    yield [act, snapshot()];
  }
}
