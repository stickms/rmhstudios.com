/**
 * /admin/alarms: acknowledge, escalate, resolve, the remediations, the alarm rules and the deep link, against a
 * watchdog of this run's own. The Node app must have been started with
 * `ONCALL_URL=http://127.0.0.1:7499 ONCALL_SIGNING_SECRET=e2e-oncall-secret-e2e-oncall-secret-0000`.
 */
import { createHmac } from 'node:crypto';
import { createServer } from 'node:http';

const PORT = 7499;
const SECRET = 'e2e-oncall-secret-e2e-oncall-secret-0000';

export default async function alarms(h) {
  const { page } = h;
  const now = Date.now();
  const tag = now.toString(36);
  const alarm = (key, over = {}) => ({
    key: `${key}:e2e-${tag}`,
    id: key,
    sev: 3,
    title: `${key} alarm`,
    detail: 'Something is over its threshold.',
    runbook: null,
    source: 'e2e',
    state: 'firing',
    firedAt: now - 3_600_000,
    updatedAt: now - 60_000,
    resolvedAt: null,
    acked: null,
    escalated: null,
    pageCount: 2,
    ...over,
  });
  const book = {
    list: [
      alarm('A08', { sev: 2 }),
      alarm('A09'),
      alarm('A15', { title: 'Outbox events are dead' }),
      alarm('A16', { title: 'Jobs are failing' }),
      alarm('D01', { title: 'The deploy failed' }),
      alarm('M01', { title: h.long('long alarm'), detail: h.long('detail'), source: h.long('source') }),
      alarm('M02', { title: 'another admin takes this one' }),
      ...Array.from({ length: 6 }, (_, i) => alarm(`B1${i}`, { sev: 4 })),
      alarm('A11', { state: 'resolved', resolvedAt: now - 7_200_000, firedAt: now - 9_000_000 }),
    ],
  };
  const of = (id) => book.list.find((a) => a.id === id);
  /** `h.now()` allows a second’s slack, so the step before is let get older than it. */
  const later = async () => {
    await page.waitForTimeout(1200);
    return h.now();
  };
  const asked = [];
  const server = createServer((req, res) => {
    let body = '';
    req.on('data', (c) => (body += c));
    req.on('end', () => {
      const [ts, nonce] = [req.headers['x-oncall-timestamp'], req.headers['x-oncall-nonce']];
      const mac = createHmac('sha256', SECRET).update(`v1:${ts}:${nonce}:${req.method}:${req.url}:${body}`);
      const send = (status, value) => {
        res.writeHead(status, { 'content-type': 'application/json' });
        res.end(JSON.stringify(value));
      };
      if (req.headers['x-oncall-signature'] !== `v1=${mac.digest('hex')}`) return send(401, {});
      if (req.method === 'GET' && req.url === '/v1/alarms') {
        return send(200, {
          now: Date.now(),
          alarms: book.list,
          heartbeats: [
            { name: 'deploy-host', maxAgeMs: 600_000, lastSeen: Date.now() - 60_000 },
            { name: h.long('late-sender'), maxAgeMs: 600_000, lastSeen: Date.now() - 6_000_000 },
            { name: 'never-seen', maxAgeMs: 600_000, lastSeen: null },
          ],
        });
      }
      const act = /^\/v1\/alarms\/([^/]+)\/(ack|escalate|resolve)$/.exec(req.url);
      if (!act || req.method !== 'POST') return send(404, {});
      const target = book.list.find((a) => a.key === decodeURIComponent(act[1]));
      const said = JSON.parse(body);
      asked.push({ key: target?.key, action: act[2], by: said.by });
      if (!target) return send(200, { ok: false, error: 'No such alarm.' });
      const actor = { by: said.by, name: said.name, via: 'web', at: Date.now() };
      if (act[2] === 'ack') {
        if (target.acked) return send(200, { ok: false, error: 'Already acknowledged.' });
        target.acked = actor;
      } else if (act[2] === 'escalate') {
        Object.assign(target, { sev: 1, acked: null, escalated: actor });
      } else {
        Object.assign(target, { state: 'resolved', resolvedAt: Date.now() });
      }
      send(200, { ok: true });
    });
  });
  await new Promise((resolve, reject) => server.once('error', reject).listen(PORT, '127.0.0.1', resolve));

  // A metric with points, so a chart is drawn.
  await h.sql(
    `insert into ops_metric_minute (at, metric, dim, count, p50, p95, p99, max, value)
     select date_trunc('minute', now() at time zone 'utc') - make_interval(mins => g), 'http.5xx_pct', 'ssr', 100, 0, 0, 0,
       424242, (g % 9)::float / 3
     from generate_series(1, 90) g`,
  );
  h.cleanup('delete from ops_metric_minute where max = 424242', []);
  await h.sql(
    `insert into ops_deploy_event (at, sha, status) values ((now() at time zone 'utc') - interval '30 min', $1, 'ok')`,
    [`e2e${tag}`],
  );
  h.cleanup('delete from ops_deploy_event where sha = $1', [`e2e${tag}`]);
  const overrides = await h.sql('select * from ops_alarm_override');

  try {
    const card = (id) => page.locator(`[id="alarm-${of(id).key}"]`);
    const audited = async (action, since, id) => {
      const rows = await h.audit(action, since);
      h.equal(
        rows.map((r) => [r.action, r.targetType, r.targetId]),
        [[action, 'oncall_alarm', of(id).key]],
        'audit',
      );
    };
    const posts = [];
    page.on('request', (r) => r.method() !== 'GET' && r.url().includes('/api/admin/oncall') && posts.push(r.url()));
    await h.go('/admin/alarms');
    const configured = await page.locator(`[id="alarm-${of('A09').key}"]`).count();
    h.assert(configured, 'the app does not ask this watchdog; see the head of this file');
    await h.shot('full', 1280);
    await h.shot('full', 390);

    await h.see('a link to an alarm puts it in view, marked, at both widths', async () => {
      for (const width of [1280, 390]) {
        await page.setViewportSize({ width, height: width < 600 ? 844 : 800 });
        for (const id of ['B15', 'A11']) {
          await h.go(`/admin/alarms?alarm=${encodeURIComponent(of(id).key)}`);
          await page.waitForTimeout(600);
          const box = await card(id).boundingBox();
          const height = page.viewportSize().height;
          h.assert(box && box.y >= 0 && box.y < height - 60, `${id} at ${width}: card at y=${box?.y}`);
          h.equal(await card(id).getAttribute('aria-current'), 'true', 'marked');
          const at = process.argv.indexOf('--shots');
          if (at > 0) await page.screenshot({ path: `${process.argv[at + 1]}/alarms-link-${id}-${width}.png` });
        }
      }
      await page.setViewportSize({ width: 1280, height: 800 });
    });

    await h.go('/admin/alarms');
    await h.see('acknowledge: the watchdog is told, the card says so at once, and it is audited', async () => {
      const since = await later();
      await h.button('Acknowledge', card('A09')).click();
      await h.said('Acknowledged. Re-pages stop.');
      await card('A09').getByText('Acknowledged', { exact: true }).waitFor();
      h.equal(asked.at(-1), { key: of('A09').key, action: 'ack', by: h.adminId }, 'watchdog');
      await audited('oncall.ack', since, 'A09');
    });
    await h.see('a refusal from the watchdog is said, the card catches up, and nothing is audited', async () => {
      const since = await later();
      of('M02').acked = { by: 'someone', name: 'Another Admin', via: 'web', at: Date.now() };
      await h.button('Acknowledge', card('M02')).click();
      await h.said('Already acknowledged.');
      await card('M02').getByText('Acknowledged by Another Admin').waitFor();
      h.equal((await h.audit('oncall.', since)).length, 0, 'audit rows');
    });
    await h.see('a server error says so and tells the watchdog nothing', async () => {
      const before = asked.length;
      await page.route('**/api/admin/oncall/alarm', (r) => r.fulfill({ status: 500, body: '{}' }));
      await h.button('Acknowledge', card('A08')).click();
      await h.said('That did not work');
      await page.unroute('**/api/admin/oncall/alarm');
      h.equal(asked.length, before, 'watchdog calls');
    });
    await h.see('escalate cancelled changes nothing; agreed by keyboard it pages as Sev1', async () => {
      posts.length = 0;
      await h.button('Escalate', card('A09')).focus();
      await page.keyboard.press('Enter');
      await h.dialog().waitFor();
      await page.keyboard.press('Escape');
      await h.dialog().waitFor({ state: 'detached' });
      h.equal(posts.length, 0, 'requests');
      const since = await later();
      await h.button('Escalate', card('A09')).focus();
      await page.keyboard.press('Enter');
      await h.dialog().waitFor();
      const confirm = h.dialog().getByRole('button', { name: 'Confirm' });
      for (let i = 0; i < 4 && !(await confirm.evaluate((b) => b === document.activeElement)); i++)
        await page.keyboard.press('Tab');
      await page.keyboard.press('Enter');
      await h.said('Escalated to Sev1. Everyone is paged.');
      await card('A09')
        .getByText(/Escalated to Sev1 by/)
        .waitFor();
      h.equal(of('A09').sev, 1, 'sev');
      await audited('oncall.escalate', since, 'A09');
    });
    await h.see('resolve cancelled changes nothing; agreed it closes and leaves the open list', async () => {
      posts.length = 0;
      await h.button('Resolve', card('A08')).click();
      await h
        .dialog()
        .getByRole('button', { name: /cancel/i })
        .click();
      await h.dialog().waitFor({ state: 'detached' });
      h.equal([posts.length, of('A08').state], [0, 'firing'], 'after cancel');
      const since = await later();
      await h.button('Resolve', card('A08')).click();
      await h.yes();
      await h.said('Resolved.');
      await card('A08').waitFor({ state: 'detached' });
      h.equal(of('A08').state, 'resolved', 'state');
      await audited('oncall.resolve', since, 'A08');
    });
    await h.see('retry failed jobs: cancelled, then run and audited', async () => {
      posts.length = 0;
      await h.button('Retry failed jobs', card('A16')).click();
      await h.dialog().waitFor();
      await page.keyboard.press('Escape');
      await h.dialog().waitFor({ state: 'detached' });
      h.equal(posts.length, 0, 'requests');
      const since = await later();
      await h.button('Retry failed jobs', card('A16')).click();
      await h.yes();
      await h.said(/Retried \d+ failed job|No failed jobs/);
      await audited('oncall.jobs.retry-failed', since, 'A16');
    });
    await h.see('requeue dead events: run on a dead event of its own and audited', async () => {
      const others = await h.one('select count(*)::int n from outbox_event where "deadAt" is not null');
      h.equal(others.n, 0, 'dead outbox events that are not this run’s (not pressed)');
      const { id } = await h.one(
        `insert into outbox_event (topic, payload, attempts, "nextAttempt", "deadAt", "createdAt")
         values ($1, '{}', 9, now(), now(), now()) returning id`,
        [`e2e.${tag}`],
      );
      h.cleanup('delete from outbox_event where id = $1', [id]);
      const since = await later();
      await h.button('Requeue dead events', card('A15')).click();
      await h.yes();
      await h.said('Requeued 1 dead outbox event across 1 topic.');
      h.equal((await h.one('select "deadAt" from outbox_event where id = $1', [id])).deadAt, null, 'deadAt');
      await audited('oncall.outbox.requeue-dead', since, 'A15');
    });
    await h.see('a remediation for an alarm resolved meanwhile is refused', async () => {
      await h.go('/admin/alarms');
      of('A16').state = 'resolved';
      const since = await later();
      await h.button('Retry failed jobs', card('A16')).click();
      await h.yes();
      await h.said(/already resolved|no longer/i);
      h.equal((await h.audit('oncall.', since)).length, 0, 'audit rows');
      await card('A16').waitFor({ state: 'detached' });
    });
    await h.see('a deploy without a token is a disabled button that says why', async () => {
      h.assert(await h.button('Re-run deploy', card('D01')).isDisabled(), 'enabled');
      await card('D01')
        .getByText(/ONCALL_GITHUB_TOKEN/)
        .waitFor();
    });
    await h.see('the tabs and the search show resolved alarms', async () => {
      await page.getByRole('link', { name: /^Resolved/ }).click();
      await card('A11').waitFor();
      await page.getByRole('searchbox', { name: 'Search alarms' }).fill('A11');
      await page.getByRole('button', { name: 'Show', exact: true }).click();
      await card('A11').waitFor();
      h.equal(await page.locator('[id^="alarm-"]').count(), 1, 'cards');
    });
    await h.see('an opened “Show data” stays open when the page is drawn again', async () => {
      await h.go('/admin/alarms');
      await page.locator('.dk-chart details summary').first().click();
      await h.button('Acknowledge', card('B10')).click();
      await h.said('Acknowledged. Re-pages stop.');
      await card('B10').getByText('Acknowledged', { exact: true }).waitFor();
      h.assert(
        await page
          .locator('.dk-chart details')
          .first()
          .evaluate((d) => d.open),
        'it closed',
      );
      await page.getByRole('link', { name: '1 hour' }).click();
      await page.waitForURL(/range=1h/);
    });

    // The alarm rules.
    await h.go('/admin/alarms');
    const rule = page
      .locator('.dk-rows > li')
      .filter({ has: page.locator('form[data-to="/api/admin/oncall-rules"]') })
      .first();
    const key = await rule.locator('input[name=key]').inputValue();
    const had = overrides.find((o) => o.key === key);
    h.assert(!had, `rule ${key} is already overridden; not touched`);
    h.cleanup('delete from ops_alarm_override where key = $1', [key]);
    const override = () => h.one('select threshold, muted from ops_alarm_override where key = $1', [key]);
    const ruleAudit = async (action, since) => {
      const rows = await h.audit('oncall.rule', since);
      h.equal(
        rows.map((r) => [r.action, r.targetType, r.targetId]),
        [[action, 'alarm_rule', key]],
        'audit',
      );
    };
    await h.see('saving a threshold by keyboard overrides the rule and is audited', async () => {
      const since = await later();
      await rule.locator('input[name=threshold]').fill('123');
      await rule.locator('input[name=threshold]').press('Enter');
      await h.said('Alarm rule saved.');
      await rule.getByRole('button', { name: 'Reset to code' }).waitFor();
      h.equal(await override(), { threshold: 123, muted: false }, 'override');
      await ruleAudit('oncall.rule.override', since);
    });
    await h.see('mute and unmute keep the threshold', async () => {
      let since = await later();
      await h.button('Mute', rule).click();
      await rule.getByText('Muted', { exact: true }).waitFor();
      h.equal(await override(), { threshold: 123, muted: true }, 'muted');
      await ruleAudit('oncall.rule.override', since);
      since = await later();
      await h.button('Unmute', rule).click();
      await h.button('Mute', rule).waitFor();
      h.equal(await override(), { threshold: 123, muted: false }, 'unmuted');
      await ruleAudit('oncall.rule.override', since);
    });
    await h.see('a server error on a rule says so and keeps it', async () => {
      await page.route('**/api/admin/oncall-rules', (r) =>
        r.request().method() === 'PATCH' ? r.fulfill({ status: 500, body: '{}' }) : r.continue(),
      );
      await h.button('Mute', rule).click();
      await h.said('That did not work');
      await page.unroute('**/api/admin/oncall-rules');
      h.equal(await override(), { threshold: 123, muted: false }, 'override');
    });
    await h.see('a threshold below zero is not sent', async () => {
      posts.length = 0;
      await rule.locator('input[name=threshold]').fill('-1');
      await h.button('Save threshold', rule).click();
      await page.waitForTimeout(500);
      h.equal(posts.length, 0, 'requests');
    });
    await h.see('reset to code removes the override and is audited', async () => {
      await h.go('/admin/alarms');
      const since = await later();
      await h.button('Reset to code', rule).click();
      await h.said('Alarm rule saved.');
      await rule.getByRole('button', { name: 'Reset to code' }).waitFor({ state: 'detached' });
      h.equal(await override(), undefined, 'override');
      await ruleAudit('oncall.rule.reset', since);
    });
    await h.see('a watchdog that does not answer is said', async () => {
      server.closeAllConnections();
      await new Promise((resolve) => server.close(resolve));
      // The endpoint keeps the overview for ten seconds.
      await page.waitForTimeout(11_000);
      await h.go('/admin/alarms');
      await page.getByText('Watchdog unreachable').waitFor();
      await h.shot('unreachable', 390);
    });
  } finally {
    server.closeAllConnections();
    server.close();
  }
}
