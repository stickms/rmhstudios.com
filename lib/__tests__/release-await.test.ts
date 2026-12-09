import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { awaitBake, awaitRelease, publishPhase, RELEASE_POLL_MS, releaseSummary } from '../../.github/scripts/release-webhook.mjs';

// awaitRelease and awaitBake default summaryFile to GITHUB_STEP_SUMMARY. Clear it so a CI run of this suite
// never appends to the test job's own step summary; tests that check the summary pass a temp file.
beforeEach(() => {
  vi.stubEnv('GITHUB_STEP_SUMMARY', '');
});
afterEach(() => {
  vi.unstubAllEnvs();
});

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
  it.each(['bake-rolledback', 'bake-rollback-failed'])(
    'stops at %s, which a poll can see without ever seeing the success before it',
    async (phase) => {
      const phases = ['traffic-moved', phase];
      const state = await awaitRelease('release-1-1', {
        pollMs: 1,
        timeoutMs: 1_000,
        request: async () => ({ status: 200, text: JSON.stringify({ phase: phases.shift() ?? phase, events: [] }) }),
      });
      expect(state.phase).toBe(phase);
    },
  );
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
      expect(readFileSync(output, 'utf8')).toBe('phase=superseded\nbake=\nphase=rolledback\nbake=\n');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('writes the bake field too, so the workflow can say the bake is still running, and only a plain word of it', () => {
    const dir = mkdtempSync(join(tmpdir(), 'phase-'));
    try {
      const output = join(dir, 'output');
      publishPhase({ phase: 'success', bake: 'running' }, output);
      publishPhase({ phase: 'success', bake: 'passed\nphase=fail' }, output);
      expect(readFileSync(output, 'utf8')).toBe('phase=success\nbake=running\nphase=success\nbake=\n');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('does nothing outside Actions', () => {
    expect(() => publishPhase({ phase: 'success' }, undefined)).not.toThrow();
  });
});

describe('awaitBake (the web bake that runs on after the host validated the release)', () => {
  const answers = (states: object[]) => {
    const last = states.at(-1);
    return async () => ({ status: 200, text: JSON.stringify(states.shift() ?? last) });
  };
  it('polls while the journal says the bake still runs, and returns its end', async () => {
    const state = await awaitBake('release-1-1', {
      pollMs: 1,
      request: answers([
        { phase: 'success', bake: 'running', events: [] },
        { phase: 'success', bake: 'running', events: [] },
        { phase: 'success', bake: 'passed', events: [] },
      ]),
    });
    expect(state).toMatchObject({ phase: 'success', bake: 'passed' });
  });
  it('returns the post-validated rollback phase', async () => {
    const state = await awaitBake('release-1-1', {
      pollMs: 1,
      request: answers([
        { phase: 'success', bake: 'running', events: [] },
        { phase: 'bake-rolledback', bake: 'rolledback', events: [] },
      ]),
    });
    expect(state.phase).toBe('bake-rolledback');
  });
  it('returns at once when no bake outlived the success (or the host predates the field)', async () => {
    let calls = 0;
    const state = await awaitBake('release-1-1', {
      pollMs: 1,
      request: async () => {
        calls += 1;
        return { status: 200, text: JSON.stringify({ phase: 'success', events: [] }) };
      },
    });
    expect(state.phase).toBe('success');
    expect(calls).toBe(1);
  });
  it('gives up after its timeout while the bake still runs', async () => {
    await expect(
      awaitBake('release-1-1', {
        pollMs: 1,
        timeoutMs: 20,
        request: answers([{ phase: 'success', bake: 'running', events: [] }]),
      }),
    ).rejects.toThrow('did not end');
  });
});

describe('what the release wait prints and leaves in the step summary', () => {
  const at = Date.UTC(2026, 11, 9, 8, 30, 0);
  const ended = {
    phase: 'success',
    requestedAt: at,
    events: [
      { phase: 'queued', at },
      { phase: 'success', at: at + 40_000 },
    ],
    steps: [
      { name: 'pull', seconds: 12, at: at + 14_000 },
      { name: 'migrate-check', seconds: 3, at: at + 18_000 },
    ],
  };
  const inDir = (fn: (summary: string) => Promise<void> | void) => async () => {
    const dir = mkdtempSync(join(tmpdir(), 'summary-'));
    try {
      await fn(join(dir, 'summary.md'));
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  };

  it('logs a phase once when it changes, not on every poll', async () => {
    const phases = ['queued', 'queued', 'queued', 'pulled', 'pulled', 'success'];
    const lines: string[] = [];
    await awaitRelease('release-1-1', {
      pollMs: 1,
      summaryFile: '',
      log: (line: string) => lines.push(line),
      request: async () => ({ status: 200, text: JSON.stringify({ phase: phases.shift(), events: [] }) }),
    });
    expect(lines.map((line) => line.replace(/ \(\+\d+s\)$/, ''))).toEqual([
      'Release release-1-1: queued',
      'Release release-1-1: pulled',
      'Release release-1-1: success',
    ]);
  });

  it(
    'writes the phases and the host steps as tables when the release ends',
    inDir(async (summary) => {
      await awaitRelease('release-1-1', {
        pollMs: 1,
        summaryFile: summary,
        log: () => {},
        request: async () => ({ status: 200, text: JSON.stringify(ended) }),
      });
      const text = readFileSync(summary, 'utf8');
      expect(text).toContain('### Release release-1-1');
      expect(text).toContain('| success | 2026-12-09T08:30:40.000Z |');
      expect(text).toContain('| Step | Seconds | Ended (s after request) | Ended (UTC) |');
      expect(text).toContain('| pull | 12 | +14 | 2026-12-09T08:30:14.000Z |');
      expect(text).toContain('| migrate-check | 3 | +18 | 2026-12-09T08:30:18.000Z |');
    }),
  );

  it(
    'writes the summary once, at the end, however many polls came before',
    inDir(async (summary) => {
      const phases = ['queued', 'pulled', 'success'];
      await awaitRelease('release-1-1', {
        pollMs: 1,
        summaryFile: summary,
        log: () => {},
        request: async () => ({ status: 200, text: JSON.stringify({ ...ended, phase: phases.shift() }) }),
      });
      expect(readFileSync(summary, 'utf8').match(/### Release/g)).toHaveLength(1);
    }),
  );

  it('leaves the steps table out for a journal without steps, and keeps journal text out of the markdown', () => {
    expect(releaseSummary('release-1-1', { phase: 'fail', events: [{ phase: 'fail', at }] })).not.toContain('Steps on the host');
    const text = releaseSummary('release-1-1', {
      phase: 'fail',
      events: [],
      steps: [
        { name: 'x | <img src=y>\n| injected |', seconds: 1, at },
        { name: 'no-seconds', seconds: 'NaN', at },
      ],
    });
    expect(text).not.toContain('<img');
    expect(text).not.toContain('\n| injected');
    expect(text).not.toContain('no-seconds');
    // One row, whatever the name held: four cells and no line of its own for the injected text.
    const rows = text.slice(text.indexOf('| --- | --: |')).trim().split('\n').slice(1);
    expect(rows).toHaveLength(1);
    expect(rows[0]!.split('|')).toHaveLength(6);
  });

  it(
    'logs the running bake once, then its end, and adds the end to the summary',
    inDir(async (summary) => {
      const states = [
        { phase: 'success', bake: 'running', events: [] },
        { phase: 'success', bake: 'running', events: [] },
        { phase: 'success', bake: 'running', events: [] },
        { phase: 'success', bake: 'passed', bakeEndedAt: at, events: [] },
      ];
      const lines: string[] = [];
      await awaitBake('release-1-1', {
        pollMs: 1,
        summaryFile: summary,
        log: (line: string) => lines.push(line),
        request: async () => ({ status: 200, text: JSON.stringify(states.shift()) }),
      });
      expect(lines.map((line) => line.replace(/ \(\+\d+s\)$/, ''))).toEqual([
        'Release release-1-1: success, bake still running',
        'Release release-1-1: success, bake passed',
      ]);
      expect(readFileSync(summary, 'utf8')).toBe('\nWeb bake of release-1-1: passed at 2026-12-09T08:30:00.000Z (phase success).\n');
    }),
  );
});
