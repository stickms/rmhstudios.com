/** /admin/feedback: status, outcome, note and reply of one message, the filters, and what is refused. */
export default async function feedback(h) {
  const { page } = h;
  h.cleanup('delete from admin_audit_log where "targetId" like \'e2e-feedback-%\'', []);
  h.cleanup('delete from notification where "entityId" like \'e2e-feedback-%\'', []);
  h.cleanup("delete from feedback where id like 'e2e-feedback-%'", []);
  let age = 0;
  const seed = async (message, more = {}) => {
    const id = h.id('fb');
    await h.sql(
      `insert into feedback (id, category, message, "userId", context, "assistiveTech", "createdAt")
       values ($1, $2, $3, $4, $5, $6, (now() at time zone 'utc') - make_interval(secs => $7))`,
      [id, more.category ?? 'bug', message, h.memberId, more.context ?? null, more.tech ?? null, ++age],
    );
    return { id, message };
  };
  const main = await seed(h.long('answer me'), {
    tech: 'screen_reader',
    context: JSON.stringify({
      where: `composer, ${'Verylongunbrokenname'.repeat(3)}`,
      path: `/a/${'very-long-path-segment'.repeat(6)}`,
      viewport: '390x844',
      edition: 'night',
      locale: 'en',
      build: 'abc123',
      errors: [`TypeError: ${'x'.repeat(120)}`, 'second'],
    }),
  });
  const gone = await seed('deleted elsewhere');
  const broken = await seed('server error');
  const idea = await seed('an idea', { category: 'feature' });
  for (let i = 0; i < 60; i++) await seed(`filler message ${i}`, { category: 'general' });
  const get = (of) =>
    h.one(
      'select status, outcome, "adminNote", reply, "replyNotifiedAt" is not null as told from feedback where id = $1',
      [of.id],
    );
  const audits = async (since, of) =>
    (await h.audit('feedback.', since))
      .filter((a) => a.targetId === of.id)
      .map((a) => [a.action, a.detail])
      .sort();
  const form = page.locator('.dk-sheet form');
  const save = () => h.button('Save', form).click();
  const open = async (of, status = 'new') => {
    await h.go(`/admin/feedback?status=${status}&id=${of.id}`);
    await form.waitFor();
  };

  await h.go('/admin/feedback');
  await h.shot('full', 1280);
  await h.shot('full', 390);
  await h.see('a row opens its message over the list', async () => {
    await page.getByRole('link', { name: /answer me/ }).click();
    await form.waitFor();
    // Loaded afresh: the globe's water keeps the width of the last resize, on any page.
    await open(main);
    await h.shot('one', 1280);
    await h.shot('one', 390);
  });
  await h.see('the context the member sent is shown', async () => {
    await open(main);
    for (const fact of ['Screen reader', '390x844', 'abc123', 'night'])
      await page.locator('.rq-facts').getByText(fact, { exact: true }).waitFor();
  });
  await h.see('saving nothing is refused and changes nothing', async () => {
    const since = await h.now();
    await open(main);
    await save();
    await page.waitForTimeout(700);
    h.equal(await audits(since, main), [], 'audit');
    h.equal((await get(main)).status, 'new', 'status');
  });
  await h.see('closing needs an outcome', async () => {
    const since = await h.now();
    await form.locator('[name=status]').selectOption('closed');
    await page.getByText('Choose an outcome to close this.').waitFor();
    await save();
    await page.waitForTimeout(700);
    h.equal((await get(main)).status, 'new', 'status');
    h.equal(await audits(since, main), [], 'audit');
  });
  await h.see('a note is saved on its own, and cleared', async () => {
    const since = await h.now();
    await open(main);
    await form.locator('[name=adminNote]').fill('seen it');
    await save();
    await h.said('Saved.');
    await page.waitForTimeout(700);
    h.equal(await get(main), { status: 'new', outcome: null, adminNote: 'seen it', reply: null, told: false }, 'row');
    await form.locator('[name=adminNote]').fill('');
    await save();
    await page.waitForTimeout(900);
    h.equal((await get(main)).adminNote, null, 'cleared');
    h.equal(
      await audits(since, main),
      [
        ['feedback.note', null],
        ['feedback.note', null],
      ],
      'audit',
    );
  });
  await h.see('a reply tells the member once and says so', async () => {
    await page.waitForTimeout(1100);
    const since = await h.now();
    await form.locator('[name=reply]').fill('thank you, fixed');
    await save();
    await h.said('Saved. The member has been told.');
    await page.getByText('The member was told on').waitFor();
    h.equal((await get(main)).told, true, 'told');
    h.equal(await audits(since, main), [['feedback.reply', null]], 'audit');
    const notices = await h.sql('select 1 from notification where "entityId" = $1', [main.id]);
    h.equal(notices.length, 1, 'notices');
  });
  await h.see('closing with an outcome moves it, by keyboard alone', async () => {
    await page.waitForTimeout(1100);
    const since = await h.now();
    await open(main);
    await form.locator('[name=status]').focus();
    await page.keyboard.type('Closed');
    await page.keyboard.press('Tab');
    await page.keyboard.type('Fixed');
    await h.button('Save', form).focus();
    await page.keyboard.press('Enter');
    await h.said('Saved.');
    await page.waitForTimeout(700);
    const row = await get(main);
    h.equal([row.status, row.outcome, row.reply], ['closed', 'fixed', 'thank you, fixed'], 'row');
    h.equal(await audits(since, main), [['feedback.status', 'closed: fixed']], 'audit');
  });
  await h.see('reopening drops the outcome', async () => {
    await open(main, 'closed');
    await form.locator('[name=status]').selectOption('in_progress');
    await save();
    await page.waitForTimeout(900);
    const row = await get(main);
    h.equal([row.status, row.outcome], ['in_progress', null], 'row');
  });
  await h.see('one deleted meanwhile is refused in words', async () => {
    await open(gone);
    await h.sql('delete from feedback where id = $1', [gone.id]);
    await form.locator('[name=adminNote]').fill('too late');
    await save();
    await h.said('Feedback not found.');
  });
  await h.see('a server error says so, changes nothing and keeps what was typed', async () => {
    await open(broken);
    await page.route('**/api/admin/feedback/*', (route) => route.fulfill({ status: 500, body: '{}' }));
    await form.locator('[name=reply]').fill('will not arrive');
    await save();
    await h.said(/did not work/i);
    await page.unroute('**/api/admin/feedback/*');
    h.equal(await form.locator('[name=reply]').inputValue(), 'will not arrive', 'typed');
    h.equal((await get(broken)).reply, null, 'row');
  });
  await h.see('category, words, more and close', async () => {
    await h.go('/admin/feedback');
    await page.locator('.dk-filters [name=category]').selectOption('feature');
    await h.button('Show').click();
    await page.getByRole('link', { name: 'an idea' }).waitFor();
    h.equal(await page.locator('.dk-rows > li').count(), 1, 'rows');
    await page.locator('.dk-filters [name=q]').fill('no such words');
    await h.button('Show').click();
    await page.getByText('No feedback matches these filters.').waitFor();
    await h.go('/admin/feedback');
    // A page at a time, to the oldest.
    for (let i = 0; i < 5 && !(await page.getByRole('link', { name: 'filler message 59' }).count()); i++) {
      await page.getByRole('link', { name: 'Load more' }).click();
      await page.waitForTimeout(700);
    }
    await page.getByRole('link', { name: 'filler message 59' }).click();
    await form.waitFor();
    await page.getByRole('link', { name: 'Close', exact: true }).click();
    await form.waitFor({ state: 'detached' });
    h.assert(idea, 'idea');
  });
}
