/** /admin/communities: the filters, search and detail, and taking one out of discovery and back, refusals too. */
export default async function communities(h) {
  const { page } = h;
  const q = `e2ec${h.id('c').split('-')[2]}`;
  h.now = async () => (await h.one("select (now() at time zone 'utc') as at")).at;
  const seed = async (tag, name, more = 0) => {
    const id = `${q}-${tag}`;
    await h.sql(`insert into community (id, slug, name, "createdById", "memberCount") values ($1, $1, $2, $3, $4)`, [
      id,
      name,
      h.memberId,
      more,
    ]);
    h.cleanup('delete from community where id = $1', [id]);
    h.cleanup('delete from admin_audit_log where "targetId" = $1', [id]);
    return id;
  };
  const before = await seed('before', 'Twin Club', 3);
  const target = await seed('target', 'Twin Club', 2);
  const long = await seed('long', 'Longest Verylongunbrokennameverylongunbroken and more', 1);
  for (let i = 0; i < 55; i++) await seed(`m${i}`, `Many ${i} ${q}`);
  await h.sql(`insert into community_member (id, "communityId", "userId", role) values ($1, $2, $3, 'MOD')`, [
    `${q}-mm`,
    target,
    h.memberId,
  ]);
  const row = (slug) => page.locator('.dk-rows > li').filter({ has: page.getByText(`/c/${slug}`, { exact: true }) });
  const one = (id) => h.one('select "delistedAt", "delistedReason", "delistedById" from community where id = $1', [id]);
  const others = async () => (await one(before)).delistedAt === null && (await one(long)).delistedAt === null;
  const fold = async () => {
    await row(target).locator('summary').click();
    return row(target).locator('form');
  };
  const list = `/admin/communities?q=${q}`;

  await h.go(list);
  await h.see('many rows, long names, both widths, and show more', async () => {
    await h.shot('list', 390);
    await h.shot('list', 1280);
    await page.getByRole('link', { name: 'Show more' }).click();
    await page.locator('.dk-rows > li').first().waitFor();
    await page.waitForURL(/cursor=/);
    h.assert(page.url().includes(`q=${q}`), 'search lost');
  });
  await h.see('detail opens and closes on the one pressed', async () => {
    await h.go(list);
    await row(target).getByRole('link', { name: 'Moderators and log' }).click();
    await row(target).getByRole('heading', { name: 'Moderators' }).waitFor();
    h.equal(await page.getByRole('heading', { name: 'Moderation log' }).count(), 1, 'details open');
    await h.shot('detail', 390);
    await row(target).getByRole('link', { name: 'Hide detail' }).click();
    await page.getByRole('heading', { name: 'Moderation log' }).waitFor({ state: 'detached' });
  });
  await h.see('a short reason and a server error change nothing', async () => {
    await h.go(list);
    const form = await fold();
    const send = () => form.getByRole('button', { name: 'Take out of discovery' }).click();
    await form.locator('textarea').fill('short');
    await send();
    await page.waitForTimeout(600);
    h.equal((await one(target)).delistedAt, null, 'short');
    await form.locator('textarea').fill('a         ');
    await send();
    await page.waitForTimeout(600);
    h.equal((await one(target)).delistedAt, null, 'blank');
    await form.locator('textarea').fill('Spam and nothing but spam');
    await page.route('**/delist', (r) => r.fulfill({ status: 500, body: '{}' }));
    await send();
    await h.said('That did not work');
    await page.unroute('**/delist');
    h.equal((await one(target)).delistedAt, null, 'error');
    h.equal(await form.locator('textarea').inputValue(), 'Spam and nothing but spam', 'reason kept');
  });
  await h.see('take out of discovery: the one pressed, audited', async () => {
    await h.go(list);
    const form = await fold();
    await form.locator('textarea').fill('Spam and nothing but spam');
    const since = await h.now();
    await form.getByRole('button', { name: 'Take out of discovery' }).click();
    await h.said('The community is out of discovery.');
    await row(target).getByRole('button', { name: 'Return to discovery' }).waitFor();
    const c = await one(target);
    h.equal([c.delistedReason, c.delistedById], ['Spam and nothing but spam', h.adminId], 'row');
    h.assert(await others(), 'another was delisted');
    h.equal((await h.audit('community', since)).filter((a) => a.targetId === target).length, 1, 'audit');
    await h.shot('delisted', 390);
  });
  await h.see('the delisted filter has it; Clear keeps the filter', async () => {
    await h.go(`/admin/communities?filter=delisted&q=${q}`);
    h.equal(await page.locator('.dk-rows > li').count(), 1, 'rows');
    const clear = page.getByRole('link', { name: 'Clear' });
    h.assert((await clear.getAttribute('href')).includes('filter=delisted'), 'clear');
  });
  await h.see('return: cancel and Escape change nothing; keyboard agrees', async () => {
    await h.go(list);
    const back = () => row(target).getByRole('button', { name: 'Return to discovery' });
    await back().click();
    await h.dialog().locator('[data-act=no]').click();
    await h.dialog().waitFor({ state: 'detached' });
    await back().focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.assert((await one(target)).delistedAt, 'returned on cancel');
    const since = await h.now();
    await back().focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    for (let i = 0; i < 6; i++) {
      if ((await page.evaluate(() => document.activeElement?.getAttribute('data-act'))) === 'yes') break;
      await page.keyboard.press('Tab');
    }
    h.equal(await page.evaluate(() => document.activeElement?.textContent.trim()), 'Return to discovery', 'button');
    await page.keyboard.press('Enter');
    await h.said('The community is back in discovery.');
    await row(target).locator('summary').waitFor();
    h.equal((await one(target)).delistedAt, null, 'row');
    h.equal((await h.audit('community', since)).filter((a) => a.targetId === target).length, 1, 'audit');
  });
  await h.see('return of one another admin returned first is refused and drawn again', async () => {
    await h.sql(
      `update community set "delistedAt" = now(), "delistedReason" = 'x', "delistedById" = $2 where id = $1`,
      [target, h.adminId],
    );
    await h.go(list);
    await h.sql(`update community set "delistedAt" = null where id = $1`, [target]);
    await row(target).getByRole('button', { name: 'Return to discovery' }).click();
    await h.yes();
    await h.said('This community is not out of discovery');
    await row(target).locator('summary').waitFor();
  });
  await h.see('delist of one another admin delisted first is refused', async () => {
    await h.go(list);
    const form = await fold();
    await h.sql(
      `update community set "delistedAt" = now(), "delistedReason" = 'first', "delistedById" = $2 where id = $1`,
      [target, h.adminId],
    );
    await form.locator('textarea').fill('Second admin, too late');
    await form.getByRole('button', { name: 'Take out of discovery' }).click();
    await h.said('This community cannot be taken out of discovery');
    h.equal((await one(target)).delistedReason, 'first', 'row');
  });
}
