import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/contract/client';
import {
  DEFAULT_SETUP,
  callPool,
  cardProgress,
  dealCards,
  dealKey,
  emptyPlay,
  goalOf,
  type BingoGoal,
  type BingoPlay,
} from '@/lib/toolbox/bingo';
import { bingoSetApi, bingoSetsApi, updateBingoSetApi } from '@/lib/toolbox/bingo-sets.contract';
import { BingoSync, type BingoStore } from '@/lib/toolbox/bingo-sync';
import { deviceStore, isDeviceSet, readGame, writeGame, type BingoGame } from './bingo-library';

/** How often a set other people may be changing is read again: by someone editing it, and by someone looking at it. */
const EDITOR_MS = 4000;
const VIEWER_MS = 30_000;

const accountStore = (id: string): BingoStore => ({
  read: async (since) => (await api(bingoSetApi, { params: { id }, query: { since } })).set,
  save: async (setup, base) => (await api(updateBingoSetApi, { params: { id }, body: { setup, base } })).version,
});

/** One open set, kept in step with the account or this device while the page is up. */
function useSet(id: string) {
  const queryClient = useQueryClient();
  const sync = useMemo(
    () =>
      isDeviceSet(id)
        ? new BingoSync(deviceStore(id), DEFAULT_SETUP, 250)
        : new BingoSync(accountStore(id), DEFAULT_SETUP),
    [id],
  );
  const state = useSyncExternalStore(sync.subscribe, sync.get, sync.get);

  useEffect(() => {
    void sync.open();
    // Leaving the tab saves, coming back reads.
    const onVisibility = () => void (document.hidden ? sync.flush() : sync.check());
    const onLeave = (event: BeforeUnloadEvent) => {
      if (!sync.dirty || sync.get().status !== 'open') return;
      void sync.flush();
      event.preventDefault();
    };
    document.addEventListener('visibilitychange', onVisibility);
    window.addEventListener('beforeunload', onLeave);
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('beforeunload', onLeave);
      // The library may have been read before this save landed.
      void sync.flush().then(() => queryClient.invalidateQueries({ queryKey: [bingoSetsApi.path] }));
    };
  }, [sync, queryClient]);

  const every = !state.view?.shared ? 0 : state.view.role === 'viewer' ? VIEWER_MS : EDITOR_MS;
  useEffect(() => {
    if (!every) return;
    const timer = setInterval(() => {
      if (!document.hidden) void sync.check();
    }, every);
    return () => clearInterval(timer);
  }, [sync, every]);

  return { sync, state };
}

/** A set's page: the setup, the cards dealt from it, and the game being played with them on this device. */
export function useBingo(id: string, card: number | null) {
  const { sync, state } = useSet(id);
  const { setup, view } = state;
  const canEdit = view !== null && view.role !== 'viewer';

  const [game, setGame] = useState<BingoGame | null>(null);
  useEffect(() => {
    const kept = readGame(id);
    setGame(card === null ? kept : { ...kept, index: card });
  }, [id, card]);
  useEffect(() => {
    if (game) writeGame(id, game);
  }, [id, game]);
  const setPlay = useCallback((play: BingoPlay) => setGame((now) => ({ index: now?.index ?? 0, play })), []);
  const setIndex = useCallback((index: number) => setGame((now) => ({ play: now?.play ?? emptyPlay(''), index })), []);

  /** What someone who cannot change the set plays for on their own device. */
  const [ownGoal, setOwnGoal] = useState<BingoGoal | null>(null);
  const goal = goalOf(ownGoal && !canEdit ? { ...setup, goal: ownGoal } : setup);
  const setGoal = (next: BingoGoal) => (canEdit ? sync.change({ goal: next }) : setOwnGoal(next));

  const key = useMemo(() => dealKey(setup), [setup]);
  const pool = useMemo(() => callPool(setup), [setup]);
  const cards = useMemo(() => dealCards(setup), [setup]);
  // A game belongs to the cards it was started with: change the list and it is gone, change it back and it returns.
  const play = useMemo(() => (game?.play.key === key ? game.play : emptyPlay(key)), [game, key]);
  const called = useMemo(() => new Set(play.called), [play]);
  /** How far every card is by the calls alone, which is what a caller goes by. */
  const standing = useMemo(
    () => cards.map((one) => cardProgress(one, goal, (_, value) => called.has(value)).missing),
    [cards, goal, called],
  );

  return {
    id,
    onDevice: isDeviceSet(id),
    status: state.status,
    saving: state.saving,
    view,
    canEdit,
    setup,
    change: sync.change,
    flush: sync.flush,
    check: sync.check,
    pool,
    cards,
    goal,
    setGoal,
    play,
    setPlay,
    called,
    standing,
    index: Math.max(0, Math.min(game?.index ?? 0, cards.length - 1)),
    setIndex,
  };
}

export type Bingo = ReturnType<typeof useBingo>;
