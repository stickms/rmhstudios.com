import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { crossingFor } from '../tickets.server';

afterEach(() => vi.unstubAllEnvs());

describe('crossingFor', () => {
  it('signs what the crossing reads', () => {
    vi.stubEnv('CROSSING_SECRET', 'a secret of at least thirty-two letters');
    vi.stubEnv('CROSSING_HOST', 'play.example.com');
    vi.stubEnv('CROSSING_PORT', '');
    // The Rust side reads the same file in its own test (web-rs/crates/crossing/src/packet.rs).
    const token = readFileSync(join(import.meta.dirname, '../../../web-rs/crates/crossing/src/token.txt'), 'utf8');
    expect(crossingFor({ id: 'world', epoch: 7 }, 'someone', 'guest', 1_800_000_000_000)).toEqual({
      host: 'play.example.com',
      port: 24600,
      token: token.trim(),
    });
  });

  it('is null where none is set up', () => {
    vi.stubEnv('CROSSING_SECRET', '');
    expect(crossingFor({ id: 'world', epoch: 7 }, 'someone', 'guest', 0)).toBeNull();
  });
});
