/** /admin/lookup: one and many looked up, the address kept clean of e-mail, every link of a result, copy, errors. */
export default async function lookup(h) {
  const { page } = h;
  const q = `e2el${h.id('l').split('-')[2]}`;
  h.cleanup(
    "delete from admin_audit_log where \"adminId\" = $1 and action like '%lookup%' and \"createdAt\" > now() at time zone 'utc' - interval '10 minutes'",
    [h.adminId],
  );
  const seed = async (tag, name) => {
    const id = `${q}-${tag}`;
    await h.sql(
      `insert into "user" (id, name, username, handle, email, "updatedAt") values ($1, $2, $1, $3, $4, now())`,
      [id, name, `${q}_${tag}`, `${q}_${tag}@example.test`],
    );
    h.cleanup('delete from "user" where id = $1', [id]);
    return id;
  };
  const before = await seed('before', 'Sam Same');
  const target = await seed('target', 'Sam Same');
  await seed('long', h.long('Lookup'));
  const many = [];
  for (let i = 0; i < 20; i++) many.push(await seed(`m${i}`, `Many ${i}`));

  h.now = async () => (await h.one("select (now() at time zone 'utc') as at")).at;
  const box = () => page.locator('form[data-batch] textarea');
  const out = page.locator('[data-batch-out]');
  const look = async (text) => {
    await box().fill(text);
    await h.button('Look up').click();
    await out.getByRole('button', { name: 'Copy results' }).waitFor();
  };
  const clean = () => h.assert(!/@|%40/.test(page.url()), `e-mail in the address: ${page.url()}`);

  await h.go('/admin/lookup');
  await h.see('one handle: found, written to the address, audited', async () => {
    const since = await h.now();
    await look(`@${q}_target`);
    h.assert((await out.textContent()).includes(target), 'not the target');
    h.assert(!(await out.textContent()).includes(before), 'the other one too');
    h.assert(page.url().includes('?q='), page.url());
    h.assert(
      (await h.audit('', since)).some((a) => /lookup/.test(a.action)),
      'no audit row',
    );
  });
  await h.see('an e-mail address is never in the address', async () => {
    await look(`${q}_target@example.test`);
    h.assert((await out.textContent()).includes(target), 'not the target');
    clean();
  });
  await h.see('many at once, with one that is nothing, and the list copied', async () => {
    const asked = [
      ...many.map((_, i) => `@${q}_m${i}`),
      `@${q}_long`,
      `@${q}_nobody_here`,
      'https://elsewhere.example/x',
    ];
    await look(asked.join('\n'));
    h.equal(await out.locator('section').count(), asked.length, 'groups');
    h.assert((await out.textContent()).includes('Not a link to this site'), 'foreign link');
    clean();
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: h.BASE });
    await out.getByRole('button', { name: 'Copy results' }).click();
    await h.said('Copied');
    const text = await page.evaluate(() => navigator.clipboard.readText());
    h.equal(text.split('\n').length, asked.length, 'lines');
    await h.shot('many', 390);
    await h.shot('many', 1280);
  });
  await h.see('too many sends nothing', async () => {
    let sent = 0;
    const count = (r) => r.url().includes('/api/admin/lookup') && sent++;
    page.on('request', count);
    await box().fill(Array.from({ length: 51 }, (_, i) => `n${i}`).join('\n'));
    await h.button('Look up').click();
    await page.getByText('At most 50 items').waitFor();
    await page.waitForTimeout(500);
    page.off('request', count);
    h.equal(sent, 0, 'requests');
  });
  await h.see('a server error is said', async () => {
    await page.route('**/api/admin/lookup', (r) => r.fulfill({ status: 500, body: '{}' }));
    await box().fill(`@${q}_target`);
    await h.button('Look up').click();
    await out.getByRole('alert').filter({ hasText: 'The lookup failed' }).waitFor();
    await page.unroute('**/api/admin/lookup');
  });
  await h.see('a shared link looks up; an old one with an e-mail only fills the box', async () => {
    await h.go(`/admin/lookup?q=%40${q}_target`);
    await out.getByText(target, { exact: true }).waitFor();
    let sent = 0;
    const count = (r) => r.url().includes('/api/admin/lookup') && sent++;
    page.on('request', count);
    await h.go(`/admin/lookup?q=${q}_target%40example.test`);
    page.off('request', count);
    h.equal(await box().inputValue(), `${q}_target@example.test`, 'box');
    h.equal(sent, 0, 'requests');
    clean();
  });
  await h.see('keyboard alone', async () => {
    await h.go('/admin/lookup');
    await box().focus();
    await page.keyboard.type(`@${q}_target`);
    await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await out.getByText(target, { exact: true }).waitFor();
  });
  const result = () => out.locator('li').filter({ hasText: target });
  const follow = async (name, check) => {
    await h.go(`/admin/lookup?q=%40${q}_target`);
    await result().getByRole('link', { name }).click();
    await check();
  };
  await h.see('Public page', () => follow('Public page', () => page.waitForURL(/\/u\//)));
  await h.see('Open in Users opens this member’s record', () =>
    follow('Open in Users', async () => {
      await page.locator('.dk-record').waitFor();
      h.equal((await page.locator('.dk-record code').textContent()).trim(), target, 'record');
      h.equal((await page.locator('.dk-record h2').first().textContent()).trim(), 'Sam Same', 'name');
    }),
  );
  await h.see('Sweep content opens the sweep of this member', () =>
    follow('Sweep content', async () => {
      await page.locator(`form[data-sweep="${target}"]`).waitFor();
      h.assert(await page.locator(`form[data-sweep="${target}"]`).isVisible(), 'folded');
    }),
  );
  await h.see('Audit log for this target', () =>
    follow('Audit log for this target', () => page.waitForURL(new RegExp(`targetId=${target}`))),
  );
  await h.see('a member found by e-mail opens in Users', async () => {
    await h.go('/admin/lookup');
    await look(`${q}_target@example.test`);
    await result().getByRole('link', { name: 'Open in Users' }).click();
    await page.locator('.dk-record').waitFor();
    h.equal((await page.locator('.dk-record h2').first().textContent()).trim(), 'Sam Same', 'name');
    clean();
  });
  await h.see('an e-mail typed in the Users search goes to the lookup', async () => {
    await h.go('/admin/users');
    await page.locator('[data-people-search]').fill(`${q}_target@example.test`);
    await page.locator('[data-people-search]').press('Enter');
    await page.waitForURL(/\/admin\/lookup/);
    await out.getByText(target, { exact: true }).waitFor();
    clean();
  });
}
