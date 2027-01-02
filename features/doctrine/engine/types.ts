/**
 * Doctrine Engine — Shared Type Definitions
 *
 * All TypeScript interfaces for the Doctrine Engine platform layer.
 */

// ─── Tiers ──────────────────────────────────────────────────────────────────

export type TierId = 'PUBLIC' | 'INSIDER' | 'OPERATOR';

export interface TierDefinition {
  id: TierId;
  name: string;
  price: number; // cents/month (0 for free)
  color: string;
  access: readonly string[];
}

// ─── Reputation ─────────────────────────────────────────────────────────────

export interface RankDefinition {
  name: string;
  minXp: number;
  badge: string;
}

// ─── Puzzles ────────────────────────────────────────────────────────────────

export type PuzzleMode = 'alibi' | 'spectrum' | 'outcast' | 'chainlink' | 'impostor';

export interface PuzzleData {
  mode: PuzzleMode;
  seed: number;
  difficulty: number;
  content: unknown; // Mode-specific
}

// ─── Reactions ──────────────────────────────────────────────────────────────

export type Reaction = 'fire' | 'based' | 'mid' | 'cringe' | 'trash' | 'tung';

export interface ReactionCount {
  fire: number;
  based: number;
  mid: number;
  cringe: number;
  trash: number;
  tung: number;
}

export const EMPTY_REACTIONS: ReactionCount = {
  fire: 0,
  based: 0,
  mid: 0,
  cringe: 0,
  trash: 0,
  tung: 0,
};

// ─── Safehouse ──────────────────────────────────────────────────────────────

// ─── Disclosures ────────────────────────────────────────────────────────────

export type DisclosureStatus = 'CLASSIFIED' | 'TEASED' | 'DISCLOSED' | 'ARCHIVED';

// ─── Recruitment ────────────────────────────────────────────────────────────

// ─── Incidents ──────────────────────────────────────────────────────────────

export type IncidentSeverity = 'COSMETIC' | 'DEGRADED' | 'CRITICAL' | 'CATASTROPHIC';
export type IncidentStatus = 'ACTIVE' | 'MITIGATED' | 'RESOLVED' | 'LEGENDARY';

// ─── Sahur Mode ─────────────────────────────────────────────────────────────

export interface SahurModeConfig {
  active: boolean;
  theme: 'sahur';
  xpMultiplier: number;
  greeting: string;
  minutesRemaining: number;
}

export interface SahurStatus {
  active: boolean;
  minutesRemaining: number;
  nextSahurAt: Date | null;
}

// ─── Feed ───────────────────────────────────────────────────────────────────

// ─── Changelog ──────────────────────────────────────────────────────────────

