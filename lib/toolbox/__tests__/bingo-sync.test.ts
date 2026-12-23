/** Two people on one set: saves that cross, changes that merge, and a page that ends up where the other one is. */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HttpError } from '@/lib/http';
import { DEFAULT_SETUP, keepCaret, mergeSetups, savedSetup, type BingoSetup } from '@/lib/toolbox/bingo';
import type { BingoSetView } from '@/lib/toolbox/bingo-sets.contract';
import { BingoSync, type BingoStore } from '@/lib/toolbox/bingo-sync';

const start: BingoSetup = { ...DEFAULT_SETUP, title: 'Trip', text: 'Cow\nHorse\nTrain' };
const withText = (text: string) => ({ ...start, text });
const merged = (mine: string, theirs: string) => mergeSetups(start, withText(mine), withText(theirs)).text;

describe('mergeSetups', () => {
  it('keeps what both people added, and leaves out what either took away', () => {
    expect(merged('Cow\nGoat\nHorse\nTrain', 'Cow\nHorse\nTrain\nBus')).toBe('Cow\nGoat\nHorse\nTrain\nBus');
    expect(merged('Cow\nTrain', 'Cow\nHorse\nTrain\nBus')).toBe('Cow\nTrain\nBus');
    expect(merged('Cow\nHorse\nTrain\nBus', 'Horse\nTrain')).toBe('Horse\nTrain\nBus');
  });

  it('takes their order when nothing changed here, because the order decides the cards', () => {
    expect(merged(start.text, 'Train\nBus\nCow')).toBe('Train\nBus\nCow');
  });

  it('keeps a line that is being started', () => {
    expect(merged('Cow\nHorse\nTrain\n', 'Cow\nHorse\nTrain\nBus')).toBe('Cow\nHorse\nTrain\n\nBus');
    expect(merged('Cow\n\nHorse\nTrain', 'Horse\nTrain')).toContain('\n');
  });

  it('adds a square both wrote once', () => {
    expect(merged('Cow\nHorse\nTrain\nBus', 'Bus\nCow\nHorse\nTrain')).toBe('Bus\nCow\nHorse\nTrain');
  });

  it('merges settings one by one, and mine stands where both changed the same one', () => {
    const mine = { ...start, title: 'Mine', cards: 30 };
    const theirs = { ...start, title: 'Theirs', accent: '#123456' };
    expect(mergeSetups(start, mine, theirs)).toEqual({ ...start, title: 'Mine', cards: 30, accent: '#123456' });
  });
});

describe('keepCaret', () => {
  it('stays on its line when lines land above it', () => {
    expect(keepCaret('Cow\nHorse', 'Bus\nCow\nHorse', 6)).toBe(10);
    expect(keepCaret('Cow\nHorse', 'Cow\nHorse\nBus', 6)).toBe(6);
  });
  it('stays inside the text when its line is gone', () => {
    expect(keepCaret('Cow\nHorse', 'Cow', 8)).toBe(3);
  });
});

/** An account that behaves as the server does: a save names its version and is refused when it is not the last. */
function account(setup: BingoSetup) {
  let now = savedSetup(setup);
  let version = 1;
  const view = (role: BingoSetView['role']): BingoSetView => ({
    setup: now,
    visibility: 'INVITED',
    role,
    version: String(version),
    tag: `${version}-${role}`,
    owner: null,
    member: true,
    shared: true,
    hidden: false,
  });
  const store = (role: BingoSetView['role'] = 'editor'): BingoStore => ({
    read: vi.fn(async (since) => (since === view(role).tag ? null : view(role))),
    save: vi.fn(async (next, base) => {
      if (base !== String(version)) throw new HttpError(409);
      now = savedSetup(next);
      return String(++version);
    }),
  });
  return { store, get: () => now };
}

describe('BingoSync', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());
  const settle = () => vi.advanceTimersByTimeAsync(1100);
  const text = (sync: BingoSync) => savedSetup(sync.get().setup).text;

  it('saves a moment after the last change, once', async () => {
    const store = account(start).store();
    const sync = new BingoSync(store, DEFAULT_SETUP);
    await sync.open();
    sync.change({ title: 'A' });
    sync.change({ title: 'AB' });
    expect(sync.get().saving).toBe('saving');
    await settle();
    expect(store.save).toHaveBeenCalledTimes(1);
    expect(sync.get()).toMatchObject({ saving: 'saved', setup: { title: 'AB' } });
  });

  it('brings two people who type at once to the same set', async () => {
    const server = account(start);
    const [a, b] = [new BingoSync(server.store(), DEFAULT_SETUP), new BingoSync(server.store(), DEFAULT_SETUP)];
    await Promise.all([a.open(), b.open()]);
    a.change({ text: 'Goat\nCow\nHorse\nTrain' });
    b.change({ text: 'Cow\nTrain\nBus', cards: 40 });
    await settle();
    await Promise.all([a.check(), b.check()]);
    await settle();
    expect(server.get()).toMatchObject({ text: 'Goat\nCow\nTrain\nBus', cards: 40 });
    expect(text(a)).toBe(server.get().text);
    expect(text(b)).toBe(server.get().text);
    expect([a.get().saving, b.get().saving]).toEqual(['saved', 'saved']);
  });

  it('keeps a change through a failed save, and sends it again', async () => {
    const store = account(start).store();
    const sync = new BingoSync(store, DEFAULT_SETUP);
    await sync.open();
    vi.mocked(store.save).mockRejectedValueOnce(new TypeError('offline'));
    sync.change({ title: 'Later' });
    await settle();
    expect(sync.get().saving).toBe('trying');
    await vi.advanceTimersByTimeAsync(3100);
    expect(sync.get()).toMatchObject({ saving: 'saved', setup: { title: 'Later' } });
  });

  it('says so when the set is taken away, and keeps what is on the page', async () => {
    const store = account(start).store();
    const sync = new BingoSync(store, DEFAULT_SETUP);
    await sync.open();
    vi.mocked(store.save).mockRejectedValue(new HttpError(404));
    sync.change({ title: 'Mine' });
    await settle();
    expect(sync.get()).toMatchObject({ saving: 'closed', setup: { title: 'Mine' } });
  });

  it('follows the owner when it may only look', async () => {
    const server = account(start);
    const [owner, viewer] = [
      new BingoSync(server.store(), DEFAULT_SETUP),
      new BingoSync(server.store('viewer'), DEFAULT_SETUP),
    ];
    await Promise.all([owner.open(), viewer.open()]);
    owner.change({ text: 'Cow\nBus' });
    await settle();
    await viewer.check();
    expect(text(viewer)).toBe('Cow\nBus');
  });

  it('tells a set that is closed from one that did not answer', async () => {
    const opened = async (error: unknown) => {
      const sync = new BingoSync({ read: vi.fn().mockRejectedValue(error), save: vi.fn() }, DEFAULT_SETUP);
      await sync.open();
      return sync.get().status;
    };
    expect(await opened(new HttpError(404))).toBe('missing');
    expect(await opened(new HttpError(503))).toBe('failed');
  });
});
