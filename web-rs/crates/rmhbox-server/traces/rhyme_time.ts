/** Records Rhyme Time: `npx tsx web-rs/crates/rmhbox-server/traces/rhyme_time.ts`. */
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import {
  isKnownWord,
  isMultiSyllableRhyme,
  isValidRhyme,
  loadRootWords,
} from '../../../../lib/rmhbox/rhyme-time/dictionary-loader';
import { SubmitRhymeSchema } from '../../../../lib/rmhbox/rhyme-time/schemas';
import { RhymeTimeMinigame } from '../../../../server/rmhbox/minigames/rhyme-time/handler';
import { record, type Plan } from './drive';

const list = readFileSync('data/rmhbox/rhyme-time/rhymes.txt', 'latin1')
  .trim()
  .split('\n')
  .map((l) => l.split(' '));
const byRhyme = new Map<string, string[]>();
for (const [word, , rhymes] of list) {
  for (const r of rhymes!.split(',')) {
    if (!byRhyme.has(r)) byRhyme.set(r, []);
    byRhyme.get(r)!.push(word!);
  }
}
const soundsOf = new Map(list.map(([word, , rhymes]) => [word!, rhymes!.split(',')]));
const rhymesWith = (word: string) => (soundsOf.get(word) ?? []).flatMap((r) => byRhyme.get(r) ?? []);

// The judging alone, on many words against many roots.
let n = 12345;
const rand = (to: number) => (n = (n * 48271) % 2147483647) % to;
const roots = loadRootWords();
const judged: unknown[] = [roots];
for (let i = 0; i < 4000; i++) {
  const root = roots[rand(roots.length)]!;
  const near = rhymesWith(root.word);
  const pick = () => (i % 2 && near.length ? near[rand(near.length)]! : list[rand(list.length)]![0]!);
  const raw =
    [pick(), `x-${pick()}`, `${pick()}-zzq`, `zz${pick()}`, ` ${pick().toUpperCase()}\t`, `${pick()}-${pick()}`][
      i % 11
    ] ?? pick();
  const word = i % 97 === 0 ? root.word : raw;
  const parsed = SubmitRhymeSchema.safeParse({ word });
  judged.push([
    word,
    root.word,
    parsed.success ? parsed.data.word : null,
    isValidRhyme(word, root.word),
    isKnownWord(word),
    isMultiSyllableRhyme(word, root.syllableCount),
  ]);
}
for (const word of [
  '',
  'a',
  "don't",
  '-a',
  'a-',
  "a''b",
  'a b',
  'é',
  'İ',
  '\u212Aite',
  '\u0085tree',
  '\uFEFFtree',
  'x'.repeat(31),
  'x'.repeat(30),
]) {
  const parsed = SubmitRhymeSchema.safeParse({ word });
  judged.push([
    word,
    'three',
    parsed.success ? parsed.data.word : null,
    isValidRhyme(word, 'three'),
    isKnownWord(word),
    isMultiSyllableRhyme(word, 1),
  ]);
}
writeFileSync(
  join(import.meta.dirname, '../tests/traces/rhyme_time_words.jsonl'),
  judged.map((j) => JSON.stringify(j)).join('\n') + '\n',
);

const players = ['ada', 'bo', 'cy', 'di'];
const plan = (seed: number, settings: Plan['settings'], ids = players): Plan => ({
  game: 'rhyme-time',
  Handler: RhymeTimeMinigame,
  players: ids,
  settings,
  seed,
  play: async (g) => {
    const rootNow = () => g.handler.state.rootWord.word as string;
    const word = (): unknown => {
      const near = rhymesWith(rootNow()).slice(0, 8);
      const kind = g.pick([0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7]);
      if (kind === 0 && near.length) return { word: g.pick(near) };
      if (kind === 1 && near.length) return { word: `${g.pick(['a', 'x', 're'])}-${g.pick(near)}` };
      if (kind === 2) return { word: g.pick(['table', 'orange', 'window', 'garden']) };
      if (kind === 3) return { word: g.pick(['zzqy', 'blorf', 'qwop']) };
      if (kind === 4) return { word: rootNow() };
      if (kind === 5) return g.pick<unknown>([{ word: 'two words' }, { word: 3 }, {}, null, 'tree', { word: 'a' }]);
      if (kind === 6 && near.length) return { word: `  ${g.pick(near).toUpperCase()} `, extra: 1 };
      return { word: g.pick(near.length ? near : ['tree']) };
    };
    await g.state('ada');
    let joined = false;
    for (let turn = 0; turn < 600 && !g.finished(); turn++) {
      const phase = g.handler.state.phase as string;
      const user = g.pick([...ids, ...ids, 'zed']);
      const what = g.pick([0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7]);
      if (what === 0) await g.input(user, 'SUBMIT_RHYME', word(), g.pick([0, 100, 700]));
      else if (what === 1) await g.wait(g.pick([1000, 2500, 6000]));
      else if (what === 2) await g.state(g.chance(0.5) ? user : null);
      else if (what === 3 && g.chance(0.4)) {
        await g.op('pause', 300);
        await g.input(user, 'SUBMIT_RHYME', word());
        await g.state(user);
        await g.wait(20_000);
        await g.op('resume', 200);
      } else if (what === 4 && g.chance(0.5)) {
        await g.member('disconnect', g.pick(ids));
        await g.member('reconnect', g.pick(ids));
      } else if (what === 5 && !joined && g.chance(0.2)) {
        joined = true;
        await g.member('join', 'eve');
        await g.input('eve', 'SUBMIT_RHYME', word());
      } else if (what === 6) await g.op('skip');
      else if (what === 7) await g.input(user, 'OTHER', {});
      else await g.wait(phase === 'INPUT' ? 500 : 3000);
    }
    await g.state('bo');
    await g.state(null);
    await g.results();
  },
});

await record('rhyme_time', [
  plan(1, {}),
  plan(2, { totalRounds: 2, inputDuration: 20, maxSubmissions: 10, invalidPenalty: -25 }),
  plan(3, { totalRounds: 1, enableMultiSyllableBonus: false, enableSpeedBonus: false }, ['ada', 'bo']),
  plan(4, { totalRounds: 4, inputDuration: 30, maxSubmissions: 3 }),
  plan(5, { totalRounds: 3, inputDuration: 30 }),
  plan(6, { totalRounds: 1, inputDuration: 90 }, ['ada', 'bo', 'cy']),
  {
    ...plan(7, { totalRounds: 3 }),
    play: async (g) => {
      await g.wait(2100);
      for (const [i, id] of players.entries()) {
        const near = rhymesWith(g.handler.state.rootWord.word).slice(0, 4);
        for (const w of near.slice(0, i + 1)) await g.input(id, 'SUBMIT_RHYME', { word: w }, 100);
      }
      await g.op('forceEnd');
      await g.results();
    },
  },
  // One player fills the limit; two share words, for the speed bonus.
  {
    ...plan(8, { totalRounds: 1, inputDuration: 90 }, ['ada', 'bo']),
    play: async (g) => {
      await g.wait(2100);
      const near = [...new Set(rhymesWith(g.handler.state.rootWord.word))].slice(0, 31);
      for (const word of near) await g.input('ada', 'SUBMIT_RHYME', { word }, 50);
      for (const word of near.slice(0, 3)) await g.input('bo', 'SUBMIT_RHYME', { word }, 50);
      await g.wait(90_000);
      await g.wait(12_000);
      await g.results();
    },
  },
]);
