/** What only a browser can say of CS:GO (`testing/e2e/rust-games.mjs`): a match on a map made here, with no models. */

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

const crate = (path) => readFileSync(new URL(`../../crates/${path}`, import.meta.url));
const ASSETS = '/api/csgo-game/assets/';
const GAME = {
  func_respawnroom: 'func_buyzone',
  func_regenerate: 'func_bomb_target',
};

/** A room of the bots' own tests, with Counter-Strike's spawns, buy zones and bomb sites in the place of TF2's. */
function room() {
  const bsp = crate('source-bots/tests/fixtures/live0.bsp');
  const [at, size] = [bsp.readInt32LE(8), bsp.readInt32LE(12)];
  const entities = bsp.toString('latin1', at, at + size).replace(/\{[^}]*\}/g, (one) => {
    const spawn = one.includes('"TeamNum" "2"') ? 'info_player_terrorist' : 'info_player_counterterrorist';
    return one.replace('info_player_teamspawn', spawn).replace(/func_re\w+/, (name) => GAME[name] ?? name);
  });
  const whole = Buffer.concat([bsp, Buffer.alloc((4 - (bsp.length % 4)) % 4), Buffer.from(entities, 'latin1')]);
  whole.writeInt32LE(whole.length - entities.length, 8);
  whole.writeInt32LE(entities.length, 12);
  return whole;
}

function files() {
  const bsp = room();
  const name = `maps/${createHash('sha256').update(bsp).digest('hex')}`;
  const manifest = {
    ...{
      v: 1,
      game: 'csgo',
      map: 'de_dust2',
      bsp: `${name}.bsp`,
      bspBytes: bsp.length,
      lighting: 'ldr',
    },
    ...{
      materials: {},
      textures: {},
      sky: null,
      props: {},
      hulls: null,
      nav: null,
    },
  };
  const entry = {
    title: 'Dust II',
    mode: 'de',
    bytes: bsp.length,
    manifest: `${name}.json`,
  };
  return {
    'maps/index.json': JSON.stringify({ v: 1, maps: { de_dust2: entry } }),
    [`${name}.json`]: JSON.stringify(manifest),
    [`${name}.bsp`]: bsp,
    'ui/index.json': '{"v":1,"weapons":"weapons.json"}',
    'ui/weapons.json': crate('source-cs/tests/fixtures/weapons.json'),
    'mdl/index.json': '{}',
    'menu/index.json': '{}',
  };
}

export default {
  async 'a match against bots, a purchase and a shot'({ page, started, base, game, wrong }) {
    const all = files();
    await page.route(`**${ASSETS}**`, (route) => {
      const body = all[new URL(route.request().url()).pathname.replace(ASSETS, '')];
      return route.fulfill(body ? { body } : { body: '{}', contentType: 'application/json' });
    });
    await page.goto(base + game.path);
    await started(page);
    await page.locator('.pano-go').click();
    const hud = page.getByText('$800');
    await hud.waitFor({ timeout: 60_000 });
    await page.mouse.click(400, 300);
    await page.waitForTimeout(500);
    for (const key of ['b', 'Digit5', 'Digit1', 'b']) {
      await page.keyboard.press(key);
      await page.waitForTimeout(400);
    }
    await page
      .getByText('$150')
      .waitFor({ timeout: 5000 })
      .catch(() => wrong.push('the vest is not bought'));
    // Nobody shoots before the buy period is over.
    const shot = async () => /1[0-2]\s*\/\s*52/.test(await page.locator('#play').innerText());
    for (let i = 0; i < 40 && !(await shot()); i++) {
      await page.mouse.down();
      await page.waitForTimeout(200);
      await page.mouse.up();
      await page.waitForTimeout(800);
    }
    if (!(await shot())) wrong.push('no shot');
  },
};
