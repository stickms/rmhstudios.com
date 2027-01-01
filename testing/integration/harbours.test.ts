/** Ships between gardens (docs/harbours.md), as two games use them: with their tokens and nothing else. */
import { randomBytes } from 'node:crypto';
import { afterAll, beforeAll, describe, expect, inject, it } from 'vitest';
import { Client, closeDb, db, type JsonBody } from './lib/client';
import { game, signInGame } from './lib/game';

afterAll(closeDb);

const newId = () => randomBytes(16).toString('hex');
type Game = ReturnType<typeof game>;

describe('harbours', () => {
  let alice: Game;
  let bob: Game;
  let worlds: Game;
  const [a, b] = [newId(), newId()];

  const open = (who: Game, id: string, over = {}) =>
    who.call('PUT', `/${id}`, {
      game: 'industrial-messiah',
      name: 'Eden',
      about: { level: 4 },
      ...over,
    });
  const say = (who: Game, id: string, body: object) => who.call('POST', `/${id}/answer`, body);
  /** Nobody waits ten minutes for a ship here. */
  const arrive = (voyage: string) =>
    db().query(`update harbour_voyage set "dueAt" = now() at time zone 'utc' - interval '1 second' where id = $1`, [
      voyage,
    ]);
  const seen = async (who: Game, id: string, voyage: string): Promise<JsonBody> =>
    (await open(who, id)).body.voyages.find((v: JsonBody) => v.id === voyage);
  const sail = async (cargo = { plate: 100 }, pay: object = { glass: 40 }) => {
    const id = newId();
    const res = await alice.call('POST', `/${a}/voyages`, {
      id,
      to: b,
      cargo,
      pay,
    });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    return id;
  };

  beforeAll(async () => {
    const tokens = await Promise.all(['alice', 'bob'].map((w) => signInGame(new Client(inject(w as 'alice').cookies))));
    [alice, bob] = tokens.map((t) => game(t.access_token, '/api/harbours')) as [Game, Game];
    worlds = game(tokens[0]!.access_token);
    await db().query('delete from harbour where "ownerId" = any($1)', [[inject('alice').id, inject('bob').id]]);
  });

  it('opens one, and shows it to nobody else', async () => {
    const made = await open(alice, a);
    expect(made.status, JSON.stringify(made.body)).toBe(200);
    expect(made.body).toMatchObject({
      harbour: { id: a, name: 'Eden' },
      friends: [],
      voyages: [],
    });
    expect(made.body.harbour.code).toMatch(/^[A-Z2-9]{4}-[A-Z2-9]{4}$/);
    expect((await open(bob, a)).body.code).toBe('not_found');
    expect((await open(alice, 'mine')).body.code).toBe('bad_input');
  });

  it('knows friends by the code of their harbour, on both sides', async () => {
    const { code } = (await open(bob, b, { name: 'Nod' })).body.harbour;
    expect(
      (
        await alice.call('POST', `/${a}/voyages`, {
          id: newId(),
          to: b,
          cargo: { plate: 1 },
          pay: {},
        })
      ).body.code,
    ).toBe('no_friend');
    expect((await alice.call('POST', `/${a}/friends`, { code: 'AAAA-AAAA' })).body.code).toBe('no_harbour');
    const res = await alice.call('POST', `/${a}/friends`, { code });
    expect(res.body.friends).toMatchObject([{ id: b, name: 'Nod', about: { level: 4 } }]);
    expect((await open(bob, b, { name: 'Nod' })).body.friends).toMatchObject([{ id: a, name: 'Eden' }]);
  });

  it('brings both what was agreed, each once', async () => {
    const ship = await sail();
    expect(await seen(bob, b, ship)).toMatchObject({
      side: 'to',
      state: 'open',
      turn: 'to',
      rev: 1,
    });
    expect((await say(bob, b, { id: ship, rev: 1, say: 'agree' })).body.code).toBe('at_sea');
    await arrive(ship);
    for (let twice = 0; twice < 2; twice++)
      expect((await say(bob, b, { id: ship, rev: 1, say: 'agree' })).status).toBe(200);
    expect(await seen(alice, a, ship)).toMatchObject({
      side: 'from',
      state: 'agreed',
      pay: { glass: 40 },
    });
    // It is not home yet, so nothing of it can be ashore.
    await alice.call('POST', `/${a}/landed`, { ids: [ship] });
    expect((await seen(alice, a, ship))?.wait).toBeGreaterThan(500);
    await arrive(ship);
    await bob.call('POST', `/${b}/landed`, { ids: [ship] });
    expect(await seen(bob, b, ship)).toBeUndefined();
    expect(await seen(alice, a, ship)).toMatchObject({ wait: 0 });
    await alice.call('POST', `/${a}/landed`, { ids: [ship] });
    expect((await db().query('select 1 from harbour_voyage where id = $1', [ship])).rowCount).toBe(0);
  });

  it('stores a ship once that was sent twice', async () => {
    const ship = await sail();
    const again = await alice.call('POST', `/${a}/voyages`, {
      id: ship,
      to: b,
      cargo: { plate: 100 },
      pay: {},
    });
    expect(again.body.voyages.filter((v: JsonBody) => v.id === ship)).toMatchObject([{ pay: { glass: 40 } }]);
    await say(alice, a, { id: ship, rev: 1, say: 'end' });
  });

  it('haggles, and only one of two words at once counts', async () => {
    const ship = await sail();
    await arrive(ship);
    const offer = {
      id: ship,
      rev: 1,
      say: 'offer',
      take: { plate: 50 },
      pay: { glass: 10 },
    };
    expect((await say(bob, b, offer)).status).toBe(200);
    expect(await seen(alice, a, ship)).toMatchObject({
      turn: 'from',
      rev: 2,
      take: { plate: 50 },
      pay: { glass: 10 },
    });
    const both = await Promise.all([
      say(alice, a, { id: ship, rev: 2, say: 'agree' }),
      say(bob, b, { id: ship, rev: 2, say: 'end' }),
    ]);
    expect(both.map((r) => r.status).sort()).toEqual([200, 409]);
    expect(both.find((r) => r.status === 409)?.body.code).toBe('moved_on');
  });

  it('turns round what nobody answers for a week', async () => {
    const ship = await sail();
    await db().query(`update harbour_voyage set "saidAt" = now() - interval '8 days' where id = $1`, [ship]);
    expect(await seen(alice, a, ship)).toMatchObject({
      state: 'home',
      wait: 0,
    });
  });

  it('ends a friendship for both, brings the ships home and changes the code', async () => {
    const ship = await sail();
    const { code } = (await open(bob, b)).body.harbour;
    const res = await bob.call('POST', `/${b}/part`, { friend: a });
    expect(res.body.friends).toEqual([]);
    expect(res.body.harbour.code).not.toBe(code);
    expect((await open(alice, a)).body.friends).toEqual([]);
    expect(await seen(alice, a, ship)).toMatchObject({ state: 'home' });
    expect((await alice.call('POST', `/${a}/friends`, { code })).body.code).toBe('no_harbour');
  });

  it('lets friends follow into the next garden', async () => {
    const { code } = (await open(bob, b)).body.harbour;
    await alice.call('POST', `/${a}/friends`, { code });
    const next = newId();
    const ship = await sail();
    // Not into the garden of somebody else.
    expect((await open(bob, newId(), { after: a })).body.friends).toEqual([]);
    expect((await open(alice, next, { after: a })).body.friends).toMatchObject([{ id: b }]);
    expect((await open(alice, a)).body.friends).toEqual([]);
    // Nobody pays a garden that is no more.
    expect(await seen(bob, b, ship)).toMatchObject({ state: 'home' });
  });

  it('listens only to the host of a hosted world', async () => {
    const made = await worlds.call('POST', '', {
      game: 'industrial-messiah',
      name: 'Ophir',
      visibility: 'unlisted',
      maxPlayers: 8,
    });
    expect(made.status, JSON.stringify(made.body)).toBe(200);
    const world = made.body.world.id;
    const { epoch } = (await worlds.join({ id: world })).body;
    const port = newId();
    expect((await open(alice, port, { world, epoch: epoch + 1 })).body.code).toBe('not_host');
    expect((await open(bob, port, { world, epoch })).body.code).toBe('not_host');
    expect((await open(alice, port, { world, epoch })).status).toBe(200);
    expect(
      (
        await alice.call('POST', `/${port}/landed`, {
          epoch: epoch + 1,
          ids: [newId()],
        })
      ).body.code,
    ).toBe('not_host');
    // The host cannot use up the harbours of the owner.
    await db().query(
      `insert into harbour (id, game, "ownerId", "worldId", name, code)
       select md5(random()::text), 'industrial-messiah', $1, $2, 'Full', upper(substr(md5(random()::text), 1, 8))
       from generate_series(1, 39)`,
      [inject('alice').id, world],
    );
    expect((await open(alice, newId(), { world, epoch })).body.code).toBe('full');
    expect((await open(alice, port, { world, epoch })).status).toBe(200);
    expect((await open(alice, newId())).status).toBe(200);
    await worlds.call('DELETE', `/${world}`);
    expect((await db().query('select 1 from harbour where id = $1', [port])).rowCount).toBe(0);
  });
});
