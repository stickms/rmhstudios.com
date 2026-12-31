import { RankingFileGame } from '../../../../server/rmhbox/minigames/ranking-file';
import { record, type Plan } from './drive';

const names = ['ann', 'bob', 'cat', 'dan', 'eve'];

const play: Plan['play'] = async (g) => {
  const everyone = () => [...g.handler.state.participants] as string[];
  let steps = 0;
  while (!g.finished() && steps++ < 120) {
    const state = g.handler.state;
    const round = state.rounds[state.currentRound];
    const user = g.pick([...everyone(), 'zed']);
    const roll = g.pick([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]);
    if (roll <= 4 && round) {
      const order = [...round.display].sort(() => (g.chance(0.5) ? 1 : -1));
      // Now and then the right answer.
      const right = round.official.map((i: { label: string }) => i.label);
      await g.input(user, 'reorder', { order: g.chance(0.3) ? right : order, extra: 1 }, g.pick([100, 700, 2500]));
    } else if (roll <= 8) {
      await g.input(user, 'lock', g.pick([{}, null, { a: 1 }]), g.pick([100, 900, 3000]));
    } else if (roll === 9 && round) {
      const bad = g.pick<unknown>([
        { order: round.display.slice(1) },
        { order: [...round.display.slice(1), round.display[1]] },
        { order: [...round.display.slice(1), 'Nowhere'] },
        { order: [...round.display.slice(1), 3] },
        null,
        [],
      ]);
      await g.input(user, 'reorder', bad);
      await g.input(user, 'lock', g.pick<unknown>([[], 'x', 3]));
      await g.input(user, 'dance', {});
    } else if (roll === 10) {
      await g.op('pause', 800);
      await g.state(user);
      await g.wait(20_000);
      await g.op('resume', 400);
      await g.state(null);
    } else if (roll === 11) {
      await g.member('disconnect', g.pick(everyone()));
      if (g.chance(0.6)) await g.member('reconnect', g.pick(everyone()), 1500);
    } else if (roll === 12) {
      await g.state(user);
      await g.state(null);
    } else {
      await g.wait(g.pick([3000, 9000, 30_000]));
    }
    if (steps === 6 && g.all.length % 2 === 0) await g.member('join', 'fay');
  }
  await g.wait(400_000);
  await g.results();
};

const plans: Plan[] = [
  { players: names.slice(0, 2), seed: 1 },
  { players: names.slice(0, 3), seed: 2, settings: { totalRounds: 3, roundSeconds: 20, category: 'history' } },
  { players: names, seed: 3, settings: { totalRounds: 8, category: 'science' } },
  { players: names.slice(0, 4), seed: 4, settings: { totalRounds: 3, roundSeconds: 90, category: 'culture' } },
  { players: names.slice(0, 2), seed: 5, settings: { category: 'geography' } },
  { players: names.slice(0, 3), seed: 6 },
  {
    players: names.slice(0, 3),
    seed: 7,
    play: async (g) => {
      await g.input('ann', 'lock', {});
      await g.wait(2000);
      await g.op('forceEnd');
      await g.results();
    },
  },
].map((p) => ({ game: 'ranking-file', Handler: RankingFileGame, play, ...p }));

void record('ranking_file', plans);
