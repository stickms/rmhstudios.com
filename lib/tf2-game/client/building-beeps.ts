/**
 * The warning beep of the Engineer's building panels (`CBaseBuildingStatus`, "Hud.Warning"): two beeps two
 * seconds apart when a building gets into trouble, one every second for as long as a sapper is on it.
 */

import { buildingAlert } from './custom-hud/building-panels';
import type { HudEngineer } from './hud-state';

const RANK = { none: 0, 'low-ammo': 1, 'low-health': 2, 'very-low-ammo': 3, 'very-low-health': 4, sapper: 5 } as const;

export class BuildingBeeps {
  private rank = 0;
  private left = 0;
  private nextAt = 0;

  update(engineer: HudEngineer | null, now: number): string[] {
    const rank = engineer
      ? Math.max(
          ...[engineer.sentry, engineer.dispenser, engineer.entrance, engineer.exit].map((b) => RANK[buildingAlert(b)]),
        )
      : 0;
    if (rank !== this.rank) {
      this.rank = rank;
      if (rank >= RANK['very-low-ammo']) {
        this.left = 2;
        this.nextAt = now;
      }
    }
    if (rank < RANK['very-low-ammo'] || this.left <= 0 || now < this.nextAt) return [];
    const sapped = rank === RANK.sapper;
    if (!sapped) this.left--;
    this.nextAt = now + (sapped ? 1 : 2);
    return ['Hud.Warning'];
  }
}
