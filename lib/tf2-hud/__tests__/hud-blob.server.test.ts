import { createHash } from 'node:crypto';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { encodeForStorage } from '../blob-codec.server';

/**
 * Blob dedupe in storeBlob(). Blobs are addressed by SHA-1, which is not collision resistant, so a second upload of
 * an existing hash is linked to the stored object only when the bytes are the same: otherwise whoever stored a
 * colliding file first would have it served in place of everyone else's copy.
 */

const db = vi.hoisted(() => ({
  blob: null as null | { storageKey: string; encoding: string; size: number },
  stored: new Map<string, Buffer>(),
  blobUpsert: vi.fn(async () => ({})),
  userBlobUpsert: vi.fn(async () => ({})),
  putObject: vi.fn(async (key: string, body: Buffer) => {
    db.stored.set(key, body);
  }),
}));

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    tf2HudUserBlob: {
      count: async () => 0,
      upsert: db.userBlobUpsert,
    },
    tf2HudBlob: {
      aggregate: async () => ({ _sum: { size: 0 } }),
      findUnique: async () => db.blob,
      upsert: db.blobUpsert,
    },
  },
}));
vi.mock('@/lib/storage/s3.server', () => ({
  putObject: db.putObject,
  getObject: async (key: string) => {
    const body = db.stored.get(key);
    return body ? { body, contentType: 'application/octet-stream' } : null;
  },
}));
vi.mock('@/lib/moderation.server', () => ({ getHiddenAuthorIds: async () => [] }));

const { storeBlob, HudError } = await import('../hud.server');

const sha1 = (b: Buffer) => createHash('sha1').update(b).digest('hex');
const text = (s: string) => Buffer.from(s.repeat(40));

function seed(bytes: Buffer, hash: string) {
  const packed = encodeForStorage(bytes);
  const storageKey = `tf2-hud/blobs/${hash.slice(0, 2)}/${hash}`;
  db.stored.set(storageKey, packed.body);
  db.blob = { storageKey, encoding: packed.encoding, size: bytes.length };
}

beforeEach(() => {
  db.blob = null;
  db.stored.clear();
  db.blobUpsert.mockClear();
  db.userBlobUpsert.mockClear();
  db.putObject.mockClear();
});

describe('storeBlob dedupe', () => {
  it('stores a new blob and links the uploader', async () => {
    const bytes = text('"HudHealth" { "xpos" "c-100" }\n');
    await storeBlob('u1', sha1(bytes), bytes);
    expect(db.putObject).toHaveBeenCalledTimes(1);
    expect(db.blobUpsert).toHaveBeenCalledTimes(1);
    expect(db.userBlobUpsert).toHaveBeenCalledWith(
      expect.objectContaining({ create: { userId: 'u1', sha1: sha1(bytes) } }),
    );
  });

  it('links a second uploader to the stored blob when the bytes are identical', async () => {
    const bytes = text('"HudAmmo" { "ypos" "r50" }\n');
    seed(bytes, sha1(bytes));
    await storeBlob('u2', sha1(bytes), bytes);
    expect(db.putObject).not.toHaveBeenCalled();
    expect(db.userBlobUpsert).toHaveBeenCalledWith(
      expect.objectContaining({ create: { userId: 'u2', sha1: sha1(bytes) } }),
    );
  });

  it('refuses to link an upload whose hash matches a stored blob with different bytes (a SHA-1 collision)', async () => {
    const victim = text('"HudHealth" { "visible" "1" }\n');
    // What a first uploader of a colliding pair would leave under the victim's hash: same length, other bytes.
    const planted = Buffer.from(victim);
    planted[10] ^= 0xff;
    seed(planted, sha1(victim));

    const err = await storeBlob('u3', sha1(victim), victim).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(HudError);
    expect((err as InstanceType<typeof HudError>).status).toBe(409);
    expect(db.userBlobUpsert).not.toHaveBeenCalled();
    expect(db.putObject).not.toHaveBeenCalled();
  });

  it('refuses when the stored row has a different size or its object is missing', async () => {
    const bytes = text('"HudCrosshair" { "wide" "32" }\n');
    seed(Buffer.concat([bytes, Buffer.from('x')]), sha1(bytes));
    await expect(storeBlob('u4', sha1(bytes), bytes)).rejects.toMatchObject({ status: 409 });

    seed(bytes, sha1(bytes));
    db.stored.clear();
    await expect(storeBlob('u4', sha1(bytes), bytes)).rejects.toMatchObject({ status: 409 });
    expect(db.userBlobUpsert).not.toHaveBeenCalled();
  });

  it('still rejects bytes that do not hash to the claimed value', async () => {
    const bytes = text('"HudDamage" {}\n');
    await expect(storeBlob('u5', '0'.repeat(40), bytes)).rejects.toMatchObject({ status: 400 });
  });
});
