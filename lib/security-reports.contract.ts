/** Contracts for /api/admin/security-reports (admin only). Client-safe: types only. */
import { endpoint } from '@/lib/contract/endpoint';
import type { SecurityReportChange, SecurityReportDTO } from '@/lib/security-reports';

export const listSecurityReportsApi = endpoint<{
  query: { status: string };
  res: { items: SecurityReportDTO[]; counts: Record<string, number> };
}>()({ method: 'GET', path: '/api/admin/security-reports' });

/** One change: a status, the triage notes, or `delete: true`. A refusal answers `{ error }`. */
export const changeSecurityReportApi = endpoint<{
  body: { id: string; status?: string; adminNotes?: string; delete?: boolean };
  res: SecurityReportChange;
}>()({ method: 'POST', path: '/api/admin/security-reports' });
