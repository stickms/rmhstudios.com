/** The watch party's rules (bingo, the notes' key, when Join opens), for `src/engine/party.rs` to repeat. */
import { pick, type Rng } from '@features/cursed-logic/engine/rng';
import { completedLines, makeCard } from '@/lib/rmhtube/bingo';
import { canJoin, relativeStart } from '@/lib/rmhtube/parties';
import { mediaKey, parsePool } from '@/lib/rmhtube/party';
import { formatDuration } from '@/lib/rmhtube/utils';

const WORDS = ['buffering', ' wait go back ', 'the villain', 'a cat', 'déjà vu', '🎬 cut', 'مرحبا', '', '  ', 'x', 'X', '\u00a0nbsp\u00a0', '\u0085kept', '\ufeffgone', 'tab\there', 'cr\r'];
const URLS = ['https://youtu.be/abc#t=4', '  https://example.org/a.mp4  ', '#only', '', `https://a.example/${'é'.repeat(1100)}`, `https://a.example/${'🎬'.repeat(600)}`];
const IDS = ['u1', 'cm9x2b7q0000', 'é-member', '🎬', ''];

const int = (dice: Rng, from: number, to: number) => Math.floor(from + dice.next() * (to - from + 1));

export function partyAct(dice: Rng): [act: Record<string, unknown>, out: unknown] {
  const kind = pick(dice, ['card', 'card', 'card', 'pool', 'key', 'clock', 'start']);
  if (kind === 'card') {
    const size = int(dice, 20, 60);
    const pool = Array.from({ length: size }, (_, i) => (dice.next() < 0.1 ? pick(dice, WORDS) : `square ${i} ${pick(dice, WORDS)}`));
    const seed = `s${int(dice, 0, 1_000_000)}`;
    const user = pick(dice, IDS);
    // Many calls on some cards, so that lines complete.
    const often = dice.next() < 0.5 ? 0.85 : 0.2;
    const called = pool.map((p) => p.trim()).filter(() => dice.next() < often);
    const card = makeCard(pool, seed, user);
    return [{ kind, pool, seed, user, called }, card && { cells: card.cells, lines: completedLines(card, new Set(called)) }];
  }
  if (kind === 'pool') {
    const text = Array.from({ length: int(dice, 0, 130) }, () => `${pick(dice, WORDS)}${dice.next() < 0.6 ? int(dice, 0, 90) : ''}`).join('\n');
    return [{ kind, text }, parsePool(text)];
  }
  if (kind === 'key') {
    const url = pick(dice, URLS);
    return [{ kind, url }, mediaKey(url)];
  }
  if (kind === 'clock') {
    const seconds = dice.next() < 0.1 ? -1 : Math.round(dice.next() * 20_000 * 10) / 10;
    return [{ kind, seconds }, formatDuration(seconds)];
  }
  const start = 1_800_000_000_000;
  const now = start + pick(dice, [int(dice, -900_100, -899_900), int(dice, -4_000_000, 4_000_000), int(dice, -300_000_000, 300_000_000)]);
  return [{ kind, start, now }, { open: canJoin(start, now), ...relativeStart(start, now) }];
}
