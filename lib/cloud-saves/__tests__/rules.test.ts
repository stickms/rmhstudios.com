import { describe, expect, it } from 'vitest';
import { versionsToDrop } from '@/lib/cloud-saves/rules';

const MINUTE = 60_000;
const NOW = 1_800_000_000_000;

describe('versions of a cloud save', () => {
  it('keeps the last save from before each of the latest updates, however much is played after it', () => {
    let saves: { createdAt: Date; size: number; version: string }[] = [];
    // An evening on each of five versions of the game, one save every three minutes.
    for (const [i, version] of ['0.5.4', '0.5.5', '0.5.6', '0.6.0', '0.6.1'].entries())
      for (let m = 0; m < 240; m += 3) {
        const at = NOW + (i * 1440 + m) * MINUTE;
        saves.push({ createdAt: new Date(at), size: 40_000, version });
        const gone = new Set(versionsToDrop(saves, at));
        saves = saves.filter((save) => !gone.has(save));
      }
    const last = (version: string) =>
      saves
        .filter((save) => save.version === version)
        .at(-1)
        ?.createdAt.getTime();
    expect(last('0.6.1')).toBe(NOW + (4 * 1440 + 237) * MINUTE);
    expect(last('0.6.0')).toBe(NOW + (3 * 1440 + 237) * MINUTE);
    expect(last('0.5.6')).toBe(NOW + (2 * 1440 + 237) * MINUTE);
    expect(saves.length).toBeLessThanOrEqual(20);
  });
});
