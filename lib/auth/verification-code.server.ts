/**
 * The six-digit email code (Better Auth's emailOTP plugin, wired in `lib/auth.ts`) confirms the address of an account
 * made with a password, which then signs in (`autoSignInAfterVerification`). The person typing it proved the password
 * at sign-up or sign-in a moment earlier, so it is not a way into an account on its own:
 *
 *  - **A code is mailed only to an account it can confirm.** `/email-otp/send-verification-otp` is anonymous and
 *    answers `{ success: true }` for any address. An account whose address is already confirmed, one with a second
 *    factor, and one with no password (a provider passed its address on unconfirmed) get no mail.
 *  - **A code never opens any other account.** `/email-otp/verify-email` creates a session outside the password, the
 *    two-factor step, the per-address lock and the recovery hold a reset starts. For those accounts it is refused
 *    before the code is checked, with the answer a wrong code gets, so the refusal says nothing about the address.
 *    Without the password rule, whoever holds the inbox of an address a provider never confirmed would sign in to
 *    that provider account (the same reason `mayReceiveResetLink` sends such an account no reset link).
 *    `beforeEmailVerification` refuses a confirmed or two-factor account again, right before Better Auth marks the
 *    address and signs in.
 *  - **One account cannot be mailed without bound.** Better Auth's limit on the endpoint is per IP;
 *    `VERIFY_CODES_PER_HOUR` caps the codes one account receives, whatever the number of IPs asking. Sign-up, sign-in
 *    before confirming and "Send a new code" all send through here, so the one cap covers them all.
 *
 * Nothing here may make an existing address answer slower than an unknown one, so the send returns at once and does
 * its work in the background.
 */
import { APIError } from 'better-auth/api';
import { prisma } from '@/lib/prisma.server';
import { sendEmail } from '@/lib/email/send.server';
import { rateLimit } from '@/lib/rate-limit';
import { redisRateLimit } from '@/lib/redis.server';
import { CREDENTIAL_PROVIDER_ID } from '@/lib/auth/providers';

/** The emailOTP endpoint that confirms an address with a code (and, with auto sign-in, signs in). */
export const VERIFY_EMAIL_CODE_PATH = '/email-otp/verify-email';

/** Verification codes one account may receive per hour, across every IP that asks. */
export const VERIFY_CODES_PER_HOUR = 5;
const VERIFY_CODE_WINDOW_MS = 60 * 60 * 1000;

interface CodeAccount {
  emailVerified?: boolean | null;
  twoFactorEnabled?: boolean | null;
}

/** Whether the account's state lets a code confirm (and so sign in): never confirmed, no second factor. */
export function codeMayConfirm(user: CodeAccount): boolean {
  return !user.emailVerified && !user.twoFactorEnabled;
}

/** The answer a wrong code gets (Better Auth's `INVALID_OTP`), so a refusal reads like one. */
function invalidCode(): APIError {
  return new APIError('BAD_REQUEST', { message: 'Invalid OTP', code: 'INVALID_OTP' });
}

/** `emailVerification.beforeEmailVerification`: the last check before Better Auth marks the address and signs in. */
export async function assertCodeMayConfirm(user: CodeAccount): Promise<void> {
  if (!codeMayConfirm(user)) throw invalidCode();
}

interface VerifyEmailCtx {
  path?: string;
  body?: unknown;
  context: {
    internalAdapter: {
      findUserByEmail: (email: string) => Promise<{ user: CodeAccount & { id: string } } | null>;
      findAccounts: (userId: string) => Promise<{ providerId: string }[]>;
    };
  };
}

/**
 * `hooks.before` for `/email-otp/verify-email`: refuse every account a code may not open (see the module comment)
 * before the code is checked, so no session is ever created for it and none of the code's attempts is spent.
 */
export async function refuseCodeForAccount(ctx: VerifyEmailCtx): Promise<void> {
  if (ctx.path !== VERIFY_EMAIL_CODE_PATH) return;
  const email = (ctx.body as { email?: unknown } | undefined)?.email;
  if (typeof email !== 'string') return;
  // The same lookup the endpoint makes after checking the code. No account: the endpoint answers as it always has.
  const found = await ctx.context.internalAdapter.findUserByEmail(email.toLowerCase());
  if (!found) return;
  if (!codeMayConfirm(found.user)) throw invalidCode();
  const accounts = await ctx.context.internalAdapter.findAccounts(found.user.id);
  if (!accounts.some((a) => a.providerId === CREDENTIAL_PROVIDER_ID)) throw invalidCode();
}

/** Count one code against the account's hourly allowance. Shared across processes when Redis is up. */
export async function takeVerifyCodeAllowance(userId: string): Promise<boolean> {
  const key = `verify-code:${userId}`;
  const shared = await redisRateLimit(key, VERIFY_CODES_PER_HOUR, VERIFY_CODE_WINDOW_MS);
  if (shared) return shared.allowed;
  return rateLimit(userId, {
    prefix: 'verify-code',
    limit: VERIFY_CODES_PER_HOUR,
    windowMs: VERIFY_CODE_WINDOW_MS,
    applyMultiplier: false,
  }).allowed;
}

/**
 * The emailOTP plugin's `sendVerificationOTP`. Better Auth calls it only for an address that has an account, after it
 * stored the code. Returns at once (see the module comment); the background work decides whether the code is mailed.
 */
export function onVerificationCodeRequested(
  data: { email: string; otp: string; type: string },
  message: (otp: string) => { subject: string; html: string; text: string },
): void {
  const { email, otp, type } = data;
  // Only a verification code is ever sent: the other kinds are disabled in `disabledPaths`, and this refuses them too.
  if (type !== 'email-verification') return;
  void (async () => {
    // `email` is the account's own address as stored (Better Auth passes the row's, not the one typed).
    const user = await prisma.user.findUnique({
      where: { email },
      select: { id: true, emailVerified: true, twoFactorEnabled: true },
    });
    if (!user || !codeMayConfirm(user)) return;
    const password = await prisma.account.findFirst({
      where: { userId: user.id, providerId: CREDENTIAL_PROVIDER_ID },
      select: { id: true },
    });
    if (!password) return;
    if (!(await takeVerifyCodeAllowance(user.id))) return;
    await sendEmail({ to: email, ...message(otp) });
  })().catch((err) => console.error('[auth] verification code send failed:', err));
}
