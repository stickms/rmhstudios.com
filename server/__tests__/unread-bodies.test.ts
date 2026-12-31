import http from 'node:http';
import type { AddressInfo } from 'node:net';
import { Readable } from 'node:stream';
import { afterAll, beforeAll, expect, it } from 'vitest';
import unreadBodies from '../nitro/unread-bodies';

// As the server's adapter has it: the body is begun as a web stream, and nobody reads it to its end.
const server = http.createServer(async (request, response) => {
  if (request.method === 'POST') await Readable.toWeb(request).getReader().read();
  response.end('answered');
});

beforeAll(async () => {
  unreadBodies();
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
});
afterAll(() => {
  server.closeAllConnections();
  server.close();
});

it('answers the next request on a connection whose last body was not read', async () => {
  const agent = new http.Agent({ keepAlive: true, maxSockets: 1 });
  const { port } = server.address() as AddressInfo;
  const ask = (method: string, body = '') =>
    new Promise<number>((done, fail) => {
      const headers = { 'content-length': String(body.length) };
      const request = http.request({ port, host: '127.0.0.1', method, agent, headers, timeout: 3000 }, (response) => {
        response.resume();
        response.on('end', () => done(response.statusCode!));
      });
      request.on('timeout', () => request.destroy(new Error('nobody answered')));
      request.on('error', fail);
      request.end(body);
    });
  expect(await ask('POST', 'y'.repeat(1_000_000))).toBe(200);
  expect(await ask('GET')).toBe(200);
});
