import { useCallback, useEffect, useMemo, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import { readJson, writeJson } from '@/lib/core/persist';
import { orFallback } from '@/lib/errors/settle';
import { HttpError } from '@/lib/http';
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
import { bingoSetApi, bingoSetsApi, createBingoSetApi, updateBingoSetApi } from '@/lib/toolbox/bingo-sets.contract';

/** The visitor's own set, and apart from it the last set opened from a link, so a link never overwrites a draft. */
const DRAFT_KEY = 'rmh.toolbox.bingo.draft';
const LINK_KEY = 'rmh.toolbox.bingo.link';

export type BingoView = 'make' | 'play';

/** The set on the member's account that the page is editing. */
export interface BingoRecord {
  id: string;
  public: boolean;
}

/** Everything about the set on the page, as this device keeps it. */
interface Saved {
  setup: BingoSetup;
  play: BingoPlay;
  index: number;
  /** What the link pointed at, when the set came from one. */
  link: string | null;
  record: BingoRecord | null;
  /** The setup as it was last opened or saved, in JSON. */
  clean: string | null;
}

const text = (value: unknown) => (typeof value === 'string' ? value : null);

function parseSaved(value: unknown): Saved | undefined {
  if (typeof value !== 'object' || value === null) return undefined;
  const o = value as Record<string, unknown>;
  const record = (typeof o.record === 'object' && o.record !== null ? o.record : {}) as Record<string, unknown>;
  return {
    setup: parseSetup(o.setup),
    play: parsePlay(o.play),
    index: typeof o.index === 'number' && Number.isInteger(o.index) && o.index >= 0 ? o.index : 0,
    link: text(o.link),
    record: typeof record.id === 'string' ? { id: record.id, public: record.public === true } : null,
    clean: text(o.clean),
  };
}

const read = (key: string) => readJson<Saved | null>(key, null, { validate: parseSaved });

const opened = (setup: BingoSetup, record: BingoRecord | null, link: string | null = null): Saved => ({
  setup,
  play: emptyPlay(''),
  index: 0,
  link,
  record,
  clean: JSON.stringify(setup),
});
const blank = (): Saved => ({ ...opened({ ...DEFAULT_SETUP, seed: newSeed() }, null), clean: null });

const edited = (set: Saved) => JSON.stringify(set.setup) !== set.clean;
/** Work that opening another set would lose: edits to a saved set, or a new one with something typed in it. */
const unsaved = (set: Saved) =>
  edited(set) && (set.record !== null || set.setup.text.trim() !== '' || set.setup.title.trim() !== '');

/** A link that could not be opened: the set is private or gone, or the site did not answer. */
export type BadLink = 'missing' | 'failed' | null;

/** Everything the bingo tool keeps: the setup, the cards dealt from it, and the game being played with them. */
export function useBingo() {
  const queryClient = useQueryClient();
  const [set, setSet] = useState<Saved>(() => opened(DEFAULT_SETUP, null));
  const [ready, setReady] = useState(false);
  const [view, setView] = useState<BingoView>('make');
  const [badLink, setBadLink] = useState<BadLink>(null);
  /** Opened from a link to one card: the page puts that card first. */
  const [player, setPlayer] = useState(false);
  const { setup, play, index, link, record } = set;

  useEffect(() => {
    let stale = false;
    /** The set a link points at, or why it cannot be opened. */
    const fetchLink = async (id: string, packed: boolean): Promise<Saved | Exclude<BadLink, null>> => {
      if (packed) {
        const old = await orFallback(() => import('@/lib/toolbox/bingo-link'), null, { source: 'toolbox:bingo-link' });
        const setup = old?.unpackSetup(id);
        return setup ? opened(setup, null, id) : old ? 'missing' : 'failed';
      }
      try {
        const got = await api(bingoSetApi, { params: { id } });
        return opened(got.setup, got.own ? { id, public: got.public } : null, id);
      } catch (error) {
        return error instanceof HttpError && error.status === 404 ? 'missing' : 'failed';
      }
    };
    const load = async () => {
      const target = readBingoHash(window.location.hash);
      if (target) {
        const got = await fetchLink(target.id, target.packed);
        if (stale) return;
        const kept = read(LINK_KEY);
        const again = kept?.link === target.id ? kept : null;
        // What was changed here stays; otherwise the maker's latest wins. Offline, the copy on this device will do.
        const next = got === 'failed' ? again : got === 'missing' ? null : again && edited(again) ? again : got;
        if (next) {
          setSet({ ...next, play: again?.play ?? next.play, index: target.card ?? again?.index ?? 0 });
          setPlayer(target.card !== null);
          setView('play');
          setBadLink(null);
          setReady(true);
          return;
        }
        setBadLink(got === 'missing' ? 'missing' : 'failed');
      } else setBadLink(null);
      setPlayer(false);
      const draft = read(DRAFT_KEY) ?? blank();
      setSet(draft);
      setReady(true);
      // A saved set may have been changed on another device since. An answer that does not come leaves the copy here.
      const { record } = draft;
      if (!record || edited(draft)) return;
      const got = await orFallback(() => api(bingoSetApi, { params: { id: record.id } }), null, {
        source: 'toolbox:bingo-set',
      });
      if (stale || !got?.own) return;
      setSet((now) =>
        now.record?.id === record.id && !edited(now)
          ? { ...now, setup: got.setup, clean: JSON.stringify(got.setup), record: { ...record, public: got.public } }
          : now,
      );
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
    if (ready) writeJson(set.link ? LINK_KEY : DRAFT_KEY, set);
  }, [ready, set]);

  const change = useCallback(
    (patch: Partial<BingoSetup>) => setSet((now) => ({ ...now, setup: { ...now.setup, ...patch } })),
    [],
  );
  const setPlay = useCallback((next: BingoPlay) => setSet((now) => ({ ...now, play: next })), []);
  const setIndex = useCallback((next: number) => setSet((now) => ({ ...now, index: next })), []);

  /** Put another set on the page as the one being made: a saved one, or a new one. */
  const start = (next: Saved) => {
    if (window.location.hash) window.history.replaceState(window.history.state, '', window.location.pathname);
    setSet(next);
    setPlayer(false);
    setBadLink(null);
    setView('make');
  };
  const startNew = () => start(blank());
  const open = async (id: string) => {
    const got = await api(bingoSetApi, { params: { id } });
    start(opened(got.setup, { id, public: got.public }));
  };
  /** Whether starting another set would lose work: on the page, or in the draft that a set opened from a link hides. */
  const losesWork = () => unsaved(set) || (link !== null && unsaved(read(DRAFT_KEY) ?? blank()));

  /** Save the set to the account as it stands: over the one it came from, or as a new one. */
  const save = async (isPublic: boolean) => {
    const body = { setup, public: isPublic };
    let id = record?.id;
    if (id) {
      try {
        await api(updateBingoSetApi, { params: { id }, body });
      } catch (error) {
        // Deleted on another device, or another account's: it is saved again as a new set.
        if (!(error instanceof HttpError && error.status === 404)) throw error;
        id = undefined;
      }
    }
    const saved = { id: id ?? (await api(createBingoSetApi, { body })).id, public: isPublic };
    setSet((now) => ({ ...now, record: saved, clean: JSON.stringify(setup) }));
    void queryClient.invalidateQueries({ queryKey: [bingoSetsApi.path] });
  };
  /** The set was deleted: what is on the page stays, as a new one. */
  const forget = (id: string) => setSet((now) => (now.record?.id === id ? { ...now, record: null, clean: null } : now));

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
    badLink,
    player,
    record,
    /** Nothing to save: the account holds the set as it stands. */
    saved: record !== null && !edited(set),
    fromLink: link !== null,
    save,
    open,
    startNew,
    losesWork,
    forget,
  };
}

export type Bingo = ReturnType<typeof useBingo>;
