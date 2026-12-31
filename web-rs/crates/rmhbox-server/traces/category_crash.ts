/** `npx tsx web-rs/crates/rmhbox-server/traces/category_crash.ts` */
import { CategoryCrashMinigame } from '../../../../server/rmhbox/minigames/category-crash/handler';
import { record, type Game, type Plan } from './drive';

const WORDS = ['bear', 'Bears', 'bearded dragon', 'berries', 'berry', 'banana', 'bananna', 'éclair', 'eclair', 'x', ''];

/** An answer that mostly begins with the round's letter, and is often shared. */
function answer(g: Game, letter: string) {
  if (g.chance(0.12)) return null;
  if (g.chance(0.2)) return g.pick(WORDS);
  const stem = g.pick(['apple', 'ardvark', 'orange', 'range r', 'mple', 'mples', "'s own.", 'mpel', ' x ']);
  return g.chance(0.1) ? stem : letter.toLowerCase() + stem;
}

async function play(g: Game, players: string[]) {
  const last = (type: string) => [...g.all].reverse().find((s) => s.data?.type === type || s.action === type)?.data;
  let turns = 0;
  while (!g.finished() && turns++ < 400) {
    const start = last('CC_ROUND_START');
    const review = last('CC_PEER_REVIEW_START');
    const phase = g.handler.state.phase;
    const user = g.pick([...players, 'watcher']);
    const count = start?.categories.length ?? 5;
    if (g.chance(0.04)) await g.state(g.chance(0.2) ? null : user);
    if (g.chance(0.02)) {
      await g.op('pause');
      await g.input(user, 'SAVE_ANSWERS', { answers: Array(count).fill('a') });
      await g.wait(20_000);
      await g.state(user);
      await g.op('resume');
    }
    if (g.chance(0.02)) {
      await g.member('disconnect', players[1]);
      await g.member('reconnect', players[1]);
    }
    if (phase === 'INPUT') {
      const answers = Array.from({ length: g.chance(0.1) ? 2 : count }, () => answer(g, start.letter));
      const roll = g.pick(['SAVE_ANSWERS', 'SAVE_ANSWERS', 'SUBMIT_ANSWERS', 'bad', 'wait', 'wait']);
      if (roll === 'wait') await g.wait(g.pick([1000, 7000, 30_000]));
      else if (roll === 'bad')
        await g.input(
          user,
          g.pick(['SAVE_ANSWERS', 'SUBMIT_ANSWERS', 'NOPE', 'VOTE_ANSWER']),
          g.pick([{}, null, { answers: ['x'.repeat(51)] }, { answers: [1, 2, 3, 4, 5] }, { answers: [] }]),
        );
      else await g.input(user, roll, { answers });
    } else if (phase === 'PEER_REVIEW') {
      const sets = review.anonymizedAnswers;
      const target = g.chance(0.1) ? g.pick(['nobody', ...players]) : g.pick(sets as any[]).anonymousLabel;
      const index = g.chance(0.85) ? g.handler.state.currentVotingCategoryIndex : g.pick([0, 1, 4, 6, 7, -1]);
      const action = g.pick([
        'VOTE_ANSWER',
        'VOTE_ANSWER',
        'VOTE_ANSWER',
        'CRASH_ANSWER',
        'CRASH_ANSWER',
        'UNCRASH_ANSWER',
        'ADVANCE_VOTING',
        'SUBMIT_ANSWERS',
        'wait',
      ]);
      if (action === 'wait') await g.wait(g.pick([2000, 11_000, 30_000]));
      else if (action === 'ADVANCE_VOTING')
        await g.input(g.chance(0.6) ? players[0] : user, action, g.pick([null, { categoryIndex: index }, {}]));
      else if (g.chance(0.05))
        await g.input(
          user,
          action,
          g.pick([{}, null, { targetUserId: '', categoryIndex: 0 }, { targetUserId: target, categoryIndex: 0.5 }]),
        );
      else
        await g.input(user, action, {
          targetUserId: target,
          categoryIndex: index,
          vote: g.pick(['crash', 'crash', 'safe', 'safe', 'maybe']),
        });
    } else {
      await g.wait(g.pick([500, 3000, 9000]));
    }
  }
  await g.state(players[0]);
  await g.state(null);
  if (!g.finished()) await g.op('forceEnd');
  await g.results();
}

const plan = (seed: number, players: string[], settings = {}): Plan => ({
  game: 'category-crash',
  Handler: CategoryCrashMinigame,
  players,
  settings,
  seed,
  play: (g) => play(g, players),
});

async function joining(g: Game) {
  await g.state('u1');
  await g.member('join', 'late');
  await g.state('late');
  await g.wait(3000);
  await g.input('late', 'SUBMIT_ANSWERS', { answers: ['a', 'a', 'a', 'a', 'a'] });
  await play(g, ['u1', 'u2', 'late']);
}

record('category_crash', [
  plan(1, ['u1', 'u2', 'u3']),
  plan(2, ['u1', 'u2', 'u3', 'u4'], { totalRounds: 3, categoriesPerRound: 3, peerReviewDuration: 15 }),
  plan(3, ['u1', 'u2'], { categoriesPerRound: 7, inputDuration: 30 }),
  { ...plan(4, ['u1', 'u2']), play: joining },
  plan(5, ['u1', 'u2', 'u3', 'u4', 'u5'], { totalRounds: 1 }),
  plan(6, ['u1', 'u2', 'u3'], { totalRounds: 4, categoriesPerRound: 6 }),
]);
