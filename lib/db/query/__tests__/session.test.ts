import type { Pool } from 'pg';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createClient } from '../client';
import { canPrepare } from '../session';

interface Sent {
  text: string;
  values?: unknown[];
  name?: string;
}

/** A pool that answers every statement with nothing, or as `answer` says, and keeps what it was sent. */
function fake(answer: (sent: Sent, n: number) => { rows: unknown[]; rowCount: number } = () => ({ rows: [], rowCount: 0 })) {
  const sent: Sent[] = [];
  const query = async (config: Sent | string) => {
    const one = typeof config === 'string' ? { text: config } : config;
    sent.push(one);
    return answer(one, sent.length);
  };
  const release = vi.fn();
  const client = { query, release, on: () => {}, off: () => {} };
  const pool = { query, connect: async () => client, on: () => {}, end: async () => {} };
  return { pool: pool as unknown as Pool, sent, release };
}
const fail = (code: string): never => {
  throw Object.assign(new Error(code), { code });
};

describe('statements', () => {
  it('compile once for each shape: other values are the same SQL', async () => {
    const { pool, sent } = fake();
    const db = createClient({ pool, prepare: false });
    await db.user.findMany({ where: { name: 'a' }, select: { id: true } });
    await db.user.findMany({ where: { name: 'b' }, select: { id: true } });
    expect(sent[0].text).toBe(sent[1].text);
    expect(sent.map((s) => s.values)).toEqual([['a'], ['b']]);
  });

  it('read only the columns selected', async () => {
    const { pool, sent } = fake();
    await createClient({ pool, prepare: false }).user.findMany({ select: { id: true } });
    expect(sent[0].text).toContain('"id"');
    expect(sent[0].text).not.toContain('"email"');
  });

  it('send no value inside the SQL', async () => {
    const { pool, sent } = fake();
    await createClient({ pool, prepare: false }).user.findMany({ where: { name: `x'; drop table "user"` } });
    expect(sent[0].text).not.toContain('drop table');
  });
});

describe('prepared statements', () => {
  const read = (db: ReturnType<typeof createClient>) =>
    db.user.findMany({ where: { name: 'x' }, select: { id: true, email: true } });

  it('are used for a statement that keeps coming back, and never when off', async () => {
    const on = fake();
    const db = createClient({ pool: on.pool, prepare: true });
    for (let i = 0; i < 25; i++) await read(db);
    expect(on.sent[0].name).toBeUndefined();
    expect(on.sent.at(-1)!.name).toBeTruthy();

    const off = fake();
    const plain = createClient({ pool: off.pool, prepare: false });
    for (let i = 0; i < 25; i++) await read(plain);
    expect(off.sent.every((s) => s.name === undefined)).toBe(true);
  });

  it('are prepared again when a migration changed a column under them', async () => {
    let stale = '';
    const { pool, sent } = fake((s) => (stale && s.name === stale ? fail('0A000') : { rows: [], rowCount: 0 }));
    const db = createClient({ pool, prepare: true });
    for (let i = 0; i < 25; i++) await read(db);
    stale = sent.at(-1)!.name!;
    await expect(read(db)).resolves.toEqual([]);
    expect(sent.at(-1)!.name).toBeTruthy();
    expect(sent.at(-1)!.name).not.toBe(stale);
  });

  it('are given up when the connection does not have them, as behind a pooler', async () => {
    let pooled = false;
    const { pool, sent } = fake((s) => (pooled && s.name ? fail('26000') : { rows: [], rowCount: 0 }));
    const db = createClient({ pool, prepare: true });
    for (let i = 0; i < 25; i++) await read(db);
    pooled = true;
    await expect(read(db)).resolves.toEqual([]);
    const failed = sent.filter((s) => s.name).length;
    await read(db);
    expect(sent.filter((s) => s.name)).toHaveLength(failed);
  });

  it('are off behind a pooler, whatever DATABASE_PREPARE does not say', () => {
    vi.stubEnv('DATABASE_PREPARE', '');
    expect(canPrepare('postgresql://u:p@h:5432/d')).toBe(true);
    expect(canPrepare('postgresql://u:p@h:6432/d')).toBe(false);
  });
});

describe('transactions', () => {
  afterEach(() => vi.useRealTimers());
  const verbs = (sent: Sent[]) => sent.map((s) => s.text.split(' ')[0].toLowerCase());

  it('commit, and give the connection back', async () => {
    const { pool, sent, release } = fake(() => ({ rows: [['0']], rowCount: 1 }));
    await createClient({ pool, prepare: false }).$transaction(async (tx) => {
      await Promise.all([tx.user.count(), tx.follow.count()]);
    });
    expect(verbs(sent)).toEqual(['begin', 'select', 'select', 'commit']);
    expect(release).toHaveBeenCalledTimes(1);
  });

  it('roll back when the callback throws, with its own error', async () => {
    const { pool, sent, release } = fake();
    const db = createClient({ pool, prepare: false });
    await expect(
      db.$transaction(async () => {
        throw new Error('stop');
      }),
    ).rejects.toThrow('stop');
    expect(verbs(sent)).toEqual(['begin', 'rollback']);
    expect(release).toHaveBeenCalledTimes(1);
  });

  it('refuse a statement after they have ended', async () => {
    const { pool } = fake();
    const db = createClient({ pool, prepare: false });
    let late!: { user: { count(): Promise<number> } };
    await db.$transaction(async (tx) => {
      late = tx;
    });
    await expect(late.user.count()).rejects.toMatchObject({ code: 'P2028' });
  });
});

describe('errors', () => {
  it('keep the codes callers check', async () => {
    const at = (code: string) => {
      const { pool } = fake(() => fail(code));
      return createClient({ pool, prepare: false }).user.count();
    };
    await expect(at('23505')).rejects.toMatchObject({ code: 'P2002' });
    await expect(at('23503')).rejects.toMatchObject({ code: 'P2003' });
    await expect(at('40001')).rejects.toMatchObject({ code: 'P2034' });
  });
});
