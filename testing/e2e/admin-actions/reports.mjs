/**
 * /admin/reports: every decision of the grouped queue and of the report-by-report one, the strike and ban forms and
 * the saved responses, with their refusals and confirms.
 */
export default async function reports(h) {
  const { page } = h;
  const user = async (what, name) => {
    const id = h.id(what);
    await h.sql('insert into "user" (id, name, handle, email, "updatedAt") values ($1, $2, $3, $4, now())', [
      id,
      name,
      `e2e_${what}_${Date.now().toString(36)}`.slice(0, 20),
      `${id}@example.test`,
    ]);
    h.cleanup('delete from "user" where id = $1', [id]);
    return id;
  };
  const author = await user('author', h.long('Reported author'));
  const struck = await user('struck', 'Struck Author');
  const reporters = [];
  for (let i = 0; i < 4; i++) reporters.push(await user(`rep${i}`, i === 0 ? h.long('Reporter') : `Reporter ${i}`));
  // Before the users go: what was written about them.
  h.cleanup('delete from admin_audit_log where "targetId" like \'e2e-reports-%\'', []);
  h.cleanup('delete from content_removal where "authorId" like \'e2e-reports-%\'', []);
  h.cleanup("delete from content_report where id like 'e2e-reports-%'", []);

  const post = async (text) => {
    const id = h.id('post');
    await h.sql('insert into rmheet (id, "userId", content, "updatedAt") values ($1, $2, $3, now())', [
      id,
      author,
      text,
    ]);
    return id;
  };
  const comment = async (of, text) => {
    const id = h.id('comment');
    await h.sql(
      'insert into rmheet_comment (id, "rmheetId", "userId", content, "updatedAt") values ($1, $2, $3, $4, now())',
      [id, of, author, text],
    );
    return id;
  };
  let age = 0;
  const report = async (kind, entity, { reason = 'SPAM', by = 0, target = author, details = null } = {}) => {
    const id = h.id('report');
    await h.sql(
      `insert into content_report (id, "reporterId", reason, details, "entityType", "entityId", "targetUserId", "createdAt")
       values ($1, $2, $3, $4, $5, $6, $7, (now() at time zone 'utc') - make_interval(mins => $8))`,
      [id, reporters[by], reason, details, kind, entity, target, ++age],
    );
    return id;
  };
  const group = async (kind, entity, n, more = {}) => {
    const ids = [];
    for (let i = 0; i < n; i++)
      ids.push(await report(kind, entity, { by: i % 4, reason: i % 2 ? 'HARASSMENT' : 'SPAM', ...more }));
    return { kind, entity, ids, key: `${kind}:${entity}` };
  };

  const p1 = await post(h.long('first post, three reports'));
  const p2 = await post('second post, to be removed');
  const p3 = await post('third post, keyboard');
  const g = {
    resolve: await group('rmhark', p1, 4, { details: h.long('details') }),
    remove: await group('rmhark', p2, 3),
    dismiss: await group('comment', await comment(p1, 'a rude reply'), 3),
    keys: await group('rmhark', p3, 3),
    single: await group('user', author, 1),
    bulkA: await group('build', h.id('build'), 2),
    bulkB: await group('build', h.id('build'), 2),
    bulkC: await group('build', h.id('build'), 2),
    bulkD: await group('build', h.id('build'), 2),
    taken: await group('build', h.id('build'), 2),
    broken: await group('build', h.id('build'), 2),
    imp: await group('impersonation', struck, 1, { target: struck }),
    song: await group('song', h.id('song'), 2),
  };

  const statuses = async (of) =>
    (await h.sql('select status from content_report where id = any($1) order by id', [of.ids])).map((r) => r.status);
  const all = (of, status) => of.ids.map(() => status);
  const li = (of) => page.locator(`li[data-group="${of.key}"]`);
  const openGroup = async (of) => {
    const row = li(of);
    if (!(await row.locator('details[open]').count())) await row.locator('summary').first().click();
    return row;
  };
  const audits = async (since, of) =>
    (await h.audit('report.', since)).filter((a) => a.targetId === of.entity).map((a) => [a.action, a.detail]);
  const question = async () => {
    await h.dialog().waitFor();
    return (await h.dialog().innerText()).replace(/\s+/g, ' ');
  };

  await h.go('/admin/reports');
  await h.shot('full', 1280);
  await h.shot('full', 390);
  await openGroup(g.resolve);
  await openGroup(g.imp);
  await h.shot('open', 1280);
  await h.shot('open', 390);

  await h.see('a question about one report says it in the singular', async () => {
    const row = await openGroup(g.single);
    await h.button('Dismiss', row).click();
    const said = await question();
    h.assert(said.includes('Dismiss 1 report?'), said);
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.equal(await statuses(g.single), ['PENDING'], 'status after Escape');
  });
  await h.see('cancelling the confirm changes nothing', async () => {
    const since = await h.now();
    const row = await openGroup(g.remove);
    await h.button('Resolve and remove content', row).click();
    await h.dialog().waitFor();
    await h.button('Cancel', h.dialog()).click();
    await h.dialog().waitFor({ state: 'detached' });
    h.equal(await statuses(g.remove), all(g.remove, 'PENDING'), 'reports');
    h.equal((await h.one('select "deletedAt" from rmheet where id = $1', [p2])).deletedAt, null, 'post');
    h.equal(await audits(since, g.remove), [], 'audit');
  });
  await h.see('resolve with a message decides the whole group, tells the author and is audited', async () => {
    const since = await h.now();
    const row = await openGroup(g.resolve);
    await row.locator('textarea[name=message]').fill('please stop');
    await h.button('Resolve', row).click();
    await h.yes();
    await h.said('4 reports decided');
    await li(g.resolve).waitFor({ state: 'detached' });
    h.equal(await statuses(g.resolve), all(g.resolve, 'RESOLVED'), 'reports');
    h.equal((await h.one('select "deletedAt" from rmheet where id = $1', [p1])).deletedAt, null, 'post kept');
    const note = await h.one('select "moderatorNote", "resolvedById" from content_report where id = $1', [
      g.resolve.ids[0],
    ]);
    h.equal(note, { moderatorNote: 'please stop', resolvedById: h.adminId }, 'note');
    h.equal(await audits(since, g.resolve), [['report.resolve', '4 reports']], 'audit');
    const told = await h.sql('select 1 from notification where "userId" = $1', [author]);
    h.equal(told.length, 1, 'notice to the author');
  });
  await h.see('resolve and remove takes the post down', async () => {
    const since = await h.now();
    const row = await openGroup(g.remove);
    await h.button('Resolve and remove content', row).click();
    await h.yes();
    await li(g.remove).waitFor({ state: 'detached' });
    h.equal(await statuses(g.remove), all(g.remove, 'RESOLVED'), 'reports');
    const gone = await h.one('select "deletedAt" is not null as gone, "deletedByAdmin" from rmheet where id = $1', [
      p2,
    ]);
    h.equal(gone, { gone: true, deletedByAdmin: true }, 'post');
    h.equal(await audits(since, g.remove), [['report.resolve', '3 reports, content removed']], 'audit');
  });
  await h.see('a song takedown says it is final, and cancelling it keeps the reports', async () => {
    const row = await openGroup(g.song);
    await h.button('Resolve and remove content', row).click();
    const said = await question();
    h.assert(said.includes('cannot be undone'), said);
    await h.button('Cancel', h.dialog()).click();
    h.equal(await statuses(g.song), all(g.song, 'PENDING'), 'reports');
  });
  await h.see('dismiss by keyboard alone, after cancelling by keyboard', async () => {
    const since = await h.now();
    const row = await openGroup(g.dismiss);
    const button = h.button('Dismiss', row);
    await button.focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    await page.keyboard.press('Escape');
    await h.dialog().waitFor({ state: 'detached' });
    h.equal(await statuses(g.dismiss), all(g.dismiss, 'PENDING'), 'after Escape');
    await button.focus();
    await page.keyboard.press('Enter');
    await h.dialog().waitFor();
    const yes = h.button('Dismiss', h.dialog());
    for (let i = 0; i < 6 && !(await yes.evaluate((b) => b === document.activeElement)); i++)
      await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await li(g.dismiss).waitFor({ state: 'detached' });
    h.equal(await statuses(g.dismiss), all(g.dismiss, 'DISMISSED'), 'reports');
    h.equal(await audits(since, g.dismiss), [['report.dismiss', '3 reports']], 'audit');
  });

  for (const [name, said, status, a, b] of [
    ['bulk resolve', 'Resolve', 'RESOLVED', g.bulkA, g.bulkB],
    ['bulk dismiss', 'Dismiss', 'DISMISSED', g.bulkC, g.bulkD],
  ]) {
    await h.see(`${name}: cancel changes nothing, agreeing decides the picked groups only`, async () => {
      const since = await h.now();
      const bar = page.locator('.dk-bulk');
      h.assert(await h.button(said, bar).isDisabled(), 'enabled with nothing picked');
      await li(a).locator('input[data-pick]').check();
      await li(b).locator('input[data-pick]').check();
      await h.button(said, bar).click();
      const asked = await question();
      h.assert(asked.includes(`${said} 4 reports?`) && asked.includes('2 targets'), asked);
      await h.button('Cancel', h.dialog()).click();
      await h.dialog().waitFor({ state: 'detached' });
      h.equal(await statuses(a), all(a, 'PENDING'), 'after cancel');
      await h.button(said, bar).click();
      await h.yes();
      await li(a).waitFor({ state: 'detached' });
      h.equal([await statuses(a), await statuses(b)], [all(a, status), all(b, status)], 'reports');
      h.equal(await statuses(g.broken), all(g.broken, 'PENDING'), 'a group not picked');
      h.equal((await audits(since, a)).length + (await audits(since, b)).length, 2, 'audit rows');
    });
  }
  await h.see('a group another admin decided first is not overwritten', async () => {
    const since = await h.now();
    await h.sql(`update content_report set status = 'DISMISSED' where id = any($1)`, [g.taken.ids]);
    const row = await openGroup(g.taken);
    await h.button('Resolve', row).click();
    await h.yes();
    await li(g.taken).waitFor({ state: 'detached' });
    h.equal(await statuses(g.taken), all(g.taken, 'DISMISSED'), 'reports');
    h.equal(await audits(since, g.taken), [], 'audit');
  });
  await h.see('a server error says so and changes nothing', async () => {
    const row = await openGroup(g.broken);
    await page.route('**/api/admin/reports/groups/decide', (route) => route.fulfill({ status: 500, body: '{}' }));
    await h.button('Resolve', row).click();
    await h.yes();
    await h.said(/decision failed/i);
    await page.unroute('**/api/admin/reports/groups/decide');
    h.equal(await statuses(g.broken), all(g.broken, 'PENDING'), 'reports');
  });
  await h.see('a saved response is saved, fills the message and is deleted, without losing the place', async () => {
    const since = await h.now();
    const title = h.id('macro');
    h.cleanup('delete from mod_macro where title = $1', [title]);
    h.cleanup(
      `delete from admin_audit_log where action like 'macro.%' and "createdAt" > now() at time zone 'utc' - interval '10 minutes'`,
      [],
    );
    await h.go('/admin/reports');
    const other = await openGroup(g.broken);
    await other.locator('textarea[name=message]').fill('half written');
    const row = await openGroup(g.keys);
    // Nothing to save or delete yet, so neither is offered.
    h.assert(await h.button('Delete this saved response', row).isHidden(), 'delete offered with none picked');
    h.assert(await row.locator('[data-macro-box] summary').isHidden(), 'save offered with no message');
    await row.locator('textarea[name=message]').fill('Hello {{user}}, about {{reason}}.');
    await row.locator('details details summary, [data-macro-box] summary').click();
    await row.locator('[data-macro-title]').fill(title);
    await h.button('Save', row).click();
    await row.locator(`select[data-macro] option`, { hasText: title }).waitFor({ state: 'attached' });
    const saved = await h.one('select id, body from mod_macro where title = $1', [title]);
    h.equal(saved.body, 'Hello {{user}}, about {{reason}}.', 'body');
    h.assert((await h.audit('macro.create', since)).length === 1, 'no audit row');
    h.equal(await other.locator('textarea[name=message]').inputValue(), 'half written', 'the other message');
    await row.locator('textarea[name=message]').fill('');
    await row.locator('select[data-macro]').selectOption({ label: title });
    const filled = await row.locator('textarea[name=message]').inputValue();
    h.assert(filled.startsWith('Hello Reported author') && filled.endsWith('about spam or scam.'), filled);
    await h.button('Delete this saved response', row).click();
    await row.locator(`select[data-macro] option`, { hasText: title }).waitFor({ state: 'detached' });
    h.equal(await h.sql('select 1 from mod_macro where title = $1', [title]), [], 'row');
    h.assert((await h.audit('macro.delete', since)).length === 1, 'no audit row for the delete');
  });
  await h.see('the two accounts are laid side by side', async () => {
    const row = await openGroup(g.imp);
    await row.getByRole('link', { name: 'The two accounts side by side' }).click();
    await page.locator('.rq-pair').first().waitFor();
    await h.shot('pair', 390);
  });
  await h.see('more than fifty groups cannot be picked at once', async () => {
    for (let i = 0; i < 60; i++) await group('build', h.id('build'), 1);
    await h.go('/admin/reports?pages=3');
    await page.locator('[data-pick-all]').check();
    const picked = await page.locator('input[data-pick]:checked').count();
    h.assert(picked === 50, `${picked} picked`);
    await h.shot('many', 390);
    await h.button('Dismiss', page.locator('.dk-bulk')).click();
    const asked = await question();
    await h.button('Cancel', h.dialog()).click();
    h.assert(asked.includes('50 targets'), asked);
    await h.go('/admin/reports?pages=2');
    h.assert((await page.locator('li[data-group]').count()) === 50, 'two pages of groups');
  });
  await h.sql("delete from content_report where id like 'e2e-reports-%' and status = 'PENDING'");

  // Report by report.
  const one = async (what, kind = 'build', more = {}) => {
    const entity = more.entity ?? h.id(kind);
    const id = await report(kind, entity, { details: what, ...more });
    return { id, entity, what };
  };
  const flat = {
    review: await one('flat review me'),
    resolve: await one('flat resolve me'),
    dismiss: await one('flat dismiss me'),
    remove: await one('flat remove me', 'rmhark', { entity: await post('flat post') }),
    taken: await one('flat taken elsewhere'),
    broken: await one('flat server error'),
    strike: await one('flat strike me', 'user', { entity: struck, target: struck }),
  };
  const row = (of) => page.locator('.dk-rows > li').filter({ hasText: of.what }).first();
  const statusOf = async (of) => (await h.one('select status from content_report where id = $1', [of.id])).status;

  await h.go('/admin/reports?flat=true');
  await h.shot('flat', 1280);
  await h.shot('flat', 390);
  for (const [name, button, of, status, action] of [
    ['mark reviewing', 'Mark reviewing', flat.review, 'REVIEWING', 'report.review'],
    ['resolve', 'Resolve', flat.resolve, 'RESOLVED', 'report.resolve'],
    ['dismiss', 'Dismiss', flat.dismiss, 'DISMISSED', 'report.dismiss'],
    ['resolve and remove', 'Resolve & remove content', flat.remove, 'RESOLVED', 'report.resolve'],
  ]) {
    await h.see(`one report: ${name}`, async () => {
      const since = await h.now();
      await h.button(button, row(of)).click();
      await row(of).waitFor({ state: 'detached' });
      h.equal(await statusOf(of), status, 'status');
      h.equal((await h.audit(action, since)).filter((a) => a.targetId === of.entity).length, 1, 'audit rows');
    });
  }
  await h.see('one report another admin decided is refused in words and leaves the queue', async () => {
    await h.sql(`update content_report set status = 'RESOLVED' where id = $1`, [flat.taken.id]);
    await h.button('Dismiss', row(flat.taken)).click();
    await h.said('already resolved');
    await row(flat.taken).waitFor({ state: 'detached' });
    h.equal(await statusOf(flat.taken), 'RESOLVED', 'status');
  });
  await h.see('one report: a server error says so and changes nothing', async () => {
    await page.route('**/api/admin/reports/e2e-*', (route) => route.fulfill({ status: 500, body: '{}' }));
    await h.button('Resolve', row(flat.broken)).click();
    await h.said(/did not work|failed/i);
    await page.unroute('**/api/admin/reports/e2e-*');
    h.equal(await statusOf(flat.broken), 'PENDING', 'status');
  });
  await h.see('strike needs a reason, then strikes the reported author', async () => {
    const since = await h.now();
    const li = row(flat.strike);
    await li.locator('summary', { hasText: 'Strike author' }).click();
    const form = li.locator('form[data-to$="/strike"]');
    await h.button('Confirm', form).click();
    await page.waitForTimeout(500);
    h.equal(await h.sql('select 1 from user_strike where "userId" = $1', [struck]), [], 'a strike with no reason');
    await form.locator('input[name=reason]').fill('spamming');
    await h.button('Confirm', form).click();
    await h.said('Strike issued');
    const strikes = await h.sql('select reason, "adminId" from user_strike where "userId" = $1', [struck]);
    h.equal(strikes, [{ reason: 'spamming', adminId: h.adminId }], 'strike');
    h.assert(
      (await h.audit('user.strike', since)).some((a) => a.targetId === struck),
      'no audit row',
    );
    h.equal(await statusOf(flat.strike), 'PENDING', 'the report stays');
  });
  for (const [name, days] of [
    ['for three days', '3'],
    ['for good', ''],
  ]) {
    await h.see(`ban ${name}`, async () => {
      const since = await h.now();
      const li = row(flat.strike);
      const form = li.locator('form[data-to$="/ban"]');
      await page.locator('[data-sonner-toast]').filter({ hasText: 'User banned' }).waitFor({ state: 'detached' });
      await li.locator('summary', { hasText: 'Ban author' }).click();
      await h.button('Ban', form).click();
      await form.locator('input[name=reason]').fill(`ban ${name}`);
      await form.locator('input[name=durationDays]').fill(days);
      await h.button('Ban', form).click();
      await h.said('User banned');
      // The form shuts and empties, so the same ban is not sent twice.
      await form.waitFor({ state: 'hidden' });
      h.equal(await form.locator('input[name=reason]').inputValue(), '', 'the form is emptied');
      const banned = await h.one(
        `select "banReason", round(extract(epoch from "bannedUntil" - (now() at time zone 'utc')) / 86400) as days
         from "user" where id = $1`,
        [struck],
      );
      h.equal(banned.banReason, `ban ${name}`, 'reason');
      h.assert(days ? Number(banned.days) === 3 : Number(banned.days) > 100000, `days ${banned.days}`);
      h.assert(
        (await h.audit('user.ban', since)).some((a) => a.targetId === struck),
        'no audit row',
      );
    });
  }
}
