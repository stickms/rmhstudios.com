// The vibe room's script against both hubs. A Discord sign-in needs Discord and is not played here.
import { compare, db, seedPeople, sleep, type Client } from "./harness";

async function seed() {
  await seedPeople();
  await db.query(
    `insert into "vibe_page" (id, slug, title, prompt, "ownerId", status, "updatedAt", html, "conversationHistory")
     values ('v1', 'ready-one', 'A', 'p', 'alice', 'ready', now(), 'x', '[]'), ('v2', 'draft-one', 'B', 'p', 'alice', 'draft', now(), 'x', '[]')`,
  );
}

const sids = new Map<string, string>();

void compare(
  "vibe-room",
  seed,
  async (connect) => {
    sids.clear();
    const who = async (name: string | null, as: string) => {
      const c = await connect(name);
      sids.set(c.socket.id!, as);
      return c;
    };
    const a = await who("alice", "A");
    const b = await who("bob", "B");
    const g = await who(null, "G");
    const say = (c: Client, event: string, data?: unknown) => c.emit(`vibe:room:${event}`, data);
    await say(g, "join", { instanceId: "i1" });
    await say(a, "join", { instanceId: "no spaces" });
    await say(a, "join", null);
    await say(a, "send", { data: 1 });
    await say(a, "join", { instanceId: "i1" });
    await say(b, "join", { instanceId: "i1" });
    await say(b, "join", { instanceId: "i1" });
    await say(b, "select", { slug: "ready-one" });
    for (const slug of ["draft-one", "nothing", "bad slug", 7, "ready-one", null, "ready-one"]) await say(a, "select", { slug });
    await say(a, "select", {});
    await say(b, "away");
    await say(b, "away");
    await say(b, "active");
    await say(b, "send", { data: { n: 1.5, big: 1e21, s: "é" } });
    await say(b, "send", {});
    await say(b, "send", { data: "x".repeat(2046) });
    await say(b, "send", { data: "x".repeat(2047) });
    await say(a, "join", { instanceId: "i2" });
    await say(a, "join", { instanceId: "i1" });
    await say(b, "leave");
    await say(b, "join", { instanceId: "i1" });
    a.socket.close();
    await sleep(200);
    for (let i = 0; i < 31; i++) b.socket.emit("vibe:room:leave");
    await sleep(300);
    // Without the offsets the Node hub adds for its connection recovery.
    return [a.heard, b.heard, g.heard].map((heard) => heard.map((told) => told.slice(0, 2)));
  },
  (value) => JSON.parse(JSON.stringify(value), (_, v) => sids.get(v) ?? v),
);
