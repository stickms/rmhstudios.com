/**
 * One open bingo set: what is on the page, what the account (or this device) holds, and the traffic between them.
 *
 * Every change shows at once and is saved a moment after the last one. A save names the version it was made from, so when
 * someone else saved first the server refuses it; their set is read, what changed here is put on top (`mergeSetups`) and
 * the save goes again. `check` reads the set for a page that may be watching someone else edit.
 */
import { mergeSetups, sameSetup, savedSetup, type BingoSetup } from '@/lib/toolbox/bingo';
import type { BingoSetView } from '@/lib/toolbox/bingo-sets.contract';
import { HttpError } from '@/lib/http';

export interface BingoStore {
  /** The set, or null when it is still what `since` (its `tag`) names. Rejects with a 404 when it cannot be opened. */
  read(since?: string): Promise<BingoSetView | null>;
  /** The new version. Rejects with a 409 when the set has changed since `base`. */
  save(setup: BingoSetup, base: string): Promise<string>;
}

export interface BingoSyncState {
  /** `missing`: private, deleted or never there. `failed`: no answer. */
  status: 'loading' | 'missing' | 'failed' | 'open';
  /** `trying`: the last save got no answer and goes again by itself. `closed`: the set can no longer be saved to. */
  saving: 'saved' | 'saving' | 'trying' | 'closed';
  setup: BingoSetup;
  view: BingoSetView | null;
}

const RETRY_MS = [3000, 8000, 20_000];
const statusOf = (error: unknown) => (error instanceof HttpError ? error.status : 0);

export class BingoSync {
  private state: BingoSyncState;
  /** The set as last read or saved: what `state.setup` is compared with and merged against. */
  private base: BingoSetup;
  private version = '';
  private timer: ReturnType<typeof setTimeout> | undefined;
  private running: Promise<void> | null = null;
  private tries = 0;
  private readonly listeners = new Set<() => void>();

  constructor(
    private readonly store: BingoStore,
    setup: BingoSetup,
    private readonly delay = 1000,
  ) {
    this.base = setup;
    this.state = { status: 'loading', saving: 'saved', setup, view: null };
  }

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };
  readonly get = () => this.state;

  private set(patch: Partial<BingoSyncState>) {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) listener();
  }

  get dirty() {
    return !sameSetup(this.base, this.state.setup);
  }

  async open() {
    try {
      const view = await this.store.read();
      if (view) this.take(view);
    } catch (error) {
      this.set({ status: statusOf(error) === 404 ? 'missing' : 'failed' });
    }
  }

  /** Someone's latest: theirs, with whatever changed here since the last one on top. */
  private take(view: BingoSetView) {
    const first = this.state.status !== 'open';
    const setup = first || view.role === 'viewer' ? view.setup : mergeSetups(this.base, this.state.setup, view.setup);
    this.base = view.setup;
    this.version = view.version;
    this.set({ status: 'open', view, setup });
  }

  readonly change = (patch: Partial<BingoSetup>) => {
    this.set({ setup: { ...this.state.setup, ...patch } });
    if (this.state.saving === 'closed') return;
    this.schedule(this.delay);
  };

  private schedule(ms: number) {
    clearTimeout(this.timer);
    this.timer = undefined;
    if (!this.dirty) {
      if (!this.running) this.set({ saving: 'saved' });
      return;
    }
    if (this.state.saving !== 'trying') this.set({ saving: 'saving' });
    this.timer = setTimeout(() => void this.flush(), ms);
  }

  /** Save now. Resolves when nothing is left to save, or when it has to be tried again later. */
  readonly flush = (): Promise<void> => {
    clearTimeout(this.timer);
    this.timer = undefined;
    if (this.state.status !== 'open' || this.state.saving === 'closed') return Promise.resolve();
    this.running ??= this.push().finally(() => {
      this.running = null;
    });
    return this.running;
  };

  private async push() {
    while (this.dirty) {
      const sent = this.state.setup;
      try {
        this.version = await this.store.save(sent, this.version);
        this.base = savedSetup(sent);
        this.tries = 0;
      } catch (error) {
        try {
          if (statusOf(error) !== 409) throw error;
          const view = await this.store.read();
          if (view) this.take(view);
          if (view?.role === 'viewer') return this.set({ saving: 'saved' });
        } catch (failure) {
          if ([401, 403, 404].includes(statusOf(failure))) return this.set({ saving: 'closed' });
          this.set({ saving: 'trying' });
          this.timer = setTimeout(() => void this.flush(), RETRY_MS[Math.min(this.tries++, RETRY_MS.length - 1)]);
          return;
        }
      }
    }
    this.set({ saving: 'saved' });
  }

  /** Take in what others saved. Quiet about a check that gets no answer: the next one may. */
  readonly check = async () => {
    if (this.state.status !== 'open' || this.running || this.state.saving === 'closed') return;
    const { version } = this;
    try {
      const view = await this.store.read(this.state.view?.tag);
      // A save went out meanwhile, and it has met this change or is about to.
      if (!view || this.running || version !== this.version) return;
      this.take(view);
      this.schedule(this.delay);
    } catch (error) {
      if (statusOf(error) !== 404) return;
      if (this.state.view?.role === 'viewer') this.set({ status: 'missing' });
      else this.set({ saving: 'closed' });
    }
  };
}
