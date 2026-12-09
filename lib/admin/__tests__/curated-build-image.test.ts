/**
 * The public curated-build thumbnail route (`/api/admin/curated-builds/image/$filename`)
 * resizes on demand. Every distinct `w`/`h`/`q` used to be its own uncached sharp encode
 * on the web tier, so an anonymous loop over widths was a CPU flood. Resizes now snap to
 * the shared ladder, clamp to the stored thumbnail size, and go through the variant
 * cache, so a sweep of widths costs a handful of encodes.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import sharp from 'sharp';

const h = vi.hoisted(() => ({ getObject: vi.fn() }));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: vi.fn(async () => null) } } }));
vi.mock('@/lib/storage/s3.server', () => ({ getObject: h.getObject }));

import { route } from '@/lib/admin/api/admin.curated-builds.image.$filename.server';

const call = async (filename: string, query = '') =>
  route.handlers.GET!({
    request: new Request(`https://rmhstudios.com/api/admin/curated-builds/image/${filename}${query}`, {
      headers: { 'cf-connecting-ip': `10.0.0.${Math.floor(Math.random() * 250)}`, accept: 'image/webp' },
    }),
    params: { filename },
  });

let png: Buffer = Buffer.alloc(0);

beforeEach(async () => {
  h.getObject.mockReset();
  if (png.length === 0) {
    png = await sharp({ create: { width: 64, height: 40, channels: 3, background: '#336699' } }).png().toBuffer();
  }
});

describe('curated build thumbnail resizes', () => {
  it('snaps and clamps widths so a sweep shares one encode', async () => {
    const name = `${crypto.randomUUID()}.png`;
    h.getObject.mockResolvedValue({ body: png, contentType: 'image/png' });

    const first = await call(name, '?w=1999&f=webp');
    expect(first.status).toBe(200);
    expect(first.headers.get('content-type')).toBe('image/webp');

    // 1999 and 1500 both clamp to the stored maximum (1280): one cache key, one load.
    const second = await call(name, '?w=1500&f=webp');
    expect(second.status).toBe(200);
    expect(h.getObject).toHaveBeenCalledTimes(1);

    // Odd qualities snap to the same step as the default.
    const third = await call(name, '?w=1281&q=81&f=webp');
    expect(third.status).toBe(200);
    expect(h.getObject).toHaveBeenCalledTimes(1);
  });

  it('treats a malformed width as no constraint instead of failing', async () => {
    const name = `${crypto.randomUUID()}.png`;
    h.getObject.mockResolvedValue({ body: png, contentType: 'image/png' });
    const res = await call(name, '?w=-5&f=webp');
    expect(res.status).toBe(200);
  });

  it('answers 404 for a missing thumbnail without encoding anything', async () => {
    const name = `${crypto.randomUUID()}.png`;
    h.getObject.mockResolvedValue(null);
    const res = await call(name, '?w=320');
    expect(res.status).toBe(404);
  });

  it('refuses an unsafe filename', async () => {
    const res = await call('..%2Fsecret', '?w=320');
    expect(res.status).toBe(400);
    expect(h.getObject).not.toHaveBeenCalled();
  });
});
