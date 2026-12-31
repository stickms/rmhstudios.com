/** /admin/deletions: "Try again now" on an overdue account: cancel, errors, refusals and the erasure itself. */
export default async function deletions(h) {
  const { page } = h;
  const q = `e2ed${h.id('d').split('-')[2]}`;
  h.now = async () => (await h.one("select (now() at time zone 'utc') as at")).at;
  const seed = async (tag, days) => {
    const id = `${q}-${tag}`;
    await h.sql(
      `insert into "user" (id, name, username, handle, email, "deletionScheduledAt", "updatedAt")
       values ($1, $2, $1, $3, $4, (now() at time zone 'utc') + make_interval(days => $5), now())`,
      [id, h.long(tag), `${q}_${tag}`, `${q}_${tag}@example.test`, days],
    );
    h.cleanup('delete from "user" where id = $1', [id]);
    h.cleanup('delete from account_erasure_attempt where "userId" = $1', [id]);
    h.cleanup('delete from deletion_hold where "userId" = $1', [id]);
    h.cleanup('delete from admin_audit_log where "targetId" = $1', [id]);
    return id;
  };
  const before = await seed('before', -40);
  const target = await seed('target', -39);
  const cancelled = await seed('cancelled', -38);
  const gone = await seed('gone', -37);
  const running = await seed('running', -36);
  await seed('waiting', 10);
  for (let i = 0; i < 25; i++) await seed(`w${i}`, 5 + i);
  await h.sql(`insert into account_erasure_attempt ("userId", trigger) values ($1, 'sweep')`, [running]);
  const row = (id) => page.locator('.dk-table tbody tr').filter({ has: page.getByText(id, { exact: true }) });
  const retry = (id) => row(id).getByRole('button', { name: 'Try again now' });
  const erased = async (id) =>
    (await h.one('select "banReason" from "user" where id = $1', [id]))?.banReason === 'account_deleted';
  const attempts = (id) =>
    h.sql('select ok, "errorName", trigger from account_erasure_attempt where "userId" = $1', [id]);

  await h.go('/admin/deletions');
  await h.see('the lists at both widths', async () => {
    await h.shot('list', 390);
    await h.shot('list', 1280);
    h.assert(await retry(running).isDisabled(), 'a running one can be pressed');
  });
  await h.see('cancel and Escape erase nothing', async () => {
    await retry(target).click();
    await h.dialog().locator('[data-act=no]').click();
    await h.dialog().waitFor({ state: 'detached' });
    await retry(target).focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    await page.waitForTimeout(500);
    h.equal((await attempts(target)).length, 0, 'attempts');
    h.assert(!(await erased(target)), 'erased');
  });
  await h.see('a server error says so and erases nothing', async () => {
    await page.route('**/retry', (r) => r.fulfill({ status: 500, body: '{}' }));
    await retry(target).click();
    await h.yes();
    await h.said('The erasure did not start. Try again.');
    await page.unroute('**/retry');
    h.assert(!(await erased(target)), 'erased');
  });
  await h.see('an erasure that fails again says its name', async () => {
    await page.route('**/retry', (r) => r.fulfill({ status: 200, json: { erased: false, errorName: 'StorageError' } }));
    await retry(target).click();
    await h.yes();
    await h.said('The erasure failed again: StorageError.');
    await page.unroute('**/retry');
  });
  await h.see('one who signed back in is refused and leaves the list', async () => {
    await h.go('/admin/deletions');
    await h.sql('update "user" set "deletionScheduledAt" = null where id = $1', [cancelled]);
    await retry(cancelled).click();
    await h.yes();
    await h.said(/overdue|not/i);
    await row(cancelled).waitFor({ state: 'detached' });
    h.assert(!(await erased(cancelled)), 'erased');
  });
  await h.see('erase by keyboard: the account pressed and no other, audited', async () => {
    await h.go('/admin/deletions');
    const since = await h.now();
    await retry(target).focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    for (let i = 0; i < 6; i++) {
      if ((await page.evaluate(() => document.activeElement?.getAttribute('data-act'))) === 'yes') break;
      await page.keyboard.press('Tab');
    }
    h.equal(await page.evaluate(() => document.activeElement?.textContent.trim()), 'Erase account', 'button');
    await page.keyboard.press('Enter');
    await h.said('The account was erased.');
    await row(target).waitFor({ state: 'detached' });
    h.assert(await erased(target), 'not erased');
    for (const id of [before, gone, running]) h.assert(!(await erased(id)), `erased ${id}`);
    h.equal(await attempts(target), [{ ok: true, errorName: null, trigger: 'admin' }], 'attempt');
    h.equal(
      (await h.audit('account.erasure.retry', since)).map((a) => a.targetId),
      [target],
      'audit',
    );
  });
}
