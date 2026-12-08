import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CATALOG_ICON_IDS, catalogIconPath } from '@/lib/catalog/icons';

describe('catalog icons', () => {
  it('lists exactly the icon files on disk', () => {
    const files = readdirSync(join(process.cwd(), 'public/images/games/icons'))
      .filter((f) => f.endsWith('.webp'))
      .map((f) => f.slice(0, -'.webp'.length))
      .sort();
    expect([...CATALOG_ICON_IDS].sort()).toEqual(files);
  });

  it("prefers the entry's own iconPath, then the file by id, else nothing", () => {
    expect(catalogIconPath({ id: 'hearthworks', iconPath: '/x.webp' })).toBe('/x.webp');
    expect(catalogIconPath({ id: 'hearthworks' })).toBe('/images/games/icons/hearthworks.webp');
    expect(catalogIconPath({ id: 'no-such-game' })).toBeUndefined();
  });
});
