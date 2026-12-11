/**
 * A queue of small jobs run in the browser's idle time, so building the next room never lands inside a scroll frame. A job
 * says what it expects to cost (ms); it runs only when the idle slice has that much left, and is forced after `FORCE_MS` so a
 * page that never idles still gets its rooms (the stage also builds on demand if the walk gets there first).
 */
export interface IdleJob {
  /** Lower runs first. */
  order: number;
  /** The piece the job is for and a tie-break, so the queue can be re-ordered by distance from the walk. */
  piece?: number;
  bias?: number;
  /** Expected cost in ms. */
  cost: number;
  run: () => void;
}

const FORCE_MS = 1500;

type Deadline = { timeRemaining(): number; didTimeout: boolean };
const request = (cb: (d: Deadline) => void, timeout: number): number =>
  typeof window.requestIdleCallback === 'function'
    ? window.requestIdleCallback(cb, { timeout })
    : window.setTimeout(() => cb({ timeRemaining: () => 8, didTimeout: false }), 40);
const cancel = (id: number) => (typeof window.cancelIdleCallback === 'function' ? window.cancelIdleCallback(id) : window.clearTimeout(id));

export class IdleQueue {
  private jobs: IdleJob[] = [];
  private id = 0;
  private stopped = false;

  /** Adds a job; the queue starts itself. */
  push(job: IdleJob) {
    this.jobs.push(job);
    this.jobs.sort((a, b) => a.order - b.order);
    this.arm();
  }

  /** Re-orders the jobs still waiting (the walk moved, so the nearest room is first). */
  reorder(order: (job: IdleJob) => number) {
    for (const j of this.jobs) j.order = order(j);
    this.jobs.sort((a, b) => a.order - b.order);
  }

  get size() {
    return this.jobs.length;
  }

  stop() {
    this.stopped = true;
    cancel(this.id);
    this.id = 0;
  }

  start() {
    this.stopped = false;
    this.arm();
  }

  private arm() {
    if (this.stopped || this.id || this.jobs.length === 0) return;
    this.id = request((d) => {
      this.id = 0;
      if (this.stopped) return;
      const first = this.jobs[0];
      if (first && (d.didTimeout || d.timeRemaining() >= first.cost)) {
        this.jobs.shift();
        first.run();
        // Another job in the same slice while it lasts.
        while (!d.didTimeout && this.jobs[0] && d.timeRemaining() >= this.jobs[0].cost) this.jobs.shift()!.run();
      }
      this.arm();
    }, FORCE_MS);
  }
}
