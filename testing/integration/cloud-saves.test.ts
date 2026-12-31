/** Worlds on the player's account (docs/cloud-saves.md), as a game on two computers uses them: with its token and nothing else. */
import { createHash, randomBytes } from 'node:crypto';
import { afterAll, beforeAll, describe, expect, inject, it } from 'vitest';
import { BASE_URL, Client, closeDb, db, type JsonBody } from './lib/client';
import { game, signInGame } from './lib/game';

afterAll(closeDb);

const sha = (bytes: Uint8Array) => createHash('sha256').update(bytes).digest('hex');
const newId = () => randomBytes(16).toString('hex');

describe('cloud saves', () => {
  let a: ReturnType<typeof game>;
  let b: ReturnType<typeof game>;
  const id = newId();
  const first = randomBytes(40_000);
  const second = randomBytes(41_000);

  const put = (who: ReturnType<typeof game>, to: string, base: number, bytes: Uint8Array, over = {}) =>
    who.call(
      'PUT',
      `/${to}/data?${new URLSearchParams({
        game: 'industrial-messiah',
        name: 'First Expedition',
        base: String(base),
        sha256: sha(bytes),
        version: '0.6.0',
        format: '6',
        seconds: '3600.4',
        device: 'Linux',
        ...over,
      })}`,
      bytes,
    );
  const list = async (who: ReturnType<typeof game>): Promise<JsonBody> =>
    (await who.call('GET', '?game=industrial-messiah')).body;

  beforeAll(async () => {
    [a, b] = (
      await Promise.all(['alice', 'bob'].map((who) => signInGame(new Client(inject(who as 'alice').cookies))))
    ).map((tokens) => game(tokens.access_token, '/api/cloud-saves')) as [typeof a, typeof b];
    await db().query('delete from cloud_save where "userId" = any($1)', [[inject('alice').id, inject('bob').id]]);
  });

  it('needs a sign-in', async () => {
    const res = await fetch(`${BASE_URL}/api/cloud-saves?game=industrial-messiah`);
    expect(res.status).toBe(401);
    expect(((await res.json()) as JsonBody).code).toBe('sign_in');
  });

  it('takes a save and gives the same bytes to the other computer', async () => {
    const made = await put(a, id, 0, first);
    expect(made.status, JSON.stringify(made.body)).toBe(200);
    expect(made.body.save).toMatchObject({ id, name: 'First Expedition', rev: 1, size: 40_000, playedSeconds: 3600 });
    const { saves } = await list(a);
    expect(saves).toEqual([made.body.save]);
    const got = await a.call('GET', `/${id}/data`);
    expect(first.equals(got.body)).toBe(true);
  });

  it('stores what was sent twice once', async () => {
    expect((await put(a, id, 0, first)).body.save.rev).toBe(1);
    expect((await a.call('GET', `/${id}/versions`)).body.versions).toHaveLength(1);
  });

  it('takes another name along with the next version', async () => {
    const other = newId();
    const { save } = (await put(a, other, 0, randomBytes(60))).body;
    const again = (await put(a, other, 1, randomBytes(60), { name: 'Nod: "East" 冒険 🌳' })).body.save;
    expect(again).toMatchObject({ name: 'Nod: "East" 冒険 🌳', rev: 2, createdAt: save.createdAt });
    expect((await put(a, newId(), 0, randomBytes(60), { name: '🌳'.repeat(30) })).status).toBe(200);
    for (const { id: made } of (await list(a)).saves.filter((s: JsonBody) => s.id !== id))
      expect((await a.call('DELETE', `/${made}`)).status).toBe(200);
  });

  it('refuses what came damaged, and an id that is none', async () => {
    expect(
      (await put(a, id, 1, second, { sha256: sha(first).replace(/^./, (c) => (c === '0' ? '1' : '0')) })).body.code,
    ).toBe('damaged');
    expect((await put(a, 'mine', 0, first)).body.code).toBe('bad_input');
  });

  it('lets only one of two computers that write at the same moment through, and says what is there', async () => {
    const other = randomBytes(39_000);
    const answers = await Promise.all([put(a, id, 1, second), put(a, id, 1, other)]);
    expect(answers.map((r) => r.status).sort()).toEqual([200, 409]);
    const [won, lost] = answers[0].status === 200 ? answers : [answers[1], answers[0]];
    expect(won?.body.save.rev).toBe(2);
    expect(lost?.body).toMatchObject({ code: 'conflict', save: { rev: 2, sha256: won?.body.save.sha256 } });
  });

  it('keeps an older game from writing over a newer save', async () => {
    const older = await put(a, id, 2, randomBytes(100), { version: '0.5.6', format: '5' });
    expect(older.body).toMatchObject({ code: 'newer_save', save: { rev: 2 } });
  });

  it('still has the version before', async () => {
    const { versions } = (await a.call('GET', `/${id}/versions`)).body;
    expect(versions.map((v: JsonBody) => v.rev)).toEqual([2, 1]);
    expect(first.equals((await a.call('GET', `/${id}/data?rev=1`)).body)).toBe(true);
  });

  it('shows nobody the saves of another', async () => {
    expect((await list(b)).saves).toEqual([]);
    for (const path of [`/${id}/data`, `/${id}/versions`])
      expect((await b.call('GET', path)).body.code).toBe('not_found');
    expect((await put(b, id, 0, first)).body.code).toBe('not_found');
    expect((await b.call('DELETE', `/${id}`)).body.code).toBe('not_found');
    expect((await list(a)).saves).toHaveLength(1);
  });

  it('takes all the worlds of a computer at once, and only an account without room is refused', async () => {
    const answers = await Promise.all(Array.from({ length: 11 }, () => put(a, newId(), 0, randomBytes(50))));
    expect(answers.map((r) => r.status)).toEqual(answers.map(() => 200));
    expect((await list(a)).saves).toHaveLength(12);
    const size = (add: number) =>
      db().query('update cloud_save_version set size = size + $2 where "saveId" = $1 and rev = 1', [id, add]);
    await size(1024 ** 3);
    expect((await put(a, newId(), 0, randomBytes(50))).body.code).toBe('full');
    await size(-(1024 ** 3));
    expect((await list(a)).saves).toHaveLength(12);
  });

  it('does not bring back what another computer has taken off', async () => {
    expect((await a.call('DELETE', `/${id}`)).body).toEqual({ ok: true });
    expect((await put(b, id, 2, second)).body.code).toBe('not_found');
    expect((await list(a)).saves).toHaveLength(11);
    const { rows } = await db().query('select 1 from cloud_save_version where "saveId" = $1', [id]);
    expect(rows).toHaveLength(0);
  });
});
