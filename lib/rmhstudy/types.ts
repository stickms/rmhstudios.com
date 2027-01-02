/**
 * RMH Study — Shared Type Definitions
 */

import type { EndView, PublicQuestion, QuizPhase, RevealView, Standing } from './quiz';

// ─── Timer Settings ─────────────────────────────────────────────

interface TimerSettings {
  workDurationMs: number;
  shortBreakMs: number;
  longBreakMs: number;
  sessionsBeforeLongBreak: number;
  autoStartBreaks: boolean;
  autoStartWork: boolean;
}

// ─── Timer State ────────────────────────────────────────────────

export type TimerPhase = 'idle' | 'working' | 'short_break' | 'long_break';

export interface TimerState {
  phase: TimerPhase;
  remainingMs: number;
  totalMs: number;
  sessionNumber: number;
  totalSessions: number;
  isPaused: boolean;
}

// ─── Room State ─────────────────────────────────────────────────

type MemberStatus = 'studying' | 'break' | 'idle' | 'away';

export interface RoomMember {
  userId: string;
  userName: string;
  avatarUrl: string | null;
  isHost: boolean;
  isConnected: boolean;
  status: MemberStatus;
  tasksCompleted: number;
  tasksTotal: number;
}

export interface ChatMessage {
  id: string;
  userId: string;
  userName: string;
  message: string;
  timestamp: number;
  reactions: Record<string, string[]>;
}

export interface Task {
  id: string;
  text: string;
  completed: boolean;
  createdAt: number;
}

interface BannedUser {
  userId: string;
  userName: string;
  bannedAt: number;
  bannedBy: string;
  reason: string | null;
}

export interface PublicStudyRoomInfo {
  roomCode: string;
  hostUserName: string;
  memberCount: number;
  maxMembers: number;
  timerPhase: TimerPhase;
  workDurationMs: number;
}

export interface ClientRoomState {
  roomCode: string;
  hostUserId: string;
  isPublic: boolean;
  settings: TimerSettings;
  members: RoomMember[];
  bannedUsers: BannedUser[];
  chat: ChatMessage[];
  timer: TimerState;
  myUserId: string;
}

// ─── Phase Complete Event ───────────────────────────────────────

export interface PhaseCompleteEvent {
  completedPhase: TimerPhase;
  nextPhase: TimerPhase;
  sessionNumber: number;
}

// ─── Errors ─────────────────────────────────────────────────────

// ─── Room Quiz (s11-15) ─────────────────────────────────────────

/** The quiz as one member's client holds it. Never stored; it ends with the room. */
export interface RoomQuizClientState {
  phase: QuizPhase;
  /** The question open now (or just revealed); null only once a stopped quiz is showing its standings. */
  question: PublicQuestion | null;
  /** This member's own choice on that question. */
  myChoice: number | null;
  /** False for a member who joined after this question opened: they watch and answer from the next one. */
  canAnswer: boolean;
  reveal: RevealView | null;
  standings: Standing[];
  /** Set when the quiz is over: the standings it ended with. */
  end: EndView | null;
}
