/**
 * Outbound TLS from this runtime offers a post-quantum hybrid key exchange (X25519MLKEM768) by default.
 *
 * Every outbound HTTPS call the site makes (Stripe, Discord, R2, the AI provider, OAuth token exchanges, web push)
 * uses the runtime's defaults: nothing sets `ecdhCurve`. Node leaves the group list to its bundled OpenSSL, whose 3.5+
 * default sends an X25519MLKEM768 key share first, and Bun's BoringSSL sends one too. A runtime downgrade (an older
 * Node, a Node built against a system OpenSSL without ML-KEM) or a global override would silently drop that, so this
 * reads the key shares out of the first message a client sends to a loopback socket. Nothing answers it, so there is no
 * certificate and no network. docs/security/post-quantum.md.
 */
import { createServer, type AddressInfo } from 'node:net';
import tls from 'node:tls';
import { describe, expect, it } from 'vitest';

const X25519MLKEM768 = 0x11ec;
const X25519 = 0x001d;
const KEY_SHARE = 0x0033;

/** The groups a ClientHello (RFC 8446 §4.1.2, inside its first record) carries a key share for, in its order. */
function keyShares(hello: Buffer): number[] {
  let at = 5 + 4 + 2 + 32; // record header, handshake header, version, random
  at += 1 + hello.readUInt8(at); // session id
  at += 2 + hello.readUInt16BE(at); // cipher suites
  at += 1 + hello.readUInt8(at); // compression methods
  const end = at + 2 + hello.readUInt16BE(at);
  for (at += 2; at < end; at += 4 + hello.readUInt16BE(at + 2)) {
    if (hello.readUInt16BE(at) !== KEY_SHARE) continue;
    const groups: number[] = [];
    const last = at + 6 + hello.readUInt16BE(at + 4);
    for (let share = at + 6; share < last; share += 4 + hello.readUInt16BE(share + 2))
      groups.push(hello.readUInt16BE(share));
    // GREASE (RFC 8701): reserved values 0x?a?a a client may add to keep servers tolerant.
    return groups.filter((group) => (group & 0x0f0f) !== 0x0a0a);
  }
  return [];
}

/** What a client sends first, taken off the wire. */
function firstMessage(connect: (port: number) => void): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    const parts: Buffer[] = [];
    const server = createServer((socket) => {
      socket.on('error', () => {});
      socket.on('data', (part: Buffer) => {
        parts.push(part);
        const all = Buffer.concat(parts);
        if (all.length < 5 || all.length < 5 + all.readUInt16BE(3)) return;
        socket.destroy();
        server.close();
        resolve(all);
      });
    });
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => connect((server.address() as AddressInfo).port));
  });
}

const tlsClient = (options: tls.ConnectionOptions = {}) =>
  firstMessage((port) => tls.connect({ host: '127.0.0.1', port, ...options }).on('error', () => {}));

function opensslAtLeast(version: string, major: number, minor: number): boolean {
  const m = /^(\d+)\.(\d+)/.exec(version);
  const [a, b] = m ? [Number(m[1]), Number(m[2])] : [0, 0];
  return a > major || (a === major && b >= minor);
}

describe('post-quantum TLS defaults', () => {
  it('sends an X25519MLKEM768 key share first with default client options', async () => {
    expect(keyShares(await tlsClient())[0]).toBe(X25519MLKEM768);
  });

  it('does so for fetch', async () => {
    const hello = await firstMessage((port) => void fetch(`https://127.0.0.1:${port}/`).then(null, () => null));
    expect(keyShares(hello)[0]).toBe(X25519MLKEM768);
  });

  it('is measuring the client: one pinned to X25519 sends only that', async () => {
    expect(keyShares(await tlsClient({ ecdhCurve: 'X25519' }))).toEqual([X25519]);
  });

  it('leaves the group list to the library, which on Node has ML-KEM (OpenSSL 3.5 or later)', () => {
    expect(tls.DEFAULT_MAX_VERSION).toBe('TLSv1.3');
    if (process.versions.bun) return;
    expect(opensslAtLeast(process.versions.openssl, 3, 5), `OpenSSL ${process.versions.openssl}`).toBe(true);
    expect(tls.DEFAULT_ECDH_CURVE).toBe('auto');
  });
});
