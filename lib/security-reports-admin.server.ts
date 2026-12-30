/**
 * The admin side of the bug-bounty reports: the list by status and one change. The React page's server functions
 * (`lib/security-reports.ts`) and the Rust page's endpoint (`/api/admin/security-reports`) call these; both check the
 * admin session first.
 */
import { db } from '@/lib/db.server';
import { logAdminAction } from '@/lib/admin-audit.server';
import { SECURITY_REPORT_STATUSES, type SecurityReportStatus } from '@/lib/security-report-schema';
import type { SecurityReportDTO, SecurityReportChange } from '@/lib/security-reports';

interface DbSecurityReport {
  id: string;
  title: string;
  category: string;
  severity: string;
  affectedArea: string | null;
  description: string;
  reporterName: string | null;
  reporterEmail: string | null;
  status: string;
  adminNotes: string | null;
  userId: string | null;
  createdAt: Date;
  updatedAt: Date;
}

function toDTO(r: DbSecurityReport): SecurityReportDTO {
  return {
    id: r.id,
    title: r.title,
    category: r.category,
    severity: r.severity,
    affectedArea: r.affectedArea,
    description: r.description,
    reporterName: r.reporterName,
    reporterEmail: r.reporterEmail,
    status: r.status as SecurityReportStatus,
    adminNotes: r.adminNotes,
    userId: r.userId,
    createdAt: r.createdAt.toISOString(),
    updatedAt: r.updatedAt.toISOString(),
  };
}

export async function securityReportsByStatus(status: string) {
  const isKnown = (SECURITY_REPORT_STATUSES as readonly string[]).includes(status);
  const where = isKnown
    ? {
        status: status as SecurityReportStatus,
      }
    : {};

  const [items, groups] = await Promise.all([
    db.securityReport.findMany({
      where,
      orderBy: {
        createdAt: 'desc',
      },
      take: 300,
    }),
    db.securityReport.groupBy({
      by: ['status'],
      _count: true,
      orderBy: {
        status: 'asc',
      },
    }),
  ]);

  const counts: Record<string, number> = {};
  for (const g of groups) counts[g.status] = g._count;

  return {
    items: (items as DbSecurityReport[]).map(toDTO),
    counts,
  };
}

export async function changeSecurityReport(data: unknown, adminId: string): Promise<SecurityReportChange> {
  const body = (data ?? {}) as {
    id?: string;
    status?: string;
    adminNotes?: string;
    delete?: boolean;
  };
  if (!body.id || typeof body.id !== 'string') return { ok: false, error: 'Missing report id.' };

  if (body.delete) {
    await db.securityReport
      .delete({
        where: {
          id: body.id,
        },
      })
      .catch(() => {});
    await logAdminAction(adminId, 'security_report.delete', {
      targetType: 'security_report',
      targetId: body.id,
    });
    return {
      ok: true,
      deleted: true,
    };
  }

  const update: {
    status?: SecurityReportStatus;
    adminNotes?: string | null;
  } = {};
  if (typeof body.status === 'string' && (SECURITY_REPORT_STATUSES as readonly string[]).includes(body.status)) {
    update.status = body.status as SecurityReportStatus;
  }
  if (typeof body.adminNotes === 'string') {
    update.adminNotes = body.adminNotes.slice(0, 4000) || null;
  }
  if (Object.keys(update).length === 0)
    return {
      ok: false,
      error: 'Nothing to update.',
    };

  // The admin panel's status control is a free select (any → any is the
  // workflow), so there is no expected state to compare against; but a row
  // deleted by another admin in the meantime is a refusal, not a 500.
  const updated = await db.securityReport
    .update({
      where: {
        id: body.id,
      },
      data: update,
    })
    .catch((err: unknown) => {
      if (
        (
          err as {
            code?: string;
          } | null
        )?.code === 'P2025'
      )
        return null;
      throw err;
    });
  if (!updated)
    return {
      ok: false,
      error: 'Report not found.',
    };
  await logAdminAction(adminId, 'security_report.update', {
    targetType: 'security_report',
    targetId: body.id,
    detail: update.status ? `status=${update.status}` : 'notes',
  });
  return {
    ok: true,
    item: toDTO(updated as DbSecurityReport),
  };
}
