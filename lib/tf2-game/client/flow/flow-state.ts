/**
 * TF2's way into a match, as a small state machine: the dashboard's side panels (mode list → Casual, or
 * Mann vs. Machine → tour → missions), the queue, "your match is ready", and the match it starts. The HUD
 * editor's live mode runs it so every screen on the way can be seen and edited.
 *
 * There is no matchmaking behind it: the queue is a wait (`QUEUE_SECONDS`), the match found is the HUD test
 * on this page. Pure and clocked by the caller, so a test can step it.
 */

import type { HudTestKind } from '../../server/match-host';
import type { Tf2Mode } from '../../data/maps';

export type FlowPanel = 'playlist' | 'casual' | 'mvm-modes' | 'mvm';

/** How long the queue takes, and how long "match ready" waits before it joins by itself (seconds). */
export const QUEUE_SECONDS = 10;
export const AUTO_JOIN_SECONDS = 4;
/** "Joining…" stays up this long before the loading screen. */
export const JOINING_SECONDS = 1;

/** The game modes the Casual list offers: those the port has maps for. */
export const CASUAL_MODES: readonly Tf2Mode[] = ['cp_ad', 'ctf', 'cp', 'koth', 'pl'];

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
  /** The Casual modes ticked. */
  modes: ReadonlySet<Tf2Mode>;
  mvm: {
    mannUp: boolean;
    step: 'tour' | 'missions';
    tour: number;
    missions: ReadonlySet<number>;
  };
}

export type FlowAction =
  | { kind: 'find' }
  | { kind: 'open'; panel: 'casual' | 'mvm-modes' }
  | { kind: 'mvm-mode'; mannUp: boolean }
  | { kind: 'mvm-step'; step: 'tour' | 'missions' }
  | { kind: 'tour'; index: number }
  | { kind: 'mission'; index: number }
  | { kind: 'mode'; mode: Tf2Mode }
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
  modes: new Set(CASUAL_MODES),
  mvm: { mannUp: false, step: 'missions', tour: 0, missions: new Set([0]) },
});

const toggled = <T>(set: ReadonlySet<T>, v: T): Set<T> => {
  const next = new Set(set);
  if (!next.delete(v)) next.add(v);
  return next;
};

/** Whether a queue may start with what is ticked (TF2 greys the button out). */
export function canQueue(s: FlowState, kind: HudTestKind): boolean {
  if (s.queue || s.found || s.ready) return false;
  return kind === 'casual' ? s.modes.size > 0 : s.mvm.missions.size > 0;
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
    case 'mode':
      return { ...s, modes: toggled(s.modes, a.mode) };
    case 'queue':
      return canQueue(s, a.match) ? { ...s, panels: [], queue: { kind: a.match, at: now } } : s;
    case 'leave-queue':
      return s.queue ? { ...s, queue: null } : s;
    case 'join':
      if (s.found) return s.found.joining ? s : { ...s, found: { ...s.found, joining: true, at: now } };
      // Skipping the wait.
      return s.queue ? { ...s, queue: null, found: { kind: s.queue.kind, at: now, joining: false } } : s;
    case 'close':
      return s.panels.length ? { ...s, panels: [] } : s;
    case 'return':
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
