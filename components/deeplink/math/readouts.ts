/**
 * The six numbers printed on the faceplates of the capabilities rack. Each is computed from the site's own maths with a
 * fixed seed, so the page, the server and a test agree. `rackReadouts` is the only export that costs anything (the drift
 * run); the capabilities route calls it from its loader and hands the browser the result.
 */
import type { CapabilityId } from '@/lib/deeplink/site';
import { bitsPerMinute } from './itr';
import { defaultDriftResult, kalmanDemo } from './kalman';
import { medianNoise, snrDbFromAmplitude, syntheticTrace } from './signal';
import { chanceThreshold, wilson } from './stats';

export interface Readout {
  /** The quantity's short name on the faceplate, in the mono face. */
  tag: string;
  /** The value, already formatted. */
  value: string;
  /** Its unit, or the conditions it was computed under. */
  unit: string;
}

export type RackReadouts = Record<CapabilityId, Readout>;

export function rackReadouts(): RackReadouts {
  const demo = kalmanDemo(11);
  const drift = defaultDriftResult();
  const tr = syntheticTrace(11);
  const noise = medianNoise(tr.samples) / 0.6745;
  const w = wilson(80, 100);
  return {
    'decoder-design': { tag: 'R²', value: demo.r2.toFixed(2), unit: 'velocity, seed 11' },
    'calibration-drift': { tag: 'GAIN', value: drift.lastDayGain.mean.toFixed(2), unit: `day ${drift.protocol.days}, refit minus fixed` },
    'closed-loop-simulation': { tag: 'ITR', value: bitsPerMinute(36, 0.9, 3).toFixed(0), unit: 'bit/min, 36 keys, 90%, 3 s' },
    'signal-quality': { tag: 'SNR', value: snrDbFromAmplitude(95, noise).toFixed(1), unit: 'dB, 95 µV spike' },
    'dataset-audit': { tag: 'CHANCE', value: `${Math.round(chanceThreshold(100, 2) * 100)}%`, unit: '2 classes, 100 trials' },
    'write-up': { tag: '95% CI', value: `${w.lo.toFixed(2)}–${w.hi.toFixed(2)}`, unit: '80 of 100 correct' },
  };
}
