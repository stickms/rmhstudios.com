import { createAuthClient } from 'better-auth/react';
// In scope so the declaration emit can name the Stripe types better-auth's Stripe plugin puts in this module's inferred
// export types (`Stripe.Checkout.Session`, ...). Without it the lib project fails TS2883: they live in stripe's internal
// modules, which no import specifier reaches. Re-exported at the end, since no code here uses it.
import type Stripe from 'stripe';
import { stripeClient } from '@better-auth/stripe/client';
import { passkeyClient } from '@better-auth/passkey/client';
import { customSessionClient, emailOTPClient, twoFactorClient } from 'better-auth/client/plugins';
import type { auth } from '@/lib/auth';
import { refreshLiveSession } from '@/lib/session/live-session';

export const authClient = createAuthClient({
  plugins: [
    stripeClient({
      subscription: true,
    }),
    passkeyClient(),
    emailOTPClient(),
    // Optional two-step verification. No redirect callback: /login reads `twoFactorRedirect` from the
    // sign-in response itself and shows the code step in place.
    twoFactorClient(),
    customSessionClient<typeof auth>(),
  ],
});

// The shell reads the session from `lib/session/live-session.ts`, which keeps this
// module (and its plugins) out of the entry. This client is never a second source
// of it: when a request made through it changes the session (sign-in, sign-out,
// profile update) the session signal flips and the live store asks again.
// `listen` reports the current value at once; only later flips are changes.
if (typeof window !== 'undefined') {
  let listening = false;
  authClient.$store.listen('$sessionSignal', () => {
    if (listening) refreshLiveSession();
  });
  listening = true;
}

/** The Stripe namespace this module's declarations name (see the import). */
export type { Stripe };
