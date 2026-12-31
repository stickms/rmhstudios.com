/** get-session, the list of sessions, ending them, sign-out and the limits on password sign-in, in both servers. */
import { expect, it } from "vitest";
import {
  NODE,
  RUST,
  describeRust,
  freshIp,
  member,
  plain,
  send,
  shape,
  sql,
  type Sent,
} from "./lib";

const SERVERS = [NODE, RUST];
/** The same request to both, each with its own member made the same way. */
async function both<T>(
  run: (base: string, who: Awaited<ReturnType<typeof member>>) => Promise<T>,
): Promise<[T, T]> {
  const results: T[] = [];
  for (const base of SERVERS)
    results.push(await run(base, await member("sess")));
  return results as [T, T];
}
const same = async (run: Parameters<typeof both>[0]) => {
  const [node, rust] = await both(run);
  expect(rust).toEqual(node);
};
/** The answer without what names the member. */
const bare = (got: Awaited<ReturnType<typeof send>>, email: string) => {
  const s = shape(got);
  return {
    ...s,
    body: s.body
      .replaceAll(email, "<email>")
      .replace(/"handle":"[^"]*"/g, '"handle":"<h>"')
      .replace(/"ipAddress":"[^"]*"/g, ""),
  };
};
const tokenOnly = (cookie: string) =>
  cookie
    .split("; ")
    .filter((c) => c.startsWith("better-auth.session_token="))
    .join("; ");
const count = async (id: string) =>
  (await sql('select 1 from session where "userId" = $1', [id])).length;

describeRust("sessions", () => {
  it("answers get-session from the copy, from the row, and for each kind of bad cookie", async () => {
    await same(async (base, who) => {
      const cases: Sent[] = [
        { cookie: who.cookie },
        { cookie: tokenOnly(who.cookie) },
        {},
        { cookie: "better-auth.session_token=abc.def" },
        {
          cookie: tokenOnly(who.cookie).replace(
            /session_token=./,
            "session_token=_",
          ),
        },
        { cookie: `${tokenOnly(who.cookie)}; better-auth.session_data=junk` },
      ];
      const all = [];
      for (const one of cases)
        all.push(bare(await send(base, "/get-session", one), who.email));
      await sql(
        `update session set "expiresAt" = now() - interval '1 day' where "userId" = $1`,
        [who.id],
      );
      all.push(
        bare(
          await send(base, "/get-session", { cookie: who.cookie }),
          who.email,
        ),
      );
      all.push(
        bare(
          await send(base, "/get-session", { cookie: tokenOnly(who.cookie) }),
          who.email,
        ),
      );
      return [all, await count(who.id)];
    });
  });

  it("reads the other server’s cookies", async () => {
    for (const [makes, reads] of [SERVERS, [...SERVERS].reverse()]) {
      const who = await member("cross");
      const signed = await send(makes!, "/sign-in/email", {
        body: { email: who.email, password: who.password },
      });
      for (const cookie of [signed.cookie, tokenOnly(signed.cookie)]) {
        const got = await send(reads!, "/get-session", { cookie });
        expect(got.json?.user?.email).toBe(who.email);
      }
    }
  });

  it("lists and ends sessions, and signs out", async () => {
    for (const path of [
      "/list-sessions",
      "/revoke-other-sessions",
      "/revoke-sessions",
      "/revoke-session",
      "/sign-out",
    ]) {
      await same(async (base, who) => {
        const second = await send(base, "/sign-in/email", {
          body: { email: who.email, password: who.password },
        });
        const stranger = await member("stranger");
        const body =
          path === "/revoke-session"
            ? { token: second.json.token }
            : path === "/list-sessions"
              ? undefined
              : {};
        const out = [];
        // Nobody, another site, a stale session made too old to list, then the member.
        out.push(shape(await send(base, path, { body })));
        out.push(
          shape(
            await send(base, path, {
              body,
              cookie: who.cookie,
              origin: "https://evil.test",
            }),
          ),
        );
        out.push(
          bare(await send(base, path, { body, cookie: who.cookie }), who.email),
        );
        out.push(
          bare(await send(base, path, { body, cookie: who.cookie }), who.email),
        );
        if (path === "/revoke-session") {
          out.push(
            shape(
              await send(base, path, {
                body: { token: stranger.token },
                cookie: who.cookie,
              }),
            ),
          );
          out.push(
            shape(await send(base, path, { body: {}, cookie: who.cookie })),
          );
        }
        return [
          out.map((o) => ({
            ...o,
            body: o.body.replace(/"ipAddress":"[^"]*"/g, ""),
          })),
          await count(who.id),
          await count(stranger.id),
        ];
      });
    }
  });

  it("refuses a day-old session the list", async () => {
    await same(async (base, who) => {
      await sql(
        `update session set "createdAt" = now() - interval '2 days' where "userId" = $1`,
        [who.id],
      );
      return shape(
        await send(base, "/list-sessions", { cookie: tokenOnly(who.cookie) }),
      );
    });
  });

  it("locks an address after ten wrong passwords, and limits one caller", async () => {
    await same(async (base, who) => {
      const wrong = () =>
        send(base, "/sign-in/email", {
          body: { email: who.email, password: "not the password" },
        });
      const burst = (await Promise.all(Array.from({ length: 14 }, wrong)))
        .map((g) => `${g.status} ${g.json?.code}`)
        .sort();
      const right = shape(
        await send(base, "/sign-in/email", {
          body: { email: who.email, password: who.password },
        }),
      );
      return [burst, right];
    });
    await same(async (base) => {
      const ip = freshIp();
      const all = [];
      for (let n = 0; n < 11; n++)
        all.push(
          await send(base, "/sign-in/email", {
            body: { email: "x", password: "y" },
            ip,
          }),
        );
      return all.map((g) => [
        g.status,
        plain(g.text),
        g.headers["x-retry-after"] !== undefined,
      ]);
    });
  });
});
