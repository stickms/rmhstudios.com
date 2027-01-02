// =============================================================================
// ALTAIR ENGINE -- Multiplayer Player Resolution Helpers
// =============================================================================
// Functions for resolving which player an enemy should target, finding alive
// players, calculating distances, etc. Used by enemy-system, wave-director,
// boss-system, and pickup-system when isMultiplayer is true.
// =============================================================================

import {
  MultiplayerPlayerEntity,
  MultiplayerGameWorld,
  EnemyEntity,
} from '../types';

/**
 * Get the nearest alive player to a given world position.
 * Returns null if no alive players exist.
 */
function getNearestPlayer(
  world: MultiplayerGameWorld,
  x: number,
  y: number,
): MultiplayerPlayerEntity | null {
  let nearest: MultiplayerPlayerEntity | null = null;
  let nearestDist = Infinity;

  for (const p of world.players.values()) {
    if (p.isDowned || p.isDead || p.isSpectating) continue;
    const dx = p.x - x;
    const dy = p.y - y;
    const dist = dx * dx + dy * dy; // squared for perf
    if (dist < nearestDist) {
      nearestDist = dist;
      nearest = p;
    }
  }
  return nearest;
}

/**
 * Distance from enemy to nearest alive player. Returns { dx, dy, dist }.
 * Falls back to world.player if no alive multiplayer players.
 */
export function distToNearestPlayer(
  enemy: EnemyEntity,
  world: MultiplayerGameWorld,
): { dx: number; dy: number; dist: number } {
  const nearest = getNearestPlayer(world, enemy.x, enemy.y);
  if (!nearest) {
    // Fallback to world.player (solo compat or all dead)
    const dx = world.player.x - enemy.x;
    const dy = world.player.y - enemy.y;
    const dist = Math.sqrt(dx * dx + dy * dy) || 1;
    return { dx, dy, dist };
  }
  const dx = nearest.x - enemy.x;
  const dy = nearest.y - enemy.y;
  const dist = Math.sqrt(dx * dx + dy * dy) || 1;
  return { dx, dy, dist };
}

