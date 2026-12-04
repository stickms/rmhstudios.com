import type { TFunction } from 'i18next';

/**
 * The telemetry's and the debug view's strings (Sprint 16, 23; namespace `flyover`, keys `telemetry-…` and `debug-…`), in
 * the labels pattern: literal keys with an English default, handed to the engine as `ctx.labels` by `boot.ts`. The console
 * note reads `telemetry-note`; the `?flyover-debug` panel reads the `debug-` keys (its words are translated like any
 * other, though only developers see it).
 */
export function telemetryLabels(t: TFunction): Record<string, string> {
  return {
    'telemetry-note': t('telemetry-note', {
      ns: 'flyover',
      defaultValue: 'This page is the Flyover. Turn it off in Settings, Appearance, or press Shift + ~ for this page.',
    }),
    'debug-title': t('debug-title', { ns: 'flyover', defaultValue: 'Flyover debug' }),
    'debug-state': t('debug-state', { ns: 'flyover', defaultValue: 'State' }),
    'debug-reason': t('debug-reason', { ns: 'flyover', defaultValue: 'Reason' }),
    'debug-tier': t('debug-tier', { ns: 'flyover', defaultValue: 'Tier' }),
    'debug-driver': t('debug-driver', { ns: 'flyover', defaultValue: 'Driver' }),
    'debug-planes': t('debug-planes', { ns: 'flyover', defaultValue: 'Planes' }),
    'debug-families': t('debug-families', { ns: 'flyover', defaultValue: 'Families' }),
    'debug-pending': t('debug-pending', { ns: 'flyover', defaultValue: 'Pending' }),
    'debug-frame-p50': t('debug-frame-p50', { ns: 'flyover', defaultValue: 'Frame p50' }),
    'debug-frame-p95': t('debug-frame-p95', { ns: 'flyover', defaultValue: 'Frame p95' }),
    'debug-none': t('debug-none', { ns: 'flyover', defaultValue: 'none' }),
    'debug-unit-ms': t('debug-unit-ms', { ns: 'flyover', defaultValue: 'ms' }),
    'debug-seek': t('debug-seek', { ns: 'flyover', defaultValue: 'Seek transition' }),
    'debug-ambient-idle': t('debug-ambient-idle', { ns: 'flyover', defaultValue: 'Ambient idle (ms)' }),
    'debug-outlines': t('debug-outlines', { ns: 'flyover', defaultValue: 'Outlines' }),
  };
}
