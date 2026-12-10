import { CLINIC_ROOMS } from '../../rooms';
import type { Built, Mats } from '../kit';
import { buildBlade } from './blade';
import { buildEye } from './eye';
import { buildForearm } from './forearm';
import { buildGimbal } from './gimbal';
import { buildInjector } from './injector';
import { buildLamp } from './lamp';
import { buildScanner } from './scanner';
import { buildSpine } from './spine';

const BUILD = {
  forearm: buildForearm,
  gimbal: buildGimbal,
  scanner: buildScanner,
  eye: buildEye,
  spine: buildSpine,
  blade: buildBlade,
  lamp: buildLamp,
  injector: buildInjector,
} satisfies Record<string, (m: Mats) => Built>;

/** Builds room `k`'s object, by the name its room gives it. */
export function buildFor(k: number, m: Mats): Built {
  return BUILD[CLINIC_ROOMS[k]!.form](m);
}
