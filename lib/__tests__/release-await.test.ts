import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { awaitRelease, publishPhase, RELEASE_POLL_MS } from '../../.github/scripts/release-webhook.mjs';

describe('awaitRelease (post-deploy verification waits for the host)', () => {
  it('asks the host every 3 s by default, so the run ends within seconds of the release', async () => {
    expect(RELEASE_POLL_MS).toBe(3_000);
    const waits: number[] = [];
    const realSetTimeout = globalThis.setTimeout;
    const phases = ['queued', 'success'];
    // Record the poll interval without waiting it out.
    const fake = ((fn: () => void, ms?: number) => {
      if (ms === RELEASE_POLL_MS) waits.push(ms);
      return realSetTimeout(fn, 0);
    }) as typeof setTimeout;
    globalThis.setTimeout = fake;
    try {
      const state = await awaitRelease('release-1-1', {
        request: async () => ({ status: 200, text: JSON.stringify({ phase: phases.shift(), events: [] }) }),
      });
      expect(state.phase).toBe('success');
    } finally {
      globalThis.setTimeout = realSetTimeout;
    }
    expect(waits).toEqual([RELEASE_POLL_MS]);
  });

  it('polls through in-flight phases and returns the terminal state', async () => {
    const phases = ['queued', 'pulled', 'success'];
    const state = await awaitRelease('release-1-1', {
      pollMs: 1,
      request: async () => ({
        status: 200,
        text: JSON.stringify({
          phase: phases.shift(),
          events: [],
        }),
      }),
    });
    expect(state.phase).toBe('success');
  });
  it('keeps polling while the listener has not journaled the release yet', async () => {
    let calls = 0;
    const state = await awaitRelease('release-1-1', {
      pollMs: 1,
      request: async () =>
        ++calls < 3
          ? {
              status: 404,
              text: '',
            }
          : {
              status: 200,
              text: JSON.stringify({
                phase: 'rolledback',
                events: [],
              }),
            },
    });
    expect(state.phase).toBe('rolledback');
  });
  it('fails loudly on a listener too old to answer with JSON', async () => {
    await expect(
      awaitRelease('release-1-1', {
        pollMs: 1,
        request: async () => ({
          status: 200,
          text: 'ok',
        }),
      }),
    ).rejects.toThrow('Listener must be upgraded');
  });
});

describe('publishPhase (the workflow reads the host\'s final phase)', () => {
  it('writes the phase as a step output, so a superseded release is not reported as a deploy', () => {
    const dir = mkdtempSync(join(tmpdir(), 'phase-'));
    try {
      const output = join(dir, 'output');
      publishPhase({ phase: 'superseded' }, output);
      publishPhase({ phase: 'rolledback' }, output);
      expect(readFileSync(output, 'utf8')).toBe('phase=superseded\nphase=rolledback\n');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('does nothing outside Actions', () => {
    expect(() => publishPhase({ phase: 'success' }, undefined)).not.toThrow();
  });
});
