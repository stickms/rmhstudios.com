// ─────────────────────────────────────────────────────────────────────────────
// The Rust games' Discord Activity mode (`kit::discord`) against a stand-in for Discord: a parent frame that answers the
// embedded SDK's messages, on https://discord.com, with the Activity framed in it on a discordsays.com origin. Every
// request is answered here, so it needs no server, database or network. The head, the sheet and the SDK's script are
// made by `scripts/web-rs/play.ts`, the document around them as `play.rs` writes it, and the production Content Security
// Policy is read from the Apache vhost. The token exchange and the hub are stand-ins too.
//
//   pnpm tsx testing/e2e/discord-activity.mjs [--browser firefox] [--shots <folder>]
//
// What it cannot say: what Discord's own client does, its proxy, and the real hub and token endpoint.
// ─────────────────────────────────────────────────────────────────────────────
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import playwright from "playwright";

const { values: args } = parseArgs({
  options: {
    browser: { type: "string", default: "chromium" },
    shots: { type: "string" },
  },
});
const ROOT = new URL("../../", import.meta.url).pathname;
const WORKSPACE = join(ROOT, "web-rs");
const PARENT = "https://discord.com";
const APP = "https://123456789012345678.discordsays.com";
const QUERY =
  "frame_id=f1&instance_id=i1&platform=desktop&channel_id=42&guild_id=7";
const TOKEN = "stand-in-token";

Object.assign(process.env, {
  WEB_RS_WAITING: "1",
  VITE_DISCORD_ACTIVITY_CLIENT_ID: "123456789012345678",
  VITE_RMHBOX_SOCKET_URL: "https://box.rmhstudios.com",
});

// The WebAssembly, as `games.mjs` builds it, and what `play.json` would say of the game.
const out = mkdtempSync(join(tmpdir(), "discord-activity-"));
const target = join(
  process.env.CARGO_TARGET_DIR ?? join(WORKSPACE, "target"),
  "games",
);
execFileSync(
  "node",
  [join(ROOT, "scripts/web-rs/games.mjs"), "--quick", "--out", out, "rmhbox"],
  {
    env: { ...process.env, CARGO_TARGET_DIR: join(target, "..") },
    stdio: ["ignore", "ignore", "inherit"],
  },
);
const script = JSON.parse(readFileSync(join(out, "games.json"), "utf8")).rmhbox;
const { page: made } = await import("../../scripts/web-rs/play.ts");
const files = new Map();
const game = await made("rmhbox", files, "");

const csp = /Content-Security-Policy "(default-src[^"]+)"/.exec(
  readFileSync(join(ROOT, "deploy/apache/rmhstudios.conf"), "utf8"),
)[1];
const block = (value) => JSON.stringify(value).replaceAll("<", "\\u003c");

/** `Games::draw` in play.rs, for a visitor. */
function document(path) {
  const sub = game.pages.find((page) => page.path === path);
  if (!sub) return null;
  const { ground, ink } = sub.look;
  return `<!DOCTYPE html><html lang="en" dir="ltr"><head>${sub.head}<link rel="modulepreload" href="/assets/rs/${script.js}"><style data-play>html,body{background:${ground}!important;color:${ink}}${game.css}</style></head><body><div id="play"></div><script type="application/json" id="play-seed">${block({ user: null, title: sub.title, hub: { ...game.hub, url: process.env.VITE_RMHBOX_SOCKET_URL }, assets: null })}</script><script type="module" src="/assets/rs/${script.js}"></script></body></html>`;
}

/** A page that stands where a game of React's would, and shakes hands with the same script. */
const stand = () =>
  `<!DOCTYPE html><html><head>${game.pages.find((p) => p.path === "/discord").head}<script type="module">
    window.__rmhDiscord.start((name) => { window.document.body.textContent += name + ' '; });
  </script></head><body>handed over </body></html>`;

/** Discord's side of the SDK's protocol: `[opcode, payload]`. */
function parent(path) {
  return `<!DOCTYPE html><html><body style="margin:0"><iframe id="app" src="${APP}${path}?${QUERY}" style="border:0;width:100vw;height:100vh"></iframe>
<script>
  const me = { id: '2', username: 'ada', discriminator: '0', avatar: null, global_name: 'Ada' };
  const grace = { ...me, id: '1', username: 'grace', global_name: 'Grace' };
  window.seen = [];
  const frame = () => document.getElementById('app').contentWindow;
  const post = (message) => frame().postMessage([1, message], '${APP}');
  window.dispatch = (evt, data) => post({ cmd: 'DISPATCH', evt, nonce: null, data });
  addEventListener('message', (event) => {
    if (event.origin !== '${APP}' || !Array.isArray(event.data)) return;
    const [opcode, data] = event.data;
    if (opcode === 0) {
      seen.push({ cmd: 'HANDSHAKE', args: data });
      window.dispatch('READY', { v: 1, config: { cdn_host: 'cdn.discordapp.com', api_endpoint: '//discord.com/api', environment: 'production' } });
      return;
    }
    const { cmd, args, nonce, evt } = data;
    if (cmd !== 'CAPTURE_LOG') seen.push({ cmd, args, evt });
    else seen.push({ cmd, args });
    const reply = (value) => post({ cmd, nonce, evt: null, data: value });
    if (cmd === 'AUTHORIZE') reply({ code: 'stand-in-code' });
    else if (cmd === 'AUTHENTICATE') reply({ access_token: '${TOKEN}', user: { ...me, public_flags: 0 }, scopes: ['identify'], expires: '2030-01-01T00:00:00.000Z', application: { id: '123456789012345678', description: '', name: 'RMH' } });
    else if (cmd === 'GET_ACTIVITY_INSTANCE_CONNECTED_PARTICIPANTS') reply({ participants: [grace, me].map((p) => ({ ...p, bot: false, flags: 0 })) });
    else if (cmd === 'SET_ACTIVITY') reply(args.activity);
    else reply({ evt: null });
  });
</script></body></html>`;
}

const player = (id, name) => ({
  userId: id,
  userName: name,
  avatarUrl: null,
  isConnected: true,
  isReady: false,
  isAway: false,
  score: 0,
  roundScore: 0,
  isHost: id === "u1",
});
const SNAPSHOT = {
  lobbyId: "ABC234",
  hostUserId: "u1",
  state: "WAITING",
  settings: {
    isPublic: true,
    maxPlayers: 8,
    maxSpectators: 20,
    allowMidGameJoin: true,
    allowSpectatorPromotion: true,
    autoStartThreshold: null,
    gameDurationOverride: null,
  },
  players: [player("u1", "Ada"), player("u2", "Grace")],
  spectators: [],
  currentGame: null,
  selectedGame: null,
  roundNumber: 0,
  chat: [],
  myRole: "player",
  myUserId: "u1",
  seq: 1,
  matchHistory: [],
  timer: null,
};

const browser = await playwright[args.browser].launch({
  executablePath:
    args.browser === "chromium"
      ? process.env.CHROMIUM_PATH || undefined
      : undefined,
});
let failed = true;
try {
  const context = await browser.newContext({
    viewport: { width: 420, height: 720 },
  });
  const page = await context.newPage();
  const errors = [];
  const logs = [];
  const exchanges = [];
  const sockets = [];
  const addresses = [];
  page.on("pageerror", (error) => errors.push(String(error)));
  page.on("console", (message) => {
    logs.push(message.text());
    if (/Content Security Policy|Content-Security-Policy/.test(message.text()))
      errors.push(message.text());
  });
  let refuse = false;

  await context.route("**/*", async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    addresses.push(url.href);
    const html = (body, headers = {}) =>
      route.fulfill({ contentType: "text/html", body, headers });
    if (url.origin === PARENT)
      return html(parent(url.searchParams.get("open")));
    if (url.origin !== APP) return route.abort();
    const { pathname } = url;
    if (pathname === "/api/discord/token") {
      exchanges.push(request.postDataJSON());
      return refuse
        ? route.fulfill({
            status: 502,
            json: { error: "Token exchange failed" },
          })
        : route.fulfill({ json: { access_token: TOKEN, linkedUserId: null } });
    }
    if (pathname === "/api/discord/vibe-launch")
      return route.fulfill({ json: { slug: null } });
    if (pathname === "/discord/lights-out")
      return html(stand(), { "content-security-policy": csp });
    const drawn = document(pathname);
    if (drawn) return html(drawn, { "content-security-policy": csp });
    const name = pathname.split("/").pop();
    if (pathname.startsWith("/assets/rs/play/") && files.has(name))
      return route.fulfill({
        body: files.get(name),
        contentType: name.endsWith(".js") ? "text/javascript" : "font/woff2",
      });
    if (
      pathname === `/assets/rs/${script.js}` ||
      pathname === `/assets/rs/${script.wasm}`
    )
      return route.fulfill({
        body: readFileSync(join(out, name)),
        contentType: name.endsWith(".js")
          ? "text/javascript"
          : "application/wasm",
      });
    return route.fulfill({ status: 204 });
  });

  // The hub, through Discord's proxy: the address `patchUrlMappings` rewrote it to.
  await context.routeWebSocket(/socket|rmhbox-ws/, (ws) => {
    const socket = { url: ws.url(), auth: null, events: [] };
    sockets.push(socket);
    const event = (name, data) => ws.send(`42${JSON.stringify([name, data])}`);
    ws.onMessage((message) => {
      if (message.startsWith("40")) {
        socket.auth = JSON.parse(message.slice(2) || "null");
        ws.send('40{"sid":"s1"}');
      } else if (message.startsWith("42")) {
        const [name] = JSON.parse(message.slice(2));
        socket.events.push(name);
        if (name === "rmhbox:lobby:auto_join")
          event("rmhbox:lobby:state_snapshot", SNAPSHOT);
      }
    });
    ws.send(
      '0{"sid":"e1","upgrades":[],"pingInterval":25000,"pingTimeout":20000,"maxPayload":1000000}',
    );
  });

  const app = () => page.frameLocator("#app");
  const said = (cmd) =>
    page.evaluate(
      (cmd) => window.seen.filter((s) => s.cmd === cmd).map((s) => s.args),
      cmd,
    );
  const shot = async (name) => {
    if (!args.shots) return;
    await page.waitForTimeout(800); // Past the arrival's fade.
    await page.screenshot({ path: join(args.shots, `${name}.png`) });
  };
  const until = async (test, what) => {
    for (let i = 0; i < 100; i += 1) {
      if (await test()) return;
      await page.waitForTimeout(100);
    }
    assert.fail(what);
  };

  // /discord: the handshake, the launch check, the picker.
  await page.goto(`${PARENT}/?open=/discord`);
  await app()
    .getByRole("heading", { name: "What are we playing?" })
    .waitFor({ timeout: 20_000 });
  await app().getByText("2 people in this Activity").waitFor();
  await app().getByText("Grace started this Activity").waitFor();
  await shot("picker");
  assert.deepEqual(exchanges, [{ code: "stand-in-code" }]);
  assert.equal((await said("AUTHORIZE"))[0].scope[0], "identify");
  assert.equal((await said("AUTHENTICATE"))[0].access_token, TOKEN);

  // RMH Box, in the same document: the hub with the Discord token, the voice channel's lobby, the presence.
  await app()
    .getByRole("button", { name: /RMH Box/ })
    .click();
  await app().getByText("ABC234").first().waitFor();
  await shot("lobby");
  assert.equal(
    sockets[0].url.startsWith("wss://123456789012345678.discordsays.com/"),
    true,
    sockets[0].url,
  );
  assert.match(sockets[0].url, /\/rmhbox-ws\//);
  // The client adds its protocol's version, as React's does.
  assert.deepEqual(
    { ...sockets[0].auth, protocol: undefined },
    {
      discordToken: TOKEN,
      channelId: "42",
      guildId: "7",
      instanceId: "i1",
      protocol: undefined,
    },
  );
  assert.equal(
    exchanges.length,
    1,
    "picking RMH Box shakes hands no second time",
  );
  await until(
    async () =>
      (await said("SET_ACTIVITY")).at(-1)?.activity.details === "Room ABC234",
    "presence",
  );

  // Small, and back.
  await page.evaluate(() =>
    window.dispatch("ACTIVITY_LAYOUT_MODE_UPDATE", { layout_mode: 1 }),
  );
  await app().getByText("Lobby ABC234").waitFor();
  await shot("pip");
  await until(() => sockets[0].events.includes("rmhbox:player:away"), "away");
  await page.evaluate(() =>
    window.dispatch("ACTIVITY_LAYOUT_MODE_UPDATE", { layout_mode: 0 }),
  );
  await until(
    () => sockets[0].events.includes("rmhbox:player:active"),
    "active",
  );

  // /discord/rmhbox by itself.
  await page.goto(`${PARENT}/?open=/discord/rmhbox`);
  await app().getByText("ABC234").first().waitFor({ timeout: 20_000 });

  // A game of another document: it has to reach Discord again, though the referrer is now the Activity's own.
  await page.goto(`${PARENT}/?open=/discord`);
  await app()
    .getByRole("button", { name: /Lights Out/ })
    .click({ timeout: 20_000 });
  await app().getByText("handed over ready").waitFor({ timeout: 20_000 });

  // A refused exchange.
  refuse = true;
  await page.goto(`${PARENT}/?open=/discord/rmhbox`);
  await app()
    .getByRole("heading", { name: "Connection Failed" })
    .waitFor({ timeout: 20_000 });
  await app().getByText("Token exchange failed").waitFor();
  await shot("failed");

  assert.equal(
    addresses.some((url) => url.includes(TOKEN)) ||
      sockets.some((s) => s.url.includes(TOKEN)),
    false,
    "the token is in no address",
  );
  assert.equal(
    logs.some((line) => line.includes(TOKEN)),
    false,
    "and in no log",
  );
  const captured = await said("CAPTURE_LOG");
  assert.equal(JSON.stringify(captured).includes(TOKEN), false);
  assert.deepEqual(errors, []);
  failed = false;
  console.log(`discord-activity (${args.browser}): passed`);
} finally {
  if (failed) console.log("discord-activity: failed");
  await browser.close();
  rmSync(out, { recursive: true, force: true });
}
