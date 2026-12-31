/**
 * The one live-results store for the whole RMH Elections microsite.
 *
 * The layout mounts `ElectionsLiveProvider` once; every sub-page reads it with
 * `useElectionsLive()`. So moving from the overview to the map to the races
 * never opens a second poll or a second event stream: the snapshot query
 * (`['elections', cycle]`, polled every 20 s live / 5 min otherwise), the SSE
 * event stream, the 2024 baselines, the followed-states alert prefs and the
 * watch-room state all live here, above the `<Outlet/>`.
 */
import { createContext, use, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { phaseOf, type Cycle, type Phase } from '@/lib/elections/calendar';
import { buildFacts, deterministicSummary, headline } from '@/lib/elections/summary';
import type { ElectionSnapshot, Office } from '@/lib/elections/types';
import type { ElectionEvent } from '@/lib/elections/events';
import type { ElectionsApiResponse } from '@/lib/elections/api-types';
import type { Baseline } from '@/lib/elections/swing';
import { chamberLean, type ChamberLean } from '@/lib/elections/liquid';
import { toggleState } from '@/lib/elections/alerts';
import { isRoomCode } from '@/lib/elections/room-config';
import { cycleParamOf } from '@/lib/elections/site';
import { useBaseline, useElectionData, useElectionEvents, useNow } from '../hooks';
import { useAlertPrefs, useElectionAlerts } from '../AlertsPanel';
import type { RoomSource } from '../room/useRoomState';
import { BaselineContext } from '../BaselineContext';
import { FollowContext } from '../FollowContext';

type AlertPrefsTuple = ReturnType<typeof useAlertPrefs>;

export interface ElectionsLive {
  cycle: Cycle;
  /** The `?cycle=` value: a year for a general, the date otherwise. */
  param: string;
  isGeneral: boolean;
  /** The cycles the switcher offers (server-computed, so SSR and hydration agree). */
  options: Cycle[];
  data: ElectionsApiResponse | undefined;
  snapshot: ElectionSnapshot | undefined;
  isError: boolean;
  isFetching: boolean;
  dataUpdatedAt: number;
  refetch: () => void;
  phase: Phase;
  live: boolean;
  hasData: boolean;
  offices: Office[];
  facts: ReturnType<typeof buildFacts> | null;
  bullets: string[];
  events: ElectionEvent[];
  eventsStatus: 'connecting' | 'live' | 'offline';
  /** Server-skewed clock, ticking every 15 s; null until mounted. */
  now: Date | null;
  baseline: Record<string, Baseline>;
  leans: { senate: ChamberLean | null; house: ChamberLean | null };
  alertPrefs: AlertPrefsTuple[0];
  setAlertPrefs: AlertPrefsTuple[1];
  /** The state whose news the wire filters to (last state opened anywhere). */
  wireState: string | null;
  setWireState: (postal: string | null) => void;
  room: RoomSource | null;
  openRoom: (source: RoomSource) => void;
  closeRoom: () => void;
  /** Switch election day, keeping the current page. */
  setCycle: (value: string) => void;
  /** Open a state's races on the map page. */
  openState: (postal: string) => void;
  /** Share the live board (native share sheet, else copy). */
  share: () => Promise<void>;
  headline: string | null;
}

const Ctx = createContext<ElectionsLive | null>(null);

export function useElectionsLive(): ElectionsLive {
  const v = use(Ctx);
  if (!v) throw new Error('useElectionsLive outside ElectionsLiveProvider');
  return v;
}

/** The same, or null outside the provider (the error and not-found pages render without data). */
export function useElectionsLiveMaybe(): ElectionsLive | null {
  return use(Ctx);
}

export function ElectionsLiveProvider({
  cycle,
  options,
  roomCode,
  children,
}: {
  cycle: Cycle;
  options: Cycle[];
  roomCode?: string;
  children: ReactNode;
}) {
  const navigate = useNavigate();
  const param = cycleParamOf(cycle);
  const isGeneral = cycle.kind !== 'other';
  const { data, isError, isFetching, refetch, dataUpdatedAt } = useElectionData(param);
  const { events, status: eventsStatus } = useElectionEvents(param);
  const [alertPrefs, setAlertPrefs] = useAlertPrefs();
  useElectionAlerts(events, alertPrefs);
  const [wireState, setWireState] = useState<string | null>(null);
  const [room, setRoom] = useState<RoomSource | null>(() => {
    const c = roomCode?.toUpperCase();
    // `?room=solo` is the Briefing Room asked for from a page the Rust server draws (web-rs `pages/elections`).
    if (c === 'SOLO') return { kind: 'solo' };
    return c && isRoomCode(c) ? { kind: 'hosted', code: c } : null;
  });

  // A live event means the numbers just changed: pull the snapshot now instead of waiting for the next
  // 20-second poll, or a pane would announce "AP calls X" above numbers that still say "awaiting polls".
  const lastLiveEvent = useMemo(() => [...events].reverse().find((e) => e.fresh)?.id ?? null, [events]);
  const lastRefetch = useRef(0);
  useEffect(() => {
    if (!lastLiveEvent) return;
    const wait = Math.max(0, 4000 - (Date.now() - lastRefetch.current)); // at most once per 4 s, however many events land
    const id = window.setTimeout(() => {
      lastRefetch.current = Date.now();
      void refetch();
    }, wait);
    return () => window.clearTimeout(id);
  }, [lastLiveEvent, refetch]);
  const now = useNow(15_000, data?.serverTime);

  const snapshot = data?.snapshot;
  const phase = data?.phase ?? phaseOf(cycle.date);
  const offices: Office[] = useMemo(() => {
    if (!snapshot) return cycle.offices;
    const present = cycle.offices.filter((o) => snapshot.races.some((r) => r.office === o));
    return present.length ? present : cycle.offices;
  }, [snapshot, cycle.offices]);
  const facts = useMemo(() => (snapshot ? buildFacts(snapshot) : null), [snapshot]);
  const bullets = useMemo(() => (snapshot ? deterministicSummary(snapshot) : []), [snapshot]);
  const live = snapshot?.live ?? false;
  const hasData = !!snapshot && snapshot.races.length > 0;
  const baseline = useBaseline(param);
  const leans = useMemo(
    () => ({
      senate: chamberLean('senate', snapshot?.chambers.senate, snapshot?.races ?? []),
      house: chamberLean('house', snapshot?.chambers.house, snapshot?.races ?? []),
    }),
    [snapshot],
  );
  const followValue = useMemo(
    () => ({
      states: alertPrefs.states,
      toggle: (postal: string) => setAlertPrefs({ ...alertPrefs, states: toggleState(alertPrefs.states, postal) }),
    }),
    [alertPrefs, setAlertPrefs],
  );

  // The tab title carries the score, so a pinned tab is a scoreboard.
  useEffect(() => {
    if (!snapshot || !snapshot.live) return;
    const prev = document.title;
    document.title = `${headline(snapshot)} | RMH Elections`;
    return () => {
      document.title = prev;
    };
  }, [snapshot]);

  const setSearch = useCallback(
    (patch: Record<string, string | undefined>) =>
      navigate({
        to: '.',
        search: (s: Record<string, unknown>) => ({ ...s, ...patch }),
        replace: true,
      } as never),
    [navigate],
  );
  const openRoom = useCallback(
    (source: RoomSource) => {
      setRoom(source);
      void setSearch({ room: source.kind === 'hosted' ? source.code : undefined });
    },
    [setSearch],
  );
  const closeRoom = useCallback(() => {
    setRoom(null);
    void setSearch({ room: undefined });
  }, [setSearch]);
  const setCycle = useCallback(
    (value: string) => void setSearch({ cycle: value, race: undefined, p: undefined }),
    [setSearch],
  );
  const openState = useCallback(
    (postal: string) => {
      setWireState(postal);
      void navigate({
        to: '/elections/$section',
        params: { section: 'map' },
        search: (s: Record<string, unknown>) => ({ cycle: s.cycle as string | undefined, room: s.room as string | undefined, state: postal }),
      } as never);
    },
    [navigate],
  );
  const share = useCallback(async () => {
    const url = `${location.origin}/elections?cycle=${param}`;
    const text = snapshot ? headline(snapshot) : cycle.title;
    try {
      if (navigator.share) await navigator.share({ title: cycle.title, text, url });
      else await navigator.clipboard.writeText(url);
    } catch {
      /* dismissed */
    }
  }, [param, snapshot, cycle.title]);

  const value: ElectionsLive = {
    cycle,
    param,
    isGeneral,
    options,
    data,
    snapshot,
    isError,
    isFetching,
    dataUpdatedAt,
    refetch: () => void refetch(),
    phase,
    live,
    hasData,
    offices,
    facts,
    bullets,
    events,
    eventsStatus,
    now,
    baseline,
    leans,
    alertPrefs,
    setAlertPrefs,
    wireState,
    setWireState,
    room,
    openRoom,
    closeRoom,
    setCycle,
    openState,
    share,
    headline: snapshot ? headline(snapshot) : null,
  };

  return (
    <Ctx value={value}>
      <BaselineContext value={baseline}>
        <FollowContext value={followValue}>{children}</FollowContext>
      </BaselineContext>
    </Ctx>
  );
}
