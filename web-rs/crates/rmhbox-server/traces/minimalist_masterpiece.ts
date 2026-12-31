/** `npx tsx web-rs/crates/rmhbox-server/traces/minimalist_masterpiece.ts` */
import crypto from 'node:crypto';
import { MinimalistMasterpieceGame } from '../../../../server/rmhbox/minigames/minimalist-masterpiece/handler';
import { record, type Game, type Plan } from './drive';

let drawn = 0;
crypto.randomUUID = (() => `drawing-${++drawn}`) as typeof crypto.randomUUID;
class Handler extends MinimalistMasterpieceGame {
  constructor(context: any) {
    super(context);
    drawn = 0;
  }
}

const PLAYERS = ['ann', 'bo', 'cy', 'di'];
const phase = (g: Game) => (g.handler as any).state.phase as string;
const ids = (g: Game): string[] => [...(g.handler as any).state.drawingIdToUserId.keys()];

function stroke(g: Game, n: number) {
  const at = () => Math.floor(g.pick([0, 1, 2, 3, 4, 5, 6, 7, 8]) * 50);
  return {
    id: `s${n}`,
    points: [
      { x: at(), y: at(), pressure: 0.5 },
      { x: at() + 0.5, y: at(), pressure: 1 },
    ],
    color: g.pick(['#000000', '#ff0000', '#12abEF']),
    width: g.pick([4, 2.5]),
    timestamp: g.now(),
  };
}

function drawing(g: Game): any {
  const strokes = Array.from({ length: g.pick([0, 1, 2, 3]) }, (_, i) => stroke(g, i));
  return g.chance(0.5) ? { strokes } : { strokes, backgroundColor: g.pick(['#ffffff', '#001122']) };
}

function broken(g: Game): any {
  const s = stroke(g, 9);
  return g.pick<any>([
    null,
    'x',
    {},
    { strokes: 'no' },
    { strokes: [{ ...s, color: 'red' }] },
    { strokes: [{ ...s, points: [s.points[0]] }] },
    { strokes: [{ ...s, points: [...s.points, s.points[0]] }] },
    { strokes: [{ ...s, width: 0 }] },
    { strokes: [{ ...s, id: '' }] },
    { strokes: [{ ...s, points: [{ x: 401, y: 0, pressure: 0 }, s.points[1]] }] },
    { strokes: [s], backgroundColor: null },
    { strokes: Array.from({ length: 6 }, () => s) },
    { strokes: Array.from({ length: 31 }, () => s) },
    { strokes: [s], extra: 1 },
  ]);
}

async function play(g: Game, wild: boolean) {
  const gone = new Set<string>();
  let turns = 0;
  while (!g.finished() && turns++ < 700) {
    const user = g.pick([...PLAYERS, ...PLAYERS, 'zed']);
    const after = g.pick([200, 500, 900, 2500]);
    if (wild && g.chance(0.01)) {
      await g.op('pause');
      await g.wait(g.pick([1000, 8000]));
      await g.state(user);
      await g.op('resume');
    } else if (wild && g.chance(0.012)) {
      if (gone.has(user) || user === 'zed') continue;
      gone.add(user);
      await g.member('disconnect', user);
    } else if (wild && gone.size && g.chance(0.04)) {
      const back = [...gone][0];
      gone.delete(back);
      await g.member('reconnect', back);
    } else if (g.chance(0.05)) {
      await g.state(g.chance(0.5) ? null : user);
    } else if (phase(g) === 'DRAWING') {
      const action = g.pick(['SAVE_DRAWING', 'SAVE_DRAWING', 'SUBMIT_DRAWING', 'SUBMIT_DRAWING', 'PLACE_BID']);
      await g.input(user, action, g.chance(0.2) ? broken(g) : drawing(g), after);
    } else if (phase(g) === 'AUCTION') {
      const all = ids(g);
      if (g.chance(0.12)) await g.input(user, 'SUBMIT_BIDS', {}, after);
      else {
        const amount = g.pick([0, 50, 100, 200, 300, 400, 650, 1000, 1050, 75, -50, 10.5]);
        const drawingId = g.chance(0.05) ? 'nope' : g.pick(all);
        const data = g.chance(0.05)
          ? g.pick<any>([null, { drawingId }, { drawingId, amount: '50' }])
          : { drawingId, amount };
        await g.input(user, 'PLACE_BID', data, after);
      }
    } else {
      await g.wait(g.pick([1000, 3000, 5000]));
    }
  }
  if (!g.finished()) await g.op('forceEnd');
  await g.state(null);
  await g.results();
}

const plan = (seed: number, settings: Record<string, number> = {}, wild = true): Plan => ({
  game: 'minimalist-masterpiece',
  Handler,
  players: PLAYERS,
  settings,
  seed,
  play: (g) => play(g, wild),
});

void record('minimalist_masterpiece', [
  plan(1, { roundCount: 2 }, false),
  plan(2, { roundCount: 2, bidIncrement: 100, startingCurrency: 700, drawingDuration: 30, auctionDuration: 30 }),
  plan(3, { roundCount: 1, maxStrokes: 7 }),
  plan(4, { roundCount: 3, drawingDuration: 40 }),
  plan(5, { roundCount: 1 }),
]);
