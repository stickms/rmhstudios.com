import { useCallback, useEffect, useMemo, useState } from 'react';
import { readJson, writeJson } from '@/lib/core/persist';
import { orFallback } from '@/lib/errors/settle';
import {
  DEFAULT_SETUP,
  callPool,
  cardProgress,
  dealCards,
  dealKey,
  emptyPlay,
  goalOf,
  newSeed,
  parsePlay,
  parseSetup,
  readBingoHash,
  type BingoPlay,
  type BingoSetup,
} from '@/lib/toolbox/bingo';

/** The visitor's own set, and apart from it the last set opened from a link, so a link never overwrites a draft. */
const DRAFT_KEY = 'rmh.toolbox.bingo.draft';
const LINK_KEY = 'rmh.toolbox.bingo.link';

export type BingoView = 'make' | 'play';

interface Saved {
  setup: BingoSetup;
  play: BingoPlay;
  index: number;
  /** The packed set a link carried, when this came from one. */
  link: string | null;
}

function parseSaved(value: unknown): Saved | undefined {
  if (typeof value !== 'object' || value === null) return undefined;
  const o = value as Record<string, unknown>;
  return {
    setup: parseSetup(o.setup),
    play: parsePlay(o.play),
    index: typeof o.index === 'number' && Number.isInteger(o.index) && o.index >= 0 ? o.index : 0,
    link: typeof o.link === 'string' ? o.link : null,
  };
}

const read = (key: string) => readJson<Saved | null>(key, null, { validate: parseSaved });

/** Where the page's set came from: `undefined` until storage and the address have been read. */
type Origin = { link: string | null } | undefined;

/** Everything the bingo tool keeps: the setup, the cards dealt from it, and the game being played with them. */
export function useBingo() {
  const [setup, setSetup] = useState<BingoSetup>(DEFAULT_SETUP);
  const [play, setPlay] = useState<BingoPlay>(() => emptyPlay(''));
  const [index, setIndex] = useState(0);
  const [view, setView] = useState<BingoView>('make');
  const [origin, setOrigin] = useState<Origin>(undefined);
  const [badLink, setBadLink] = useState(false);
  /** Opened from a link to one card: the page puts that card first. */
  const [player, setPlayer] = useState(false);

  useEffect(() => {
    let stale = false;
    const apply = (saved: Saved) => {
      setSetup(saved.setup);
      setPlay(saved.play);
      setIndex(saved.index);
      setOrigin({ link: saved.link });
    };
    const load = async () => {
      let broken = false;
      const target = readBingoHash(window.location.hash);
      if (target) {
        // The packer is only fetched for a page that has something to unpack.
        const link = await orFallback(() => import('@/lib/toolbox/bingo-link'), null, { source: 'toolbox:bingo-link' });
        if (stale) return;
        const shared = link?.unpackSetup(target.packed);
        if (shared) {
          const before = read(LINK_KEY);
          const again = before?.link === target.packed ? before : null;
          apply({
            setup: again?.setup ?? shared,
            play: again?.play ?? emptyPlay(''),
            index: target.card ?? again?.index ?? 0,
            link: target.packed,
          });
          setPlayer(target.card !== null);
          setView('play');
          setBadLink(false);
          return;
        }
        broken = true;
      }
      setBadLink(broken);
      setPlayer(false);
      apply(read(DRAFT_KEY) ?? { setup: { ...DEFAULT_SETUP, seed: newSeed() }, play: emptyPlay(''), index: 0, link: null });
    };
    const onHash = () => {
      if (readBingoHash(window.location.hash)) void load();
    };
    void load();
    window.addEventListener('hashchange', onHash);
    return () => {
      stale = true;
      window.removeEventListener('hashchange', onHash);
    };
  }, []);

  useEffect(() => {
    if (!origin) return;
    writeJson(origin.link ? LINK_KEY : DRAFT_KEY, { setup, play, index, link: origin.link } satisfies Saved);
  }, [origin, setup, play, index]);

  const key = useMemo(() => dealKey(setup), [setup]);
  const pool = useMemo(() => callPool(setup), [setup]);
  const cards = useMemo(() => dealCards(setup), [setup]);
  const goal = goalOf(setup);
  // A game belongs to the cards it was started with: change the list and it is gone, change it back and it returns.
  const live = useMemo(() => (play.key === key ? play : emptyPlay(key)), [play, key]);
  const called = useMemo(() => new Set(live.called), [live]);
  /** How far every card is by the calls alone, which is what a caller goes by. */
  const standing = useMemo(
    () => cards.map((card) => cardProgress(card, goal, (_, value) => called.has(value)).missing),
    [cards, goal, called],
  );

  const change = useCallback((patch: Partial<BingoSetup>) => setSetup((prev) => ({ ...prev, ...patch })), []);

  return {
    setup,
    change,
    key,
    pool,
    cards,
    goal,
    play: live,
    setPlay,
    called,
    standing,
    index: Math.max(0, Math.min(index, cards.length - 1)),
    setIndex,
    view,
    setView,
    ready: origin !== undefined,
    badLink,
    player,
  };
}

export type Bingo = ReturnType<typeof useBingo>;

/** The packed form of `setup` for a share link, or null while it is being made. */
export function usePackedSetup(setup: BingoSetup, enabled: boolean): string | null {
  const [made, setMade] = useState<{ setup: BingoSetup; packed: string } | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let stale = false;
    // Ready before the press: Safari refuses a clipboard write that has to wait for a download first.
    const timer = window.setTimeout(() => {
      void import('@/lib/toolbox/bingo-link').then(
        ({ packSetup }) => {
          if (!stale) setMade({ setup, packed: packSetup(setup) });
        },
        () => undefined,
      );
    }, 400);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
  }, [setup, enabled]);
  return made?.setup === setup ? made.packed : null;
}
