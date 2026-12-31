# Left to do: sign-in in Rust (claude/port-a-auth)

Every path of `/api/auth` that the site uses is in `web-rs/crates/api/src/auth/` and compared with Node's by the files in
`testing/integration/rust-auth/` (how to run them: the top of `lib.ts`). One path goes back to Node by its name in
`WEB_RS_API_OFF` (`/api/auth/callback/:id`), all of them by `/api/auth/$`.

## Stays Node's

- Stripe: webhooks, checkout and the plugin's `/api/auth/stripe` and `/api/auth/subscription` paths.
- `/sign-up/email` and `/request-password-reset` while Turnstile is configured.
- The Discord and GitHub paths while either has no credentials, or another provider is configured.
- Everything, with `BETTER_AUTH_RATE_LIMIT_DB=1`, a pattern in `BETTER_AUTH_TRUSTED_ORIGINS`, or
  `BETTER_AUTH_SECRETS`.
- Passkey attestations other than `none` and `packed` self-attestation are refused (the site asks for `none`).

## Not proven

- No real Discord, GitHub or Steam has been spoken to: the exchanges are compared against a stand-in
  (`auth/social/tests.rs`, needs `RUST_AUTH_DB`).
- No mail has gone through Resend, and no customer has been made at Stripe.
- `__Secure-` cookies on https, `PASSKEY_ORIGIN` and `PASSKEY_RP_ID`.
- An app's sign-in resumed after a social or two-step sign-in.
- Firefox with a passkey.

## Running the comparisons

- `social.test.ts` needs a Node of its own with fake provider credentials, one worker (`NITRO_CLUSTER_WORKERS=1`, or
  each worker counts its own rate limit) and `fetch` sent to the stand-in (the top of the file).
- `INTEGRATION_BASE_URL` has to be `BETTER_AUTH_URL`: the shared setup posts from that origin.
