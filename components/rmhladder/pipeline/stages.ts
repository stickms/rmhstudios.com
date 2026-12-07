import type { TFunction } from 'i18next';

/** Bottom to top climb order. */
export const CLIMB_STAGES = [
  'not_applied',
  'planning',
  'applied',
  'networking',
  'interviewing',
  'final_round',
  'offer',
] as const;

export type ClimbStage = (typeof CLIMB_STAGES)[number];
export const OFF_LADDER = ['rejected', 'withdrawn'] as const;
export const ALL_STAGES = [...CLIMB_STAGES, ...OFF_LADDER] as const;

/** The stage one rung up (1) or down (-1), or null at an end or off the ladder. */
export function nextStage(current: string, direction: 1 | -1): ClimbStage | null {
  const idx = CLIMB_STAGES.indexOf(current as ClimbStage);
  if (idx === -1) return null;
  const next = idx + direction;
  if (next < 0 || next >= CLIMB_STAGES.length) return null;
  return CLIMB_STAGES[next] ?? null;
}

/** A stage in words, from `c-rmhladder`. Literal keys, so the extractor reads them. */
export function stageLabel(t: TFunction, stage: string): string {
  switch (stage) {
    case 'not_applied':
      return t('pipeline.stage.notApplied', { ns: 'c-rmhladder', defaultValue: 'Not applied' });
    case 'planning':
      return t('pipeline.stage.planning', { ns: 'c-rmhladder', defaultValue: 'Planning' });
    case 'applied':
      return t('pipeline.stage.applied', { ns: 'c-rmhladder', defaultValue: 'Applied' });
    case 'networking':
      return t('pipeline.stage.networking', { ns: 'c-rmhladder', defaultValue: 'Networking' });
    case 'interviewing':
      return t('pipeline.stage.interviewing', { ns: 'c-rmhladder', defaultValue: 'Interviewing' });
    case 'final_round':
      return t('pipeline.stage.finalRound', { ns: 'c-rmhladder', defaultValue: 'Final round' });
    case 'offer':
      return t('pipeline.stage.offer', { ns: 'c-rmhladder', defaultValue: 'Offer' });
    case 'rejected':
      return t('pipeline.stage.rejected', { ns: 'c-rmhladder', defaultValue: 'Rejected' });
    case 'withdrawn':
      return t('pipeline.stage.withdrawn', { ns: 'c-rmhladder', defaultValue: 'Withdrawn' });
    default:
      return stage;
  }
}

/** The rack unit number of a climb stage: the bottom bay is U1, Offer at the top is U7; off the ladder is 0. */
export function rackUnit(stage: string): number {
  return CLIMB_STAGES.indexOf(stage as ClimbStage) + 1;
}
