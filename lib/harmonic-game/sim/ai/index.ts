/**
 * Enemy AI (plan H2.2). Importing this registers `npc_meridian_trooper`, `npc_meridian_shield`,
 * `npc_meridian_sniper` and `harmonic_beam`. `enemyAi(world)` is the per-world service (squads,
 * nav, hearing, the `AiEvent` stream). H2.3's Unstrung extend `HarmonicNpc`.
 */
import './meridian';
import './unstrung';

export * from './constants';
export { Brain, type BrainHost, type BrainState, type MoveStatus, type Senses } from './brain';
export { pickCover, mapBlocks, type CoverQuery } from './cover';
export { NavGraph, PathFollower, buildWorldNav, stepMove, walkable, dropToFloor } from './nav';
export type { HullBody, NavNode, WalkTest } from './nav';
export { HarmonicNpc, rayBoxDistance } from './npc';
export {
  MeridianTrooper,
  MeridianShield,
  MeridianSniper,
  MeridianTuned,
  MeridianVoss,
  HarmonicBeam,
  HarmonicLampBeam,
  hitIsFrontal,
} from './meridian';
export { enemyAi, existingEnemyAi, EnemyAi, type AiEvent, type AiListener } from './service';
export { Squad, type SquadMember } from './squad';
export {
  UnstrungNpc,
  UnstrungDrifter,
  UnstrungStutter,
  UnstrungChorus,
  UnstrungEcho,
  flickerDwell,
} from './unstrung';
