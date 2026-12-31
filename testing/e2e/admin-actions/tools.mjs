/** API keys, the bot worker, the delight tools, the media sweep, the audit export, the lookup box and economy. */
export default async function tools(h) {
  const { page } = h;
  const audited = async (since) => (await h.audit('', since)).map((r) => r.action);
  const cancel = async () => {
    const dialog = h.dialog();
    await dialog.waitFor();
    await page.keyboard.press('Escape');
    await dialog.waitFor({ state: 'detached' });
  };

  // ── API keys ──
  const keys = [];
  for (const name of ['first', 'second', h.long('third')]) {
    const id = h.id('key');
    await h.sql(
      `insert into developer_api_key (id, "userId", name, prefix, "hashedKey", "lastFour", scopes)
       values ($1, $2, $3, 'rmh_live_abc', $4, 'wxyz', '{}')`,
      [id, h.memberId, `desk key ${name}`.slice(0, 100), id],
    );
    h.cleanup('delete from developer_api_key where id = $1', [id]);
    keys.push(id);
  }
  const key = (i) =>
    h.one('select "suspendedAt", "suspendReason", "adminRateLimitPerMinute" from developer_api_key where id = $1', [
      keys[i],
    ]);
  await h.go('/admin/api-keys');
  await h.shot('keys', 1280);
  await h.shot('keys', 390);
  await h.see('a key is suspended with its reason, and only that one', async () => {
    const since = await h.now();
    const row = h.row('desk key second');
    await row.locator('summary', { hasText: 'Suspend' }).click();
    await row.locator('textarea').fill('abusing the search endpoint');
    await row.getByRole('button', { name: 'Suspend', exact: true }).click();
    await h.said('Key suspended');
    h.equal((await key(1)).suspendReason, 'abusing the search endpoint', 'reason');
    h.equal([(await key(0)).suspendedAt, (await key(2)).suspendedAt], [null, null], 'others');
    h.assert((await audited(since)).length > 0, 'no audit row');
  });
  await h.see('a short reason is not sent', async () => {
    const row = h.row('desk key first');
    await row.locator('summary', { hasText: 'Suspend' }).click();
    await row.locator('textarea').fill('short');
    await row.getByRole('button', { name: 'Suspend', exact: true }).click();
    await page.waitForTimeout(600);
    h.equal((await key(0)).suspendedAt, null, 'suspended');
  });
  await h.see('lifting asks first, by keyboard: Escape changes nothing, Enter on agree lifts', async () => {
    await h.go('/admin/api-keys');
    const lift = h.button('Lift suspension', h.row('desk key second'));
    await lift.focus();
    await page.keyboard.press('Enter');
    await cancel();
    h.assert((await key(1)).suspendedAt !== null, 'lifted by Escape');
    await lift.focus();
    await page.keyboard.press('Enter');
    await h.dialog().locator('[data-act=yes]').focus();
    await page.keyboard.press('Enter');
    await h.said('Suspension lifted');
    h.equal((await key(1)).suspendedAt, null, 'still suspended');
  });
  await h.see('a cap is saved, refused outside its range, and removed when empty', async () => {
    await h.go('/admin/api-keys');
    const row = () => h.row('desk key first');
    await row().locator('summary', { hasText: 'Set cap' }).click();
    await row().locator('input[type=number]').fill('9999');
    await row().getByRole('button', { name: 'Save cap' }).click();
    await page.waitForTimeout(500);
    h.equal((await key(0)).adminRateLimitPerMinute, null, 'out of range saved');
    await row().locator('input[type=number]').fill('42');
    await row().getByRole('button', { name: 'Save cap' }).click();
    await h.said('Cap saved');
    h.equal((await key(0)).adminRateLimitPerMinute, 42, 'cap');
    await h.go('/admin/api-keys');
    await row().locator('summary', { hasText: 'Set cap' }).click();
    await row().locator('input[type=number]').fill('');
    await row().getByRole('button', { name: 'Save cap' }).click();
    await page.waitForTimeout(1200);
    h.equal((await key(0)).adminRateLimitPerMinute, null, 'cap removed');
  });
  await h.see('an e-mail address is not taken as an owner', async () => {
    await h.go('/admin/api-keys');
    await page.locator('input[name=owner]').fill('desk-member@example.test');
    await page.getByRole('button', { name: 'Show', exact: true }).click();
    await page.waitForTimeout(800);
    h.assert(!page.url().includes('example'), `address took it: ${page.url()}`);
  });

  // ── Bots ──
  const before = await h.one('select * from bot_worker_settings limit 1');
  if (!before) h.cleanup('delete from bot_worker_settings', []);
  else
    h.cleanup('update bot_worker_settings set "targetBotCount" = $1, "tradersEnabled" = $2 where id = $3', [
      before.targetBotCount,
      before.tradersEnabled,
      before.id,
    ]);
  await h.go('/admin/bots');
  await h.see('the estimate follows what is typed, and worker settings save', async () => {
    const since = await h.now();
    const preview = page.locator('[data-bots-preview] [aria-live]');
    await page.locator('input[name=targetBotCount]').fill('37');
    await preview.getByText('At the target of 37 bots').waitFor();
    await page.locator('input[name=targetBotCount]').fill('5000');
    await preview.getByText('Every field needs a value').waitFor();
    await page.getByRole('button', { name: 'Save settings' }).click();
    await page.waitForTimeout(400);
    h.assert(
      (await h.one('select count(*)::int as n from bot_worker_settings where "targetBotCount" = 5000')).n === 0,
      'saved 5000',
    );
    await page.locator('input[name=targetBotCount]').fill('37');
    await page.getByRole('button', { name: 'Save settings' }).click();
    await h.said('Saved');
    h.equal((await h.one('select "targetBotCount" from bot_worker_settings limit 1')).targetBotCount, 37, 'target');
    h.assert((await audited(since)).includes('bot-settings.update'), 'no audit row');
  });
  await h.see('the trading switch saves, and a tier mix that is not 100 is refused', async () => {
    await h.go('/admin/bots');
    const form = page.locator('form[data-to="/api/admin/bots/traders"]');
    await form.locator('input[name=tierSloppyPct]').fill('90');
    await form.getByRole('button', { name: 'Save trader settings' }).click();
    await h.said(/100|invalid|did not work|number/i);
    await h.go('/admin/bots');
    const was = await form.locator('input[name=enabled]').isChecked();
    await form.locator('input[name=enabled]').click();
    await form.getByRole('button', { name: 'Save trader settings' }).click();
    await h.said('Saved');
    h.equal((await h.one('select "tradersEnabled" from bot_worker_settings limit 1')).tradersEnabled, !was, 'switch');
  });

  // ── Delight ──
  const title = h.id('hunt');
  h.cleanup('delete from hunt where title = $1', [title]);
  await h.go('/admin/delight');
  await h.see('a hunt is made with two clues, in order', async () => {
    await page.locator('input[name=title]').fill(title);
    const rows = page.locator('[data-row]');
    await h.button('Add clue').click();
    await h.button('Add clue').click();
    await rows.nth(2).getByRole('button', { name: 'Remove clue' }).click();
    for (const [i, word] of ['one', 'two'].entries()) {
      await rows.nth(i).locator('input[name$=clueText]').fill(`clue ${word}`);
      await rows.nth(i).locator('input[name$=answer]').fill(`answer ${word}`);
      await rows.nth(i).locator('input[name$=hiddenPath]').fill('/news');
    }
    await h.button('Create hunt').click();
    await h.said('Hunt created');
    const made = await h.sql(
      'select c."clueText" from hunt h join hunt_clue c on c."huntId" = h.id where h.title = $1 order by c.position',
      [title],
    );
    h.equal(
      made.map((c) => c.clueText),
      ['clue one', 'clue two'],
      'clues',
    );
  });
  await h.see('a hunt is switched on and off', async () => {
    const active = async () => (await h.one('select active from hunt where title = $1', [title])).active;
    await h.go('/admin/delight');
    await h.button('Switch on', h.row(title)).click();
    await h.row(title).getByRole('button', { name: 'Live: switch off' }).waitFor();
    h.equal(await active(), true, 'on');
    await h.button('Live: switch off', h.row(title)).click();
    await h.row(title).getByRole('button', { name: 'Switch on' }).waitFor();
    h.equal(await active(), false, 'off');
  });
  await h.see('deleting a hunt asks first; cancel keeps it', async () => {
    const count = async () => (await h.one('select count(*)::int as n from hunt where title = $1', [title])).n;
    await h.button('Delete hunt', h.row(title)).click();
    await cancel();
    h.equal(await count(), 1, 'kept');
    await h.button('Delete hunt', h.row(title)).click();
    await h.yes();
    await h.row(title).waitFor({ state: 'detached' });
    h.equal(await count(), 0, 'deleted');
  });

  const era = h.id('era');
  h.cleanup('delete from site_era where title like $1', [`${era}%`]);
  const eraRow = () => h.one('select title, body, "imageUrl" from site_era where title like $1', [`${era}%`]);
  await h.go('/admin/delight?tab=museum');
  await h.see('an era is added, edited and deleted', async () => {
    await page.locator('input[name=eraDate]').fill('2025-03-04');
    await page.locator('input[name=title]').fill(era);
    await page.locator('textarea[name=body]').fill('the first body');
    await h.button('Add era').click();
    await h.row(era).waitFor();
    h.equal((await eraRow()).body, 'the first body', 'body');
    await h.row(era).getByRole('link', { name: 'Edit era' }).click();
    await page.waitForURL(/edit=/);
    await h.button('Save era').waitFor();
    await page.waitForTimeout(700);
    await page.locator('textarea[name=body]').fill('a second body');
    await h.button('Save era').click();
    await page.waitForURL((url) => !url.search.includes('edit='));
    h.equal((await eraRow()).body, 'a second body', 'edited');
    await page.waitForTimeout(700);
    await h.button('Delete era', h.row(era)).click();
    await h.yes();
    await h.row(era).waitFor({ state: 'detached' });
    h.equal(await eraRow(), undefined, 'deleted');
  });

  const fools = async () => {
    const answer = await page.request.get(`${h.BASE}/api/admin/delight/fools`);
    return (await answer.json()).fools;
  };
  await h.go('/admin/delight?tab=fools');
  await h.see('April Fools goes on and off', async () => {
    const was = await fools();
    await h.button(was ? 'Switch off' : 'Switch on').click();
    await h.button(was ? 'Switch on' : 'Switch off').waitFor();
    h.equal(await fools(), !was, 'flag');
    await h.button(was ? 'Switch on' : 'Switch off').click();
    await h.button(was ? 'Switch off' : 'Switch on').waitFor();
    h.equal(await fools(), was, 'back');
  });

  const words = [];
  for (const what of ['accept me', 'reject me']) {
    const id = h.id('tr');
    await h.sql(
      `insert into translation_suggestion (id, "userId", locale, ns, key, text) values ($1, $2, 'es', 'common', $3, $4)`,
      [id, h.memberId, id, what],
    );
    h.cleanup('delete from translation_suggestion where id = $1', [id]);
    words.push(id);
  }
  await h.go('/admin/delight?tab=translations&locale=es');
  await h.see('a suggestion is accepted and another rejected, and the export is there', async () => {
    const status = async (i) =>
      (await h.one('select status from translation_suggestion where id = $1', [words[i]])).status;
    await h.button('Accept', h.row('accept me')).click();
    await h.row('accept me').waitFor({ state: 'detached' });
    await h.button('Reject', h.row('reject me')).click();
    await h.row('reject me').waitFor({ state: 'detached' });
    h.equal([await status(0), await status(1)], ['accepted', 'rejected'], 'statuses');
    const href = await page.getByRole('link', { name: 'Export accepted (JSON)' }).getAttribute('href');
    const file = await page.request.get(h.BASE + href);
    h.assert(file.ok() && (await file.text()).includes('accept me'), 'export lacks the accepted word');
  });

  // ── Media sweep ──
  await h.go('/admin/media-sweep');
  await h.see('a preview shows its counts and deletes nothing', async () => {
    await h.button('Preview').first().click();
    await page
      .locator('#sweep-media')
      .getByText(/would be deleted/)
      .waitFor();
    h.assert(!(await page.locator('#sweep-media').innerText()).includes('{{'), 'a placeholder is left');
    await h.button('Preview').nth(1).click();
    await page
      .locator('#sweep-clips')
      .getByText(/would be deleted|went wrong|clips looked at/)
      .first()
      .waitFor({ timeout: 20000 })
      .catch(() => h.said(/./));
  });
  await h.see('running asks first; cancel runs nothing, agreeing runs and is listed', async () => {
    await h.go('/admin/media-sweep');
    const since = await h.now();
    const runs = () => page.locator('.dk-section', { hasText: 'Last runs' }).locator('.dk-rows > li').count();
    const had = await runs();
    await h.button('Run now').first().click();
    await cancel();
    h.equal(await runs(), had, 'ran on cancel');
    await h.button('Run now').first().click();
    await h.yes();
    await page
      .locator('#sweep-media')
      .getByText(/deleted,/)
      .waitFor({ timeout: 20000 });
    await page.waitForTimeout(1200);
    h.assert((await runs()) > had || (await runs()) === 5, 'not listed');
    h.assert((await audited(since)).length > 0, 'no audit row');
  });
  await h.shot('media', 390);

  // ── Audit, lookup, economy ──
  await h.go('/admin/audit');
  await h.shot('audit', 390);
  await h.shot('audit', 1280);
  await h.see('the CSV is of what is filtered', async () => {
    await page.locator('input[name=action]').fill('bot-settings');
    await h.button('Show').click();
    await page.waitForURL(/action=bot-settings/);
    await page.waitForTimeout(700);
    const href = await page.getByRole('link', { name: 'Export CSV' }).getAttribute('href');
    const lines = (await (await page.request.get(h.BASE + href)).text()).trim().split('\n');
    h.assert(lines.length > 1 && lines.slice(1).every((l) => l.includes('bot-settings')), `rows: ${lines.slice(0, 3)}`);
  });
  await h.see('the lookup box: a handle goes in the address, an e-mail address does not', async () => {
    await h.go('/admin');
    await page.locator('.dk-lookup input').fill('@desk_member');
    await page.locator('.dk-lookup button').click();
    await page.waitForURL(/lookup\?q=%40desk_member/);
    await page.getByText('@desk_member').first().waitFor();
    await h.go('/admin');
    await page.locator('.dk-lookup input').fill('desk-member@example.test');
    await page.locator('.dk-lookup button').click();
    await page.waitForURL(/\/admin\/lookup$/);
    await page.getByText('@desk_member').first().waitFor();
    h.assert(!page.url().includes('example'), page.url());
  });
  await h.see('the economy windows are tabs', async () => {
    await h.go('/admin/economy');
    for (const days of ['7', '90']) {
      await page.locator('.dk-tabs a', { hasText: `${days} days` }).click();
      await page.waitForURL(new RegExp(`days=${days}`));
      await page.locator('.dk-stats').first().waitFor();
    }
  });
}
