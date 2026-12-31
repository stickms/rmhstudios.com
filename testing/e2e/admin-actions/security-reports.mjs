/** /admin/security-reports: triage notes, the status select and the delete, with their refusals and the confirm. */
export default async function securityReports(h) {
  const { page } = h;
  h.cleanup('delete from admin_audit_log where "targetId" like \'e2e-security-reports-%\'', []);
  h.cleanup("delete from security_report where id like 'e2e-security-reports-%'", []);
  const seed = async (title, severity = 'low', more = {}) => {
    const id = h.id('bug');
    await h.sql(
      `insert into security_report (id, title, category, severity, "affectedArea", description, "reporterName",
        "reporterEmail", "adminNotes", "userId", "updatedAt")
       values ($1, $2, 'XSS', $3, $4, $5, $6, $7, $8, $9, now())`,
      [
        id,
        title,
        severity,
        more.area ?? null,
        more.description ?? 'what happens',
        more.name ?? null,
        more.mail ?? null,
        more.notes ?? null,
        more.user ?? null,
      ],
    );
    return { id, title };
  };
  const long = await seed(h.long('critical finding'), 'critical', {
    area: h.long('area'),
    description: h.long('description'),
    name: h.long('finder'),
    mail: `${'a-very-long-address'.repeat(5)}@example.test`,
    user: h.memberId,
  });
  for (let i = 0; i < 30; i++) await seed(`filler ${i}`, ['low', 'medium', 'high'][i % 3]);
  const r = {
    status: await seed('change my status', 'high'),
    keys: await seed('status by keyboard', 'high'),
    notes: await seed('take notes', 'high'),
    other: await seed('half typed', 'high'),
    del: await seed('delete me at once', 'high'),
    delKeys: await seed('delete me by keyboard', 'high'),
    gone: await seed('gone elsewhere', 'high'),
    broken: await seed('server error', 'high', { notes: 'kept' }),
  };
  const row = (of) => page.locator('.dk-rows > li').filter({ hasText: of.title }).first();
  const get = (of) => h.one('select status, "adminNotes" from security_report where id = $1', [of.id]);
  const audits = async (since, of) =>
    (await h.audit('security_report.', since)).filter((a) => a.targetId === of.id).map((a) => [a.action, a.detail]);
  const notes = (of) => row(of).locator('textarea');

  await h.go('/admin/security-reports');
  await h.shot('full', 1280);
  await h.shot('full', 390);
  await h.see('the worst come first and an empty note is empty', async () => {
    h.assert((await page.locator('.dk-rows > li').first().innerText()).includes(long.title), 'order');
    h.equal(await notes(r.status).inputValue(), '', 'note field');
  });
  await h.see('notes are saved and cleared, and audited', async () => {
    const since = await h.now();
    await notes(r.other).fill('not sent yet');
    await notes(r.notes).fill('first line\nsecond line');
    await h.button('Save notes', row(r.notes)).click();
    await h.said('Notes saved');
    h.equal(await get(r.notes), { status: 'NEW', adminNotes: 'first line\nsecond line' }, 'row');
    await notes(r.notes).fill('');
    await h.button('Save notes', row(r.notes)).click();
    await page.waitForTimeout(700);
    h.equal(await get(r.notes), { status: 'NEW', adminNotes: null }, 'cleared');
    h.equal((await audits(since, r.notes)).length, 2, 'audit rows');
    h.equal(await notes(r.other).inputValue(), 'not sent yet', 'another report’s typing');
  });
  await h.see('choosing a status moves the report, says which, and keeps what is typed elsewhere', async () => {
    const since = await h.now();
    await row(r.status).locator('select').selectOption('TRIAGING');
    await h.said('Marked Triaging');
    await row(r.status).waitFor({ state: 'detached' });
    h.equal((await get(r.status)).status, 'TRIAGING', 'status');
    h.equal(await audits(since, r.status), [['security_report.update', 'status=TRIAGING']], 'audit');
    h.equal(await notes(r.other).inputValue(), 'not sent yet', 'typing');
  });
  await h.see('a status is chosen by keyboard', async () => {
    await row(r.keys).locator('select').focus();
    await page.keyboard.type('Accepted');
    await row(r.keys).waitFor({ state: 'detached' });
    h.equal((await get(r.keys)).status, 'ACCEPTED', 'status');
  });
  await h.see('cancelling the delete changes nothing, by pointer and by keyboard', async () => {
    const since = await h.now();
    await h.button('Delete report', row(r.del)).click();
    await h.button('Cancel', h.dialog()).click();
    await h.dialog().waitFor({ state: 'detached' });
    await h.button('Delete report', row(r.delKeys)).focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.assert((await get(r.del)) && (await get(r.delKeys)), 'deleted');
    h.equal(await audits(since, r.del), [], 'audit');
  });
  await h.see('delete removes that report only, and is audited', async () => {
    const since = await h.now();
    await h.button('Delete report', row(r.del)).click();
    await h.yes();
    await h.said('Report deleted');
    await row(r.del).waitFor({ state: 'detached' });
    h.equal(await get(r.del), undefined, 'row');
    h.assert(await get(r.delKeys), 'the neighbour went too');
    h.equal(await audits(since, r.del), [['security_report.delete', null]], 'audit');
  });
  await h.see('delete by keyboard alone', async () => {
    await h.button('Delete report', row(r.delKeys)).focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    const yes = h.button('Confirm', h.dialog());
    for (let i = 0; i < 6 && !(await yes.evaluate((b) => b === document.activeElement)); i++)
      await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await row(r.delKeys).waitFor({ state: 'detached' });
    h.equal(await get(r.delKeys), undefined, 'row');
  });
  await h.see('a report another admin deleted is refused in words and leaves the queue', async () => {
    const since = await h.now();
    await h.sql('delete from security_report where id = $1', [r.gone.id]);
    await row(r.gone).locator('select').selectOption('RESOLVED');
    await h.said('Report not found.');
    await row(r.gone).waitFor({ state: 'detached' });
    h.equal(await audits(since, r.gone), [], 'audit');
  });
  await h.see('a server error says so, changes nothing and puts the select back', async () => {
    await page.route('**/api/admin/security-reports', (route) =>
      route.request().method() === 'POST' ? route.fulfill({ status: 500, body: '{}' }) : route.continue(),
    );
    await row(r.broken).locator('select').selectOption('DUPLICATE');
    await h.said(/did not work/i);
    await page.waitForTimeout(500);
    h.equal(await row(r.broken).locator('select').inputValue(), 'NEW', 'select');
    await notes(r.broken).fill('lost?');
    await h.button('Save notes', row(r.broken)).click();
    await page.waitForTimeout(500);
    h.equal(await notes(r.broken).inputValue(), 'lost?', 'typed note kept');
    await page.unroute('**/api/admin/security-reports');
    h.equal(await get(r.broken), { status: 'NEW', adminNotes: 'kept' }, 'row');
  });
  await h.see('the other tabs hold what was moved there', async () => {
    await h.go('/admin/security-reports?status=TRIAGING');
    await row(r.status).waitFor();
  });
}
