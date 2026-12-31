/** `npx tsx web-rs/crates/rmhbox-server/traces/emoji_cinema.ts`, from the repository's root. */
import { EmojiCinemaGame } from '../../../../server/rmhbox/minigames/emoji-cinema';
import { record, type Game, type Plan } from './drive';

const EMOJI = ['🦁', '👑', '🚢', '🧊', '❤️', '👨‍👩‍👧', '🏴󠁧󠁢󠁥󠁮󠁧󠁿', '1️⃣', '👍🏽', '⭐', '♻', '🇫🇷'];
const NOT_EMOJI = ['a', 'ab', '', ' ', '!', '12', '🦁🦁', 'é', '👑 ', '🦁🦁🦁🦁🦁🦁', '©', '…', 'ⅻ'];

function typo(g: Game, text: string): string {
  const chars = [...text];
  for (let n = g.pick([1, 1, 2, 3, 5]); n > 0; n--) {
    const at = Math.floor(g.pick([0, 0.13, 0.31, 0.5, 0.77, 0.99]) * chars.length);
    const op = g.pick(['drop', 'add', 'change', 'double']);
    if (op === 'drop') chars.splice(at, 1);
    else if (op === 'add') chars.splice(at, 0, g.pick(['x', ' ', '.', "'", '&', '2']));
    else if (op === 'change') chars[at] = g.pick(['q', 'é', 'S', '3', '-']);
    else chars.splice(at, 0, chars[at] ?? 'a');
  }
  return chars.join('');
}

function guess(g: Game): string {
  const movie = g.handler.state.currentMovie;
  const other = g.pick<any>(g.handler.moviePool);
  const m = g.chance(0.8) ? movie : other;
  const title: string = m.title;
  const words = title.split(' ');
  return g.pick([
    title,
    title.toUpperCase(),
    `  ${title}  `,
    `the ${title}`,
    title.replace(/ /g, ''),
    title.replace(/[^a-z0-9]/gi, ' '),
    `${title} ${m.year}`,
    `${title} ${m.year + 1}`,
    m.alternativeTitles[0] ?? title,
    words.slice(0, 2).join(' '),
    words.slice(-2).join(' '),
    words[0],
    `${title} 2`,
    typo(g, title),
    typo(g, title),
    typo(g, m.titleNormalized),
    'zzz',
    'the',
    'e',
    '   ',
    'Ｔｈｅ　Ｌｉｏｎ　Ｋｉｎｇ',
  ]);
}

async function play(g: Game, players: string[]) {
  const everyone = [...players, 'nobody'];
  let joined = false;
  const gone = new Set<string>();
  for (let step = 0; step < 500 && !g.finished(); step++) {
    const s = g.handler.state;
    const producer: string = s.currentProducerUserId;
    const some = () => g.pick(everyone);
    if (g.chance(0.02)) {
      await g.op('pause');
      await g.input(producer, 'ADD_EMOJI', { emoji: '🦁', position: 0 });
      await g.wait(20_000);
      await g.op('resume');
    }
    if (g.chance(0.03)) {
      const user = g.pick(players);
      await g.member(gone.has(user) ? 'reconnect' : 'disconnect', user);
      if (gone.has(user)) gone.delete(user);
      else gone.add(user);
      if (user === producer && g.chance(0.4)) await g.wait(11_000);
    }
    if (g.chance(0.05)) await g.state(g.pick([producer, g.pick(players), null]));
    if (!joined && g.chance(0.02)) {
      joined = true;
      await g.member('join', 'zed');
      everyone.push('zed');
    }
    if (g.finished()) break;
    if (g.handler.state.phase === 'MOVIE_SELECTION') {
      const choices = g.handler.state.movieChoices;
      if (g.chance(0.25)) await g.wait(g.pick([1000, 16_000]));
      else
        await g.input(
          g.chance(0.8) ? producer : some(),
          'SELECT_MOVIE',
          g.pick<unknown>([
            { movieTitle: g.pick<any>(choices).title },
            { movieTitle: g.pick<any>(choices).title },
            { movieTitle: 'Nothing' },
            { movieTitle: '' },
            {},
            null,
          ]),
        );
      continue;
    }
    if (g.handler.state.phase !== 'EMOJI_CONSTRUCTION') {
      await g.wait(g.pick([700, 1000, 3000]));
      continue;
    }
    const what = g.pick([
      'add',
      'add',
      'add',
      'remove',
      'reorder',
      'guess',
      'guess',
      'guess',
      'guess',
      'guess',
      'wait',
      'skip',
    ]);
    const at = () => g.pick<unknown>([0, 1, 2, 3, 5, 6, -1, 1.5, '1']);
    if (what === 'add')
      await g.input(g.chance(0.85) ? producer : some(), 'ADD_EMOJI', {
        emoji: g.chance(0.75) ? g.pick(EMOJI) : g.pick(NOT_EMOJI),
        position: g.chance(0.85) ? g.pick([0, 1, 2, 3, 4, 5]) : at(),
        extra: true,
      });
    else if (what === 'remove') await g.input(g.chance(0.85) ? producer : some(), 'REMOVE_EMOJI', { position: at() });
    else if (what === 'reorder')
      await g.input(g.chance(0.85) ? producer : some(), 'REORDER_EMOJI', { fromIndex: at(), toIndex: at() });
    else if (what === 'guess')
      await g.input(
        some(),
        'SUBMIT_GUESS',
        g.chance(0.95) ? { guess: guess(g) } : g.pick([{}, { guess: 5 }, { guess: '' }]),
      );
    else if (what === 'wait') await g.wait(g.pick([2000, 9000, 46_000]));
    else if (g.chance(0.3)) await g.op(g.pick(['skip', 'skip', 'forceEnd']));
  }
  await g.state(players[1]);
  await g.state(null);
  await g.results();
}

const plan = (seed: number, players: string[], settings: Record<string, number> = {}): Plan => ({
  game: 'emoji-cinema',
  Handler: EmojiCinemaGame,
  players,
  settings,
  seed,
  play: (g) => play(g, players),
});

record('emoji_cinema', [
  plan(1, ['ann', 'ben', 'cal']),
  plan(2, ['ann', 'ben']),
  plan(3, ['ann', 'ben', 'cal', 'dee', 'eve'], { maxEmojis: 3, maxGuessesPerPlayer: 4 }),
  plan(4, ['ann', 'ben', 'cal', 'dee'], { maxRounds: 2, roundDuration: 30 }),
  plan(5, ['ann', 'ben', 'cal', 'dee'], { maxGuesses: 2 }),
  plan(6, ['ann', 'ben', 'cal']),
  plan(7, ['ann', 'ben', 'cal', 'dee', 'eve', 'fox']),
  plan(8, ['ann', 'ben', 'cal']),
  // `GAMES=300` plays that many more: not to be committed.
  ...Array.from({ length: Number(process.env.GAMES ?? 0) }, (_, i) =>
    plan(100 + i, ['ann', 'ben', 'cal', 'dee'].slice(0, 2 + (i % 3))),
  ),
]);
