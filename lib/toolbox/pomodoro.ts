/** The Pomodoro technique: focus blocks with short breaks, and a long break after a set number of blocks. */

export type Phase = 'focus' | 'short' | 'long';

export interface PomodoroSettings {
  focusMinutes: number;
  shortMinutes: number;
  longMinutes: number;
  /** Focus blocks before a long break. */
  rounds: number;
}

export const DEFAULT_POMODORO: PomodoroSettings = { focusMinutes: 25, shortMinutes: 5, longMinutes: 15, rounds: 4 };

export interface PomodoroState {
  phase: Phase;
  /** Focus blocks finished in the current cycle of `rounds`. */
  completed: number;
  /** Focus blocks finished in this session. */
  total: number;
}

export const START_STATE: PomodoroState = { phase: 'focus', completed: 0, total: 0 };

export function phaseMs(phase: Phase, s: PomodoroSettings): number {
  const minutes = phase === 'focus' ? s.focusMinutes : phase === 'short' ? s.shortMinutes : s.longMinutes;
  return Math.max(1, minutes) * 60_000;
}

/** The state after the current phase ends. */
export function nextState(state: PomodoroState, s: PomodoroSettings): PomodoroState {
  if (state.phase !== 'focus') return { ...state, phase: 'focus', completed: state.phase === 'long' ? 0 : state.completed };
  const completed = state.completed + 1;
  const total = state.total + 1;
  return { phase: completed >= Math.max(1, s.rounds) ? 'long' : 'short', completed, total };
}
