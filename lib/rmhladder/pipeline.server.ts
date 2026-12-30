/** The pipeline page's read, shared by the React route's server function and GET /api/rmhladder/pipeline. */
import { db } from '@/lib/db.server';
import { listApplications, type QueriesDb } from '@/lib/rmhladder/server/queries';

const queriesDb = db as unknown as QueriesDb;

export async function loadPipeline(userId: string) {
  const [applications, resumes] = await Promise.all([
    listApplications(queriesDb, userId),
    db.ladderResume.findMany({
      where: { userId },
      select: {
        id: true,
        name: true,
        activeVersion: { select: { id: true, filename: true, versionNumber: true } },
      },
      orderBy: { updatedAt: 'desc' },
    }),
  ]);
  return {
    applications,
    resumeVersions: resumes.flatMap((resume) =>
      resume.activeVersion ? [{ ...resume.activeVersion, resumeName: resume.name }] : [],
    ),
  };
}
