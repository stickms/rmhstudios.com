/** Real Socket.IO clients on a real server: the multiplayer path, without the site's sign-in. */
import { createServer, type Server as HttpServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { Server } from 'socket.io';
import { io as connect, type Socket } from 'socket.io-client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { MAX_CREW } from '../../engine/config';
import type { DiverSnap, Snapshot } from '../../engine/types';
import { C2S, S2C, type CrewRow, type JoinReply, type JoinRequest } from '../../net/protocol';
import { handleKeelsongDisconnect, registerKeelsongHandlers, resetKeelsong } from '../handlers';

let http: HttpServer;
let hub: Server;
let port = 0;
const open: Client[] = [];
const wait = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));

class Client {
  snap!: Snapshot;
  id = '';
  code = '';
  constructor(readonly socket: Socket) {
    socket.on(S2C.SNAP, (s: Snapshot) => (this.snap = s));
  }
  async join(req: JoinRequest = {}): Promise<JoinReply> {
    const r = (await this.socket.emitWithAck(C2S.JOIN, req)) as JoinReply;
    if (r.ok) Object.assign(this, { id: r.id, code: r.code, snap: r.snap });
    return r;
  }
  get me(): DiverSnap {
    return this.snap.divers.find((d) => d.id === this.id)!;
  }
  move(x: number, z: number): void {
    const { y, yaw, pitch, roll } = this.me;
    this.socket.emit(C2S.POSE, { x, y, z, yaw, pitch, roll, cut: false });
  }
}
const client = (): Client => {
  const c = new Client(connect(`http://localhost:${port}`, { transports: ['websocket'], forceNew: true }));
  open.push(c);
  return c;
};
async function until(ok: () => boolean, ms = 3000): Promise<void> {
  for (const end = Date.now() + ms; !ok(); await wait(15)) if (Date.now() > end) throw new Error('timed out');
}

beforeEach(async () => {
  http = createServer();
  hub = new Server(http);
  hub.on('connection', (s) => {
    registerKeelsongHandlers(hub, s);
    s.on('disconnect', () => handleKeelsongDisconnect(hub, s));
  });
  await new Promise<void>((r) => http.listen(0, r));
  port = (http.address() as AddressInfo).port;
});
afterEach(async () => {
  open.splice(0).forEach((c) => c.socket.disconnect());
  resetKeelsong();
  await hub.close();
});

describe('a crew on the hub', () => {
  it('puts two players in one world, and one sees the other move', async () => {
    const [a, b] = [client(), client()];
    await a.join({ name: 'Ada' });
    await b.join({ name: 'Bo' });
    expect(b.code).toBe(a.code);
    await until(() => a.snap.divers.length === 2);
    const { x, z } = a.me;
    for (let i = 1; i <= 12; i++) {
      a.move(x + i * 0.4, z);
      await wait(66);
    }
    await until(() => b.snap.divers.find((d) => d.id === a.id)!.x > x + 4);
    expect(b.snap.divers.map((d) => d.name).sort()).toEqual(['Ada', 'Bo']);
  });

  it('seats two in a moth and hands over the controls when the pilot drops', async () => {
    const [a, b] = [client(), client()];
    await a.join();
    await b.join();
    const board = async (c: Client): Promise<void> => {
      const m = c.snap.moths[0]!;
      for (let i = 0; i < 90; i++) {
        const [dx, dz] = [m.x - c.me.x, m.z - c.me.z];
        const d = Math.hypot(dx, dz);
        if (d < 5) break;
        c.move(c.me.x + (dx / d) * 0.6, c.me.z + (dz / d) * 0.6);
        await wait(70);
      }
      c.socket.emit(C2S.ACT, { a: 'use' });
    };
    await board(a);
    await until(() => a.me.st === 'pilot');
    await board(b);
    await until(() => b.me.st === 'rider');
    a.socket.disconnect();
    await until(() => b.me.st === 'pilot');
  }, 15_000);

  it('keeps private crews off the list and reachable by code', async () => {
    const [a, b, c] = [client(), client(), client()];
    await a.join({ hidden: true });
    expect((await b.socket.emitWithAck(C2S.LIST)) as CrewRow[]).toEqual([]);
    await b.join();
    expect(b.code).not.toBe(a.code);
    expect(await c.join({ code: a.code.toLowerCase() })).toMatchObject({ ok: true, code: a.code });
    expect(await b.join({ code: 'ZZZZZZ' })).toEqual({ ok: false, why: 'missing' });
  });

  it('turns away a ninth diver', async () => {
    const first = client();
    await first.join();
    for (let i = 1; i < MAX_CREW; i++) expect((await client().join({ code: first.code })).ok).toBe(true);
    expect(await client().join({ code: first.code })).toEqual({ ok: false, why: 'full' });
  });

  it('ignores malformed messages and refuses a teleport', async () => {
    const a = client();
    await a.join();
    const { x, z, warp } = a.me;
    for (const junk of [null, 'x', { x: 'a' }]) a.socket.emit(C2S.POSE, junk);
    a.socket.emit(C2S.ACT, { a: 'buy', id: 'everything' });
    a.move(x + 500, z);
    await until(() => a.me.warp > warp);
    expect(a.me.x).toBeCloseTo(x);
  });
});
