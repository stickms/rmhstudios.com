/** /admin/flags: create, switch, rollout, delete, the allow and deny lists, the check and the history. */
export default async function flags(h) {
  const { page } = h;
  const run = Date.now().toString(36);
  const key = (what) => `e2e.${run}.${what}`;
  h.cleanup('delete from admin_audit_log where "targetId" like $1', [`e2e.${run}.%`]);
  h.cleanup('delete from feature_flag where key like $1', [`e2e.${run}.%`]);
  const seed = async (what, enabled = false, percent = 100, about = '') => {
    await h.sql(
      `insert into feature_flag (key, enabled, "rolloutPercent", description, "updatedAt") values ($1, $2, $3, $4, now())`,
      [key(what), enabled, percent, about],
    );
    return key(what);
  };
  const long = await seed(`long.${'x'.repeat(40)}`, true, 50, h.long('gates'));
  for (let i = 0; i < 20; i++) await seed(`filler-${String(i).padStart(2, '0')}`);
  const main = await seed('main', false, 100, 'the main one');
  const doomed = await seed('doomed');
  const doomed2 = await seed('doomed-by-keys');
  const gone = await seed('gone');
  const row = (of) => page.locator('.dk-rows > li').filter({ has: page.locator(`code:text-is("${of}")`) });
  const get = (of) =>
    h.one('select enabled, "rolloutPercent" as percent, description from feature_flag where key = $1', [of]);
  const audits = async (since, of) =>
    (await h.audit('flag.', since)).filter((a) => a.targetId === of).map((a) => [a.action, a.detail]);
  const create = page.locator('form.dk-form');
  const toast = (text) => h.said(text);
  let puts = 0;
  page.on('request', (r) => {
    if (r.url().endsWith('/api/admin/flags') && r.method() === 'PUT') puts++;
  });

  await h.go('/admin/flags');
  await h.shot('full', 1280);
  await h.shot('full', 390);
  await h.see('create makes a flag that is off, lowercased, and audited', async () => {
    const since = await h.now();
    await create.locator('[name=key]').pressSequentially(key('New').toUpperCase());
    await create.locator('[name=description]').fill('brand new');
    await h.button('Create flag', create).click();
    await row(key('new')).waitFor();
    h.equal(await get(key('new')), { enabled: false, percent: 100, description: 'brand new' }, 'flag');
    h.equal(await audits(since, key('new')), [['flag.upsert', 'off · 100%']], 'audit');
    h.equal(await create.locator('[name=key]').inputValue(), '', 'the field is emptied');
  });
  await h.see('a key that is taken, empty or malformed is not sent', async () => {
    const before = puts;
    for (const typed of [main, '', '1abc', 'has space']) {
      await create.locator('[name=key]').fill(typed);
      await h.button('Create flag', create).click();
    }
    await page.waitForTimeout(600);
    h.equal(puts, before, 'requests');
    h.equal((await get(main)).description, 'the main one', 'the taken flag');
  });
  await h.see('the switch turns it on and off, by pointer and by keyboard, and is audited', async () => {
    const since = await h.now();
    const before = puts;
    await row(main).locator('[name=enabled]').click();
    await page.waitForTimeout(900);
    h.equal((await get(main)).enabled, true, 'on');
    await row(main).locator('[name=enabled]').focus();
    await page.keyboard.press('Space');
    await page.waitForTimeout(900);
    h.equal(await get(main), { enabled: false, percent: 100, description: 'the main one' }, 'off');
    h.equal(puts - before, 2, 'requests');
    h.equal((await audits(since, main)).map((a) => a[1]).sort(), ['off · 100%', 'on · 100%'], 'audit');
  });
  await h.see('the rollout is saved once, on Enter', async () => {
    const before = puts;
    await row(main).locator('[name=rolloutPercent]').fill('25');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(1200);
    h.equal((await get(main)).percent, 25, 'percent');
    h.equal(puts - before, 1, 'requests');
  });
  await h.see('a rollout out of range or not whole is not saved', async () => {
    const before = puts;
    for (const typed of ['150', '-3', '2.5', '']) {
      await row(main).locator('[name=rolloutPercent]').fill(typed);
      await row(main).locator('[name=rolloutPercent]').blur();
    }
    await page.waitForTimeout(600);
    h.equal(puts, before, 'requests');
    h.equal((await get(main)).percent, 25, 'percent');
  });
  await h.see('a server error says so and puts the switch back', async () => {
    await h.go('/admin/flags');
    await page.route('**/api/admin/flags', (route) => route.fulfill({ status: 500, body: '{}' }));
    await row(main).locator('[name=enabled]').click();
    await toast(/did not work/i);
    await page.waitForTimeout(500);
    h.equal(await row(main).locator('[name=enabled]').isChecked(), false, 'switch');
    await page.unroute('**/api/admin/flags');
    h.equal((await get(main)).enabled, false, 'row');
  });
  await h.see('cancelling a delete changes nothing, by pointer and by keyboard', async () => {
    const since = await h.now();
    await h.button('Delete', row(doomed)).click();
    await h.button('Cancel', h.dialog()).click();
    await h.dialog().waitFor({ state: 'detached' });
    await h.button('Delete', row(doomed2)).focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.assert((await get(doomed)) && (await get(doomed2)), 'deleted');
    h.equal(await audits(since, doomed), [], 'audit');
  });
  await h.see('delete removes that flag only and is audited', async () => {
    const since = await h.now();
    await h.button('Delete', row(doomed)).click();
    await h.button('Delete', h.dialog()).click();
    await row(doomed).waitFor({ state: 'detached' });
    h.equal(await get(doomed), undefined, 'row');
    h.assert(await get(doomed2), 'the neighbour went');
    h.equal(await audits(since, doomed), [['flag.delete', null]], 'audit');
  });
  await h.see('delete by keyboard alone', async () => {
    await h.button('Delete', row(doomed2)).focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    const yes = h.button('Delete', h.dialog());
    for (let i = 0; i < 6 && !(await yes.evaluate((b) => b === document.activeElement)); i++)
      await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await row(doomed2).waitFor({ state: 'detached' });
    h.equal(await get(doomed2), undefined, 'row');
  });
  await h.see('deleting one another admin deleted is harmless and the list catches up', async () => {
    await h.sql('delete from feature_flag where key = $1', [gone]);
    await h.button('Delete', row(gone)).click();
    await h.button('Delete', h.dialog()).click();
    await row(gone).waitFor({ state: 'detached' });
  });

  const allow = () => row(main).locator('section').filter({ hasText: 'Always on for' });
  const deny = () => row(main).locator('section').filter({ hasText: 'Always off for' });
  const lists = () =>
    h.one('select "allowUserIds" as allow, "denyUserIds" as deny from feature_flag where key = $1', [main]);
  await h.see('a member is added to a list by handle, moved, and removed', async () => {
    const since = await h.now();
    await row(main)
      .getByRole('link', { name: /Targeting/ })
      .click();
    await allow().locator('[name=add]').fill('@Desk_Member');
    await h.button('Add', allow()).click();
    await allow().getByRole('button', { name: 'Remove @desk_member' }).waitFor();
    h.equal(await lists(), { allow: [h.memberId], deny: [] }, 'allow');
    await h.shot('open', 1280);
    await h.shot('open', 390);
    await deny().locator('[name=add]').fill('desk_member');
    await page.keyboard.press('Enter');
    await deny().getByRole('button', { name: 'Remove @desk_member' }).waitFor();
    h.equal(await lists(), { allow: [], deny: [h.memberId] }, 'moved');
    await deny().getByRole('button', { name: 'Remove @desk_member' }).click();
    await deny().getByRole('button', { name: 'Remove @desk_member' }).waitFor({ state: 'detached' });
    h.equal(await lists(), { allow: [], deny: [] }, 'removed');
    h.equal((await audits(since, main)).length, 3, 'audit rows');
  });
  await h.see('an unknown handle is refused in words', async () => {
    await allow().locator('[name=add]').fill('nobody_here');
    await h.button('Add', allow()).click();
    await toast('No member has that handle');
    h.equal(await lists(), { allow: [], deny: [] }, 'lists');
  });
  await h.see('a list server error says so and changes nothing', async () => {
    await page.route('**/targeting', (route) => route.fulfill({ status: 500, body: '{}' }));
    await allow().locator('[name=add]').fill('desk_member');
    await h.button('Add', allow()).click();
    await toast(/did not work/i);
    await page.unroute('**/targeting');
    h.equal(await lists(), { allow: [], deny: [] }, 'lists');
  });
  await h.see('the check says why, and that nobody has a handle', async () => {
    const check = row(main).locator('section').filter({ hasText: 'Check a member' });
    await check.locator('[name=check]').fill('desk_member');
    await h.button('Check', check).click();
    await page.getByText('Off: flag disabled').waitFor();
    await check.locator('[name=check]').fill('nobody_here');
    await h.button('Check', check).click();
    await page.getByText('No member has that handle.').waitFor();
    await row(main).getByText('Changed the lists').first().waitFor();
  });
}
