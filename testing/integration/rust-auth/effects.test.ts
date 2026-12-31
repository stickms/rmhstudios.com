// What a sign-in sets off (auth/effects.rs, auth/deletion.rs): the new-device alert and the lifting of a deletion's
// hold, row by row against Node's. Run as lib.ts says. No mail leaves: neither server has RESEND_API_KEY. The job
// cases need pg-boss's schema with the `account.billing-sync` queue, which the jobs worker makes.
import { expect, it } from "vitest";
import { NODE, RUST, describeRust, member, send, sql } from "./lib";

const CHROME =
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/141 Safari/537.36";
const FIREFOX =
  "Mozilla/5.0 (Windows NT 10.0; rv:145.0) Gecko/20100101 Firefox/145.0";

type Member = Awaited<ReturnType<typeof member>>;
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** What runs beside an answer has ended once the rows stop changing. */
async function settled<T>(read: () => Promise<T>): Promise<T> {
  let last = JSON.stringify(await read());
  for (let quiet = 0, turn = 0; quiet < 6 && turn < 100; turn++) {
    await sleep(150);
    const next = JSON.stringify(await read());
    quiet = next === last ? quiet + 1 : 0;
    last = next;
  }
  return read();
}

async function signIn(
  base: string,
  who: Member,
  agent: string,
  headers: Record<string, string> = {},
) {
  const got = await send(base, "/sign-in/email", {
    body: { email: who.email, password: who.password },
    headers: { "user-agent": agent, ...headers },
  });
  expect(got.status).toBe(200);
  return got;
}

/** A new member whose sign-up has set off all it does. */
async function ready(of: string) {
  const who = await member(of);
  await settled(() =>
    sql(`select kind from security_event where "userId" = $1`, [who.id]),
  );
  return who;
}

/** The rows of an alert, with the member's own ids named. */
async function alertRows(userId: string) {
  const notices = await sql(
    `select type, "actorId", "entityType", "entityId", preview, "previewKey", "previewParams", link, "groupKey", read
       from notification where "userId" = $1 order by "createdAt"`,
    [userId],
  );
  const mails = await sql(
    `select kind, "dedupeKey", "campaignId" from email_delivery where "userId" = $1`,
    [userId],
  );
  const events = await sql(
    `select kind, device from security_event where "userId" = $1 order by kind, device`,
    [userId],
  );
  const sessions = await sql<{ id: string }>(
    `select id, "deviceFp", "alertedAt" is not null as alerted from session where "userId" = $1 order by "createdAt"`,
    [userId],
  );
  let text = JSON.stringify({ notices, mails, events, sessions });
  sessions.forEach(
    (session, at) => (text = text.replaceAll(session.id, `<session ${at}>`)),
  );
  return JSON.parse(text) as {
    notices: any[];
    mails: any[];
    events: any[];
    sessions: any[];
  };
}

async function alerted(
  base: string,
  prepare?: (who: Member) => Promise<unknown>,
) {
  const who = await ready("alert");
  await prepare?.(who);
  await signIn(base, who, CHROME);
  const first = await settled(() => alertRows(who.id));
  await signIn(base, who, CHROME);
  const again = await settled(() => alertRows(who.id));
  return { first, again };
}

describeRust("the new-device alert", () => {
  it("writes the rows Node writes, once for a device", async () => {
    const [node, rust] = [await alerted(NODE), await alerted(RUST)];
    expect(rust).toEqual(node);
    expect(rust.first.notices).toHaveLength(1);
    expect(rust.first.mails).toEqual([
      {
        kind: "security",
        dedupeKey: "security:new-device:<session 1>",
        campaignId: null,
      },
    ]);
    expect(rust.again.notices).toHaveLength(1);
    expect(rust.again.mails).toHaveLength(1);
  });

  it("sends no mail to who turned security mail off, and still warns in the app", async () => {
    const off = (who: Member) =>
      sql(
        `insert into notification_preference ("userId", "emailSecurity", system) values ($1, false, false)`,
        [who.id],
      );
    const [node, rust] = [await alerted(NODE, off), await alerted(RUST, off)];
    expect(rust).toEqual(node);
    expect(rust.first.mails).toEqual([]);
    expect(rust.first.notices).toHaveLength(1);
  });

  it("stops at five security mails in an hour", async () => {
    const full = (who: Member) =>
      sql(
        `insert into email_delivery ("userId", kind, "dedupeKey")
           select $1, 'security', 'filled:' || n from generate_series(1, 5) n`,
        [who.id],
      );
    const [node, rust] = [await alerted(NODE, full), await alerted(RUST, full)];
    expect(rust).toEqual(node);
    expect(rust.first.mails).toHaveLength(5);
  });

  it("speaks the reader’s language where the build has it", async () => {
    // Needs a build with French catalogs (`pnpm i18n:pull` before it): without one, both servers write English.
    const french = async (base: string) => {
      const who = await ready("french");
      await signIn(base, who, FIREFOX, {
        cookie: "rmh-lang=fr",
        "accept-language": "es",
      });
      return (await settled(() => alertRows(who.id))).notices[0]
        .preview as string;
    };
    const [node, rust] = [await french(NODE), await french(RUST)];
    if (process.env.RUST_AUTH_CATALOGS)
      expect(rust).not.toBe("New sign-in from Firefox on Windows");
    else expect(rust).toBe(node);
  });
});

describeRust("a change to how an account signs in", () => {
  it("is told in the app and by mail as Node tells it", async () => {
    const removed = async (base: string) => {
      const who = await ready("passkey");
      await sql(
        `insert into passkey (id, "publicKey", "userId", "credentialID", counter, "deviceType", "backedUp")
           values ($1, 'k', $2, $1, 0, 'singleDevice', false)`,
        [`${who.id}-key`, who.id],
      );
      const got = await send(base, "/passkey/delete-passkey", {
        body: { id: `${who.id}-key` },
        cookie: who.cookie,
      });
      expect(got.status).toBe(200);
      const rows = await settled(() => alertRows(who.id));
      const mails = rows.mails.map((mail) => ({
        ...mail,
        dedupeKey: mail.dedupeKey.replace(/:\d+$/, ":<bucket>"),
      }));
      return { notices: rows.notices, mails };
    };
    const [node, rust] = [await removed(NODE), await removed(RUST)];
    expect(rust).toEqual(node);
    expect(rust.notices[0].entityId).toBe("sign-in-methods:passkey_removed");
    expect(rust.mails).toHaveLength(1);
  });
});

/** A member waiting to be deleted, with one of each thing a request pauses and some it must not give back. */
async function leaving(
  of: string,
  scheduled = true,
  banReason: string | null = null,
) {
  const who = await ready(of);
  const id = who.id;
  const key = (name: string, reason: string, revoked = false) =>
    sql(
      `insert into developer_api_key (id, "userId", name, prefix, "hashedKey", "suspendedAt", "suspendReason", "revokedAt")
         values ($1, $2, $3, 'p', $1, now(), $4, ${revoked ? "now()" : "null"})`,
      [`${id}-${name}`, id, name, reason],
    );
  await key("mine", "Account deletion requested");
  await key("admins", "abuse");
  await key("revoked", "Account deletion requested", true);
  await key("unheld", "Account deletion requested");
  const hook = (name: string, admin: boolean) =>
    sql(
      `insert into webhook_endpoint (id, "userId", url, secret, enabled, "failureCount", "adminDisabledAt", "updatedAt")
         values ($1, $2, 'https://example.test/h', 's', false, 3, ${admin ? "now()" : "null"}, '2020-01-01')`,
      [`${id}-${name}`, id],
    );
  await hook("mine", false);
  await hook("admins", true);
  const held = (names: string[]) => names.map((name) => `${id}-${name}`);
  await sql(
    `insert into deletion_hold ("userId", "keyIds", "webhookIds", "subscriptionIds", "billingSyncedAt", "createdAt")
       values ($1, $2, $3, '{sub_1}', now(), '2026-01-02 03:04:05.006')`,
    [id, held(["mine", "admins", "revoked"]), held(["mine", "admins"])],
  );
  for (const n of [1, 2]) {
    await sql(
      `insert into scheduled_post (id, "userId", content, "scheduledAt", "updatedAt")
         values ($1, $2, 'x', '2026-02-01', now())`,
      [`${id}-post${n}`, id],
    );
  }
  await sql(
    `update "user" set "deletionScheduledAt" = $2, "banReason" = $3 where id = $1`,
    [id, scheduled ? "2030-01-01" : null, banReason],
  );
  return who;
}

async function deletionRows(userId: string) {
  const user = await sql(
    `select "deletionScheduledAt" is not null as scheduled from "user" where id = $1`,
    [userId],
  );
  const keys = await sql(
    `select id, "suspendedAt" is null as live, "suspendReason" from developer_api_key where "userId" = $1 order by id`,
    [userId],
  );
  const hooks = await sql(
    `select id, enabled, "failureCount", "updatedAt" > '2021-01-01' as touched
       from webhook_endpoint where "userId" = $1 order by id`,
    [userId],
  );
  const hold = await sql(
    `select "keyIds", "webhookIds", "subscriptionIds", "billingSyncedAt" is null as unsynced
       from deletion_hold where "userId" = $1`,
    [userId],
  );
  const notices = await sql(
    `select type, "entityType", "entityId", preview, "previewKey", "previewParams", link from notification
       where "userId" = $1 and "entityType" <> 'security'`,
    [userId],
  );
  const events = await sql(
    `select kind, device, "ipHash", "sessionId" from security_event where "userId" = $1 and kind = 'deletion_cancelled'`,
    [userId],
  );
  const jobs = await sql(
    `select name, data, priority, state, singleton_key, expire_seconds, deletion_seconds, retry_limit, retry_delay,
            retry_backoff, retry_delay_max, policy, dead_letter, heartbeat_seconds, blocked, blocking,
            pending_dependencies, extract(epoch from keep_until - start_after)::int as keep
       from pgboss.job where name = 'account.billing-sync' and data->>'userId' = $1`,
    [userId],
  );
  return JSON.parse(
    JSON.stringify({
      user,
      keys,
      hooks,
      hold,
      notices,
      events,
      jobs,
    }).replaceAll(userId, "<me>"),
  );
}

async function back(base: string, of: Parameters<typeof leaving>) {
  const who = await leaving(...of);
  await signIn(base, who, "rust-auth-compare");
  return settled(() => deletionRows(who.id));
}

describeRust("signing back in", () => {
  it("calls the deletion off and lifts the hold as Node does", async () => {
    const [node, rust] = [
      await back(NODE, ["back"]),
      await back(RUST, ["back"]),
    ];
    expect(rust).toEqual(node);
    expect(rust.user).toEqual([{ scheduled: false }]);
    expect(rust.events).toHaveLength(1);
    expect(rust.jobs).toHaveLength(1);
    expect(rust.notices).toHaveLength(1);
  });

  it("retries a hold left behind with nothing pending", async () => {
    const [node, rust] = [
      await back(NODE, ["left", false]),
      await back(RUST, ["left", false]),
    ];
    expect(rust).toEqual(node);
    expect(rust.events).toEqual([]);
    expect(rust.hold[0].keyIds).toEqual([]);
  });

  it("leaves an anonymised account alone", async () => {
    for (const scheduled of [true, false]) {
      const rows = [];
      for (const base of [NODE, RUST]) {
        const who = await leaving("gone", scheduled);
        // A banned member cannot sign in, so the ban is read once the session is being made: by the reason alone.
        await sql(
          `update "user" set "banReason" = 'account_deleted' where id = $1`,
          [who.id],
        );
        await signIn(base, who, "rust-auth-compare");
        rows.push(await settled(() => deletionRows(who.id)));
      }
      expect(rows[1]).toEqual(rows[0]);
      expect(rows[1].jobs).toEqual([]);
    }
  });

  it("cancels once for sign-ins at the same moment", async () => {
    const who = await leaving("twice");
    await Promise.all([
      signIn(RUST, who, "rust-auth-compare"),
      signIn(NODE, who, "rust-auth-compare"),
    ]);
    const rows = await settled(() => deletionRows(who.id));
    expect(rows.events).toHaveLength(1);
    expect(rows.jobs).toHaveLength(1);
  });
});
