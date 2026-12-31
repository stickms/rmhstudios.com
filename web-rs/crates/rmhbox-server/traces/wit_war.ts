/** `npx tsx web-rs/crates/rmhbox-server/traces/wit_war.ts` */
import { WitWarMinigame } from '../../../../server/rmhbox/minigames/wit-war/handler';
import { record, type Game, type Plan } from './drive';

const PLAYERS = ['ann', 'bo', 'cy', 'di'];
const state = (g: Game) => (g.handler as any).state;

async function play(g: Game, players: string[], wild: boolean) {
  const gone = new Set<string>();
  let turns = 0;
  while (!g.finished() && turns++ < 800) {
    const user = g.pick([...players, ...players, 'zed']);
    const after = g.pick([200, 500, 900, 1500]);
    const s = state(g);
    if (wild && g.chance(0.01)) {
      await g.op('pause');
      await g.wait(g.pick([1000, 8000]));
      await g.state(user);
      await g.op('resume');
    } else if (wild && g.chance(0.012)) {
      if (gone.has(user) || user === 'zed') continue;
      gone.add(user);
      await g.member('disconnect', user);
    } else if (wild && gone.size && g.chance(0.05)) {
      const back = [...gone][0];
      gone.delete(back);
      await g.member('reconnect', back);
    } else if (g.chance(0.06)) {
      await g.state(g.chance(0.4) ? null : user);
    } else if (s.phase === 'WRITING') {
      const mine = s.assignments[user] ?? [];
      const promptIndex = mine.length && g.chance(0.9) ? g.pick<any>(mine).promptIndex : g.pick([0, 1, -1, 2.5]);
      const answer = g.chance(0.85)
        ? g.pick(['a duck', '  spaced \u00a0 ', 'é🎉', 'x'.repeat(200), '   '])
        : g.pick<any>(['', 'x'.repeat(201), 3, null]);
      await g.input(user, 'WW_SUBMIT_ANSWER', g.chance(0.03) ? null : { promptIndex, answer }, after);
    } else if (s.phase === 'VOTING') {
      const m = s.matchups[s.currentMatchupIndex];
      const votedForUserId = g.chance(0.9) ? g.pick([m.playerA, m.playerA, m.playerB]) : g.pick([user, 'nobody', '']);
      const matchupIndex = g.chance(0.93) ? s.currentMatchupIndex : g.pick([99, -1, 0.5]);
      const data = { matchupIndex, votedForUserId };
      if (g.chance(0.3)) await g.vote(g.pick(['spec1', 'spec2', 'spec3']), data, after);
      else await g.input(user, g.chance(0.02) ? 'WW_NOPE' : 'WW_CAST_VOTE', data, after);
    } else if (g.chance(0.2)) {
      await g.input(user, 'WW_CAST_VOTE', { matchupIndex: 0, votedForUserId: 'ann' }, after);
    } else {
      await g.wait(g.pick([500, 1000, 3000]));
    }
  }
  if (!g.finished()) await g.op('forceEnd');
  await g.state(null);
  await g.results();
}

const plan = (seed: number, players: string[], settings: Record<string, number> = {}, wild = true): Plan => ({
  game: 'wit-war',
  Handler: WitWarMinigame,
  players,
  settings,
  seed,
  play: (g) => play(g, players, wild),
});

void record('wit_war', [
  plan(11, PLAYERS, {}, false),
  plan(12, PLAYERS, { totalRounds: 3, writingDuration: 30, votingDuration: 10 }),
  plan(13, ['ann', 'bo', 'cy'], { totalRounds: 1 }),
  plan(14, ['ann', 'bo', 'cy', 'di', 'ed', 'fay'], { totalRounds: 2 }),
  plan(15, ['ann', 'bo'], { totalRounds: 1 }),
]);
