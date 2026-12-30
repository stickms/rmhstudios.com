import { createHmac } from 'node:crypto';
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

  it('derives the key from the secret of the site, as deploy.sh does', () => {
    vi.stubEnv('CROSSING_SECRET', '');
    vi.stubEnv('CROSSING_HOST', 'play.example.com');
    vi.stubEnv('BETTER_AUTH_SECRET', 'fixture-auth-secret');
    const token = crossingFor({ id: 'world', epoch: 7 }, 'someone', 'guest', 0)?.token ?? '';
    // printf 'rmhstudios crossing v1' | openssl dgst -sha256 -hmac fixture-auth-secret -r
    // lib/__tests__/deploy-orchestration/crossing-service.test.ts holds deploy.sh to the same key.
    const key = '4ac117960ccb122b5fea61466ffc692c90bb1effc33db811e3ae429bae3200de';
    expect(token.split('.')[1]).toBe(createHmac('sha256', key).update(token.split('.')[0]!).digest('base64url'));
  });

  it('is null where none is set up', () => {
    vi.stubEnv('CROSSING_SECRET', 'a secret of at least thirty-two letters');
    vi.stubEnv('CROSSING_HOST', '');
    expect(crossingFor({ id: 'world', epoch: 7 }, 'someone', 'guest', 0)).toBeNull();
  });
});
