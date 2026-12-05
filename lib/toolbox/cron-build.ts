/** Build a cron expression from plain choices for each field. */

import type { CronField } from '@/lib/toolbox/cron';

export type FieldMode = 'every' | 'step' | 'list' | 'range';

export interface FieldChoice {
  mode: FieldMode;
  /** `step`: the interval. */
  step: number;
  /** `list`: the chosen values. */
  values: number[];
  /** `range`: the inclusive bounds. */
  from: number;
  to: number;
}

export const FIELD_LIMITS: Record<CronField, { min: number; max: number }> = {
  minute: { min: 0, max: 59 },
  hour: { min: 0, max: 23 },
  dayOfMonth: { min: 1, max: 31 },
  month: { min: 1, max: 12 },
  dayOfWeek: { min: 0, max: 6 },
};

export const defaultChoice = (field: CronField): FieldChoice => ({
  mode: 'every',
  step: 5,
  values: [FIELD_LIMITS[field].min],
  from: FIELD_LIMITS[field].min,
  to: FIELD_LIMITS[field].max,
});

export function fieldText(field: CronField, c: FieldChoice): string {
  const { min, max } = FIELD_LIMITS[field];
  switch (c.mode) {
    case 'every':
      return '*';
    case 'step':
      return c.step > 1 ? `*/${Math.max(1, Math.round(c.step))}` : '*';
    case 'list': {
      const values = [...new Set(c.values)].filter((v) => v >= min && v <= max).sort((a, b) => a - b);
      return values.length ? values.join(',') : '*';
    }
    case 'range': {
      const from = Math.min(Math.max(c.from, min), max);
      const to = Math.min(Math.max(c.to, min), max);
      return from === to ? String(from) : `${Math.min(from, to)}-${Math.max(from, to)}`;
    }
  }
}

export function buildCron(choices: Record<CronField, FieldChoice>): string {
  return (['minute', 'hour', 'dayOfMonth', 'month', 'dayOfWeek'] as const).map((f) => fieldText(f, choices[f])).join(' ');
}
