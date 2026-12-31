/** /admin/jobs: bulk and single retry, cancel and delete on pg-boss jobs of queues made for this run. */
import { PgBoss } from 'pg-boss';

export default async function jobs(h) {
  const { page } = h;
  const boss = new PgBoss({ connectionString: process.env.DATABASE_URL, supervise: false, schedule: false, max: 2 });
  boss.on('error', () => {});
  await boss.start();
  const stamp = Date.now().toString(36);
  const queue = `e2e.jobs.${stamp}`;
  const longQueue = `e2e.jobs.${stamp}.${'verylongqueuename'.repeat(5)}`.slice(0, 100);
  for (const name of [queue, longQueue]) {
    await boss.createQueue(name);
    h.cleanup('select pgboss.delete_queue($1)', [name]);
  }

  /** `n` jobs of `queue`, brought to `state` the way a worker would. */
  const seed = async (name, state, n, message = 'the mail server said no') => {
    const ids = [];
    for (let i = 0; i < n; i++) {
      const options = state === 'retry' ? { retryLimit: 5, retryDelay: 86_400 } : { retryLimit: 0 };
      // Fetched by priority, so this one and no queued one.
      const id = await boss.send(
        name,
        { memberId: h.memberId, subject: h.long('subject'), apiKey: 'hidden' },
        { ...options, priority: state === 'created' ? 0 : 10 },
      );
      ids.push(id);
      if (state === 'created') continue;
      await boss.fetch(name);
      if (state !== 'active') await boss.fail(name, id, { message: `${message}\n at send (mail.ts:1)` });
    }
    return ids;
  };
  const stateOf = async (id) => (await h.one('select state from pgboss.job where id = $1', [id]))?.state ?? 'gone';
  const states = (ids) => Promise.all(ids.map(stateOf));
  const failed = await seed(queue, 'failed', 8);
  const retrying = await seed(queue, 'retry', 3);
  const active = await seed(queue, 'active', 2);
  const queued = await seed(queue, 'created', 3);
  await seed(longQueue, 'failed', 1, h.long('boom'));
  await seed(longQueue, 'failed', 50);
  // The queue's own counts are kept by pg-boss's supervisor, which nothing runs here.
  await boss.supervise?.(queue).catch(() => {});
  await h.sql(
    `update pgboss.queue q set failed_count = (select count(*) from pgboss.job j where j.name = q.name and state = 'failed'),
       total_count = (select count(*) from pgboss.job j where j.name = q.name) where name = any($1)`,
    [[queue, longQueue]],
  );
  await boss.stop({ graceful: false });

  const to = (state, q = queue) => `/admin/jobs?queue=${encodeURIComponent(q)}&state=${state}`;
  const row = (id) => h.row(id);
  const tick = async (...ids) => {
    for (const id of ids) await row(id).locator('input[data-pick]').check();
  };
  const audit = async (action, since, ids) => {
    const rows = await h.audit(action, since);
    h.equal(rows.length, 1, `${action} audit rows`);
    h.assert(rows[0].targetType === 'pgboss_job', 'target type');
    h.assert(
      ids.every((id) => rows[0].detail.includes(id)),
      `audit detail lacks an id: ${rows[0].detail}`,
    );
  };
  const posts = [];
  page.on('request', (r) => r.method() === 'POST' && r.url().includes('/api/admin/jobs/') && posts.push(r.url()));

  await h.go('/admin/jobs');
  await h.shot('queues', 1280);
  await h.shot('queues', 390);
  await h.see('the queue list shows both queues and filters by name', async () => {
    await h.row(queue).waitFor();
    await page.getByRole('searchbox', { name: 'Filter queues by name' }).fill('verylongqueue');
    h.equal(await page.locator('.dk-rows > li:visible').count(), 1, 'rows');
    const none = page.getByText('No queue matches this name.');
    h.assert(!(await none.isVisible()), 'said with a row left');
    await page.getByRole('searchbox', { name: 'Filter queues by name' }).fill('no such queue');
    await none.waitFor();
  });

  await h.go(to('failed'));
  await h.shot('failed', 1280);
  await h.shot('failed', 390);
  await h.see('a bulk retry cancelled at the question sends nothing', async () => {
    await tick(failed[0], failed[1]);
    await h.button('Retry selected').click();
    await h.dialog().waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.equal(posts.length, 0, 'requests');
    h.equal(await states(failed.slice(0, 2)), ['failed', 'failed']);
  });
  await h.see('bulk retry retries the picked jobs, says how many, and is audited', async () => {
    const since = await h.now();
    await h.button('Retry selected').click();
    await h.yes();
    await h.said('Retried 2 of 2.');
    await row(failed[0]).waitFor({ state: 'detached' });
    h.equal(await states(failed.slice(0, 2)), ['retry', 'retry']);
    await audit('jobs.retry', since, failed.slice(0, 2));
  });
  await h.see('bulk delete, cancelled, keeps the jobs', async () => {
    posts.length = 0;
    await tick(failed[2], failed[3]);
    await h.button('Delete selected').click();
    await h.dialog().waitFor();
    await h
      .dialog()
      .getByRole('button', { name: /cancel/i })
      .click();
    await h.dialog().waitFor({ state: 'detached' });
    h.equal(posts.length, 0, 'requests');
    h.equal(await states(failed.slice(2, 4)), ['failed', 'failed']);
  });
  await h.see('bulk delete by keyboard removes them and is audited', async () => {
    await h.go(to('failed'));
    const since = await h.now();
    for (const id of failed.slice(2, 4)) {
      await row(id).locator('input[data-pick]').focus();
      await page.keyboard.press('Space');
    }
    await h.button('Delete selected').focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    const confirm = h.dialog().getByRole('button', { name: 'Confirm' });
    for (let i = 0; i < 4 && !(await confirm.evaluate((b) => b === document.activeElement)); i++)
      await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await h.said('Deleted 2 of 2.');
    await row(failed[2]).waitFor({ state: 'detached' });
    h.equal(await states(failed.slice(2, 4)), ['gone', 'gone']);
    await audit('jobs.delete', since, failed.slice(2, 4));
  });
  await h.see('select all, then a server error: said, and nothing changes', async () => {
    await page.locator('[data-pick-all]').check();
    h.equal(await page.locator('input[data-pick]:checked').count(), 4, 'picked');
    await page.route('**/api/admin/jobs/*/actions', (r) => r.fulfill({ status: 500, body: '{}' }));
    await h.button('Retry selected').click();
    await h.yes();
    await h.said('That did not work');
    await page.unroute('**/api/admin/jobs/*/actions');
    h.equal(await states(failed.slice(4)), ['failed', 'failed', 'failed', 'failed']);
  });
  await h.see('a job another admin retried first: 0 of 1 is said', async () => {
    await h.go(to('failed'));
    await tick(failed[4]);
    await h.sql(`update pgboss.job set state = 'retry' where id = $1`, [failed[4]]);
    await h.button('Retry selected').click();
    await h.yes();
    await h.said('Retried 0 of 1.');
    await row(failed[4]).waitFor({ state: 'detached' });
  });

  await h.see('an opened job shows its data with secrets hidden', async () => {
    await h.go(to('failed'));
    await row(failed[5]).getByRole('link', { name: failed[5] }).click();
    const sheet = page.locator('section.dk-sheet');
    await sheet.waitFor();
    await page.waitForTimeout(500);
    const box = await sheet.boundingBox();
    h.assert(
      box.y < page.viewportSize().height - 100 && box.y + box.height > 100,
      `the job is out of view: y=${box.y}`,
    );
    const text = await sheet.innerText();
    h.assert(text.includes('[redacted]') && !text.includes('"hidden"'), 'secret not redacted');
    h.assert(text.includes('the mail server said no'), 'no error');
  });
  await h.shot('detail', 1280);
  await h.shot('detail', 390);
  await h.see('copy job id copies it', async () => {
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    await h.button('Copy job id', page.locator('section.dk-sheet')).click();
    await h.said('Copied');
    h.equal(await page.evaluate(() => navigator.clipboard.readText()), failed[5], 'clipboard');
  });
  await h.see('retry from the opened job', async () => {
    const since = await h.now();
    await h.button('Retry', page.locator('section.dk-sheet')).click();
    await h.yes();
    await h.said('Retried 1 of 1.');
    h.equal(await stateOf(failed[5]), 'retry');
    await audit('jobs.retry', since, [failed[5]]);
  });
  await h.see('delete from the opened job, cancelled then agreed, closes it', async () => {
    await h.go(`${to('failed')}&job=${failed[6]}`);
    const sheet = page.locator('section.dk-sheet');
    await h.button('Delete', sheet).click();
    await h.dialog().waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.equal(await stateOf(failed[6]), 'failed');
    const since = await h.now();
    await h.button('Delete', sheet).click();
    await h.yes();
    await h.said('Deleted 1 of 1.');
    await sheet.waitFor({ state: 'detached' });
    h.equal(await stateOf(failed[6]), 'gone');
    await audit('jobs.delete', since, [failed[6]]);
  });
  await h.see('closing an opened job leaves the list', async () => {
    await h.go(`${to('failed')}&job=${failed[7]}`);
    await page.locator('section.dk-sheet').getByRole('link', { name: 'Close' }).click();
    await page.locator('section.dk-sheet').waitFor({ state: 'detached' });
    await row(failed[7]).waitFor();
  });

  for (const [state, ids, tab] of [
    ['retry', retrying, 'Retrying'],
    ['active', active, 'Active'],
    ['created', queued, 'Queued'],
  ]) {
    await h.see(`cancel on the ${tab} tab cancels and is audited`, async () => {
      await h.go(to('failed'));
      await page.getByRole('link', { name: tab, exact: true }).click();
      await row(ids[0]).waitFor();
      const since = await h.now();
      await tick(ids[0], ids[1]);
      await h.button('Cancel selected').click();
      await h.yes();
      await h.said('Cancelled 2 of 2.');
      await row(ids[0]).waitFor({ state: 'detached' });
      h.equal(await states(ids.slice(0, 2)), ['cancelled', 'cancelled']);
      await audit('jobs.cancel', since, ids.slice(0, 2));
    });
  }
  await h.see('cancel from an opened queued job', async () => {
    await h.go(`${to('created')}&job=${queued[2]}`);
    const since = await h.now();
    await h.button('Cancel job', page.locator('section.dk-sheet')).click();
    await h.yes();
    await h.said('Cancelled 1 of 1.');
    h.equal(await stateOf(queued[2]), 'cancelled');
    await audit('jobs.cancel', since, [queued[2]]);
  });
  await h.see('a cancelled job can be deleted from its own sheet', async () => {
    await h.go(`${to('created')}&job=${queued[2]}`);
    await h.button('Delete', page.locator('section.dk-sheet')).click();
    await h.yes();
    await h.said('Deleted 1 of 1.');
    h.equal(await stateOf(queued[2]), 'gone');
  });
  await h.see('Load more and Refresh answer', async () => {
    await h.go(to('failed', longQueue));
    h.equal(await page.locator('.dk-rows > li').count(), 50, 'first page');
    await page.getByRole('link', { name: 'Load more' }).click();
    await page.waitForURL(/after=/);
    await page.waitForTimeout(900);
    h.equal(await page.locator('.dk-rows > li').count(), 1, 'second page');
    await page.getByRole('link', { name: 'Refresh' }).click();
    await page.locator('.dk-rows > li').first().waitFor();
  });
  await h.see('a queue of very long names fits the window', async () => {
    await h.go(to('failed', longQueue));
    await h.shot('long', 1280);
    await h.shot('long', 390);
  });
}
