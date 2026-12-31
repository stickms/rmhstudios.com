/** `npx tsx web-rs/crates/rmhbox-server/traces/human_keyboard.ts` */
import { HumanKeyboardGame } from '../../../../server/rmhbox/minigames/human-keyboard/handler';
import { record, type Game, type Plan } from './drive';

async function play(g: Game, players: string[], care: number) {
  let turns = 0;
  while (!g.finished() && turns++ < 1500) {
    const state = g.handler.state;
    const user = g.pick([...players, 'watcher']);
    if (g.chance(0.008)) await g.state(g.chance(0.2) ? null : user);
    if (g.chance(0.006)) {
      await g.op('pause');
      await g.input(user, 'press', { key: 'a' });
      await g.wait(20_000);
      await g.state(user);
      await g.op('resume', g.pick([1, 3000]));
    }
    if (g.chance(0.008)) {
      const gone = g.pick(players);
      await g.member('disconnect', gone);
      if (g.chance(0.4)) await g.member('reconnect', gone, 1000);
      else {
        await g.wait(6000);
        if (g.chance(0.6)) await g.member('reconnect', gone);
      }
    }
    if (state.phase !== 'TYPING') {
      if (g.chance(0.3)) await g.input(user, 'press', { key: 'a' });
      await g.wait(g.pick([500, 3000]));
      continue;
    }
    const text = state.sentences[state.currentRound].text;
    const next = text[state.cursor];
    const holder = [...state.deal].find(([, letters]) => (letters as string[]).includes(next))?.[0] as string;
    if (g.chance(0.03)) await g.wait(g.pick([1000, 5000, 8000, 40_000]));
    else if (g.chance(3 / 100))
      await g.input(
        user,
        g.pick(['press', 'input', 'nope']),
        g.pick([null, {}, { key: 'A' }, { key: 'ab' }, { type: 'x', key: 'a' }, { type: 'press', key: 'e' }, 'a']),
        50,
      );
    else if (g.chance(care) && holder) await g.input(holder, 'press', { key: next }, g.pick([30, 150, 300, 600]));
    else await g.input(user, 'press', { key: g.pick('abcdefghijklmnopqrstuvwxyz'.split('')) }, g.pick([10, 100, 700]));
  }
  await g.state(players[0]);
  await g.state(null);
  if (!g.finished()) await g.op('forceEnd');
  await g.results();
}

const plan = (seed: number, players: string[], settings = {}, care = 0.9): Plan => ({
  game: 'human-keyboard',
  Handler: HumanKeyboardGame,
  players,
  settings,
  seed,
  play: (g) => play(g, players, care),
});

record('human_keyboard', [
  plan(1, ['u1', 'u2', 'u3']),
  plan(2, ['u1', 'u2', 'u3', 'u4', 'u5'], { rounds: 3, reshuffleSeconds: 6 }),
  plan(3, ['u1', 'u2'], { rounds: 1, reshuffleSeconds: 15 }, 1),
  plan(4, ['u1', 'u2', 'u3'], { rounds: 1, packCode: 'x' }, 0.97),
  plan(5, ['u1', 'u2', 'u3', 'u4'], { rounds: 1 }, 0.05),
]);
