/** Contracts for the bug bounty's triage. Client-safe: types only, by `import type`. */
import { endpoint } from '@/lib/contract/endpoint';
import type { SecurityReportDTO } from '@/lib/security-reports';

export const listAdminSecurityReportsApi = endpoint<{
  query: { status?: string | undefined };
  res: { items: SecurityReportDTO[]; counts: Record<string, number> };
}>()({ method: 'GET', path: '/api/admin/security-reports' });

export const changeAdminSecurityReportApi = endpoint<{
  body: { id: string; status?: string | undefined; adminNotes?: string | undefined; delete?: boolean | undefined };
  res: { ok: true };
}>()({ method: 'POST', path: '/api/admin/security-reports' });
