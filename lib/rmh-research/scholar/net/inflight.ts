/**
 * Work running now in this process, by key, so concurrent callers join one call instead of starting another.
 *
 * It is not a cache: an entry is added when a call starts and leaves when that call settles, so the registry only
 * ever holds live work. Values that outlive a call go through `cached()` or `putL1()` (lib/cached.server.ts).
 */
export class Inflight<T> {
  private readonly live = new Map<string, T>();

  get(key: string): T | undefined {
    return this.live.get(key);
  }

  /** Register a call that has just started. */
  start(key: string, value: T): void {
    this.live.set(key, value);
  }

  /** Remove a settled call, unless a newer one has taken its key meanwhile. */
  settle(key: string, value: T): void {
    if (this.live.get(key) === value) this.live.delete(key);
  }

  clear(): void {
    this.live.clear();
  }
}
