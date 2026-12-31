/** Records Sequence Sam: `npx tsx web-rs/crates/rmhbox-server/traces/sequence_sam.ts`. */
import { SequenceSamGame } from '../../../../server/rmhbox/minigames/sequence-sam/handler';
import { record, type Plan } from './drive';

const players = ['ada', 'bo', 'cy', 'di'];
const plan = (seed: number, settings: Plan['settings'], ids: string[], skill: number): Plan => ({
  game: 'sequence-sam',
  Handler: SequenceSamGame,
  players: ids,
  settings,
  seed,
  play: async (g) => {
    await g.state('ada');
    await g.state(null);
    let joined = false;
    for (let turn = 0; turn < 900 && !g.finished(); turn++) {
      const s = g.handler.state;
      const user = g.pick([...ids, ...ids, ...ids, 'zed']);
      const what = g.pick([0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6]);
      if (what === 0) {
        const next = s.sequences[s.currentRound]?.[s.correct.get(user) ?? 0] ?? 0;
        const data = g.chance(skill)
          ? g.chance(0.1)
            ? { type: 'tap', pad: next, more: 1 }
            : { pad: next }
          : g.pick<unknown>([
              { pad: (next + 1) % 4 },
              { pad: 4 },
              { pad: 1.5 },
              { pad: '1' },
              { type: 'x', pad: 1 },
              null,
              2,
            ]);
        await g.input(user, g.chance(0.9) ? 'tap' : g.pick(['input', 'poke']), data, g.pick([50, 200, 900]));
      } else if (what === 1) await g.wait(g.pick([700, 3000, 9000]));
      else if (what === 2) await g.state(g.chance(0.6) ? user : null);
      else if (what === 3 && g.chance(0.25)) {
        await g.op('pause', 250);
        await g.input(g.pick(ids), 'tap', { pad: s.sequences[s.currentRound]?.[0] ?? 0 });
        await g.state(user);
        await g.wait(30_000);
        await g.op('resume', 100);
        await g.state(user);
      } else if (what === 4 && g.chance(0.3)) {
        const who = g.pick(ids);
        await g.member('disconnect', who);
        await g.wait(400);
        await g.member('reconnect', who);
      } else if (what === 5 && !joined && g.chance(0.2)) {
        joined = true;
        await g.member('join', 'eve');
        await g.state('eve');
      } else if (what === 6) await g.op('skip');
      else await g.wait(500);
    }
    await g.state('bo');
    await g.results();
  },
});

await record('sequence_sam', [
  plan(11, {}, players, 0.9),
  plan(12, { rounds: 5, recallSeconds: 10, stepMs: 900 }, players, 0.96),
  plan(13, { rounds: 6, recallSeconds: 40 }, ['ada', 'bo'], 0.98),
  plan(14, {}, ['ada'], 0.99),
  plan(15, { rounds: 12 }, players, 1),
  plan(16, {}, players, 0.3),
  {
    ...plan(17, {}, players, 1),
    play: async (g) => {
      await g.wait(4000);
      await g.input('ada', 'tap', { pad: g.handler.state.sequences[0][0] });
      await g.op('forceEnd');
      await g.results();
    },
  },
  // Everyone plays every round through, to the longest sequence.
  {
    ...plan(18, { rounds: 12, stepMs: 900 }, ['ada', 'bo', 'cy'], 1),
    play: async (g) => {
      for (let turn = 0; turn < 200 && !g.finished(); turn++) {
        if (g.handler.state.phase !== 'RECALL') {
          await g.wait(700);
          continue;
        }
        for (const id of ['ada', 'bo', 'cy']) {
          const round = g.handler.state.currentRound;
          for (const pad of [...g.handler.state.sequences[round]]) {
            if (g.handler.state.currentRound === round && g.handler.state.phase === 'RECALL') {
              await g.input(id, 'tap', { pad }, id === 'ada' ? 100 : 130);
            }
          }
        }
        await g.state('cy');
      }
      await g.results();
    },
  },
]);
