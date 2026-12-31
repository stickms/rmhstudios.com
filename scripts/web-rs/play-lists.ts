/** What the API in Rust (web-rs/crates/api/src/play_lists.rs) takes from the games' own catalogues. */
import { TRICK_LIST } from '@features/nightrail/engine/constants';
import { RANKED_GAMES } from '@/lib/ranked/elo';
import { RANK_TIERS } from '@/lib/ranked/tiers';
import { passageTitle } from '@/lib/rmhtype/challenges';
import { TYPING_LAYOUTS } from '@/lib/rmhtype/keystats';
import { courseFor } from '@/lib/rmhtype/lessons';
import { PASSAGES } from '@/lib/rmhtype/passages';
import { CODE_SNIPPETS } from '@/lib/rmhtype/sources';

const passage = (id: string, text: string) => ({
  id,
  text,
  title: passageTitle(id),
});

export const playLists = () => ({
  rankedGames: RANKED_GAMES,
  rankTiers: RANK_TIERS,
  passages: PASSAGES.map((p) => passage(p.id, p.text)),
  codeSnippets: CODE_SNIPPETS.map((s) => passage(`code-${s.id}`, s.text)),
  lessons: TYPING_LAYOUTS.flatMap((layout) =>
    courseFor(layout).map((lesson) => ({
      id: lesson.id,
      layout,
      wpm: lesson.targets.wpm,
      accuracy: lesson.targets.accuracy,
    })),
  ),
  trickNames: TRICK_LIST.map((trick) => trick.name),
  // As `Intl` spells them. A zone spelled any other way is left to Node, which knows the aliases.
  timeZones: ['UTC', ...Intl.supportedValuesOf('timeZone')],
});
