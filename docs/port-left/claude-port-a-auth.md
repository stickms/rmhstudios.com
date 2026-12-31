# Left to do: sign-in in Rust (claude/port-a-auth)

Every path of `/api/auth` is Node's until it is marked `ready` in `web-rs/crates/api/src/auth/`.

- Not ported, and left for last: Stripe (webhooks, checkout, the plugin's endpoints under `/api/auth/stripe` and
  `/api/auth/subscription`, and the customer it makes for a new member).
- Mail and in-app notices are not sent by Rust (`auth/effects.rs`). They wait for `api-notify`.
- Calls to other sites (Discord, GitHub, Steam, Turnstile) wait for an HTTPS client.
- Signing in does not yet lift the hold of an account that was waiting to be deleted (`restoreAfterCancel`).
