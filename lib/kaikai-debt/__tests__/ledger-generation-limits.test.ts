/**
 * Ledger generation has a ceiling that anonymous reads cannot get around
 * (money criterion: model spend, with no per-user AI budget on this path).
 *
 *  - An empty page for a cursor older than the frontier (`?cursor=1`) is not a
 *    reader at the bottom of the list. It used to count as "urgent", skip the
 *    cooldown, and force a 120-line model batch per request.
 *  - Every generation, urgent or not, waits a short site-wide gap measured from
 *    the newest generated row.
 *  - Past the hourly/daily model ceiling a batch is all procedural fallback.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const FRONTIER = new Date('2025-11-01T00:00:00Z');

const h = vi.hoisted(() => ({
  newestGeneratedAt: 0,
  modelCalls: 0,
  transactions: 0,
  createMany: vi.fn(async (_args: { data: unknown[] }) => ({ count: 0 })),
  generateReceipts: vi.fn(async () => [] as unknown[]),
}));

function uuid7(ms: number): string {
  const hex = ms.toString(16).padStart(12, '0');
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-7000-8000-000000000000`;
}

vi.mock('@/lib/realtime-bus.server', () => ({
  createBus: () => ({ publish: () => {}, subscribe: () => () => {} }),
}));
vi.mock('@/lib/kaikai-debt/ai.server', () => ({
  generateReceipts: h.generateReceipts,
  isAiConfigured: () => true,
}));
vi.mock('@/lib/prisma.server', () => {
  const entries = {
    findMany: async () => [],
    count: async () => 0,
    findFirst: async (args: { where?: { source?: string } }) =>
      args.where?.source === 'ledger'
        ? h.newestGeneratedAt
          ? { id: uuid7(h.newestGeneratedAt) }
          : null
        : { createdAt: FRONTIER },
    createMany: h.createMany,
  };
  const tx = {
    $executeRaw: async () => 0,
    $queryRaw: async (strings: TemplateStringsArray) =>
      strings.join('?').includes('pg_try_advisory_xact_lock') ? [{ locked: true }] : [],
    kaikaiDebtEntry: entries,
    aiUsage: { count: async () => h.modelCalls },
  };
  return {
    prisma: {
      kaikaiDebtEntry: entries,
      $queryRaw: async () => [{}],
      $transaction: async (fn: (t: typeof tx) => unknown) => {
        h.transactions += 1;
        return fn(tx);
      },
    },
  };
});

const { getLedgerPage } = await import('@/lib/kaikai-debt/ledger.server');

beforeEach(() => {
  h.newestGeneratedAt = Date.now() - 60_000;
  h.modelCalls = 0;
  h.transactions = 0;
  h.createMany.mockClear();
  h.generateReceipts.mockClear();
});

describe('getLedgerPage generation limits', () => {
  it('does not generate for a cursor older than the frontier, and points it at the frontier', async () => {
    const page = await getLedgerPage({ cursor: '1' });
    expect(page.entries).toEqual([]);
    expect(page.nextCursor).toBe(String(FRONTIER.getTime()));
    expect(h.transactions).toBe(0);
    expect(h.generateReceipts).not.toHaveBeenCalled();
  });

  it('a reader waiting at the frontier still gets a model-written batch', async () => {
    await getLedgerPage({ cursor: String(FRONTIER.getTime()) });
    expect(h.generateReceipts).toHaveBeenCalledTimes(1);
    expect(h.createMany).toHaveBeenCalledTimes(1);
  });

  it('waits out the site-wide gap even when the reader is waiting at the frontier', async () => {
    h.newestGeneratedAt = Date.now() - 2_000;
    await getLedgerPage({ cursor: String(FRONTIER.getTime()) });
    expect(h.generateReceipts).not.toHaveBeenCalled();
    expect(h.createMany).not.toHaveBeenCalled();
  });

  it('past the model ceiling, fills the batch from the fallback with no model call', async () => {
    h.modelCalls = 20;
    await getLedgerPage({ cursor: String(FRONTIER.getTime()) });
    expect(h.generateReceipts).not.toHaveBeenCalled();
    expect(h.createMany).toHaveBeenCalledTimes(1);
    expect(h.createMany.mock.calls[0]![0].data).toHaveLength(120);
  });
});
