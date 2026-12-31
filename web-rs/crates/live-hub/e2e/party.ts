// Parties against both hubs: who may be invited, the leader's powers, and a game queued on each side with its ticket.
import { io } from "socket.io-client";
import { PROTOCOL_VERSION } from "../../../../lib/shared/realtime/protocol";
import { compare, db, seedPeople, sleep, type Client, type Connect } from "./harness";
import { plain } from "./plain";

async function seed() {
  await seedPeople();
  await db.query(`truncate "notification"`);
  await db.query(
    `insert into "follow" (id, "followerId", "followingId") values ('f1','bob','alice'), ('f2','carol','alice'), ('f3','dave','alice'), ('f4','alice','erin')`,
  );
  await db.query(`insert into "user_block" (id, "blockerId", "blockedId") values ('b1','dave','alice')`);
}

/** A game's socket, which asks for `hub` or for none. */
async function game(name: string, hub?: string) {
  const socket = io(`http://127.0.0.1:${process.env.E2E_PORT}`, {
    path: "/socket/",
    ...(hub ? { query: { hub } } : {}),
    transports: ["websocket"],
    extraHeaders: { origin: "http://e2e.test" },
    auth: { protocol: PROTOCOL_VERSION, token: `t-${name}` },
  });
  const heard: unknown[][] = [];
  socket.onAny((...told) => heard.push(told.slice(0, 2)));
  await new Promise<void>((resolve) => socket.once("connect", () => resolve()));
  return { socket, heard };
}

async function play(connect: Connect) {
  const c: Record<string, Client> = {};
  for (const name of ["alice", "bob", "carol", "dave", "erin"]) c[name] = await connect(name);
  const guest = await connect(null);
  const say = async (who: Client, event: string, data?: unknown) => {
    await who.emit(event, data);
    await sleep(100);
  };
  const last = (who: string, event: string) => c[who].heard.filter(([e]) => e === event).at(-1)![1] as any;

  await say(guest, "party:create");
  await say(c.alice, "party:invite", { userId: "bob" });
  await say(c.alice, "party:create");
  for (const userId of ["bob", "bob", "carol", "dave", "erin", "alice"]) await say(c.alice, "party:invite", { userId });
  const partyId = last("bob", "party:invited").partyId;
  await say(c.erin, "party:accept", { partyId });
  await say(c.erin, "party:accept", { partyId: "pty_none" });
  await say(c.bob, "party:accept", { partyId });
  await say(c.carol, "party:accept", { partyId });
  await say(c.bob, "party:queue", { game: "globeset" });
  await say(c.bob, "party:kick", { userId: "carol" });
  await say(c.bob, "party:transfer", { userId: "bob" });
  await say(c.alice, "party:kick", { userId: "carol" });
  await say(c.carol, "party:accept", { partyId });
  await say(c.bob, "party:invite", { userId: "carol" });
  await say(c.alice, "gcall:lookup", { origin: "party", originId: partyId });
  await say(c.erin, "gcall:lookup", { origin: "party", originId: partyId });
  await say(c.alice, "party:queue", { game: "rmhbox" });

  // A game served by Node, whose socket seats the member by the ticket.
  await say(c.alice, "party:queue", { game: "laundry-sort" });
  await sleep(400);
  const sorter = await game("bob");
  sorter.socket.emit("ls:ticket", { token: last("bob", "party:ticket").token });
  await sleep(300);
  // And one served by Rust.
  await say(c.alice, "party:queue", { game: "globeset" });
  await sleep(400);
  const racer = await game("bob", "globeset");
  racer.socket.emit("globeset:ticket", { ticket: last("bob", "party:ticket").token });
  await sleep(300);

  await say(c.alice, "party:transfer", { userId: "bob" });
  await say(c.bob, "party:leave");
  c.alice.socket.close();
  await sleep(300);
  sorter.socket.close();
  racer.socket.close();
  const rows = (
    await db.query(
      `select "userId", "actorId", type, "entityType", preview, "previewKey", "previewParams", link from "notification" order by "userId"`,
    )
  ).rows;
  const told = Object.fromEntries(Object.entries({ ...c, guest }).map(([name, x]) => [name, x.heard.map((h) => h.slice(0, 2))]));
  const joined = (heard: unknown[][]) => heard.map(([event]) => event).filter((e) => String(e).match(/^(ls|globeset):(joined|lobby|error)/));
  return { told, rows, sorter: joined(sorter.heard), racer: joined(racer.heard) };
}

void compare("party", seed, play, plain);
