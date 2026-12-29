/** A bug-bounty report from anyone: what the form on /security sends (`POST /api/security/report`). */
import { db } from '@/lib/db.server';
import { auth } from '@/lib/auth';
import { rateLimit, getClientIp } from '@/lib/rate-limit';
import { hashIp } from '@/lib/hash-ip.server';
import { securityReportInputSchema } from '@/lib/security-report-schema';

export type SecurityReportResult = { ok: true } | { ok: false; error: string };

export async function receiveSecurityReport(request: Request, data: unknown): Promise<SecurityReportResult> {
  const ip = getClientIp(request);

  // 5 reports/hour/IP — generous for real researchers, closes spam floods.
  const { allowed, retryAfter } = rateLimit(ip, {
    limit: 5,
    windowMs: 60 * 60_000,
    prefix: 'security-report',
  });
  if (!allowed) {
    const mins = Math.max(1, Math.ceil(retryAfter / 60));
    return {
      ok: false,
      error: `You've submitted several reports recently. Please try again in ${mins} minute${mins === 1 ? '' : 's'}.`,
    };
  }

  const parsed = securityReportInputSchema.safeParse(data);
  if (!parsed.success) {
    return {
      ok: false,
      error: parsed.error.issues[0]?.message ?? 'Please check the form and try again.',
    };
  }
  const input = parsed.data;

  // Honeypot tripped — pretend success so bots don't learn, but drop it.
  if (input.company)
    return {
      ok: true,
    };

  const session = await auth.api
    .getSession({
      headers: request.headers,
    })
    .catch(() => null);
  const ipHash = ip ? hashIp(ip) : null;

  try {
    await db.securityReport.create({
      data: {
        title: input.title,
        category: input.category,
        severity: input.severity,
        affectedArea: input.affectedArea || null,
        description: input.description,
        reporterName: input.reporterName || null,
        reporterEmail: input.reporterEmail || null,
        userId: session?.user?.id ?? null,
        ipHash,
      },
    });
    return {
      ok: true,
    };
  } catch (err) {
    console.error('[security-report] create failed:', err);
    return {
      ok: false,
      error: 'Something went wrong saving your report. Please try again, or email security@rmhstudios.com.',
    };
  }
}
