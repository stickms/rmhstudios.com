import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { initiateRmhCodeAuthApi } from '@/lib/rmhcode/tokens.contract';
/**
 * Initiate OAuth flow for CLI authentication.
 * Called when user clicks "Authorize" on the auth page.
 * POST /api/rmhcode/auth/initiate
 */

import { randomBytes } from 'crypto';
import { prisma } from '@/lib/prisma.server';
import { hashRmhCodeToken } from '@/lib/rmhcode-auth';
import { parseCliCallback } from '@/lib/rmhcode/callback';
import { z } from 'zod';

const initiateSchema = z.object({
  sessionId: z.string().min(1).max(100),
  // The page sends the token to this URL, so never mint one for anything but the CLI's loopback
  // listener (same rule as the page: `javascript://localhost/...` has hostname localhost too).
  callback: z
    .string()
    .max(2048)
    .refine((cb) => parseCliCallback(cb) !== null, { message: 'Invalid callback URL' }),
});

// Token validity: 30 days
const TOKEN_EXPIRY_MS = 30 * 24 * 60 * 60 * 1000;

export const route = apiRoute('/api/rmhcode/auth/initiate', {
  POST: implement(
    initiateRmhCodeAuthApi,
    {
      rateLimit: {
        limit: 10,
        windowMs: 60 * 60 * 1000,
        prefix: 'rmhcode-oauth',
        message: 'Too many requests. Please try again later.',
      },
      body: initiateSchema,
      allowEmptyBody: true,
      verboseValidationErrors: true,
    },
    // `body` is validated by the wrapper but unused here — the CLI's
    // sessionId is checked for shape only, never read, and the callback must
    // be the CLI's loopback listener or nothing is minted.
    async ({ session }) => {
      const token = randomBytes(32).toString('hex');

      // Store only the token's hash with the CLI session name.
      await prisma.rmhCodeToken.create({
        data: {
          userId: session.user.id,
          token: hashRmhCodeToken(token),
          name: `CLI Login (${new Date().toLocaleDateString()})`,
          expiresAt: new Date(Date.now() + TOKEN_EXPIRY_MS),
        },
      });

      return Response.json({
        token,
        user: {
          id: session.user.id,
          name: session.user.name,
          username: (session.user as { username?: string }).username,
        },
      });
    },
  ),
});
