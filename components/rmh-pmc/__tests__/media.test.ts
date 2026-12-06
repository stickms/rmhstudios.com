import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (_k: string, o: { defaultValue: string }) => o.defaultValue }),
}));

const { MEDIA } = await import('../media');
const { useUmbrellas } = await import('../capabilities');

const root = process.cwd();
const ids = Object.keys(MEDIA);

describe('RMH PMC picture slots', () => {
  it('has exactly 36 slots, each named by its id', () => {
    expect(ids).toHaveLength(36);
    for (const id of ids) expect(MEDIA[id as keyof typeof MEDIA].poster).toBe(`/rmh-pmc/media/${id}.jpg`);
  });

  it('never uses one picture file for two slots', () => {
    const posters = Object.values(MEDIA).map((m) => m.poster);
    expect(new Set(posters).size).toBe(posters.length);
  });

  it('gives every umbrella its own footage, and no clip to two slots', () => {
    const umbrellaVideos = ids.filter((id) => id.startsWith('um-')).map((id) => MEDIA[id as keyof typeof MEDIA].video);
    expect(umbrellaVideos.every(Boolean)).toBe(true);
    const videos = Object.values(MEDIA).flatMap((m) => (m.video ? [m.video] : []));
    expect(new Set(videos).size).toBe(videos.length);
  });

  it('never ships the same clip twice under two names', () => {
    const dir = join(root, 'public/rmh-pmc/media');
    const clips = readdirSync(dir).filter((f) => f.endsWith('.mp4'));
    const sizes = clips.map((f) => readFileSync(join(dir, f)).length);
    expect(new Set(sizes).size).toBe(clips.length);
  });

  it('has every poster and video file on disk', () => {
    for (const m of Object.values(MEDIA)) {
      for (const f of [m.poster, m.video].filter(Boolean) as string[]) {
        expect(existsSync(join(root, 'public', f)), f).toBe(true);
      }
    }
  });

  it('leaves no unused picture in the media folder', () => {
    const used = new Set(Object.values(MEDIA).flatMap((m) => [m.poster, m.video].filter(Boolean) as string[]).map((f) => f.split('/').pop()));
    const files = readdirSync(join(root, 'public/rmh-pmc/media')).filter((f) => /\.(jpg|mp4)$/.test(f));
    for (const f of files) expect(used.has(f), f).toBe(true);
  });

  it('points every umbrella and unit at its own slot, no slot twice', () => {
    const seen: string[] = [];
    for (const u of useUmbrellas()) {
      expect(MEDIA[u.media], u.id).toBeDefined();
      expect(u.media).toMatch(/^um-/);
      seen.push(u.media);
      for (const c of u.capabilities) {
        expect(MEDIA[c.media], c.id).toBeDefined();
        expect(c.media).toBe(`u-${c.id}`);
        seen.push(c.media);
      }
    }
    expect(new Set(seen).size).toBe(seen.length);
  });

  it('names only slot ids in page components', () => {
    const src = readdirSync(join(root, 'components/rmh-pmc'))
      .filter((f) => f.endsWith('.tsx'))
      .map((f) => [f, readFileSync(join(root, 'components/rmh-pmc', f), 'utf8') as string] as const);
    for (const [f, text] of src) {
      for (const m of text.matchAll(/media[=:]\s*\{?["']([a-z0-9-]+)["']/g)) {
        expect(ids, `${f}: ${m[1]}`).toContain(m[1]);
      }
    }
  });
});
