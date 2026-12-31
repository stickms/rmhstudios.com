/** /admin/insights: recompute retention, publish and archive notices, resolve errors, create, start and stop experiments. */
export default async function insights(h) {
  const { page } = h;
  const tag = Date.now().toString(36);
  // Retention rows are all worked out again from sessions; with none stored before, what the press writes is removed.
  const cohorts = (await h.one('select count(*)::int n from cohort_retention')).n;
  if (!cohorts) h.cleanup('delete from cohort_retention', []);
  h.cleanup('delete from route_view_day where route = any($1)', [[`/e2e-${tag}`, `/e2e-${tag}-${'long'.repeat(20)}`]]);
  await h.sql(`insert into route_view_day (route, day, views) values ($1, current_date, 3), ($2, current_date, 4000)`, [
    `/e2e-${tag}`,
    `/e2e-${tag}-${'long'.repeat(20)}`,
  ]);
  const errorIds = [h.id('error'), h.id('error'), h.id('error')];
  h.cleanup('delete from client_error_group where id = any($1)', [errorIds]);
  for (const [i, message] of [h.long('TypeError'), 'resolve me', 'gone elsewhere'].entries()) {
    await h.sql(
      `insert into client_error_group (id, fingerprint, message, "topFrame", source, "sampleUrl", count, "firstSeenAt", "lastSeenAt", "firstRelease", "lastRelease")
       values ($1, $5, $2, $3, 'window.onerror', $4, 1234, now() - interval '3 days', now(), 'abc123', 'def456')`,
      [
        errorIds[i],
        message,
        `at ${'deep/'.repeat(30)}file.js:1:1`,
        `https://rmhstudios.com/${'path'.repeat(30)}`,
        errorIds[i],
      ],
    );
  }
  const longName = h.long('experiment');
  h.cleanup(`delete from experiment_exposure where "experimentId" in (select id from experiment where key like $1)`, [
    `e2e-${tag}%`,
  ]);
  h.cleanup('delete from experiment where key like $1', [`e2e-${tag}%`]);
  h.cleanup('delete from targeted_notice where title like $1', [`e2e ${tag}%`]);

  /** `h.now()` allows a second’s slack, so the step before is let get older than it. */
  const later = async () => {
    await page.waitForTimeout(1200);
    return h.now();
  };
  const posts = [];
  page.on('request', (r) => r.method() !== 'GET' && r.url().includes('/api/admin/insights/') && posts.push(r.url()));

  // Retention.
  await h.go('/admin/insights');
  await h.see('recompute by keyboard writes the cohorts and says when', async () => {
    const since = await later();
    await h.button('Recompute now').focus();
    await page.keyboard.press('Enter');
    await h.said('Done');
    await page.getByText(/Last computed/).waitFor();
    const at = await h.one('select count(*)::int n from cohort_retention where "computedAt" >= $1', [since]);
    h.assert(at.n > 0, 'no rows computed');
  });
  await h.shot('cohorts', 1280);
  await h.shot('cohorts', 390);
  await h.see('a server error on recompute is said', async () => {
    await page.route('**/api/admin/insights/cohorts', (r) =>
      r.request().method() === 'POST' ? r.fulfill({ status: 500, body: '{}' }) : r.continue(),
    );
    await h.button('Recompute now').click();
    await h.said('That did not work');
    await page.unroute('**/api/admin/insights/cohorts');
  });

  // Notices.
  await h.go('/admin/insights?tab=notices');
  const title = () => page.getByRole('textbox', { name: 'Title' });
  const message = () => page.getByRole('textbox', { name: 'Message' });
  const audience = () => page.getByRole('combobox', { name: 'Audience' });
  const notice = (what) =>
    h.one('select id, segment, "segmentValue", "linkUrl", "archivedAt" from targeted_notice where title = $1', [
      `e2e ${tag} ${what}`,
    ]);
  const publish = async (what, choose) => {
    await title().fill(`e2e ${tag} ${what}`);
    await message().fill(h.long('message'));
    await choose?.();
    const since = await later();
    await h.button('Publish notice').click();
    await h.said('Notice published.');
    await h.row(`e2e ${tag} ${what}`).waitFor();
    const row = await notice(what);
    const audit = await h.audit('notice', since);
    h.equal(
      audit.map((a) => [a.action, a.targetType, a.targetId]),
      [['notice.create', 'TargetedNotice', row.id]],
    );
    return row;
  };
  await h.see('publish to everyone, with a link, is stored, audited and clears the form', async () => {
    const row = await publish('everyone', () => page.getByRole('textbox', { name: 'Link (optional)' }).fill('/games'));
    h.equal([row.segment, row.segmentValue, row.linkUrl], ['all', null, '/games']);
    h.equal(await title().inputValue(), '', 'title after');
  });
  await h.see('publish to players of a game', async () => {
    let game;
    const row = await publish('game', async () => {
      await audience().selectOption('game');
      const list = page.getByRole('combobox', { name: 'Game' });
      game = await list.locator('option').nth(1).getAttribute('value');
      await list.selectOption(game);
    });
    h.equal([row.segment, row.segmentValue], ['game', game]);
  });
  await h.see('a language picked and then “a game” instead sends the game', async () => {
    let game;
    const row = await publish('changed mind', async () => {
      await audience().selectOption('locale');
      await page.getByRole('combobox', { name: 'Language' }).selectOption('fr');
      await audience().selectOption('game');
      const list = page.getByRole('combobox', { name: 'Game' });
      game = await list.locator('option').nth(1).getAttribute('value');
      await list.selectOption(game);
    });
    h.equal([row.segment, row.segmentValue], ['game', game]);
  });
  await h.see('publish to a language', async () => {
    const row = await publish('language', async () => {
      await audience().selectOption('locale');
      await page.getByRole('combobox', { name: 'Language' }).selectOption('ar');
    });
    h.equal([row.segment, row.segmentValue], ['locale', 'ar']);
  });
  await h.see('a game audience with no game is refused and the words are kept', async () => {
    await title().fill(`e2e ${tag} nogame`);
    await message().fill('body');
    await audience().selectOption('game');
    await h.button('Publish notice').click();
    await h.said(/invalid|check|pick|did not work/i);
    h.equal(await notice('nogame'), undefined, 'row');
    h.equal(await title().inputValue(), `e2e ${tag} nogame`, 'kept');
  });
  await h.shot('notices', 1280);
  await h.shot('notices', 390);
  await h.see('archive stops a notice and is audited', async () => {
    await h.go('/admin/insights?tab=notices');
    const row = h.row(`e2e ${tag} everyone`);
    const since = await later();
    const { id } = await notice('everyone');
    await h.button('Archive', row).click();
    await row.getByText('archived').waitFor();
    h.assert((await notice('everyone')).archivedAt, 'not archived');
    const audit = await h.audit('notice', since);
    h.equal(
      audit.map((a) => [a.action, a.targetId]),
      [['notice.archive', id]],
    );
  });
  await h.see('archiving one archived meanwhile says so', async () => {
    await h.sql('update targeted_notice set "archivedAt" = now() where title = $1', [`e2e ${tag} game`]);
    await h.button('Archive', h.row(`e2e ${tag} game`)).click();
    await h.said('Not found');
  });

  // Dead routes.
  await h.go('/admin/insights?tab=routes');
  await h.see('dead routes list the seeded views', async () => {
    await page.getByText(`/e2e-${tag}`, { exact: true }).waitFor();
  });
  await h.shot('routes', 1280);
  await h.shot('routes', 390);

  // Errors.
  await h.go('/admin/insights?tab=errors');
  await h.shot('errors', 1280);
  await h.shot('errors', 390);
  const group = (id) => h.one('select "resolvedAt" is not null resolved from client_error_group where id = $1', [id]);
  await h.see('mark resolved and reopen', async () => {
    const row = h.row('resolve me');
    await h.button('Mark resolved', row).click();
    await h.button('Reopen', row).waitFor();
    h.equal((await group(errorIds[1])).resolved, true);
    await h.button('Reopen', row).focus();
    await page.keyboard.press('Enter');
    await h.button('Mark resolved', row).waitFor();
    h.equal((await group(errorIds[1])).resolved, false);
  });
  await h.see('a group removed meanwhile says so', async () => {
    await h.sql('delete from client_error_group where id = $1', [errorIds[2]]);
    await h.button('Mark resolved', h.row('gone elsewhere')).click();
    await h.said('Not found');
  });

  // Experiments.
  await h.go('/admin/insights?tab=experiments');
  const key = `e2e-${tag}`;
  const experiment = (k = key) =>
    h.one('select id, name, status, "testPct", "startedAt" from experiment where key = $1', [k]);
  const fill = async (k, name, pct) => {
    await page.getByRole('textbox', { name: 'Key' }).fill(k);
    await page.getByRole('textbox', { name: 'Name' }).fill(name);
    await page.getByRole('spinbutton', { name: 'Test %' }).fill(pct);
  };
  const xaudit = async (action, since) => {
    const rows = await h.audit('experiment', since);
    h.equal(
      rows.map((r) => [r.action, r.targetType, r.targetId]),
      [[action, 'Experiment', (await experiment()).id]],
    );
  };
  await h.see('create by keyboard makes a draft and is audited', async () => {
    const since = await later();
    await fill(key, longName, '30');
    await page.getByRole('spinbutton', { name: 'Test %' }).press('Enter');
    await h.row(key).waitFor();
    const x = await experiment();
    h.equal([x.name, x.status, x.testPct], [longName.slice(0, 120), 'DRAFT', 30]);
    await xaudit('experiment.create', since);
  });
  await h.see('a key that is taken is refused in words', async () => {
    await fill(key, 'again', '50');
    await h.button('Create').click();
    await h.said('That key is already taken');
    h.equal((await h.one('select count(*)::int n from experiment where key = $1', [key])).n, 1);
  });
  await h.shot('experiments', 1280);
  await h.shot('experiments', 390);
  await h.see('start and stop change the status and are audited', async () => {
    let since = await later();
    await h.button('Start', h.row(key)).click();
    await h.button('Stop', h.row(key)).waitFor();
    h.equal((await experiment()).status, 'RUNNING');
    h.assert((await experiment()).startedAt, 'no start');
    await xaudit('experiment.update', since);
    since = await later();
    await h.button('Stop', h.row(key)).click();
    await h.button('Start', h.row(key)).waitFor();
    h.equal((await experiment()).status, 'STOPPED');
    await xaudit('experiment.update', since);
  });
  await h.see('starting one already started elsewhere is refused', async () => {
    await h.sql(`update experiment set status = 'RUNNING' where key = $1`, [key]);
    const since = await later();
    await h.button('Start', h.row(key)).click();
    await h.said('Not found, or running');
    h.equal((await h.audit('experiment', since)).length, 0, 'audit rows');
  });
}
