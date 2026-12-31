/** Multiplayer: the World runs on the games hub (`features/keelsong/server`). */
import { sessionAuthClient } from '@/lib/auth-session-client';
import { orFallback } from '@/lib/errors/settle';
import { createRealtimeClient, type RealtimeClient } from '@/lib/shared/realtime/client';
import type { Action, PoseInput, Snapshot } from '../engine/types';
import type { Driver, DriverSink } from './driver';
import { C2S, S2C, type JoinReply, type JoinRequest } from './protocol';

export class JoinError extends Error {
  constructor(readonly why: 'full' | 'missing' | 'busy' | 'bad' | 'offline' | 'outdated') {
    super(why);
  }
}

const JOIN_TIMEOUT_MS = 9000;

class HubDriver implements Driver {
  id = '';
  code = '';
  client!: RealtimeClient;

  pose(p: PoseInput): void {
    this.client.socket.volatile.emit(C2S.POSE, p);
  }
  act(a: Action): void {
    this.client.emit(C2S.ACT, a);
  }
  update(): void {}
  close(): void {
    this.client.emit(C2S.LEAVE);
    this.client.destroy();
  }
}

/** Join a crew. Resolves once the hub has seated this diver and sent the first picture of the world. */
export function joinCrew(req: JoinRequest, sink: DriverSink): Promise<Driver> {
  return new Promise((resolve, reject) => {
    const driver = new HubDriver();
    let settled = false;
    const fail = (why: JoinError['why']): void => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      driver.client?.destroy();
      reject(new JoinError(why));
    };
    const timeout = setTimeout(() => fail('offline'), JOIN_TIMEOUT_MS);

    driver.client = createRealtimeClient({
      name: 'Keelsong',
      url: import.meta.env.VITE_SOCKET_URL,
      path: '/socket/',
      // Soft auth: a signed-in player brings their name, a guest plays under the one they typed.
      auth: async () => {
        const session = await orFallback(sessionAuthClient.getSession(), null, { source: 'keelsong:session' });
        return { token: session?.data?.session?.token };
      },
      onProtocolOutdated: () => {
        sink.link('outdated');
        fail('outdated');
      },
      onStatus: (status) => {
        if (!settled) return;
        if (status !== 'connected') sink.link('lost');
      },
      onConnect: (socket) => {
        // A reconnect is a new socket id, so the seat is taken again under the same code.
        socket.emit(C2S.JOIN, { ...req, code: driver.code || req.code }, (r: JoinReply) => {
          if (!r.ok) {
            // The hub began anew and the crew's world is not in it: nothing to wait for.
            if (settled) sink.link(r.why === 'missing' ? 'gone' : 'lost');
            return fail(r.why);
          }
          driver.id = r.id;
          driver.code = r.code;
          sink.snapshot(r.snap);
          sink.link('live');
          if (!settled) {
            settled = true;
            clearTimeout(timeout);
            resolve(driver);
          }
        });
      },
      bind: (socket) => {
        socket.on(S2C.SNAP, (s: Snapshot) => {
          if (driver.id) sink.snapshot(s);
        });
      },
    });
  });
}
