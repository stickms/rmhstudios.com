// Nitro startup plugin: throw away what a handler did not read of a request's body.
//
// A handler may answer before it has read the body: a 401 to whoever is not signed in, a 413, a 503. Node drops the
// rest itself only when nobody has begun to read, and the server's adapter always has. The rest then stayed in the
// socket, and the next request on that connection waited behind it for minutes. Behind a proxy that keeps its
// connections (Apache, the Rust web server) that next request is another visitor's.
import { subscribe } from 'node:diagnostics_channel';
import type { IncomingMessage } from 'node:http';

export function discardUnreadBody(request: IncomingMessage): void {
  if (request.complete || request.destroyed) return;
  // The adapter's own listener stops the stream again as soon as its buffer is full.
  request.removeAllListeners('data');
  request.on('data', () => {});
  request.resume();
}

export default function unreadBodiesPlugin(): void {
  subscribe('http.server.response.finish', (message) => {
    discardUnreadBody((message as { request: IncomingMessage }).request);
  });
}
