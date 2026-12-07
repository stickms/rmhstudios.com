import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { GifInput, SolveInput, WorkerEvent, WorkerRequest } from '../types';

class FakeWorker {
  static instances: FakeWorker[] = [];
  posted: WorkerRequest[] = [];
  terminated = 0;
  onmessage: ((event: { data: WorkerEvent }) => void) | null = null;
  onerror: ((event: { message: string }) => void) | null = null;
  onmessageerror: (() => void) | null = null;

  constructor() {
    FakeWorker.instances.push(this);
  }

  postMessage(message: WorkerRequest): void {
    this.posted.push(message);
  }

  terminate(): void {
    this.terminated++;
  }

  deliver(event: WorkerEvent): void {
    this.onmessage?.({ data: event });
  }

  requests<T extends WorkerRequest['type']>(type: T): Array<Extract<WorkerRequest, { type: T }>> {
    return this.posted.filter((r): r is Extract<WorkerRequest, { type: T }> => r.type === type);
  }
}

const solveInput = (algorithm: SolveInput['algorithm']): SolveInput => ({
  side: 2,
  source: new Uint8Array(12),
  target: new Uint8Array(12),
  weights: new Uint8Array(4),
  proximity: 1,
  algorithm,
  swapsPerPixel: 1,
  preview: false,
});

const gifInput: GifInput = { side: 2, source: new Uint8Array(12), assignments: new Uint32Array(4), reverse: false };

const solved = (job: number): WorkerEvent => ({
  type: 'solved',
  job,
  assignments: new Uint32Array(4),
  iterations: 1,
  ms: 1,
  deadlineHit: false,
});

const flush = async () => {
  for (let i = 0; i < 5; i++) await Promise.resolve();
};

/** A fresh client module and its fake worker, already past `ready`. */
async function setup() {
  vi.resetModules();
  vi.doMock('../core-loader', () => ({ loadCoreModule: async () => ({}) }));
  const { getMjifyClient } = await import('../client');
  const pending = getMjifyClient();
  await flush();
  const worker = FakeWorker.instances.at(-1)!;
  worker.deliver({ type: 'ready' });
  const client = await pending;
  return { client, worker };
}

beforeEach(() => {
  FakeWorker.instances = [];
  vi.stubGlobal('Worker', FakeWorker);
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.doUnmock('../core-loader');
});

describe('the MJify client', () => {
  it('cancelling an unsent optimal solve does not terminate the worker', async () => {
    const { client, worker } = await setup();
    const first = client.solve(solveInput('optimal'));
    first.cancel();
    await expect(first.result).resolves.toBeNull();
    expect(worker.terminated).toBe(0);
    await flush();
    expect(worker.requests('solve')).toHaveLength(0);

    const second = client.solve(solveInput('fast'));
    await flush();
    const [request] = worker.requests('solve');
    expect(request).toBeDefined();
    worker.deliver(solved(request!.job));
    await expect(second.result).resolves.toMatchObject({ iterations: 1 });
  });

  it('cancelling a sent optimal solve terminates the worker and resolves null', async () => {
    const { client, worker } = await setup();
    const job = client.solve(solveInput('optimal'));
    await flush();
    expect(worker.requests('solve')).toHaveLength(1);
    job.cancel();
    await expect(job.result).resolves.toBeNull();
    expect(worker.terminated).toBe(1);
  });

  it('a cancelled fast solve resolves null even if the worker then reports solved', async () => {
    const { client, worker } = await setup();
    const job = client.solve(solveInput('fast'));
    await flush();
    const id = worker.requests('solve')[0]!.job;
    job.cancel();
    expect(worker.requests('cancel')).toEqual([{ type: 'cancel', job: id }]);
    worker.deliver(solved(id));
    await expect(job.result).resolves.toBeNull();
    expect(worker.terminated).toBe(0);
  });

  it('a cancelled job resolves null even if the worker then reports an error', async () => {
    const { client, worker } = await setup();
    const job = client.exportGif(gifInput);
    await flush();
    const id = worker.requests('gif')[0]!.job;
    job.cancel();
    worker.deliver({ type: 'error', job: id, message: 'late failure' });
    await expect(job.result).resolves.toBeNull();
  });

  it('progress after cancel is not delivered', async () => {
    const { client, worker } = await setup();
    const onProgress = vi.fn();
    const job = client.solve(solveInput('fast'), onProgress);
    await flush();
    const id = worker.requests('solve')[0]!.job;
    worker.deliver({ type: 'progress', job: id, value: 0.1, preview: null });
    expect(onProgress).toHaveBeenCalledTimes(1);
    job.cancel();
    worker.deliver({ type: 'progress', job: id, value: 0.5, preview: null });
    expect(onProgress).toHaveBeenCalledTimes(1);
    worker.deliver({ type: 'cancelled', job: id });
    await expect(job.result).resolves.toBeNull();
  });

  it('a worker error rejects running jobs and the next job gets a new worker', async () => {
    const { client, worker } = await setup();
    const job = client.solve(solveInput('fast'));
    await flush();
    worker.deliver({ type: 'error', job: 0, message: 'trap' });
    await expect(job.result).rejects.toThrow('trap');
    expect(worker.terminated).toBe(1);

    const { getMjifyClient } = await import('../client');
    const next = getMjifyClient();
    await flush();
    expect(FakeWorker.instances).toHaveLength(2);
    FakeWorker.instances[1]!.deliver({ type: 'ready' });
    await next;
  });
});
