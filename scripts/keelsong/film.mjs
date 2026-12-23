/**
 * Films the world: node scripts/keelsong/film.mjs <preview-dir> <out-dir> <shot|list> [width] [every-nth-frame]
 * Runs the preview build in headless Chromium, stages each shot on a real World and saves its frames as JPEGs.
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { chromium } from 'playwright';

const [dir, out, name, width = '1920', nth = '1'] = process.argv.slice(2);
const FPS = 30;
const W = Number(width);

/** Runs in the page. Every shot: seconds long, a setup on the World `w`, and a camera per moment `t` (0 to 1 is `k`). */
function stageShots() {
  const S = window.__keelsong.stage;
  const w = S.driver.world;
  const H = S.floor;
  const mix = (a, b, k) => a + (b - a) * k;
  const ease = (k) => k * k * (3 - 2 * k);
  const at = (x, z, up) => [x, H(x, z) + up, z];
  const cast = (id, x, z, yaw = 0) => {
    w.join(id, id);
    const d = w.divers.get(id);
    Object.assign(d, { x, z, y: H(x, z), yaw, water: 100, hp: 100 });
    return d;
  };
  const walkTo = (d, x, z, speed, dt) => {
    const a = Math.atan2(x - d.x, z - d.z);
    if (Math.hypot(x - d.x, z - d.z) < 0.3) return;
    d.yaw = a;
    d.x += Math.sin(a) * speed * dt;
    d.z += Math.cos(a) * speed * dt;
    d.y = H(d.x, d.z);
  };
  const seat = (id, n) => {
    const d = cast(id, 0, 0);
    Object.assign(d, { st: 'pilot', moth: n });
    w.moths[n].pilot = id;
    return d;
  };
  const place = (d, m, x, y, z, yaw, pitch = 0, roll = 0) => {
    Object.assign(m, { x, y, z, yaw, pitch, roll });
    Object.assign(d, { x, y, z, yaw });
  };
  // The title screen hides its crew; the film wants them.
  S.driver.sink.snapshot = (s) => S.receive({ ...s, events: [] });
  w.leave(S.driver.id);
  // The keelback takes direction here instead of hunting.
  w.stepKeelback = () => {};
  w.stepSquall = () => {};
  Object.assign(w.keel, { x: -800, z: 300, st: 'rest', t: 0 });
  const b0 = w.blooms[0];
  const b1 = w.blooms[1];
  return {
    dawn: {
      sec: 8,
      time: -14,
      cam: (t, k) => {
        const e = ease(k);
        const x = mix(196, 92, e);
        const z = mix(238, 116, e);
        return { eye: at(x, z, mix(9, 17, e)), aim: [mix(10, -4, e), mix(26, 19, e), mix(4, -4, e)], fov: 46 };
      },
    },
    outpost: {
      sec: 6,
      time: 14,
      setup: () => {
        const a = cast('a', 2, 24, 2.5);
        const b = cast('b', 8, 26, 2.6);
        const c = cast('c', -6, 8, 0.4);
        w.total = w.bank = 210;
        return (t, dt) => {
          walkTo(a, 10, 2, 2.4, dt);
          walkTo(b, 15, 4, 2.4, dt);
          c.yaw = 0.4;
        };
      },
      cam: (t, k) => ({ eye: [mix(14, 6, k), H(10, 30) + mix(4.5, 3.4, k), mix(33, 35, k)], aim: [mix(-6, -10, k), H(0, 0) + mix(5, 8, k), mix(-6, -10, k)], fov: 48 }),
    },
    cutting: {
      sec: 7,
      time: 8,
      setup: () => {
        b0.salt = b0.max = 150;
        const crew = [cast('a', b0.x - 4, b0.z - 1), cast('b', b0.x + 1.2, b0.z - 4.4), cast('c', b0.x - 3.2, b0.z + 3.6)];
        return () => crew.forEach((d) => Object.assign(d, { yaw: Math.atan2(b0.x - d.x, b0.z - d.z), cut: true, salt: 10 }));
      },
      cam: (t, k) => {
        const a = mix(-2.65, -2.1, ease(k));
        const r = mix(17, 11, ease(k));
        return { eye: at(b0.x + Math.sin(a) * r, b0.z + Math.cos(a) * r, 2.1), aim: [b0.x, H(b0.x, b0.z) + 2.2, b0.z], fov: 44 };
      },
    },
    flight: {
      sec: 8,
      time: 48,
      setup: () => {
        const p = seat('a', 0);
        const q = seat('b', 2);
        const path = (s, side) => {
          const a = 2.6 - s * 0.19;
          const r = 235 + side;
          const x = Math.cos(a) * r - 40;
          const z = Math.sin(a) * r - 60;
          return [x, H(x, z) * 0.4 + 26 + Math.sin(s * 0.9) * 5 + side * 0.25, z];
        };
        S.path = path;
        return (t) => {
          for (const [d, n, lag, side] of [
            [p, 0, 0, 0],
            [q, 2, -0.75, 17],
          ]) {
            const s = t + lag;
            const [x, y, z] = path(s, side);
            const [x2, y2, z2] = path(s + 0.05, side);
            place(d, w.moths[n], x, y, z, Math.atan2(x2 - x, z2 - z), Math.atan2(y2 - y, Math.hypot(x2 - x, z2 - z)), -0.32);
          }
        };
      },
      cam: (t, k) => {
        const [x, y, z] = S.path(t - 0.14, 0);
        const [bx, , bz] = S.path(t - 0.14 - mix(0.32, 0.5, k), mix(-13, 9, ease(k)));
        return { eye: [bx, y + mix(1, 5.5, k), bz], aim: [x, y + 1.5, z], fov: 60, roll: -0.05 };
      },
    },
    rake: {
      sec: 7,
      time: 70,
      setup: () => {
        b1.salt = b1.max = 150;
        const gx = b1.x + 9;
        const gz = b1.z + 3;
        Object.assign(w.rake, { x: gx, z: gz, y: H(gx, gz), yaw: -2, st: 'raking', salt: 40 });
        const a = cast('a', gx + 5, gz - 9);
        const b = cast('b', b1.x - 1, b1.z - 4.4);
        return (t, dt) => {
          walkTo(a, gx - 2, gz - 8, 1.6, dt);
          Object.assign(b, { yaw: 0.2, cut: true, salt: 10 });
        };
      },
      cam: (t, k) => ({ eye: at(mix(b1.x + 27, b1.x + 17, ease(k)), mix(b1.z - 17, b1.z - 19, k), mix(5, 3, k)), aim: [b1.x + 5, H(b1.x, b1.z) + 3, b1.z], fov: 46 }),
    },
    fins: {
      sec: 6,
      time: 92,
      setup: () => {
        const k = w.keel;
        Object.assign(k, { x: -330, z: 330, yaw: 2.35, st: 'hunt', anger: 1 });
        return (t, dt) => {
          k.yaw = 2.3 + Math.sin(t * 0.9) * 0.16;
          k.x += Math.sin(k.yaw) * 25 * dt;
          k.z += Math.cos(k.yaw) * 25 * dt;
        };
      },
      cam: () => {
        const { x, z, yaw } = w.keel;
        const back = 34;
        const side = 26;
        const ex = x - Math.sin(yaw) * back + Math.cos(yaw) * side;
        const ez = z - Math.cos(yaw) * back - Math.sin(yaw) * side;
        S.lag ??= [ex, ez];
        S.lag = [mix(S.lag[0], ex, 0.12), mix(S.lag[1], ez, 0.12)];
        return { eye: at(S.lag[0], S.lag[1], 11), aim: [x - Math.sin(yaw) * 12, H(x, z) + 1, z - Math.cos(yaw) * 12], fov: 54 };
      },
    },
    breach: {
      sec: 8,
      time: 72,
      setup: () => {
        const gx = b1.x - 40;
        const gz = b1.z + 30;
        S.site = [gx, gz];
        const a = cast('a', gx + 14, gz - 11, -0.9);
        const b = cast('b', gx + 17, gz - 8, -0.9);
        w.buoys.push({ id: 900, x: gx, z: gz, left: 60 });
        const k = w.keel;
        Object.assign(k, { x: gx, z: gz, yaw: 1.2, st: 'warn', t: 0, anger: 1 });
        return (t, dt) => {
          walkTo(a, gx + 38, gz - 40, t > 1.2 ? 7 : 0.01, dt);
          walkTo(b, gx + 44, gz - 38, t > 1.5 ? 7 : 0.01, dt);
          // The leap plays at two-thirds speed, for scale.
          k.t += k.st === 'breach' ? dt * 0.66 : dt;
          if (k.st === 'warn' && k.t > 1.9) {
            Object.assign(k, { st: 'breach', t: 0 });
            w.buoys.length = 0;
          }
        };
      },
      cam: (t, k) => {
        const [x, z] = S.site;
        const s = t > 1.9 && t < 5 ? Math.sin(t * 47) * 0.05 * (5 - t) : 0;
        const e = ease(Math.max(0, Math.min(1, (t - 1.6) / 1.8)));
        const ex = x + mix(34, 44, k);
        const ez = z - mix(33, 40, k);
        const y = Math.max(H(ex, ez), H(x, z) - 1);
        return { eye: [ex, y + 5 + s, ez], aim: [x + mix(6, 24, e), H(x, z) + mix(3, 15, e) + s, z + mix(0, 10, e)], fov: mix(38, 64, e) };
      },
    },
    squall: {
      sec: 6,
      time: 34,
      setup: () => {
        const s = w.squall;
        Object.assign(s, { live: true, dx: -0.8, dz: -0.6, at: -470, next: 0 });
        const d = cast('a', 72, 97, 2.6);
        return (t, dt) => {
          s.at += 24 * dt;
          walkTo(d, 30, 40, 8.6, dt);
        };
      },
      cam: (t, k) => {
        const d = w.divers.get('a');
        return { eye: [d.x - 6 - k * 3, Math.max(H(d.x - 6 - k * 3, d.z - 8 - k * 3) + 1.8, d.y + 1.6), d.z - 8 - k * 3], aim: [d.x + 6, d.y + 5, d.z + 5], fov: 58 };
      },
    },
    night: {
      sec: 7,
      time: 402,
      setup: () => {
        const d = seat('a', 0);
        w.moths[0].charge = 100;
        const [bx, bz] = [b1.x, b1.z];
        return (t) => place(d, w.moths[0], bx + 40 - t * 13, H(bx, bz) + 15 + t * 0.8, bz + 4 - t * 11, -2.27, 0.05, 0);
      },
      cam: (t, k) => ({ eye: at(mix(b1.x + 15, b1.x + 11, k), mix(b1.z + 19, b1.z + 15, k), 1.7), aim: [b1.x - 9, H(b1.x, b1.z) + mix(5.5, 8.5, ease(k)), b1.z - 15], fov: 56 }),
    },
    lantern: {
      sec: 9,
      time: 418,
      setup: () => {
        w.total = w.bank = 380;
        cast('a', 3, 9, -2.4);
        cast('b', 6, 7, -2.4);
        cast('c', 9, 10, -2.5);
        return (t) => {
          if (t > 1.8) w.total = 402;
        };
      },
      cam: (t, k) => {
        const e = ease(k);
        return { eye: [mix(24, 74, e), H(0, 0) + mix(6, 30, e), mix(27, 90, e)], aim: [mix(-10, -8, e), H(0, 0) + mix(19, 26, e), mix(-12, -10, e)], fov: 54 };
      },
    },
  };
}

const TYPES = { html: 'text/html', js: 'text/javascript', css: 'text/css' };
const server = createServer((req, res) => {
  const path = new URL(req.url, 'http://x').pathname;
  const file = path === '/' ? 'index.html' : path.slice(1);
  if (!/^(index\.html|game\.(js|css))$/.test(file)) return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': TYPES[file.split('.')[1]] }).end(readFileSync(join(dir, file)));
}).listen(0);
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
});
const page = await browser.newPage({ viewport: { width: W, height: Math.round((W * 9) / 16) } });
page.on('pageerror', (e) => console.error(e.message));
await page.route(/fonts\.googleapis/, (r) => r.abort());
await page.goto(`http://localhost:${server.address().port}/`);
await page.waitForFunction(() => window.__keelsong, null, { timeout: 60_000 });
await page.evaluate((src) => {
  window.requestAnimationFrame = () => 0;
  window.shots = new Function(`return (${src})()`)();
}, stageShots.toString());
if (name === 'list') console.warn(await page.evaluate(() => Object.entries(window.shots).map(([k, v]) => `${k} ${v.sec}`).join('\n')));
else {
  mkdirSync(out, { recursive: true });
  const frames = await page.evaluate(
    ([id, fps]) => {
      const S = window.__keelsong.stage;
      const w = S.driver.world;
      const shot = window.shots[id];
      w.time = shot.time - 1.2;
      const tick = shot.setup?.() ?? (() => {});
      const draw = S.render;
      const total = Math.round(shot.sec * fps);
      const dt = 1 / fps;
      window.shoot = (n, keep) => {
        S.render = keep ? draw : () => {};
        const t = Math.max(0, n / fps);
        if (n >= 0) tick(t, dt);
        else tick(0, 0);
        S.shot = shot.cam(t, Math.min(1, t / shot.sec), dt);
        S.frame(dt);
        return keep ? S.renderer.domElement.toDataURL('image/jpeg', 0.94).slice(23) : '';
      };
      // Settle wings, scarves, dust and the snapshot delay before the first frame.
      for (let i = -36; i < 0; i++) window.shoot(i, false);
      return total;
    },
    [name, FPS],
  );
  for (let i = 0; i < frames; i++) {
    const keep = i % Number(nth) === 0;
    const data = await page.evaluate(([n, k]) => window.shoot(n, k), [i, keep]);
    if (keep) writeFileSync(join(out, `${name}-${String(i / Number(nth)).padStart(4, '0')}.jpg`), Buffer.from(data, 'base64'));
  }
  console.warn(name, frames);
}
await browser.close();
server.close();
