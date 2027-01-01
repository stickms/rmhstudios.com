/**
 * Sign in with RMH Studios, and worlds that players host in turn (docs/hosted-worlds.md), as a game uses them: the
 * browser part with a cookie jar, the rest with the token the game gets, and nothing else.
 */
import { createHash, createHmac, randomBytes } from 'node:crypto';
import { afterAll, beforeAll, describe, expect, inject, it } from 'vitest';
import { BASE_URL, Client, closeDb, db, type JsonBody } from './lib/client';
import { authorize, browse, CALLBACK, CLIENT, form, game, signInGame, type Tokens } from './lib/game';

afterAll(closeDb);

const alice = () => new Client(inject('alice').cookies);
const bob = () => new Client(inject('bob').cookies);
const carol = () => new Client(inject('carol').cookies);

describe('Sign in with RMH Studios', () => {
  it('sends somebody who is not signed in to the sign-in page and back to the same request', async () => {
    const { path, state } = authorize();
    const at = await browse(new Client(), path);
    expect(at.pathname).toBe('/login');
    const back = new URL(at.searchParams.get('callbackURL') ?? '', BASE_URL);
    expect(back.pathname).toBe('/api/auth/oauth2/authorize');
    expect(back.searchParams.get('state')).toBe(state);
    expect(back.searchParams.has('sig')).toBe(false);
  });

  it('asks once, and gives tokens only to who started', async () => {
    const client = carol();
    const { path } = authorize();
    expect((await browse(client, path)).pathname).toBe('/oauth/consent');
    const tokens = await signInGame(client);
    expect(tokens.refresh_token).toBeTruthy();
    expect(tokens.id_token?.split('.')).toHaveLength(3);
    // The second time it goes straight back to the game.
    const again = authorize();
    const at = await browse(client, again.path);
    expect(at.origin + at.pathname).toBe(CALLBACK);
    // Without the secret the game kept, the code is worth nothing.
    const stolen = await form('/api/auth/oauth2/token', {
      ...CLIENT,
      grant_type: 'authorization_code',
      code: at.searchParams.get('code') ?? '',
      redirect_uri: CALLBACK,
      code_verifier: randomBytes(32).toString('base64url'),
    });
    expect(stolen.status).toBeGreaterThanOrEqual(400);
  });

  it('goes back only to the player’s own computer, and only for apps we know', async () => {
    for (const over of [{ redirect_uri: 'https://evil.example/callback' }, { client_id: 'stranger' }] as Record<
      string,
      string
    >[]) {
      const res = await alice().get(authorize(over).path);
      const to = `${res.headers.get('location')} ${JSON.stringify(res.body)}`;
      expect(to).not.toContain('evil.example');
      expect(to).not.toContain('code=');
    }
  });

  it('renews, shows up in the settings, and ends there', async () => {
    const client = carol();
    const tokens = await signInGame(client);
    const res = await form('/api/auth/oauth2/token', {
      ...CLIENT,
      grant_type: 'refresh_token',
      refresh_token: tokens.refresh_token,
    });
    const next = (await res.json()) as Tokens;
    expect(res.status, JSON.stringify(next)).toBe(200);
    expect((await game(next.access_token).call('GET', '/me')).body.user.name).toBe(inject('carol').name);

    const apps = await client.get('/api/account/apps');
    expect(apps.body.apps).toEqual([
      expect.objectContaining({ clientId: 'industrial-messiah', name: 'Industrial Messiah' }),
    ]);
    expect((await client.delete('/api/account/apps/industrial-messiah')).status).toBe(200);
    expect((await game(next.access_token).call('GET', '/me')).status).toBe(401);
    const dead = await form('/api/auth/oauth2/token', {
      ...CLIENT,
      grant_type: 'refresh_token',
      refresh_token: next.refresh_token,
    });
    expect(dead.status).toBeGreaterThanOrEqual(400);
  });

  it('opens nothing but the worlds with a token', async () => {
    const { access_token } = await signInGame(alice());
    const headers = { authorization: `Bearer ${access_token}` };
    expect((await fetch(`${BASE_URL}/api/account/apps`, { headers })).status).toBe(401);
    const session = await fetch(`${BASE_URL}/api/auth/get-session`, { headers });
    expect(await session.text()).toMatch(/^(null)?$/);
  });
});

describe('worlds', () => {
  let a: ReturnType<typeof game>;
  let b: ReturnType<typeof game>;
  let c: ReturnType<typeof game>;
  let id: string;
  let code: string;

  beforeAll(async () => {
    [a, b, c] = (await Promise.all([alice(), bob(), carol()].map(signInGame))).map((t) => game(t.access_token)) as [
      typeof a,
      typeof b,
      typeof c,
    ];
    await db().query('delete from hosted_world where "ownerId" = any($1)', [[inject('alice').id, inject('bob').id]]);
    const made = await a.call('POST', '', {
      game: 'industrial-messiah',
      name: '  Smoke \u202e and   steel ',
      visibility: 'unlisted',
      password: 'coal',
      maxPlayers: 3,
    });
    expect(made.status, JSON.stringify(made.body)).toBe(200);
    expect(made.body.world).toMatchObject({ name: 'Smoke and steel', locked: true, running: false, mine: true });
    ({ id, code } = made.body.world);
  });

  it('needs a sign-in', async () => {
    const res = await fetch(`${BASE_URL}/api/worlds?game=industrial-messiah`);
    expect(res.status).toBe(401);
    expect(((await res.json()) as JsonBody).code).toBe('sign_in');
  });

  it('gives no hint until code and password are right, and an address never', async () => {
    const host = await a.join({ id });
    expect(host.body).toMatchObject({ role: 'host', epoch: 1, hasSave: false });
    const beat = {
      epoch: 1,
      players: [inject('alice').id],
      seconds: 5,
      direct: ['192.168.1.5:27015', '10.0.0.1:22', 'x'],
    };
    expect((await a.call('POST', `/${id}/beat`, beat)).body).toEqual({
      ok: true,
      banned: [],
      // With a pass of its own, or none at all where there is no crossing.
      crossing: host.body.crossing && { ...host.body.crossing, token: expect.any(String) },
    });

    expect((await b.join({ id })).body.code).toBe('not_found');
    expect((await b.join({ code: 'AAAA-AAAA' })).body.code).toBe('not_found');
    expect((await b.join({ code })).body.code).toBe('password_needed');
    expect((await b.join({ code, password: 'iron' })).body.code).toBe('wrong_password');

    const seen = await b.call('GET', `/code/${code}`);
    expect(seen.body.world).toMatchObject({ running: true, players: 1, member: false });
    for (const res of [seen, await b.call('GET', '?game=industrial-messiah')]) {
      expect(JSON.stringify(res.body)).not.toContain('192.168.1.5');
    }
    expect(seen.body.world.code).toBeUndefined();

    const guest = await b.join({ code, password: 'coal' });
    expect(guest.body).toMatchObject({ role: 'guest', epoch: 1 });
    // Not even then: whatever a host says about its address goes to nobody.
    expect(JSON.stringify(guest.body)).not.toMatch(/192\.168\.1\.5|direct/);
    const [text, mac] = guest.body.ticket.split('.');
    expect(createHmac('sha256', host.body.hostKey).update(text).digest('base64url')).toBe(mac);
    expect(JSON.parse(Buffer.from(text, 'base64url').toString())).toMatchObject({
      w: id,
      e: 1,
      u: inject('bob').id,
      n: inject('bob').name,
    });
    // A member from now on: by id, and without the password.
    expect((await b.join({ id })).body.role).toBe('guest');
    expect((await b.call('GET', '/mine?game=industrial-messiah')).body.worlds).toEqual([
      expect.objectContaining({ id, member: true, mine: false, code }),
    ]);
    expect((await b.join({ id, build: 'b2' })).body.code).toBe('other_build');
  });

  it('hands the world over with its save, and hears the old host no more', async () => {
    const save = randomBytes(300_000);
    expect((await b.call('PUT', `/${id}/save?epoch=1`, save)).body.code).toBe('not_host');
    expect((await a.call('PUT', `/${id}/save?epoch=1`, save)).status).toBe(200);
    expect((await a.call('POST', `/${id}/pass`, { epoch: 1, to: inject('bob').id })).status).toBe(200);
    expect((await a.join({ id })).body.role).toBe('wait');
    const next = await b.join({ id });
    expect(next.body).toMatchObject({ role: 'host', epoch: 2, hasSave: true });

    for (const [path, body] of [
      ['beat', { epoch: 1, players: [], seconds: 6 }],
      ['rest', { epoch: 1 }],
      ['pass', { epoch: 1, to: inject('bob').id }],
    ] as const)
      expect((await a.call('POST', `/${id}/${path}`, body)).body.code, path).toBe('not_host');
    expect((await a.call('PUT', `/${id}/save?epoch=1`, randomBytes(10))).body.code).toBe('not_host');

    const got = await b.call('GET', `/${id}/save?epoch=2`);
    expect(save.equals(got.body)).toBe(true);
    expect((await a.join({ id })).body).toMatchObject({ role: 'guest', epoch: 2 });
    // Whoever has been in may keep a copy without hosting. To anybody else the world is not there.
    for (const who of [a, b]) expect(save.equals((await who.call('GET', `/${id}/save`)).body)).toBe(true);
    expect((await c.call('GET', `/${id}/save`)).body.code).toBe('not_found');
  });

  it('gives a world whose host fell silent to one of those who ask, and only to one', async () => {
    expect((await a.join({ id, lost: 2 })).body.role).toBe('wait');
    await db().query(
      `update hosted_world set "beatAt" = "beatAt" - interval '14 seconds', "leaseUntil" = "leaseUntil" - interval '14 seconds' where id = $1`,
      [id],
    );
    expect((await c.join({ code, password: 'coal' })).body.role).toBe('guest');
    const all = await Promise.all([a.join({ id, lost: 2 }), c.join({ id, lost: 2 })]);
    expect(all.filter((r) => r.body.role === 'host')).toHaveLength(1);
    const winner = all[0].body.role === 'host' ? a : c;
    const loser = winner === a ? c : a;
    expect((await loser.join({ id, lost: 2 })).body).toMatchObject({ role: 'guest', epoch: 3 });
    expect((await winner.call('POST', `/${id}/rest`, { epoch: 3 })).status).toBe(200);
  });

  it('will not open a save in a game that is too old for it', async () => {
    expect((await a.join({ id, format: 2 })).body.code).toBe('newer_save');
  });

  it('shuts somebody out at once, even as the host', async () => {
    const host = await c.join({ id });
    expect(host.body.role).toBe('host');
    expect((await b.call('POST', `/${id}/ban`, { userId: inject('carol').id, banned: true })).body.code).toBe(
      'not_found',
    );
    expect((await a.call('POST', `/${id}/ban`, { userId: inject('carol').id, banned: true })).status).toBe(200);
    const beat = { epoch: host.body.epoch, players: [inject('carol').id], seconds: 9 };
    expect((await c.call('POST', `/${id}/beat`, beat)).body.code).toBe('not_host');
    expect((await c.join({ code, password: 'coal' })).body.code).toBe('banned');
    expect((await c.call('GET', `/${id}/save`)).body.code).toBe('banned');
  });

  it('shuts out somebody who left first, and nobody who does not exist', async () => {
    const carol = inject('carol').id;
    expect((await a.call('POST', `/${id}/ban`, { userId: carol, banned: false })).status).toBe(200);
    expect((await c.call('POST', `/${id}/leave`)).status).toBe(200);
    expect((await a.call('POST', `/${id}/ban`, { userId: carol, banned: true })).status).toBe(200);
    expect((await c.join({ code, password: 'coal' })).body.code).toBe('banned');
    expect((await a.call('POST', `/${id}/ban`, { userId: 'nobody-at-all', banned: true })).body.code).toBe('not_found');
  });

  it('asks members for the new password, and forgets the old code', async () => {
    const changed = await a.call('PATCH', `/${id}`, { password: 'ore', newCode: true, visibility: 'public' });
    expect(changed.body.world.code).not.toBe(code);
    expect((await b.join({ id })).body.code).toBe('password_needed');
    expect((await b.call('GET', `/${id}/save`)).body.code).toBe('password_needed');
    expect((await b.join({ code, password: 'ore' })).body.code).toBe('not_found');
    ({ code } = changed.body.world);
    // On the website, where it answers with the world and nothing of where it runs.
    const entered = await bob().post('/api/worlds/enter', { code, password: 'ore' });
    expect(entered.body.world).toMatchObject({ id, member: true });
    const list = await b.call('GET', '?game=industrial-messiah&q=smoke');
    expect(list.body.worlds).toEqual([expect.objectContaining({ id, member: true })]);
  });

  it('goes back to an older save while nobody plays', async () => {
    const host = await a.join({ id });
    const { epoch } = host.body;
    await a.call('PUT', `/${id}/save?epoch=${epoch}`, Buffer.from('ruined'));
    const { saves } = (await a.call('GET', `/${id}/saves`)).body;
    expect(saves).toHaveLength(2);
    expect((await a.call('POST', `/${id}/restore`, { saveId: saves[1].id })).body.code).toBe('bad_input');
    await a.call('POST', `/${id}/rest`, { epoch });
    expect((await a.call('POST', `/${id}/restore`, { saveId: saves[1].id })).status).toBe(200);
    expect((await a.call('GET', `/${id}/save`)).body).toHaveLength(300_000);
    expect((await b.call('GET', `/${id}/saves`)).body.code).toBe('not_found');
  });

  it('has a page for its invite, and goes when its owner deletes it', async () => {
    const page = await fetch(`${BASE_URL}/join/${code}`, { headers: { accept: 'text/html' } });
    const html = await page.text();
    expect(page.status).toBe(200);
    expect(html).toContain('Smoke and steel');
    expect(html).not.toContain('192.168.1.5');
    expect(html).toContain('content="Join Smoke and steel in Industrial Messiah | RMH Studios"');
    const picture = html.match(/property="og:image" content="[^"]*?(\/api\/og\/world\/[^"]+)"/)?.[1] ?? '';
    const card = await fetch(BASE_URL + picture.replaceAll('&amp;', '&'));
    expect([card.status, card.headers.get('content-type')]).toEqual([200, 'image/png']);
    expect((await fetch(`${BASE_URL}/api/og/world/AAAA-AAAA`)).status).toBe(404);
    const old = await fetch(`${BASE_URL}/im/join/${code}`, { redirect: 'manual' });
    expect([old.status, old.headers.get('location')]).toEqual([301, `/join/${code}`]);
    expect((await b.call('DELETE', `/${id}`)).body.code).toBe('not_found');
    expect((await a.call('DELETE', `/${id}`)).status).toBe(200);
    expect((await a.call('GET', `/code/${code}`)).body.code).toBe('not_found');
  });
});
