/** `npx tsx web-rs/crates/rmhbox-server/traces/fact_or_friction.ts` */
import { FactOrFrictionGame } from '../../../../server/rmhbox/minigames/fact-or-friction/handler';
import { record, type Game, type Plan } from './drive';

const names = ['ann', 'bo', 'cy', 'di'];

async function play(g: Game) {
  let joined = false;
  for (let turn = 0; turn < 160 && !g.finished(); turn++) {
    const h = g.handler;
    const players = [...h.context.players.keys()] as string[];
    const user = g.pick(players);
    const correct = h.state.questions[h.state.currentQuestionIndex]?.correctIndex ?? 0;
    if (h.state.phase === 'ANSWER') {
      const roll = g.pick([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
      const right = g.chance(0.5) ? correct : g.pick([0, 1, 2, 3]);
      if (roll < 4) await g.input(user, 'SUBMIT_ANSWER', { selectedIndex: right }, g.pick([10, 400, 1700, 3000]));
      else if (roll === 4) await g.input(user, 'PASS_QUESTION', g.pick([{}, { x: 1 }]));
      else if (roll === 5)
        await g.input(user, 'SUBMIT_ANSWER', g.pick([{ selectedIndex: 4 }, { selectedIndex: 1.5 }, {}, null, []]));
      else if (roll === 6) await g.input('zed', g.pick(['SUBMIT_ANSWER', 'PASS_QUESTION']), { selectedIndex: 0 });
      else if (roll === 7) await g.wait(g.pick([1000, 2500, 6000]));
      else if (roll === 8 && g.chance(0.4)) {
        await g.op('pause');
        await g.wait(3100);
        await g.state(user);
        await g.input(user, 'SUBMIT_ANSWER', { selectedIndex: right });
        await g.op('resume', 2000);
      } else if (roll === 9 && g.chance(0.5)) {
        await g.member('disconnect', user);
        await g.wait(500);
        await g.member('reconnect', user);
      } else await g.wait(800);
    } else {
      if (g.chance(0.15)) await g.input(user, 'SUBMIT_ANSWER', { selectedIndex: 0 }, 100);
      if (g.chance(0.3)) await g.state(g.chance(0.5) ? user : null);
      if (!joined && g.chance(0.1)) {
        joined = true;
        await g.member('join', 'late');
      }
      await g.wait(g.pick([900, 2000, 4100]));
    }
  }
  await g.state('ann');
  await g.state(null);
  await g.results();
}

const plan = (seed: number, players: number, settings: Record<string, boolean | number | string>): Plan => ({
  game: 'fact-or-friction',
  Handler: FactOrFrictionGame,
  players: names.slice(0, players),
  settings,
  seed,
  play,
});

await record('fact_or_friction', [
  plan(1, 4, {}),
  plan(2, 2, { totalQuestions: 5, difficulty: 'hard', potStartValue: 300, answerDuration: 8 }),
  plan(3, 3, { totalQuestions: 11, difficulty: 'easy', enableScoreFloor: false }),
  plan(4, 4, { totalQuestions: 6, difficulty: 'medium' }),
  plan(5, 1, { totalQuestions: 4, difficulty: 'nonsense' }),
  plan(6, 3, { totalQuestions: 9 }),
]);
