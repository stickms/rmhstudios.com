import { createServerFn } from '@tanstack/react-start';
import { getRequest } from '@tanstack/react-start/server';
import { auth } from '@/lib/auth';
import { changeSecurityReport, securityReportsByStatus } from '@/lib/security-reports-admin.server';
import type { SecurityReportStatus } from '@/lib/security-report-schema';

/**
 * Server functions backing the bug-bounty program:
 *  - the admin functions require an admin session and are called from the
 *    admin review page.
 * A report itself is sent to `POST /api/security/report`.
 *
 * These are `createServerFn`s (not file routes), so the client gets typed RPC
 * stubs and no server code — db/auth stay on the server.
 */

export interface SecurityReportDTO {
  id: string;
  title: string;
  category: string;
  severity: string;
  affectedArea: string | null;
  description: string;
  reporterName: string | null;
  reporterEmail: string | null;
  status: SecurityReportStatus;
  adminNotes: string | null;
  userId: string | null;
  createdAt: string;
  updatedAt: string;
}

async function requireAdminSession() {
  const request = getRequest();
  const session = await auth.api.getSession({
    headers: request.headers,
  });
  if (
    !session ||
    !(
      session.user as {
        isAdmin?: boolean;
      }
    ).isAdmin
  )
    return null;
  return session;
}

export interface SecurityReportChange {
  ok: boolean;
  error?: string;
  deleted?: boolean;
  item?: SecurityReportDTO;
}

// ─── Admin: list by status (+ per-status counts) ────────────────────────────
export const listSecurityReports = createServerFn({
  method: 'GET',
})
  .validator((status: unknown) => (typeof status === 'string' ? status : 'NEW'))
  .handler(async ({ data: status }) => {
    const session = await requireAdminSession();
    if (!session) throw new Error('Forbidden');
    return securityReportsByStatus(status);
  });

// ─── Admin: update status / notes, or delete ────────────────────────────────
export const updateSecurityReport = createServerFn({
  method: 'POST',
})
  .validator((data: unknown) => data)
  .handler(async ({ data }): Promise<SecurityReportChange> => {
    const session = await requireAdminSession();
    if (!session) throw new Error('Forbidden');
    return changeSecurityReport(data, session.user.id);
  });
