/**
 * Outbound TLS from this Node runtime offers a post-quantum hybrid key exchange (X25519MLKEM768) by default.
 *
 * Every outbound HTTPS call the site makes (Stripe, Discord, R2, the AI provider, OAuth token exchanges, web push)
 * uses Node's defaults: nothing sets `ecdhCurve`, and Node leaves the group list to its bundled OpenSSL, whose 3.5+
 * default sends an X25519MLKEM768 key share first. A runtime downgrade (an older Node, a Node built against a system
 * OpenSSL without ML-KEM) or a global override would silently drop that, so this pins it with a loopback TLS 1.3
 * handshake. TLS-PSK keeps it offline and certificate-free. docs/security/post-quantum.md.
 */
import type { AddressInfo } from 'node:net';
import tls from 'node:tls';
import { describe, expect, it } from 'vitest';

const PSK = Buffer.alloc(32, 7);
const CIPHERS = 'TLS_AES_128_GCM_SHA256';

/** Handshake over loopback: the server accepts PQ and classical groups; the client is whatever `clientOpts` leaves. */
function negotiatedGroup(clientOpts: tls.ConnectionOptions = {}): Promise<string | undefined> {
  return new Promise((resolve, reject) => {
    const server = tls.createServer(
      {
        minVersion: 'TLSv1.3',
        ciphers: CIPHERS,
        ecdhCurve: 'X25519MLKEM768:X25519:P-256',
        pskCallback: (_socket, identity) => (identity === 'pq-probe' ? PSK : null),
      },
      (socket) => socket.end(),
    );
    server.on('tlsClientError', reject);
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address() as AddressInfo;
      const client = tls.connect({
        host: '127.0.0.1',
        port,
        minVersion: 'TLSv1.3',
        ciphers: CIPHERS,
        checkServerIdentity: () => undefined,
        pskCallback: () => ({ psk: PSK, identity: 'pq-probe' }),
        ...clientOpts,
      });
      client.on('secureConnect', () => {
        const info = client.getEphemeralKeyInfo() as { name?: string } | null;
        client.destroy();
        server.close();
        resolve(info?.name);
      });
      client.on('error', (e) => {
        server.close();
        reject(e);
      });
    });
  });
}

function opensslAtLeast(version: string, major: number, minor: number): boolean {
  const m = /^(\d+)\.(\d+)/.exec(version);
  if (!m) return false;
  const [a, b] = [Number(m[1]), Number(m[2])];
  return a > major || (a === major && b >= minor);
}

describe('post-quantum TLS defaults', () => {
  it('runs on an OpenSSL with ML-KEM (3.5 or later) and leaves the group list to it', () => {
    expect(opensslAtLeast(process.versions.openssl, 3, 5), `OpenSSL ${process.versions.openssl}`).toBe(true);
    expect(tls.DEFAULT_ECDH_CURVE).toBe('auto');
    expect(tls.DEFAULT_MAX_VERSION).toBe('TLSv1.3');
  });

  it('negotiates X25519MLKEM768 with default client options', async () => {
    expect(await negotiatedGroup()).toBe('X25519MLKEM768');
  });

  it('is measuring the client: a client pinned to X25519 negotiates X25519', async () => {
    expect(await negotiatedGroup({ ecdhCurve: 'X25519' })).toBe('X25519');
  });
});
