/**
 * How Better Auth finds the client's IP (`advanced.ipAddress` in `lib/auth.ts`): the key of its per-IP rate limits
 * on sign-in, sign-up, password reset, the verification code and two-factor, and the IP stored on a session.
 *
 * In production a request reaches Node through Cloudflare and then Apache (`deploy/apache/rmhstudios.conf`).
 * `mod_remoteip` sets the client from CF-Connecting-IP, trusted only from Cloudflare's ranges, and `mod_proxy_http`
 * appends that client to X-Forwarded-For. So the header at Node is `<what the client and Cloudflare sent>, <client>`,
 * at least two entries. Better Auth trusts a forwarded header only when it has exactly one entry unless
 * `trustedProxies` is set, so without this every visitor shared one bucket per path (`no-trusted-ip|/sign-in/email`)
 * and ten bad sign-ins a minute from anyone locked everyone out.
 *
 * With `trustedProxies` set, Better Auth reads the header from the right, skips the trusted entries and takes the
 * first other one: the hop Apache appended. Entries a client writes on the left are never reached. This is the same
 * choice as `getClientIp` in `lib/rate-limit.ts` (the rightmost entry, `TRUST_PROXY_HOPS=1`). Loopback is the only
 * trusted hop; Apache's own address never appears in the header.
 */
export const AUTH_IP_ADDRESS_OPTIONS: { ipAddressHeaders: string[]; trustedProxies: string[] } = {
  ipAddressHeaders: ['x-forwarded-for'],
  trustedProxies: ['127.0.0.1', '::1'],
};
