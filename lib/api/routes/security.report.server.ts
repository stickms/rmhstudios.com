import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { sendSecurityReportApi } from '@/lib/security-report.contract';
import { receiveSecurityReport } from '@/lib/security-report.server';

// Anyone may report; the shared function has the limit of its own and checks what it was sent.
export const route = apiRoute('/api/security/report', {
  POST: implement(sendSecurityReportApi, { auth: 'none' }, async ({ request }) =>
    receiveSecurityReport(request, await request.json().catch(() => null)),
  ),
});
