import { UndercoverEditorGame } from '../../../../server/rmhbox/minigames/undercover-editor';
import { record, type Plan, type Game } from './drive';

const names = ['ann', 'bob', 'cat', 'dan', 'eve'];
const lines = [
  'The door creaked open and nobody was there.',
  '  Somebody <b>shouted</b> from the   cellar below!  ',
  '<i></i><br><br><br>',
  'A very short one indeed, ten and more.',
  'Ünïcode wörds 🎉 stay as they are.\u00a0Yes.',
  'short',
  'x'.repeat(201),
];
const words = ['banana', 'quietly', '<b>', 'two words', '', 'y'.repeat(31), 'ghost<i>', 'moon'];

/** Plays whatever the phase calls for, with a wrong thing now and then. */
const play =
  (rough: number): Plan['play'] =>
  async (g: Game) => {
    const h = g.handler;
    let steps = 0;
    while (!g.finished() && steps++ < 260) {
      const s = h.state;
      const player: string = g.pick([...s.playerIds]);
      const anyone: string = g.chance(0.05) ? 'zed' : player;
      const host = 'ann';
      if (g.chance(rough)) {
        const roll = g.pick([1, 2, 3, 4, 5, 6, 7, 8]);
        if (roll === 1) {
          await g.op('pause', 300);
          await g.state(player);
          await g.wait(15_000);
          await g.op('resume');
        } else if (roll === 2) {
          await g.member('disconnect', g.chance(0.5) ? host : player);
          await g.wait(g.pick([1000, 7000, 20_000]));
        } else if (roll === 3) {
          await g.member('reconnect', g.chance(0.5) ? host : player);
        } else if (roll === 4) {
          await g.state(player);
          await g.state(null);
        } else if (roll === 5) {
          await g.input(
            anyone,
            g.pick(['WRITE_SENTENCE', 'UNSUBMIT_SENTENCE', 'EDIT_WORDS', 'SKIP_EDIT']),
            g.pick([{}, null, [], { storyId: '' }]),
            100,
          );
        } else if (roll === 6) {
          await g.input(
            anyone,
            g.pick(['SUBMIT_MATCHING', 'LOCK_IN_MATCHING', 'NEXT_SENTENCE', 'NEXT_STORY', 'DANCE']),
            {},
            100,
          );
        } else if (roll === 7) {
          await g.op('skip', 200);
        } else {
          await g.wait(g.pick([4000, 13_000]));
        }
        continue;
      }
      if (s.phase === 'WRITE') {
        const storyId = g.chance(0.9) ? (s.writeAssignments.get(anyone) ?? 'ann') : g.pick([...s.stories.keys()]);
        if (g.chance(0.12)) await g.input(anyone, 'UNSUBMIT_SENTENCE', { storyId });
        else
          await g.input(
            anyone,
            'WRITE_SENTENCE',
            { storyId, text: g.chance(0.6) ? lines[0] : g.pick(lines) },
            g.pick([200, 1500, 4000]),
          );
      } else if (s.phase === 'EDIT') {
        const storyId = s.editorAssignments.get(anyone) ?? 'bob';
        if (g.chance(0.2)) await g.input(anyone, 'SKIP_EDIT', {});
        else {
          const one = () => ({
            wordIndex: g.pick([0, 0, 1, 2, 3, 40, -1, 1.5]),
            newWord: g.chance(0.7) ? 'ghost' : g.pick(words),
          });
          const edits = g.pick([[one()], [one(), one()], [one(), one()], [], [one(), one(), one()]]);
          await g.input(anyone, 'EDIT_WORDS', { storyId, edits }, g.pick([200, 2000, 9000]));
        }
      } else if (s.phase === 'READING') {
        const by = g.chance(0.85) ? host : player;
        await g.input(by, g.chance(0.75) ? 'NEXT_SENTENCE' : 'NEXT_STORY', {}, g.pick([300, 2000, 7000]));
      } else if (s.phase === 'REVIEW') {
        if (g.chance(0.35)) await g.input(anyone, 'LOCK_IN_MATCHING', {}, g.pick([200, 3000]));
        else {
          const guesses: Record<string, string> = {};
          const free = [...s.playerIds].filter((p) => p !== anyone);
          for (const id of s.stories.keys()) {
            if (id === s.editorAssignments.get(anyone) && !g.chance(0.05)) continue;
            if (g.chance(0.2) || free.length === 0) continue;
            const at = free.indexOf(g.pick(free));
            guesses[id] = g.chance(0.04) ? anyone : free.splice(at, 1)[0];
          }
          await g.input(anyone, 'SUBMIT_MATCHING', { guesses }, g.pick([200, 3000]));
        }
        if (g.chance(0.04)) await g.wait(130_000);
      } else if (s.phase === 'REVEAL') {
        await g.state(player);
        await g.state(null);
        await g.op('skip');
      } else {
        await g.wait(1000);
      }
    }
    if (!g.finished()) await g.op('forceEnd');
    await g.results();
  };

const plans: Plan[] = [
  { players: names.slice(0, 4), seed: 1, play: play(0.03) },
  { players: names.slice(0, 4), seed: 2, settings: { writeTimeout: 20, editTimeout: 15 }, play: play(0.15) },
  { players: names, seed: 3, play: play(0.06) },
  { players: names.slice(0, 3), seed: 4, play: play(0.25) },
  { players: names.slice(0, 4), seed: 5, play: play(0.1) },
  // Nobody does anything: every clock runs out, and the host is gone.
  {
    players: names.slice(0, 4),
    seed: 6,
    play: async (g) => {
      await g.member('disconnect', 'ann');
      await g.wait(2_000_000);
      await g.state(null);
      await g.results();
    },
  },
  // Ended by force while reading, then while matching.
  {
    players: names.slice(0, 4),
    seed: 7,
    play: async (g) => {
      await g.wait(400_000);
      await g.op('forceEnd');
      await g.state('bob');
      await g.op('forceEnd');
      await g.results();
    },
  },
].map((p) => ({ game: 'undercover-editor', Handler: UndercoverEditorGame, ...p }));

void record('undercover_editor', plans);
