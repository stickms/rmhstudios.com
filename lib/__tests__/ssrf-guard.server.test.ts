import { describe, it, expect, vi, beforeEach } from 'vitest';

// Controllable DNS + undici mocks so we can drive redirect chains and rebinding
// scenarios without real network. `safeFetch` resolves hostnames via
// node:dns/promises#lookup and issues requests via undici's fetch; we replace
// both. The Agent is a no-op whose only contract here is a `destroy()` method.
// vi.hoisted so the mock fns exist before the hoisted vi.mock factories run.
const { lookupMock, fetchMock, runtime } = vi.hoisted(() => ({
  runtime: { agentIsAStub: false },
  lookupMock: vi.fn<
    (
      host: string,
      opts: unknown,
    ) => Promise<
      {
        address: string;
        family: number;
      }[]
    >
  >(),
  fetchMock: vi.fn(),
}));
vi.mock('node:dns/promises', () => ({
  lookup: (host: string, opts: unknown) => lookupMock(host, opts),
}));
vi.mock('undici', () => ({
  Agent: class FakeAgent {
    destroy: unknown = runtime.agentIsAStub ? undefined : () => Promise.resolve();
  },
  fetch: (...args: unknown[]) => fetchMock(...args),
}));

import { safeFetch, isPrivateIp, SsrfError } from '@/lib/ssrf-guard.server';

/** Minimal stand-in for the undici Response shape safeFetch consumes. */
function res(init: { status: number; location?: string; body?: ReadableStream<Uint8Array> | null }) {
  const headers = new Headers();
  if (init.location) headers.set('location', init.location);
  return {
    status: init.status,
    statusText: '',
    headers,
    body: init.body ?? null,
  };
}

beforeEach(() => {
  lookupMock.mockReset();
  fetchMock.mockReset();
  runtime.agentIsAStub = false;
});

it('sends nothing on a runtime whose Agent cannot pin the address (Bun)', async () => {
  runtime.agentIsAStub = true;
  lookupMock.mockResolvedValue([{ address: '93.184.216.34', family: 4 }]);
  await expect(safeFetch('https://example.com/a.png')).rejects.toThrow(SsrfError);
  expect(fetchMock).not.toHaveBeenCalled();
});

describe('isPrivateIp', () => {
  it('flags loopback, private, link-local and metadata IPv4', () => {
    for (const ip of [
      '127.0.0.1',
      '10.0.0.5',
      '172.16.0.1',
      '172.31.255.255',
      '192.168.1.1',
      '169.254.169.254', // cloud metadata
      '100.64.0.1', // CGNAT
      '0.0.0.0',
      '224.0.0.1', // multicast
    ]) {
      expect(isPrivateIp(ip), ip).toBe(true);
    }
  });

  it('allows ordinary public IPv4', () => {
    for (const ip of ['93.184.216.34', '8.8.8.8', '1.1.1.1', '172.15.0.1', '172.32.0.1']) {
      expect(isPrivateIp(ip), ip).toBe(false);
    }
  });

  it('returns false for non-IP strings (hostnames are validated via DNS instead)', () => {
    // isPrivateIp only judges literal IPs; a string isIP() rejects is a
    // hostname, which safeFetch resolves + re-checks per record downstream.
    for (const s of ['999.1.1.1', 'example.com', 'not-an-ip', '']) {
      expect(isPrivateIp(s), s).toBe(false);
    }
  });

  it('flags IPv6 loopback, ULA, link-local and mapped-private', () => {
    for (const ip of [
      '::1',
      '::',
      'fc00::1',
      'fd12:3456::1',
      'fe80::1',
      'feba::1',
      '::ffff:127.0.0.1',
      '::ffff:10.0.0.1',
    ]) {
      expect(isPrivateIp(ip), ip).toBe(true);
    }
  });

  it('judges an IPv4 address carried inside IPv6 by that address, in hex or dotted form', () => {
    for (const ip of [
      '::ffff:7f00:1', // 127.0.0.1, hex notation
      '::ffff:a9fe:a9fe', // 169.254.169.254, the cloud metadata address
      '::ffff:a00:1', // 10.0.0.1
      '::ffff:c0a8:101', // 192.168.1.1
      '0:0:0:0:0:ffff:7f00:1', // uncompressed
      '::7f00:1', // v4-compatible loopback
      '::127.0.0.1',
      '64:ff9b::7f00:1', // NAT64 of 127.0.0.1
      '64:ff9b::a9fe:a9fe', // NAT64 of the metadata address
      '2002:7f00:1::', // 6to4 of 127.0.0.1
      '2002:a9fe:a9fe::1', // 6to4 of the metadata address
    ]) {
      expect(isPrivateIp(ip), ip).toBe(true);
    }
  });

  it('flags the other non-public IPv6 ranges', () => {
    for (const ip of [
      'fec0::1', // site-local
      'ff02::1', // multicast
      'ff00::', // multicast
      '2001::1', // Teredo
      '2001:db8::1', // documentation
      '100::1', // discard-only
      '64:ff9b:1::1', // local-use NAT64
      'fe80::1%eth0', // link-local with a zone id
    ]) {
      expect(isPrivateIp(ip), ip).toBe(true);
    }
  });

  it('allows public addresses carried inside IPv6 and ordinary public IPv6', () => {
    for (const ip of [
      '::ffff:5db8:d822', // 93.184.216.34, hex notation
      '64:ff9b::5db8:d822', // NAT64 of 93.184.216.34
      '2002:5db8:d822::1', // 6to4 of 93.184.216.34
      '2606:4700:4700::1111',
      '2a00:1450:4001:81b::200e',
      '2001:4860:4860::8888',
    ]) {
      expect(isPrivateIp(ip), ip).toBe(false);
    }
  });

  it('allows public IPv6 and public IPv4-mapped', () => {
    expect(isPrivateIp('2606:4700:4700::1111')).toBe(false);
    expect(isPrivateIp('::ffff:93.184.216.34')).toBe(false);
  });
});

describe('safeFetch — direct targets', () => {
  it('rejects an IP-literal metadata address before any fetch', async () => {
    await expect(
      safeFetch('http://169.254.169.254/latest/meta-data/', {
        allowedProtocols: ['http:'],
      }),
    ).rejects.toBeInstanceOf(SsrfError);
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('rejects a disallowed protocol', async () => {
    await expect(safeFetch('file:///etc/passwd')).rejects.toBeInstanceOf(SsrfError);
    expect(lookupMock).not.toHaveBeenCalled();
  });

  it('rejects a hostname that resolves to a private address (rebinding via DNS)', async () => {
    lookupMock.mockResolvedValue([
      {
        address: '10.1.2.3',
        family: 4,
      },
    ]);
    await expect(safeFetch('https://sneaky.example/')).rejects.toBeInstanceOf(SsrfError);
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('rejects when ANY resolved record is private (mixed A records)', async () => {
    lookupMock.mockResolvedValue([
      {
        address: '93.184.216.34',
        family: 4,
      },
      {
        address: '127.0.0.1',
        family: 4,
      },
    ]);
    await expect(safeFetch('https://mixed.example/')).rejects.toBeInstanceOf(SsrfError);
  });
});

describe('safeFetch — redirect re-validation', () => {
  it('re-validates a single redirect and blocks an internal Location', async () => {
    lookupMock.mockImplementation(async (host: string) => {
      if (host === 'ok.example')
        return [
          {
            address: '93.184.216.34',
            family: 4,
          },
        ];
      return [
        {
          address: '169.254.169.254',
          family: 4,
        },
      ]; // evil.internal → metadata
    });
    fetchMock.mockResolvedValueOnce(
      res({
        status: 302,
        location: 'http://evil.internal/x',
      }),
    );

    await expect(
      safeFetch('http://ok.example/', {
        allowedProtocols: ['http:'],
      }),
    ).rejects.toBeInstanceOf(SsrfError);
    // The first (public) hop WAS fetched; the internal redirect target was
    // caught by re-validating the Location before following it.
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('blocks an internal target at the end of a redirect chain', async () => {
    lookupMock.mockImplementation(async (host: string) => {
      if (host.endsWith('.internal'))
        return [
          {
            address: '10.0.0.9',
            family: 4,
          },
        ];
      return [
        {
          address: '93.184.216.34',
          family: 4,
        },
      ];
    });
    fetchMock
      .mockResolvedValueOnce(
        res({
          status: 302,
          location: 'https://b.public.example/',
        }),
      )
      .mockResolvedValueOnce(
        res({
          status: 302,
          location: 'https://c.internal/',
        }),
      );

    await expect(safeFetch('https://a.public.example/')).rejects.toBeInstanceOf(SsrfError);
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  it('caps the number of redirects followed', async () => {
    lookupMock.mockResolvedValue([
      {
        address: '93.184.216.34',
        family: 4,
      },
    ]);
    fetchMock.mockResolvedValue(
      res({
        status: 302,
        location: 'https://loop.example/next',
      }),
    );

    await expect(
      safeFetch('https://loop.example/', {
        maxRedirects: 2,
      }),
    ).rejects.toThrow(/too many redirects/i);
  });

  it('returns the response on a normal 200', async () => {
    lookupMock.mockResolvedValue([
      {
        address: '93.184.216.34',
        family: 4,
      },
    ]);
    fetchMock.mockResolvedValue(
      res({
        status: 200,
      }),
    );

    const out = await safeFetch('https://ok.example/');
    expect(out.status).toBe(200);
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });
});

describe('safeFetch — the timeout covers the body', () => {
  /** A body that sends one chunk and then nothing, erroring only when the request's signal aborts (as undici does). */
  function stallingBody(signal: AbortSignal): ReadableStream<Uint8Array> {
    return new ReadableStream<Uint8Array>({
      start(controller) {
        controller.enqueue(new Uint8Array([1]));
        signal.addEventListener('abort', () => controller.error(new DOMException('aborted', 'AbortError')), {
          once: true,
        });
      },
    });
  }

  beforeEach(() => {
    lookupMock.mockResolvedValue([{ address: '93.184.216.34', family: 4 }]);
  });

  it('aborts a body that trickles past the deadline after the headers arrived', async () => {
    fetchMock.mockImplementation(async (_url: string, init: { signal: AbortSignal }) =>
      res({ status: 200, body: stallingBody(init.signal) }),
    );
    const out = await safeFetch('https://slow.example/', { timeoutMs: 60 });
    const started = Date.now();
    await expect(out.arrayBuffer()).rejects.toThrow();
    expect(Date.now() - started).toBeLessThan(2_000);
  });

  it('disarms the deadline once the body has been read', async () => {
    let signal: AbortSignal | undefined;
    fetchMock.mockImplementation(async (_url: string, init: { signal: AbortSignal }) => {
      signal = init.signal;
      return res({
        status: 200,
        body: new ReadableStream<Uint8Array>({
          start(controller) {
            controller.enqueue(new Uint8Array([1, 2, 3]));
            controller.close();
          },
        }),
      });
    });
    const out = await safeFetch('https://fast.example/', { timeoutMs: 40 });
    expect(new Uint8Array(await out.arrayBuffer())).toEqual(new Uint8Array([1, 2, 3]));
    await new Promise((r) => setTimeout(r, 80));
    expect(signal?.aborted).toBe(false);
  });

  it('forwards a caller abort to a body still being read', async () => {
    fetchMock.mockImplementation(async (_url: string, init: { signal: AbortSignal }) =>
      res({ status: 200, body: stallingBody(init.signal) }),
    );
    const caller = new AbortController();
    const out = await safeFetch('https://slow.example/', { timeoutMs: 60_000, signal: caller.signal });
    const reading = out.arrayBuffer();
    caller.abort();
    await expect(reading).rejects.toThrow();
  });
});
