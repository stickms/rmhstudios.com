/**
 * `npx tsx web-rs/crates/rmhbox-server/traces/identity_crisis.ts`, from the repository's root. No database is reached:
 * the two reads the handler makes (a member's timeout, a community pack) are this script's.
 */
process.env.DATABASE_URL ??= 'postgres://nobody:nothing@127.0.0.1:9/none';
import { record, type Game, type Plan } from './drive';

async function main() {
  const { IdentityCrisisGame } = await import('../../../../server/rmhbox/minigames/identity-crisis');
  const { getDb } = await import('../../../../server/rmhbox/db-client');
  const { clearRestrictionCache } = await import('../../../../lib/moderation/restrictions-core');
  const { usablePackLines } = await import('../../../../lib/party/pack-games');
  const { loadIdentities } = await import('../../../../lib/rmhbox/identity-crisis/data-loader');

  let context: any = null;
  let waiting: { what: 'Restricted' | 'Pack'; resolve: (rows: unknown) => void } | null = null;
  const ask = (what: 'Restricted' | 'Pack') => () =>
    new Promise((resolve) => {
      waiting = { what, resolve };
      context.recordRequest(what);
    });
  const db = getDb() as any;
  Object.defineProperty(db, 'featureRestriction', { value: { findMany: ask('Restricted') }, configurable: true });
  Object.defineProperty(db, 'rmhboxPack', { value: { findFirst: ask('Pack') }, configurable: true });

  const packs: Record<string, string[] | null> = {
    // Enough for the table: the whole pool.
    FULL01: Array.from({ length: 24 }, (_, i) =>
      i % 3 ? `Pack Person ${i} | Nick${i} | PP ${i}` : `Pack Person ${i}`,
    ),
    // Unknown.
    NONE01: null,
    // Too few usable lines once the bad ones are dropped.
    FEW001: ['Ada Lovelace', 'x', 'Grace Hopper | g'],
    DIRTY1: Array.from({ length: 26 }, (_, i) =>
      i % 5 === 0 ? `  Zo${'é'.repeat(1 + (i % 2))}  ${i} |  | Al\u202e ${i}\t x` : `Someone ${i}`,
    ),
  };

  const answer = async (g: Game, restricted: boolean, code: string) => {
    if (!waiting) return;
    const w = waiting;
    waiting = null;
    if (w.what === 'Pack') {
      const stored = packs[code];
      const data = stored ? usablePackLines('identity-crisis', stored) : null;
      await g.answer(data, () => w.resolve(stored && { prompts: stored }));
    } else {
      await g.answer(restricted, () => w.resolve(restricted ? [{ feature: 'message', expiresAt: null }] : []));
    }
  };

  const typo = (g: Game, text: string) => {
    const chars = [...text];
    for (let n = g.pick([1, 1, 2, 2, 3, 6]); n > 0; n--) {
      const at = Math.floor(g.pick([0, 0.13, 0.31, 0.5, 0.77, 0.99]) * chars.length);
      const op = g.pick(['drop', 'add', 'change', 'double']);
      if (op === 'drop') chars.splice(at, 1);
      else if (op === 'add') chars.splice(at, 0, g.pick(['x', ' ', '.', "'", 'é', '2']));
      else if (op === 'change') chars[at] = g.pick(['q', 'é', 'S', '3', '-']);
      else chars.splice(at, 0, chars[at] ?? 'a');
    }
    return chars.join('');
  };

  const guess = (g: Game, user: string): string => {
    const mine = g.handler.state.players.get(user)?.identity ?? g.pick<any>(loadIdentities());
    const identity = g.chance(0.75) ? mine : g.pick<any>(loadIdentities());
    const name: string = identity.name;
    const alias: string = identity.aliases[0] ?? name;
    return g.pick([
      name,
      name.toUpperCase(),
      `  ${name}!  `,
      alias,
      name.split(' ')[0]!,
      name.split(' ').slice(-1)[0]!,
      name.slice(0, 3),
      name.slice(0, 2),
      typo(g, name),
      typo(g, name),
      typo(g, name),
      typo(g, alias),
      typo(g, alias),
      `is it ${name}`,
      `${name} ${name} ${name}`.slice(0, 90),
      typo(g, `${name} of the very long description indeed`),
      'zzzzz',
      'the',
      '',
      '\u0000\t ',
      'x'.repeat(101),
      'x'.repeat(401),
    ]);
  };

  async function play(g: Game, players: string[], code: string) {
    // A pack is asked for during `start`.
    if (waiting) {
      if (g.chance(0.5)) await g.state(players[0]!);
      if (g.chance(0.5)) await g.state(null);
      await answer(g, false, code);
    }
    const everyone = [...players, 'nobody'];
    const gone = new Set<string>();
    for (let step = 0; step < 700 && !g.finished(); step++) {
      const s = g.handler.state;
      const some = () => g.pick(everyone);
      if (g.chance(0.02)) {
        await g.op('pause');
        await g.wait(30_000);
        await g.state(g.pick(players));
        await g.op('resume', 2500);
      }
      if (g.chance(0.025)) {
        const user = g.chance(0.5) && s.askerId ? s.askerId : g.pick(players);
        await g.member(gone.has(user) ? 'reconnect' : 'disconnect', user);
        if (gone.has(user)) gone.delete(user);
        else gone.add(user);
      }
      if (g.chance(0.04)) await g.state(g.pick([s.askerId ?? players[0]!, g.pick(players), null]));
      if (g.finished()) break;
      clearRestrictionCache();
      const phase: string = g.handler.state.phase;
      const asker: string | null = g.handler.state.askerId;
      const roll = g.pick([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
      if (phase === 'ASK' && roll < 6 && asker) {
        const who = g.chance(0.85) ? asker : some();
        await g.input(
          who,
          'ask',
          g.pick<unknown>([
            { text: 'Am I alive?' },
            { text: '  Am\tI   a\nfictional one?  ' },
            { text: 'Did I live long ago? 🦁' },
            { text: 'x' },
            { text: 'y'.repeat(201) },
            { text: 'z'.repeat(200) },
            { text: 7 },
            {},
          ]),
        );
        await answer(g, g.chance(0.08), code);
      } else if (phase === 'VOTE' && roll < 8) {
        const voter = g.chance(0.9) ? g.pick(players) : some();
        await g.input(voter, 'vote', { vote: g.pick(['yes', 'no', 'maybe', 'yes', 'no', 'perhaps']) });
      } else if (roll < 9 && g.chance(phase === 'FINAL' ? 0.9 : 0.25)) {
        const who = g.chance(0.95) ? g.pick(players) : some();
        await g.input(who, 'guess', { text: guess(g, who) });
      } else if (g.chance(0.05)) {
        await g.input(g.pick(players), g.pick(['ask', 'vote', 'guess', 'dance']), { text: 'Am I here?', vote: 'yes' });
        await answer(g, false, code);
      } else if (g.chance(0.004)) {
        await g.op(g.pick(['skip', 'forceEnd']));
      } else {
        await g.wait(g.pick([1000, 4000, 7000, 16_000]));
      }
    }
    await g.state(players[0]!);
    await g.state(null);
    await g.results();
  }

  const plan = (
    seed: number,
    players: string[],
    settings: Record<string, number | boolean | string> = {},
    priorGames = 0,
  ): Plan => ({
    game: 'identity-crisis',
    Handler: class extends IdentityCrisisGame {
      constructor(own: any) {
        super(own);
        context = own;
        waiting = null;
      }
    },
    players,
    settings,
    seed,
    priorGames,
    play: (g) => play(g, players, String(settings.packCode ?? '')),
  });

  await record('identity_crisis', [
    plan(1, ['ann', 'ben', 'cal', 'dee']),
    plan(2, ['ann', 'ben', 'cal'], { questionsPerPlayer: 2, askSeconds: 10 }, 1),
    plan(3, ['ann', 'ben', 'cal', 'dee', 'eve'], { hardIdentities: true }, 2),
    plan(4, ['ann', 'ben'], { questionsPerPlayer: 5 }),
    plan(5, ['ann', 'ben', 'cal', 'dee'], { packCode: 'FULL01', questionsPerPlayer: 2 }),
    plan(6, ['ann', 'ben', 'cal'], { packCode: 'NONE01', questionsPerPlayer: 2 }),
    plan(7, ['ann', 'ben', 'cal'], { packCode: 'FEW001', questionsPerPlayer: 2 }, 1),
    plan(8, ['ann', 'ben', 'cal'], { packCode: 'DIRTY1', questionsPerPlayer: 2 }),
    plan(9, ['ann', 'ben', 'cal', 'dee']),
    plan(10, ['ann', 'ben', 'cal']),
    // `GAMES=300` plays that many more: not to be committed.
    ...Array.from({ length: Number(process.env.GAMES ?? 0) }, (_, i) =>
      plan(100 + i, ['ann', 'ben', 'cal', 'dee'].slice(0, 2 + (i % 3)), { hardIdentities: i % 2 === 0 }, i % 3),
    ),
  ]);
}

main();
