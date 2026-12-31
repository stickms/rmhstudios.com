/** /admin/census: take a snapshot, the question before this month's is written over, a stored month and the filters. */
export default async function census(h) {
  const { page } = h;
  const month = new Date().toISOString().slice(0, 7);
  const before = await h.sql('select month, "takenAt", source, data from db_census_snapshot');
  h.assert(!before.some((s) => s.month === month), 'this month already has a snapshot; not touched');
  h.cleanup('delete from db_census_snapshot where month = any($1)', [[month, '2001-01']]);
  const posts = [];
  page.on('request', (r) => r.method() === 'POST' && r.url().includes('/api/admin/census') && posts.push(r.url()));
  const stored = () => h.one('select "takenAt", source from db_census_snapshot where month = $1', [month]);
  const take = () => h.button('Take snapshot now');

  await h.go('/admin/census');
  // A stored month from before: it must not make this month's first snapshot ask about writing over.
  await h.sql(
    `insert into db_census_snapshot (month, "takenAt", source, data)
     values ('2001-01', '2001-01-01', 'cron', $1)`,
    [
      JSON.stringify({
        version: 1,
        takenAt: '2001-01-01T00:00:00.000Z',
        activeDays: 30,
        quietDays: 90,
        statsReset: null,
        tables: [],
        products: [],
      }),
    ],
  );
  await h.go('/admin/census');
  await h.shot('full', 1280);
  await h.shot('full', 390);

  await h.see('the first snapshot of a month is taken without a question, and audited', async () => {
    const since = await h.now();
    await take().click();
    await h.said(`Snapshot for ${month} saved.`);
    h.equal((await stored())?.source, 'manual', 'snapshot');
    const rows = await h.audit('census', since);
    h.equal(
      rows.map((r) => [r.action, r.targetType, r.targetId]),
      [['census.snapshot', 'db_census_snapshot', month]],
    );
    await page.locator(`select[name=month] option[value="${month}"]`).waitFor({ state: 'attached' });
  });
  await h.see('writing over it asks; cancelled by keyboard nothing is sent', async () => {
    posts.length = 0;
    const was = await stored();
    await take().focus();
    await page.keyboard.press('Enter');
    await h.dialog().getByText(`Replace the ${month} snapshot?`).waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.equal([posts.length, await stored()], [0, was]);
  });
  await h.see('agreed, it is written over and audited', async () => {
    const was = await stored();
    const since = await h.now();
    await take().click();
    await h.yes();
    await h.said(`Snapshot for ${month} saved.`);
    h.assert((await stored()).takenAt > was.takenAt, 'not newer');
    h.equal((await h.audit('census', since)).length, 1, 'audit rows');
  });
  await h.see('a server error and a rate limit are said and audit nothing', async () => {
    // `h.now()` allows a second’s slack, and the press before must be older than that.
    await page.waitForTimeout(1200);
    const since = await h.now();
    await page.route('**/api/admin/census', (r) =>
      r.request().method() === 'POST' ? r.fulfill({ status: 500, body: '{}' }) : r.continue(),
    );
    await take().click();
    await h.yes();
    await h.said('That did not work');
    await page.unroute('**/api/admin/census');
    await page.route('**/api/admin/census', (r) =>
      r.request().method() === 'POST'
        ? r.fulfill({ status: 429, body: '{"error":"Too many requests"}' })
        : r.continue(),
    );
    await take().click();
    await h.yes();
    await h.said('Too many requests');
    await page.unroute('**/api/admin/census');
    h.equal((await h.audit('census', since)).length, 0, 'audit rows');
  });
  await h.see('a stored month, the tabs, the filter and the name search are answered', async () => {
    await h.go('/admin/census');
    await page.locator('select[name=month]').selectOption('2001-01');
    await h.button('Show').click();
    await page.getByText('Stored by the monthly job. Taken 2001-01-01 00:00 UTC.').waitFor();
    await h.go('/admin/census');
    await page.getByRole('searchbox', { name: 'Filter by name' }).fill('admin_audit');
    await h.button('Show').click();
    await page.locator('.dk-table tbody tr').first().waitFor();
    h.equal(await page.locator('.dk-table tbody tr').count(), 1, 'rows');
    await page.getByRole('link', { name: /^Products/ }).click();
    await page.waitForURL(/tab=products/);
    await h.go('/admin/census?tab=products');
    await h.shot('products', 1280);
    await h.shot('products', 390);
    const head = page.locator('.dk-table th').first();
    await head.locator('button').focus();
    await page.keyboard.press('Enter');
    h.equal(await head.getAttribute('aria-sort'), 'ascending', 'sort');
    await h.go('/admin/census?month=1999-01');
    await page.getByText('Could not load the census.').waitFor();
  });
}
