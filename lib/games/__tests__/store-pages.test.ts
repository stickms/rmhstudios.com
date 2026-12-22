/**
 * The store pages' copy and screenshots stay in step with the catalog: every title the Store lists has both, nothing is
 * written for a title it does not list, and every screenshot named has its two files on disk at the sizes the page says.
 */
import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';
import { describe, expect, it } from 'vitest';
import { listCuratedBuilds } from '@/lib/builds/curated';
import { moreLikeThis, storeStatus, type StoreItem } from '../store';
import { STORE_PAGES } from '../store-pages.server';
import { STORE_SHOT_IDS, storeShots } from '../store-shots.server';

const ids = listCuratedBuilds().map((b) => b.id);
const PUBLIC = join(process.cwd(), 'public');

describe('store page copy', () => {
  it('covers exactly the titles the Store lists', () => {
    expect(Object.keys(STORE_PAGES).sort()).toEqual([...ids].sort());
  });

  it('gives each title a note and at least three features, in plain words', () => {
    for (const [id, page] of Object.entries(STORE_PAGES)) {
      expect(page.note.length, id).toBeGreaterThan(40);
      expect(page.features.length, id).toBeGreaterThanOrEqual(3);
      expect(new Set(page.features).size, id).toBe(page.features.length);
      expect([page.note, ...page.features].join(' '), id).not.toMatch(/[—!]/);
    }
  });
});

describe('store page screenshots', () => {
  it('covers exactly the titles the Store lists, two or more each', () => {
    expect([...STORE_SHOT_IDS].sort()).toEqual([...ids].sort());
    for (const id of ids) expect(storeShots(id).length, id).toBeGreaterThanOrEqual(2);
  });

  it('describes each picture, differently from the others of its title', () => {
    for (const id of ids) {
      const alts = storeShots(id).map((s) => s.alt);
      expect(new Set(alts).size, id).toBe(alts.length);
      for (const alt of alts) expect(alt.length, `${id}: ${alt}`).toBeGreaterThan(20);
    }
  });

  it('has the files it names at the sizes the page states, and no others', async () => {
    for (const id of ids) {
      const shots = storeShots(id);
      const files = readdirSync(join(PUBLIC, 'images/screens', id));
      expect(files.length, id).toBe(shots.length * 2);
      for (const s of shots) {
        const [full, thumb] = [join(PUBLIC, s.src), join(PUBLIC, s.thumb)];
        expect(existsSync(full) && existsSync(thumb), s.src).toBe(true);
        expect(await sharp(full).metadata(), s.src).toMatchObject({ width: 1280, height: 720 });
        expect(await sharp(thumb).metadata(), s.thumb).toMatchObject({ width: 240, height: 135 });
      }
    }
  });

  it('is empty for an id that is not a title, an inherited property name included', () => {
    expect(storeShots('constructor')).toEqual([]);
  });
});

describe('moreLikeThis', () => {
  const item = (id: string, ...tags: string[]): StoreItem => ({ id, title: id, description: '', tags, kind: 'game' });
  const items = [
    item('a', 'Racing', 'Neon', 'Beta'),
    item('b', 'Racing'),
    item('c', 'racing', 'Neon'),
    item('d', 'Beta'),
    item('e', 'Racing'),
  ];

  it('puts the closest match first, whatever the case of its tags, and keeps catalog order in a tie', () => {
    expect(moreLikeThis(items, 'a').map((x) => x.id)).toEqual(['c', 'b', 'e']);
  });

  it('counts a rare tag for more than a common one', () => {
    const list = [item('x', 'Common', 'Rare'), item('y', 'Common'), item('w', 'Common'), item('z', 'Rare')];
    expect(moreLikeThis(list, 'x').map((x) => x.id)).toEqual(['z', 'y', 'w']);
  });

  it('is empty for an unknown title and for one that shares nothing', () => {
    expect(moreLikeThis(items, 'nope')).toEqual([]);
    expect(moreLikeThis(items, 'd')).toEqual([]);
  });

  it('stops at the limit', () => {
    expect(moreLikeThis(items, 'a', 1).map((x) => x.id)).toEqual(['c']);
  });
});

describe('storeStatus', () => {
  it('mentions an unfinished state and nothing else', () => {
    expect(storeStatus('Beta')).toBe('Beta');
    expect(storeStatus('Playable')).toBeNull();
    expect(storeStatus(undefined)).toBeNull();
  });
});
