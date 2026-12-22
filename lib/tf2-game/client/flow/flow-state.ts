/**
 * TF2's way into a match, as a small state machine: the dashboard's side panels (mode list → Casual, or
 * Mann vs. Machine → tour → missions), the queue, "your match is ready", and the match it starts. The HUD
 * editor's live mode runs it so every screen on the way can be seen and edited.
 *
 * There is no matchmaking behind it: the queue is a wait (`QUEUE_SECONDS`), the match found is the HUD test
 * on this page. Pure and clocked by the caller, so a test can step it.
 */

import type { HudTestKind } from '../../server/match-host';
import { TF2_MAPS, type Tf2MapInfo, type Tf2Mode } from '../../data/maps';

export type FlowPanel = 'playlist' | 'casual' | 'mvm-modes' | 'mvm';

/** How long the queue takes, and how long "match ready" waits before it joins by itself (seconds). */
export const QUEUE_SECONDS = 10;
export const AUTO_JOIN_SECONDS = 4;
/** "Joining…" stays up this long before the loading screen. */
export const JOINING_SECONDS = 1;

/** The game modes the Casual list offers: those the port has maps for. */
export const CASUAL_MODES: readonly Tf2Mode[] = ['cp_ad', 'ctf', 'cp', 'koth', 'pl'];
/** A mode's maps, by title: what "View Maps" unfolds. */
export const casualMaps = (mode: Tf2Mode): Tf2MapInfo[] =>
  TF2_MAPS.filter((m) => m.mode === mode).sort((a, b) => a.title.localeCompare(b.title, 'en'));
const ALL_MAPS: readonly string[] = CASUAL_MODES.flatMap((m) => casualMaps(m).map((x) => x.name));

export interface FlowTour {
  token: string;
  name: string;
  skill: 'Intermediate' | 'Advanced' | 'Expert';
}
export const MVM_TOURS: readonly FlowTour[] = [
  { token: 'TF_MvM_Tour_Intermediate_1', name: 'Operation Oil Spill', skill: 'Intermediate' },
  { token: 'TF_MvM_Tour_Advanced_1', name: 'Operation Steel Trap', skill: 'Advanced' },
  { token: 'TF_MvM_Tour_Advanced_2', name: 'Operation Mecha Engine', skill: 'Advanced' },
  { token: 'TF_MvM_Tour_Advanced_3', name: 'Operation Two Cities', skill: 'Advanced' },
  { token: 'TF_MvM_Tour_Expert_1', name: 'Operation Gear Grinder', skill: 'Expert' },
];

export interface FlowMission {
  token: string;
  name: string;
  skill: 'Normal' | 'Intermediate' | 'Advanced';
}
export const MVM_MISSIONS: readonly FlowMission[] = [
  { token: 'TF_MVM_Challenge_CoalTown1', name: 'Crash Course', skill: 'Normal' },
  { token: 'TF_MVM_Challenge_Decoy1', name: "Doe's Drill", skill: 'Normal' },
  { token: 'TF_MVM_Challenge_Mannworks1', name: 'Mann-euvers', skill: 'Normal' },
  { token: 'TF_MVM_Challenge_BigRock', name: 'Benign Infiltration', skill: 'Normal' },
  { token: 'TF_MVM_Challenge_CoalTown_Intermediate', name: 'Cave-in', skill: 'Intermediate' },
  { token: 'TF_MVM_Challenge_Decoy_Intermediate', name: "Doe's Doom", skill: 'Intermediate' },
  { token: 'TF_MVM_Challenge_CoalTown2', name: 'Ctrl+Alt+Destruction', skill: 'Advanced' },
  { token: 'TF_MVM_Challenge_Mannhattan1', name: 'Empire Escalation', skill: 'Advanced' },
];

export interface FlowState {
  /** The open side panels, the active one last. */
  panels: readonly FlowPanel[];
  /** In a queue since `at` (seconds, the caller's clock). */
  queue: { kind: HudTestKind; at: number } | null;
  /** A match is ready since `at`; `joining` once accepted. */
  found: { kind: HudTestKind; at: number; joining: boolean } | null;
  /** The match to load: the caller starts it and sends `started`. */
  ready: HudTestKind | null;
  /** The Casual maps ticked. A mode is ticked while any of its maps is, and the group while any mode is. */
  maps: ReadonlySet<string>;
  /** The modes whose maps are unfolded, and how far the list is scrolled (virtual units). */
  open: ReadonlySet<Tf2Mode>;
  scroll: number;
  /** What the Casual list's save button kept, for its restore button. */
  saved: ReadonlySet<string>;
  /** The open help bubble of the Casual list's "?", by number. */
  help: number | null;
  mvm: {
    mannUp: boolean;
    step: 'tour' | 'missions';
    tour: number;
    missions: ReadonlySet<number>;
    /** "Join game in progress". */
    late: boolean;
  };
}

export type FlowAction =
  | { kind: 'find' }
  | { kind: 'open'; panel: 'casual' | 'mvm-modes' }
  | { kind: 'mvm-mode'; mannUp: boolean }
  | { kind: 'mvm-step'; step: 'tour' | 'missions' }
  | { kind: 'tour'; index: number }
  | { kind: 'mission'; index: number }
  /** One mode, or all of them. */
  | { kind: 'mode'; mode: Tf2Mode | 'all' }
  | { kind: 'map'; map: string }
  | { kind: 'late' }
  | { kind: 'unfold'; mode: Tf2Mode }
  | { kind: 'scroll'; to: number }
  | { kind: 'save-maps' }
  | { kind: 'restore-maps' }
  | { kind: 'help'; index: number | null }
  | { kind: 'queue'; match: HudTestKind }
  | { kind: 'leave-queue' }
  | { kind: 'join' }
  | { kind: 'close' }
  | { kind: 'return' }
  | { kind: 'started' }
  | { kind: 'tick' };

/** Commands of the flow's files the caller answers itself. */
export type FlowRequest = 'quit' | 'resume' | 'disconnect' | 'continue' | 'back' | 'unavailable';

export const initialFlow = (): FlowState => ({
  panels: [],
  queue: null,
  found: null,
  ready: null,
  maps: new Set(ALL_MAPS),
  open: new Set(),
  scroll: 0,
  saved: new Set(ALL_MAPS),
  help: null,
  mvm: { mannUp: false, step: 'missions', tour: 0, missions: new Set([0]), late: false },
});

const toggled = <T>(set: ReadonlySet<T>, v: T): Set<T> => {
  const next = new Set(set);
  if (!next.delete(v)) next.add(v);
  return next;
};

/** All of `names` off while any is on, else all on (a category's box, a group's). */
const ticked = (set: ReadonlySet<string>, names: readonly string[]): Set<string> => {
  const next = new Set(set);
  const off = names.some((n) => set.has(n));
  for (const n of names) if (off) next.delete(n);
  else next.add(n);
  return next;
};
/** Whether a mode's box is ticked. */
export const modeOn = (s: FlowState, mode: Tf2Mode | 'all'): boolean =>
  mode === 'all' ? s.maps.size > 0 : casualMaps(mode).some((m) => s.maps.has(m.name));

/** Whether a queue may start with what is ticked (TF2 greys the button out). */
export function canQueue(s: FlowState, kind: HudTestKind): boolean {
  if (s.queue || s.found || s.ready) return false;
  return kind === 'casual' ? s.maps.size > 0 : s.mvm.missions.size > 0;
}

export function flowReducer(s: FlowState, a: FlowAction, now: number): FlowState {
  switch (a.kind) {
    case 'find':
      return s.panels.length ? s : { ...s, panels: ['playlist'] };
    case 'open':
      return { ...s, panels: ['playlist', a.panel] };
    case 'mvm-mode':
      return {
        ...s,
        panels: ['playlist', 'mvm-modes', 'mvm'],
        // Mann Up picks a tour first; Boot Camp goes straight to its missions.
        mvm: { ...s.mvm, mannUp: a.mannUp, step: a.mannUp ? 'tour' : 'missions' },
      };
    case 'mvm-step':
      return { ...s, mvm: { ...s.mvm, step: a.step } };
    case 'tour':
      return MVM_TOURS[a.index] ? { ...s, mvm: { ...s.mvm, tour: a.index } } : s;
    case 'mission':
      return MVM_MISSIONS[a.index] ? { ...s, mvm: { ...s.mvm, missions: toggled(s.mvm.missions, a.index) } } : s;
    case 'late':
      return { ...s, mvm: { ...s.mvm, late: !s.mvm.late } };
    case 'mode':
      return { ...s, maps: ticked(s.maps, a.mode === 'all' ? ALL_MAPS : casualMaps(a.mode).map((m) => m.name)) };
    case 'map':
      return { ...s, maps: toggled(s.maps, a.map) };
    case 'unfold':
      return { ...s, open: toggled(s.open, a.mode) };
    case 'scroll':
      return { ...s, scroll: Math.max(0, a.to) };
    case 'save-maps':
      return { ...s, saved: s.maps };
    case 'restore-maps':
      return { ...s, maps: s.saved };
    case 'help':
      return { ...s, help: a.index };
    case 'queue':
      return canQueue(s, a.match) ? { ...s, panels: [], help: null, queue: { kind: a.match, at: now } } : s;
    case 'leave-queue':
      return s.queue ? { ...s, queue: null } : s;
    case 'join':
      if (s.found) return s.found.joining ? s : { ...s, found: { ...s.found, joining: true, at: now } };
      // Skipping the wait.
      return s.queue ? { ...s, queue: null, found: { kind: s.queue.kind, at: now, joining: false } } : s;
    case 'close':
      return s.panels.length ? { ...s, panels: [], help: null } : s;
    case 'return':
      // The bubble closes first.
      if (s.help !== null) return { ...s, help: null };
      return s.panels.length ? { ...s, panels: s.panels.slice(0, -1) } : s;
    case 'started':
      return { ...s, panels: [], queue: null, found: null, ready: null };
    case 'tick': {
      if (s.queue && now - s.queue.at >= QUEUE_SECONDS)
        return { ...s, panels: [], queue: null, found: { kind: s.queue.kind, at: now, joining: false } };
      if (s.found && !s.found.joining && now - s.found.at >= AUTO_JOIN_SECONDS)
        return { ...s, found: { ...s.found, joining: true, at: now } };
      if (s.found?.joining && now - s.found.at >= JOINING_SECONDS)
        return { ...s, found: null, ready: s.found.kind };
      return s;
    }
  }
}

/** Whether time moves the flow on (the caller ticks only then). */
export const flowWaits = (s: FlowState): boolean => !!s.queue || !!s.found;
