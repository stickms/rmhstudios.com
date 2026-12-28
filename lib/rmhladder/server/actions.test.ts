/* eslint-disable @typescript-eslint/no-explicit-any -- fake-db harness file */
import { describe, expect, it } from 'vitest';
import {
  setJobAction,
  updateApplication,
  resolveReviewTask,
  setCompanyEnabled,
  setCompanyPriority,
  upsertKeyword,
  deleteKeyword,
  updatePrefs,
  toggleWatchlist,
  markAlertsRead,
} from './actions';

type AnyRow = Record<string, any>;
type FakeArgs = any;

/** Fake database implementing only the shapes used by actions.ts (returned as any). */
function makeFakeDb() {
  const companies = new Map<string, AnyRow>();
  // job1 is a catalogue job (no owner): the guard on writes that take a jobId finds it.
  const jobs = new Map<string, AnyRow>([['job1', { id: 'job1', ownerId: null }]]);
  const jobActions: AnyRow[] = [];
  const applications: AnyRow[] = [];
  const reviewTasks: AnyRow[] = [];
  const verifications: AnyRow[] = [];
  const keywords: AnyRow[] = [];
  const watchlist: AnyRow[] = [];
  const prefs = new Map<string, AnyRow>();
  const alerts: AnyRow[] = [];

  let actSeq = 0,
    appSeq = 0,
    veriSeq = 0,
    kwSeq = 0;

  return {
    ladderJobAction: {
      async findUnique({ where }: FakeArgs) {
        return (
          jobActions.find((a) => a.userId === where.userId_jobId.userId && a.jobId === where.userId_jobId.jobId) ?? null
        );
      },
      async upsert({ where, create, update }: FakeArgs) {
        const existing = jobActions.find(
          (a) => a.userId === where.userId_jobId.userId && a.jobId === where.userId_jobId.jobId,
        );
        if (existing) {
          Object.assign(existing, update);
          return existing;
        }
        const row = {
          id: `a-${++actSeq}`,
          ...create,
        } as AnyRow;
        jobActions.push(row);
        return row;
      },
      async delete({ where }: FakeArgs) {
        const idx = jobActions.findIndex(
          (a) => a.userId === where.userId_jobId.userId && a.jobId === where.userId_jobId.jobId,
        );
        if (idx >= 0) jobActions.splice(idx, 1);
      },
    },
    ladderApplication: {
      async findUnique({ where }: FakeArgs) {
        return (
          applications.find((a) => a.userId === where.userId_jobId.userId && a.jobId === where.userId_jobId.jobId) ??
          null
        );
      },
      async upsert({ where, create, update }: FakeArgs) {
        const existing = applications.find(
          (a) => a.userId === where.userId_jobId.userId && a.jobId === where.userId_jobId.jobId,
        );
        if (existing) {
          Object.assign(existing, update);
          return existing;
        }
        const row = {
          id: `ap-${++appSeq}`,
          ...create,
        } as AnyRow;
        applications.push(row);
        return row;
      },
    },
    ladderReviewTask: {
      async findUnique({ where }: FakeArgs) {
        return reviewTasks.find((t) => t.id === where.id) ?? null;
      },
      async update({ where, data }: FakeArgs) {
        const task = reviewTasks.find((t) => t.id === where.id);
        if (task) Object.assign(task, data);
        return task;
      },
    },
    ladderJob: {
      async findUnique({ where }: FakeArgs) {
        return jobs.get(where.id) ?? null;
      },
      async update({ where, data }: FakeArgs) {
        const job = jobs.get(where.id);
        if (job) Object.assign(job, data);
        return job;
      },
    },
    ladderVerification: {
      async create({ data }: FakeArgs) {
        const row = {
          id: `v-${++veriSeq}`,
          ...data,
        } as AnyRow;
        verifications.push(row);
        return row;
      },
    },
    ladderCompany: {
      async update({ where, data }: FakeArgs) {
        const comp = companies.get(where.id);
        if (comp) Object.assign(comp, data);
        return comp;
      },
    },
    ladderKeyword: {
      async findUnique({ where }: FakeArgs) {
        return (
          keywords.find(
            (k) =>
              k.userId === where.userId_keyword_type.userId &&
              k.keyword === where.userId_keyword_type.keyword &&
              k.type === where.userId_keyword_type.type,
          ) ?? null
        );
      },
      async upsert({ where, create, update }: FakeArgs) {
        const idx = keywords.findIndex(
          (k) =>
            k.userId === where.userId_keyword_type.userId &&
            k.keyword === where.userId_keyword_type.keyword &&
            k.type === where.userId_keyword_type.type,
        );
        if (idx >= 0) {
          Object.assign(keywords[idx], update);
          return keywords[idx];
        }
        const row = {
          id: `k-${++kwSeq}`,
          ...create,
        } as AnyRow;
        keywords.push(row);
        return row;
      },
      async delete({ where }: FakeArgs) {
        const idx = keywords.findIndex(
          (k) =>
            k.userId === where.userId_keyword_type.userId &&
            k.keyword === where.userId_keyword_type.keyword &&
            k.type === where.userId_keyword_type.type,
        );
        if (idx >= 0) keywords.splice(idx, 1);
      },
    },
    ladderUserPrefs: {
      async upsert({ where, create, update }: FakeArgs) {
        let row = prefs.get(where.userId);
        if (!row) {
          row = {
            id: `p-${where.userId}`,
            userId: where.userId,
            ...create,
          } as AnyRow;
          prefs.set(where.userId, row);
        } else {
          Object.assign(row, update);
        }
        return row;
      },
    },
    ladderWatchlistEntry: {
      async findUnique({ where }: FakeArgs) {
        return (
          watchlist.find(
            (w) => w.userId === where.userId_companyId.userId && w.companyId === where.userId_companyId.companyId,
          ) ?? null
        );
      },
      async create({ data }: FakeArgs) {
        const row = {
          id: `w-${Math.random()}`,
          ...data,
        } as AnyRow;
        watchlist.push(row);
        return row;
      },
      async delete({ where }: FakeArgs) {
        const idx = watchlist.findIndex(
          (w) => w.userId === where.userId_companyId.userId && w.companyId === where.userId_companyId.companyId,
        );
        if (idx >= 0) watchlist.splice(idx, 1);
      },
    },
    ladderAlert: {
      async updateMany({ where, data }: FakeArgs) {
        const targets = alerts.filter((a) => a.userId === where.userId && (where.readAt !== null || a.readAt == null));
        for (const a of targets) Object.assign(a, data);
        return {
          count: targets.length,
        };
      },
    },
    ladderAlertEvent: {
      async updateMany({ where, data }: FakeArgs) {
        const targets = alerts.filter(
          (a) =>
            a.userId === where.userId &&
            (!where.id || a.id === where.id) &&
            (where.readAt !== null || a.readAt == null),
        );
        for (const a of targets) Object.assign(a, data);
        return {
          count: targets.length,
        };
      },
    },
    _state: {
      companies,
      jobs,
      jobActions,
      applications,
      reviewTasks,
      verifications,
      keywords,
      watchlist,
      prefs,
      alerts,
    },
  } as any;
}

describe('actions.ts', () => {
  describe('setJobAction', () => {
    it('upserts saved/applied/ignored action', async () => {
      const db = makeFakeDb();
      await setJobAction(db, 'user1', 'job1', 'saved');
      expect(db._state.jobActions.length).toBe(1);
      expect(db._state.jobActions[0].action).toBe('saved');
    });

    it('deletes action when passed null', async () => {
      const db = makeFakeDb();
      await setJobAction(db, 'user1', 'job1', 'saved');
      await setJobAction(db, 'user1', 'job1', null);
      expect(db._state.jobActions.length).toBe(0);
    });

    it('applied creates LadderApplication with appliedDate', async () => {
      const db = makeFakeDb();
      const before = new Date();
      await setJobAction(db, 'user1', 'job1', 'applied');
      expect(db._state.applications.length).toBe(1);
      expect(db._state.applications[0].status).toBe('applied');
      expect(db._state.applications[0].appliedDate).not.toBeUndefined();
      const appDate = new Date(db._state.applications[0].appliedDate);
      expect(appDate.getTime()).toBeGreaterThanOrEqual(before.getTime());
    });

    it('applied does not downgrade existing application status', async () => {
      const db = makeFakeDb();
      db._state.applications.push({
        id: 'ap1',
        userId: 'user1',
        jobId: 'job1',
        status: 'interviewing',
        appliedDate: new Date(),
      });
      await setJobAction(db, 'user1', 'job1', 'applied');
      expect(db._state.applications[0].status).toBe('interviewing');
    });
  });

  describe('resolveReviewTask', () => {
    it('verify: sets job active + creates verification row', async () => {
      const db = makeFakeDb();
      db._state.jobs.set('job1', {
        id: 'job1',
        status: 'unknown',
      });
      db._state.reviewTasks.push({
        id: 't1',
        jobId: 'job1',
        status: 'open',
      });

      await resolveReviewTask(db, 'user1', 't1', 'verify');
      expect(db._state.jobs.get('job1')?.status).toBe('active');
      expect(db._state.verifications.some((v: AnyRow) => v.jobId === 'job1' && v.status === 'verified_probable')).toBe(
        true,
      );
      expect(db._state.reviewTasks[0].status).toBe('resolved');
    });

    it('expire: sets job expired + creates verification row', async () => {
      const db = makeFakeDb();
      db._state.jobs.set('job1', {
        id: 'job1',
        status: 'active',
      });
      db._state.reviewTasks.push({
        id: 't1',
        jobId: 'job1',
        status: 'open',
      });

      await resolveReviewTask(db, 'user1', 't1', 'expire');
      expect(db._state.jobs.get('job1')?.status).toBe('expired');
      expect(db._state.verifications.some((v: AnyRow) => v.jobId === 'job1' && v.status === 'expired')).toBe(true);
    });

    it('non_us: creates verification row only, no job mutation', async () => {
      const db = makeFakeDb();
      db._state.jobs.set('job1', {
        id: 'job1',
        status: 'active',
      });
      db._state.reviewTasks.push({
        id: 't1',
        jobId: 'job1',
        status: 'open',
      });

      await resolveReviewTask(db, 'user1', 't1', 'non_us');
      expect(db._state.jobs.get('job1')?.status).toBe('active');
      expect(db._state.verifications.some((v: AnyRow) => v.jobId === 'job1' && v.status === 'non_us_role')).toBe(true);
    });

    it('duplicate: expires the duplicate job and records verification', async () => {
      const db = makeFakeDb();
      db._state.jobs.set('job1', {
        id: 'job1',
        status: 'active',
      });
      db._state.reviewTasks.push({
        id: 't1',
        jobId: 'job1',
        status: 'open',
      });

      await resolveReviewTask(db, 'user1', 't1', 'duplicate');
      expect(db._state.jobs.get('job1')?.status).toBe('expired');
      expect(db._state.verifications.some((v: AnyRow) => v.jobId === 'job1' && v.status === 'expired')).toBe(true);
      expect(db._state.reviewTasks[0].status).toBe('resolved');
    });

    it('null jobId: returns error without throwing', async () => {
      const db = makeFakeDb();
      db._state.reviewTasks.push({
        id: 't1',
        jobId: null,
        status: 'open',
      });

      const result = await resolveReviewTask(db, 'user1', 't1', 'verify');
      expect(result).toEqual({
        ok: false,
        error: 'task has no job',
      });
    });
  });

  describe('updateApplication', () => {
    it('accepts valid patch', async () => {
      const db = makeFakeDb();
      db._state.applications.push({
        id: 'ap1',
        userId: 'user1',
        jobId: 'job1',
        status: 'applied',
      });

      const result = await updateApplication(db, 'user1', 'job1', {
        status: 'interviewing',
      });
      expect(result.status).toBe('interviewing');
    });

    it('rejects invalid status via zod', async () => {
      const db = makeFakeDb();
      try {
        await updateApplication(db, 'user1', 'job1', {
          status: 'invalid_status' as any,
        });
        expect.fail('should throw');
      } catch (e) {
        expect((e as any).message).toContain('Invalid');
      }
    });

    it('rejects string > 2000 chars via zod', async () => {
      const db = makeFakeDb();
      const longStr = 'x'.repeat(2001);
      try {
        await updateApplication(db, 'user1', 'job1', {
          notes: longStr,
        });
        expect.fail('should throw');
      } catch (e) {
        expect((e as any).message).toContain('Maximum');
      }
    });
  });

  describe('upsertKeyword & deleteKeyword', () => {
    it('upsert creates or updates keyword', async () => {
      const db = makeFakeDb();
      await upsertKeyword(db, 'user1', 'machine learning', 'boost', 15);
      expect(db._state.keywords.length).toBe(1);
      expect(db._state.keywords[0].keyword).toBe('machine learning');

      await upsertKeyword(db, 'user1', 'machine learning', 'boost', 20);
      expect(db._state.keywords.length).toBe(1);
      expect(db._state.keywords[0].weight).toBe(20);
    });

    it('delete removes keyword', async () => {
      const db = makeFakeDb();
      await upsertKeyword(db, 'user1', 'machine learning', 'boost', 15);
      await deleteKeyword(db, 'user1', 'machine learning', 'boost');
      expect(db._state.keywords.length).toBe(0);
    });
  });

  describe('updatePrefs', () => {
    it('updates preferences with zod validation', async () => {
      const db = makeFakeDb();
      const result = await updatePrefs(db, 'user1', {
        relevanceThreshold: 75,
        preferredCities: ['NYC', 'SF'],
      });
      expect(result.relevanceThreshold).toBe(75);
      expect(result.preferredCities).toEqual(['NYC', 'SF']);
    });

    it('rejects threshold > 100 via zod', async () => {
      const db = makeFakeDb();
      try {
        await updatePrefs(db, 'user1', {
          relevanceThreshold: 101,
        });
        expect.fail('should throw');
      } catch (e) {
        expect((e as any).message).toContain('Maximum');
      }
    });
  });

  describe('toggleWatchlist', () => {
    it('adds company to watchlist if not present', async () => {
      const db = makeFakeDb();
      const result = await toggleWatchlist(db, 'user1', 'company1', true);
      expect(result.isWatchlisted).toBe(true);
      expect(db._state.watchlist.length).toBe(1);
    });

    it('removes from watchlist if present and toggle false', async () => {
      const db = makeFakeDb();
      await toggleWatchlist(db, 'user1', 'company1', true);
      const result = await toggleWatchlist(db, 'user1', 'company1', false);
      expect(result.isWatchlisted).toBe(false);
      expect(db._state.watchlist.length).toBe(0);
    });
  });

  describe('markAlertsRead', () => {
    it('stamps readAt on the user’s unread alerts only', async () => {
      const db = makeFakeDb();
      const alreadyRead = new Date('2026-01-01');
      db._state.alerts.push(
        {
          id: 'a1',
          userId: 'user1',
          readAt: null,
        },
        {
          id: 'a2',
          userId: 'user1',
          readAt: alreadyRead,
        },
        {
          id: 'a3',
          userId: 'other',
          readAt: null,
        },
      );
      await markAlertsRead(db, 'user1');
      expect(db._state.alerts[0].readAt).not.toBeNull();
      expect(db._state.alerts[1].readAt).toBe(alreadyRead); // untouched
      expect(db._state.alerts[2].readAt).toBeNull();
    });

    it('can mark one alert read without changing the rest', async () => {
      const db = makeFakeDb();
      db._state.alerts.push(
        {
          id: 'a1',
          userId: 'user1',
          readAt: null,
        },
        {
          id: 'a2',
          userId: 'user1',
          readAt: null,
        },
      );
      await markAlertsRead(db, 'user1', 'a2');
      expect(db._state.alerts[0].readAt).toBeNull();
      expect(db._state.alerts[1].readAt).not.toBeNull();
    });
  });

  describe('setCompanyEnabled & setCompanyPriority', () => {
    it('setCompanyEnabled sets enabled flag', async () => {
      const db = makeFakeDb();
      db._state.companies.set('c1', {
        id: 'c1',
        name: 'Test',
        enabled: true,
      });
      const result = await setCompanyEnabled(db, 'c1', false);
      expect(result?.enabled).toBe(false);
    });

    it('setCompanyPriority sets priority level', async () => {
      const db = makeFakeDb();
      db._state.companies.set('c1', {
        id: 'c1',
        name: 'Test',
        priorityLevel: 3,
      });
      const result = await setCompanyPriority(db, 'c1', 1);
      expect(result?.priorityLevel).toBe(1);
    });
  });
});
