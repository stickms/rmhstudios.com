/** Contract for POST /api/security/report. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { SecurityReportResult } from '@/lib/security-report.server';

export const sendSecurityReportApi = endpoint<{
  body: unknown;
  res: SecurityReportResult;
}>()({
  method: 'POST',
  path: '/api/security/report',
});
