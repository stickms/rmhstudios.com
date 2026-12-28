/** Persistence for the P21 tools: study plans, calculator notebooks, marathon lists. */
import { randomBytes } from 'node:crypto';
import { db } from '@/lib/db.server';
import {
  MAX_LISTS,
  MAX_NOTEBOOKS,
  MAX_PLANS,
  type MarathonListInput,
  type StudyPlanInput,
} from './schemas';

type Out = { ok: true; id: string } | { ok: false; status: number; error: string };
const full = { ok: false as const, status: 409, error: 'Limit reached' };

// ── Study plans ──
export const listStudyPlans = (userId: string) =>
  db.studyPlan.findMany({
    where: { userId },
    orderBy: { updatedAt: 'desc' },
    take: MAX_PLANS,
  });

export async function createStudyPlan(userId: string, d: StudyPlanInput): Promise<Out> {
  if ((await db.studyPlan.count({ where: { userId } })) >= MAX_PLANS) return full;
  const row = await db.studyPlan.create({
    data: {
      userId,
      title: d.title,
      examDate: d.examDate,
      topics: d.topics,
      hoursByWeekday: d.hoursByWeekday,
    },
    select: { id: true },
  });
  return { ok: true, id: row.id };
}

export async function updateStudyPlan(userId: string, id: string, d: StudyPlanInput) {
  const r = await db.studyPlan.updateMany({
    where: { id, userId },
    data: {
      title: d.title,
      examDate: d.examDate,
      topics: d.topics,
      hoursByWeekday: d.hoursByWeekday,
    },
  });
  return r.count > 0;
}

export async function deleteStudyPlan(userId: string, id: string) {
  return (await db.studyPlan.deleteMany({ where: { id, userId } })).count > 0;
}

// ── Calculator notebooks ──
export const listNotebooks = (userId: string) =>
  db.calcNotebook.findMany({
    where: { userId },
    orderBy: { updatedAt: 'desc' },
    take: MAX_NOTEBOOKS,
    select: { id: true, title: true, body: true, updatedAt: true },
  });

export async function createNotebook(
  userId: string,
  d: { title: string; body: string },
): Promise<Out> {
  if ((await db.calcNotebook.count({ where: { userId } })) >= MAX_NOTEBOOKS) return full;
  const row = await db.calcNotebook.create({
    data: { userId, title: d.title, body: d.body },
    select: { id: true },
  });
  return { ok: true, id: row.id };
}

export async function updateNotebook(
  userId: string,
  id: string,
  d: { title: string; body: string },
) {
  return (await db.calcNotebook.updateMany({ where: { id, userId }, data: d })).count > 0;
}

export async function deleteNotebook(userId: string, id: string) {
  return (await db.calcNotebook.deleteMany({ where: { id, userId } })).count > 0;
}

// ── Marathon lists ──
export const listMarathons = (userId: string) =>
  db.marathonList.findMany({
    where: { userId },
    orderBy: { updatedAt: 'desc' },
    take: MAX_LISTS,
  });

export async function createMarathon(userId: string, d: MarathonListInput): Promise<Out> {
  if ((await db.marathonList.count({ where: { userId } })) >= MAX_LISTS) return full;
  const row = await db.marathonList.create({
    data: {
      userId,
      title: d.title,
      deadline: d.deadline,
      items: d.items,
      shareId: randomBytes(9).toString('base64url'),
    },
    select: { id: true },
  });
  return { ok: true, id: row.id };
}

export async function updateMarathon(userId: string, id: string, d: MarathonListInput) {
  return (
    (
      await db.marathonList.updateMany({
        where: { id, userId },
        data: { title: d.title, deadline: d.deadline, items: d.items },
      })
    ).count > 0
  );
}

export async function deleteMarathon(userId: string, id: string) {
  return (await db.marathonList.deleteMany({ where: { id, userId } })).count > 0;
}

export const getSharedMarathon = (shareId: string) =>
  db.marathonList.findUnique({
    where: { shareId },
    select: { title: true, deadline: true, items: true },
  });
