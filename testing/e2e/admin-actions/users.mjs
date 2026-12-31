/** /admin/users: every button of the list and of a member's record, pressed, with the row and the audit log read. */
import { execFileSync } from 'node:child_process';

export default async function users(h) {
  const { page } = h;
  const run = h.id('u').split('-').slice(2, 3)[0];
  const q = `e2eu${run}`;
  h.cleanup('delete from admin_audit_log where "targetId" like $1 or detail like $1', [`%${q}%`]);
  /** A member; alike ones share a name and differ by handle. */
  const seed = async (tag, name = 'Alex Alike', age = 0, more = {}) => {
    const id = `${q}-${tag}`;
    await h.sql(
      `insert into "user" (id, name, username, handle, email, "isAdmin", "createdAt", "updatedAt")
       values ($1, $2, $1, $3, $4, $5, now() - make_interval(secs => $6), now())`,
      [id, name, `${q}_${tag}`, `${q}_${tag}@example.test`, !!more.admin, age],
    );
    h.cleanup('delete from "user" where id = $1', [id]);
    h.cleanup('delete from admin_audit_log where "targetId" = $1', [id]);
    return id;
  };
  // Three alike, the target in the middle; many more, so that the list pages.
  const before = await seed('before', 'Alex Alike', 1);
  const target = await seed('target', 'Alex Alike', 2);
  const after = await seed('after', 'Alex Alike', 3);
  const longName = await seed('long', h.long('Longest'), 4);
  const boss = await seed('boss', 'Alex Alike', 5, { admin: true });
  const mod = await seed('mod', 'Alex Alike', 6);
  for (let i = 0; i < 52; i++) await seed(`many${i}`, `Many ${i}`, 100 + i);
  const others = async () =>
    h.sql(
      `select id, "isAdmin", "isVerified", "bannedUntil", handle,
        (select count(*) from user_strike s where s."userId" = u.id) as strikes,
        (select count(*) from feature_restriction r where r."userId" = u.id) as timeouts,
        (select count(*) from gift_membership g where g."userId" = u.id) as gifts,
        (select count(*) from coin_adjustment c where c."userId" = u.id) as coins,
        (select count(*) from moderator_note n where n."subjectId" = u.id) as notes,
        (select count(*) from session s where s."userId" = u.id) as sessions
       from "user" u where id = any($1) order by id`,
      [[before, after]],
    );
  // A user with a coin movement cannot be deleted before it.
  h.cleanup('delete from coin_transaction where "senderId" like $1 or "recipientId" like $1', [`${q}-%`]);
  const untouched = await others();

  // The writes of one admin share a limit of thirty a minute, and these are more than thirty.
  const unlimited = () => {
    try {
      const keys = execFileSync('redis-cli', ['-p', '6390', '--scan', '--pattern', `*${h.adminId}*`])
        .toString()
        .split('\n')
        .filter(Boolean);
      if (keys.length) execFileSync('redis-cli', ['-p', '6390', 'del', ...keys]);
    } catch {
      /* no redis: the limit is the process's own */
    }
  };

  // `h.now` is a second early, and these presses are closer together than that.
  h.now = async () => (await h.one("select (now() at time zone 'utc') as at")).at;
  /** Waits for the database to say so: a toast of an earlier press may still be up. */
  const until = async (what, fn) => {
    for (let i = 0; i < 50; i++) {
      if (await fn()) return;
      await page.waitForTimeout(100);
    }
    throw new Error(`never: ${what}`);
  };
  const record = () => page.locator('.dk-record');
  const user = (id) => h.one('select * from "user" where id = $1', [id]);
  const audited = async (action, since, id = target) => {
    const rows = (await h.audit(action, since)).filter((r) => r.targetId === id);
    h.assert(rows.length === 1, `audit ${action}: ${rows.length} rows for ${id}`);
    return rows[0];
  };
  const openRecord = async (id = target) => {
    unlimited();
    await h.go(`/admin/users?q=${q}&open=${id}`);
  };
  const fold = async (name) => {
    const summary = record().locator('summary').filter({ hasText: name }).first();
    const details = summary.locator('..');
    if ((await details.getAttribute('open')) === null) await summary.click();
    return details;
  };
  const tr = (tag) =>
    page.locator('.dk-table tbody tr').filter({ has: page.getByText(`${q}_${tag}@example.test`, { exact: true }) });
  const no = async () => {
    const dialog = h.dialog();
    await dialog.waitFor();
    await dialog.locator('[data-act=no]').click();
    await dialog.waitFor({ state: 'detached' });
  };
  /** Opens the question from the keyboard and answers it with Tab and Enter, or Escape. */
  const byKeys = async (button, yes) => {
    await button.focus();
    await page.keyboard.press('Enter');
    const dialog = h.dialog();
    await dialog.waitFor();
    if (yes) {
      for (let i = 0; i < 6; i++) {
        if ((await page.evaluate(() => document.activeElement?.getAttribute('data-act'))) === 'yes') break;
        await page.keyboard.press('Tab');
      }
      h.equal(await page.evaluate(() => document.activeElement?.getAttribute('data-act')), 'yes', 'focus');
      await page.keyboard.press('Enter');
    } else await page.keyboard.press('Escape');
    await dialog.waitFor({ state: 'detached' });
  };
  const settle = () => page.waitForTimeout(700);

  unlimited();
  await h.go(`/admin/users?q=${q}`);
  await h.see('list at both widths, long names and many rows', async () => {
    await h.shot('list', 1280);
    await h.shot('list', 390);
  });
  await h.see('show more keeps the search and reaches the last rows', async () => {
    await page.getByRole('link', { name: 'Show more' }).click();
    await page.locator('.dk-table').getByText(`${q}_many51@example.test`).waitFor();
    h.assert(page.url().includes(`q=${q}`), 'search lost');
    await settle();
  });
  await h.go(`/admin/users?q=${q}`);

  await h.see('verify and remove verification act on the row pressed', async () => {
    let since = await h.now();
    await h.button('Verify User', tr('target')).click();
    await tr('target').getByRole('button', { name: 'Remove Verification' }).waitFor();
    h.equal((await user(target)).isVerified, true, 'verified');
    await audited('user.update', since);
    since = await h.now();
    await h.button('Remove Verification', tr('target')).click();
    await tr('target').getByRole('button', { name: 'Verify User' }).waitFor();
    h.equal((await user(target)).isVerified, false, 'verified');
    await audited('user.update', since);
  });
  await h.see('make admin: cancel and Escape change nothing', async () => {
    const since = await h.now();
    await h.button('Make Admin', tr('target')).click();
    await no();
    await byKeys(h.button('Make Admin', tr('target')), false);
    await settle();
    h.equal((await user(target)).isAdmin, false, 'isAdmin');
    h.equal((await h.audit('user.', since)).filter((r) => r.targetId === target).length, 0, 'audit');
  });
  await h.see('make admin by keyboard, then remove admin', async () => {
    let since = await h.now();
    await byKeys(h.button('Make Admin', tr('target')), true);
    await tr('target').getByRole('button', { name: 'Remove Admin' }).waitFor();
    h.equal((await user(target)).isAdmin, true, 'isAdmin');
    await audited('user.update', since);
    since = await h.now();
    await h.button('Remove Admin', tr('target')).click();
    await tr('target').getByRole('button', { name: 'Make Admin' }).waitFor();
    h.equal((await user(target)).isAdmin, false, 'isAdmin');
    await audited('user.update', since);
  });
  await h.see('no remove admin on your own row', async () => {
    await h.go('/admin/users?q=desk-admin%40');
    await h.go('/admin/users?q=Desk+admin');
    h.equal(await h.button('Remove Admin', h.row('Desk admin')).count(), 0, 'button');
    await h.go(`/admin/users?q=${q}`);
  });
  await h.see('change handle, a taken one refused, a server error said', async () => {
    const form = async () => {
      const row = tr('target');
      await row.locator('summary').click();
      return row;
    };
    let row = await form();
    await row.locator('input[name=handle]').fill(`${q}_after`);
    await h.button('Save handle', row).click();
    await h.said(/taken|in use|already/i);
    h.equal((await user(target)).handle, `${q}_target`, 'handle');
    await page.route('**/api/admin/users', (r) => r.fulfill({ status: 500, body: '{}' }));
    await row.locator('input[name=handle]').fill(`${q}_x`);
    await h.button('Save handle', row).click();
    await h.said('That did not work');
    await page.unroute('**/api/admin/users');
    const since = await h.now();
    const typed = `${q}_Ren-Amed`.slice(0, 20);
    await row.locator('input[name=handle]').fill('');
    await row.locator('input[name=handle]').pressSequentially(typed);
    const clean = typed.toLowerCase().replace(/[^a-z0-9_]/g, '');
    await h.button('Save handle', row).click();
    await page.locator('.dk-table').getByText(`@${clean}`).waitFor();
    h.equal((await user(target)).handle, clean, 'handle');
    await audited('user.update', since);
    await h.sql('update "user" set handle = $2 where id = $1', [target, `${q}_target`]);
  });

  await openRecord();
  await h.see('record at both widths', async () => {
    h.equal((await record().locator('h2').first().textContent()).trim(), 'Alex Alike', 'name');
    h.assert((await record().textContent()).includes(target), 'id');
    await h.shot('record', 1280);
    await h.shot('record', 390);
  });
  await h.see('a strike needs a reason; added with one', async () => {
    let since = await h.now();
    let form = await fold('Add strike');
    await form.getByRole('button', { name: 'Add strike', exact: true }).click();
    await settle();
    h.equal((await h.sql('select 1 from user_strike where "userId" = $1', [target])).length, 0, 'no reason');
    await form.locator('textarea').fill('spoke out of turn');
    await form.getByRole('button', { name: 'Add strike', exact: true }).click();
    await h.said('Strike added');
    await record().getByText('spoke out of turn', { exact: true }).waitFor();
    const s = await h.sql('select reason, "adminId" from user_strike where "userId" = $1', [target]);
    h.equal(s, [{ reason: 'spoke out of turn', adminId: h.adminId }], 'strike');
    await audited('user.strike', since);
  });
  await h.see('time out and lift, with a server error first', async () => {
    let form = await fold('Time out from a feature');
    await form.locator('select[name=feature]').selectOption('comment');
    await form.locator('select[name=durationDays]').selectOption('3');
    await form.locator('textarea').fill('cool off');
    await page.route('**/restrictions', (r) => r.fulfill({ status: 500, body: '{}' }));
    await form.getByRole('button', { name: 'Time out', exact: true }).click();
    await h.said('That did not work');
    await page.unroute('**/restrictions');
    h.equal((await h.sql('select 1 from feature_restriction where "userId" = $1', [target])).length, 0, 'row');
    let since = await h.now();
    await form.getByRole('button', { name: 'Time out', exact: true }).click();
    await h.said('Timed out');
    await h.button('Lift', record()).waitFor();
    const r = await h.one(
      `select feature, reason, round(extract(epoch from "expiresAt" - "createdAt") / 86400) as days
       from feature_restriction where "userId" = $1`,
      [target],
    );
    h.equal([r.feature, r.reason, Number(r.days)], ['comment', 'cool off', 3], 'restriction');
    await audited('user.restrict', since);
    since = await h.now();
    await h.button('Lift', record()).click();
    await h.said('Restriction lifted');
    await h.button('Lift', record()).waitFor({ state: 'detached' });
    const lifted = await h.one('select "liftedById" from feature_restriction where "userId" = $1', [target]);
    h.equal(lifted.liftedById, h.adminId, 'lifted');
    const log = await h.audit('user.', since);
    h.assert(log.length >= 1, 'no audit for lift');
  });
  await h.see('suspend for good and lift it', async () => {
    let since = await h.now();
    await h.sql(
      `insert into session (id, "userId", token, "expiresAt", "updatedAt") values ($1, $2, $1, now() + interval '1 day', now())`,
      [`${q}-s1`, target],
    );
    let form = await fold('Suspend account');
    await form.locator('select[name=durationDays]').selectOption('');
    await form.locator('textarea').fill('spam');
    await form.getByRole('button', { name: 'Suspend account', exact: true }).click();
    await h.said('Account suspended.');
    await h.button('Lift suspension', record()).waitFor();
    const u = await user(target);
    h.equal([u.banReason, u.bannedUntil?.getUTCFullYear()], ['spam', 9999], 'ban');
    h.equal((await h.sql('select 1 from session where "userId" = $1', [target])).length, 0, 'sessions');
    await audited('user.ban', since);
    since = await h.now();
    await h.button('Lift suspension', record()).click();
    await h.said('Suspension lifted');
    await record().locator('summary', { hasText: 'Suspend account' }).waitFor();
    h.equal((await user(target)).bannedUntil, null, 'unban');
    await audited('user.unban', since);
  });
  await h.see('suspend with no reason for a week; an account deleted meanwhile is refused', async () => {
    let form = await fold('Suspend account');
    await h.sql(`update "user" set "banReason" = 'account_deleted' where id = $1`, [target]);
    const was = await h.one('select "banReason" from "user" where id = $1', [target]);
    await form.getByRole('button', { name: 'Suspend account', exact: true }).click();
    await h.said(/deleted/i);
    h.equal((await user(target)).bannedUntil, null, was.banReason);
    await h.sql(`update "user" set "banReason" = null where id = $1`, [target]);
    await form.getByRole('button', { name: 'Suspend account', exact: true }).click();
    await until('suspended', async () => (await user(target)).bannedUntil);
    const days = ((await user(target)).bannedUntil - Date.now()) / 86_400_000;
    h.assert(days > 6.5 && days < 7.5, `days ${days}`);
    await h.sql(`update "user" set "bannedUntil" = null where id = $1`, [target]);
  });

  await openRecord();
  await h.see('coins: add, remove too many, correction without a note, reverse by cancel and keys', async () => {
    let form = await fold('Adjust coins');
    const apply = () => form.getByRole('button', { name: 'Apply', exact: true }).click();
    let since = await h.now();
    await form.locator('input[name=amount]').fill('250');
    await form.locator('textarea').fill('for the trouble');
    await apply();
    await h.said('Coins adjusted');
    await record().getByText('for the trouble').waitFor();
    const rows = () =>
      h.sql('select delta, reason, note from coin_adjustment where "userId" = $1 order by "createdAt"', [target]);
    h.equal(
      (await rows()).map((r) => [Number(r.delta), r.reason, r.note]),
      [[250, 'goodwill', 'for the trouble']],
    );
    await audited('coins', since);
    form = await fold('Adjust coins');
    await form.locator('select[name=direction]').selectOption('remove');
    await form.locator('input[name=amount]').fill('9000');
    await form.locator('input[name=confirmAmount]').fill('9000');
    await apply();
    await h.said(/does not have that many coins \(balance: \d+\)/);
    await form.locator('input[name=amount]').fill('10');
    await form.locator('input[name=confirmAmount]').fill('');
    await form.locator('select[name=reason]').selectOption('correction');
    await apply();
    await page.waitForTimeout(600);
    h.equal((await rows()).length, 1, 'a correction with no note');
    h.assert(await form.locator('textarea').evaluate((e) => !e.validity.valid), 'the note is not asked for');
    await form.locator('select[name=reason]').selectOption('goodwill');
    await form.locator('input[name=amount]').fill('200000');
    await apply();
    await page.waitForTimeout(600);
    h.equal((await rows()).length, 1, 'a large amount typed once');
    const reverse = () => h.button('Reverse', record()).first();
    await reverse().click();
    await no();
    await byKeys(reverse(), false);
    h.equal((await rows()).length, 1, 'rows after cancel');
    since = await h.now();
    await byKeys(reverse(), true);
    await h.said('Adjustment reversed');
    await record().getByText('Reversed', { exact: true }).waitFor();
    h.equal(
      (await rows()).map((r) => Number(r.delta)),
      [250, -250],
    );
    await audited('coins', since);
  });
  await h.see('reverse an adjustment someone else reversed', async () => {
    await openRecord();
    let form = await fold('Adjust coins');
    await form.locator('input[name=amount]').fill('7');
    await form.getByRole('button', { name: 'Apply', exact: true }).click();
    await h.said('Coins adjusted');
    await record().getByText('+7', { exact: true }).waitFor();
    const row = await h.one('select id from coin_adjustment where "userId" = $1 and delta = 7', [target]);
    await h.sql('update coin_adjustment set "reversedById" = $2 where id = $1', [row.id, `${q}-other`]);
    await h.button('Reverse', record()).first().click();
    await h.yes();
    await h.said('already reversed');
    h.equal((await h.sql('select 1 from coin_adjustment where "userId" = $1', [target])).length, 3, 'rows');
  });
  await h.see('membership: grant, revoke cancelled, revoke', async () => {
    let since = await h.now();
    const form = record().locator('form:has([name=tier])');
    await form.locator('select[name=tier]').selectOption('starter');
    await form.locator('input[name=months]').fill('3');
    await form.getByRole('button', { name: 'Grant', exact: true }).click();
    await h.said('Granted starter.');
    const gifts = () =>
      h.sql('select tier, "gifterId" from gift_membership where "userId" = $1 and "expiresAt" > now()', [target]);
    h.equal(await gifts(), [{ tier: 'starter', gifterId: h.adminId }], 'gift');
    await audited('membership.grant', since);
    await settle();
    since = await h.now();
    await h.button('Revoke active grants', record()).click();
    await no();
    h.equal((await gifts()).length, 1, 'cancelled');
    await h.button('Revoke active grants', record()).click();
    await h.yes();
    await h.said('Active grants revoked.');
    h.equal((await gifts()).length, 0, 'revoked');
    await audited('membership.revoke', since);
  });
  await h.see('secure account: no reason, cancel, then done and counts drawn again', async () => {
    const form = record().locator('form[data-secure]');
    await h.sql(
      `insert into session (id, "userId", token, "expiresAt", "updatedAt") values ($1, $2, $1, now() + interval '1 day', now())`,
      [`${q}-s2`, target],
    );
    await openRecord();
    const sessions = () => h.sql('select 1 from session where "userId" = $1', [target]);
    await h.button('Secure account', form).click();
    await settle();
    h.equal(await page.getByRole('dialog').count(), 0, 'asked without a reason');
    await form.locator('textarea').fill('phished');
    await h.button('Secure account', form).click();
    await no();
    await byKeys(h.button('Secure account', form), false);
    h.equal((await sessions()).length, 1, 'cancelled');
    await page.route('**/secure', (r) =>
      r.request().method() === 'POST' ? r.fulfill({ status: 500, body: '{}' }) : r.continue(),
    );
    await h.button('Secure account', form).click();
    await h.yes();
    await h.said('Could not secure the account.');
    await page.unroute('**/secure');
    const since = await h.now();
    await h.button('Secure account', form).click();
    await h.yes();
    await h.said('Account secured');
    h.equal((await sessions()).length, 0, 'sessions');
    await audited('user.secure', since);
    await form.getByText('Sessions ended: 1').waitFor();
    await record().locator('li', { hasText: 'Signed-in sessions' }).getByText('0', { exact: true }).waitFor();
  });
  await h.see('notes: add, edit, pin, unpin, search, delete by cancel and yes', async () => {
    await openRecord();
    const add = record().locator('form:has(button:text-is("Add note"))');
    const notes = () =>
      h.sql(
        'select body, pinned, "deletedAt" is not null as gone, "strikeId" is not null as linked from moderator_note where "subjectId" = $1 and body not like \'Secured%\'',
        [target],
      );
    let since = await h.now();
    await add.locator('textarea').fill('see https://example.com/a. Watch this one');
    await add.locator('select[name=strikeId]').selectOption({ index: 1 });
    await add.getByRole('button', { name: 'Add note' }).click();
    await h.said('Note added');
    h.equal(await notes(), [
      { body: 'see https://example.com/a. Watch this one', pinned: false, gone: false, linked: true },
    ]);
    await audited('user.note.create', since);
    const note = () =>
      record()
        .locator('.dk-rows > li')
        .filter({ has: page.locator('[data-act-send]') })
        .filter({ hasText: 'Watch' })
        .first();
    await note().locator('summary', { hasText: 'Edit note' }).click();
    h.equal(
      await note().locator('form textarea').inputValue(),
      'see https://example.com/a. Watch this one',
      'edit box',
    );
    await note().locator('form textarea').fill('Watch this one closely');
    since = await h.now();
    await h.button('Save', note()).click();
    await record().locator('.dk-pre-line', { hasText: 'closely' }).waitFor();
    h.equal((await notes())[0].body, 'Watch this one closely', 'edit');
    await audited('user.note.edit', since);
    since = await h.now();
    await note()
      .getByRole('button', { name: /Pin note/ })
      .click();
    await h.button('Unpin note', note()).waitFor();
    h.equal((await notes())[0].pinned, true, 'pin');
    await audited('user.note.pin', since);
    since = await h.now();
    await h.button('Unpin note', note()).click();
    await note()
      .getByRole('button', { name: /Pin note/ })
      .waitFor();
    h.equal((await notes())[0].pinned, false, 'unpin');
    await audited('user.note.unpin', since);
    const find = record().locator('input[name=nq]');
    await find.fill('nothing like this');
    await find.press('Enter');
    await record().getByText('No notes match.').waitFor();
    await openRecord();
    await h.button('Delete', note()).click();
    await no();
    h.equal((await notes())[0].gone, false, 'cancelled');
    since = await h.now();
    await byKeys(h.button('Delete', note()), true);
    await record()
      .getByText(/Deleted by/)
      .waitFor();
    h.equal((await notes())[0].gone, true, 'deleted');
    await audited('user.note.delete', since);
  });

  await h.see('owned communities: hand one of a suspended owner to a moderator', async () => {
    const slug = `${q}-c`;
    await h.sql(`insert into community (id, slug, name, "createdById") values ($1, $1, $2, $3)`, [
      slug,
      h.long('Orphaned').slice(0, 60),
      target,
    ]);
    h.cleanup('delete from community where id = $1', [slug]);
    h.cleanup('delete from admin_audit_log where "targetId" = $1', [slug]);
    for (const [who, role] of [
      [target, 'ADMIN'],
      [mod, 'MOD'],
      [after, 'MEMBER'],
    ])
      await h.sql('insert into community_member (id, "communityId", "userId", role) values ($1, $2, $3, $4)', [
        `${slug}-${who}`,
        slug,
        who,
        role,
      ]);
    await h.sql(`update "user" set "bannedUntil" = now() + interval '30 days' where id = $1`, [target]);
    await openRecord();
    const form = record().locator('form:has([name=userId])');
    await form.getByRole('button', { name: 'Assign owner' }).click();
    await settle();
    const owner = async () => (await h.one('select "createdById" as o from community where id = $1', [slug])).o;
    h.equal(await owner(), target, 'nobody chosen');
    await form.locator('select').selectOption(mod);
    const since = await h.now();
    await form.getByRole('button', { name: 'Assign owner' }).click();
    await h.said('New owner set');
    h.equal(await owner(), mod, 'owner');
    h.assert((await h.audit('community.assign-owner', since)).length === 1, 'no audit');
    await h.sql(`update "user" set "bannedUntil" = null where id = $1`, [target]);
  });

  await h.see('sweep: short reason, preview, a changed form drops the preview, cancel, start', async () => {
    for (let i = 0; i < 3; i++)
      await h.sql(`insert into rmheet (id, "userId", content, "updatedAt") values ($1, $2, $3, now())`, [
        `${q}-p${i}`,
        target,
        i ? `buy now ${i}` : h.long('buy now'),
      ]);
    await openRecord();
    const form = async () => (await fold('Sweep content')).locator('form');
    let f = await form();
    const sweeps = () => h.sql('select status from moderation_sweep where "subjectId" = $1', [target]);
    h.cleanup('delete from moderation_sweep where "subjectId" = $1', [target]);
    await f.locator('textarea').fill('short');
    await h.button('Preview', f).click();
    await settle();
    h.equal((await sweeps()).length, 0, 'short reason previewed');
    await f.locator('textarea').fill('          x');
    await h.button('Preview', f).click();
    await settle();
    h.equal((await sweeps()).length, 0, 'blank reason previewed');
    await f.locator('textarea').fill('Advertising in every thread');
    await h.button('Preview', f).click();
    await f.getByRole('button', { name: 'Remove 3 items' }).waitFor();
    await h.shot('sweep', 390);
    await h.shot('sweep', 1280);
    await f.locator('[name=includePosts]').uncheck();
    h.equal(await f.getByRole('button', { name: 'Remove 3 items' }).count(), 0, 'stale preview still startable');
    await f.locator('[name=includePosts]').check();
    await h.button('Preview', f).click();
    const start = f.getByRole('button', { name: 'Remove 3 items' });
    await start.click();
    await no();
    await byKeys(start, false);
    h.assert(
      (await sweeps()).every((s) => s.status === 'PREVIEW'),
      'started on cancel',
    );
    await h.sql(`update moderation_sweep set status = 'DONE' where "subjectId" = $1`, [target]);
    await start.click();
    await h.yes();
    await h.said('This sweep was already started.');
    await h.button('Preview', f).click();
    const since = await h.now();
    await byKeys(f.getByRole('button', { name: 'Remove 3 items' }), true);
    await h.said('The sweep is running');
    await until(
      'posts removed',
      async () =>
        (await h.one('select count(*)::int as n from rmheet where "userId" = $1 and "deletedAt" is null', [target]))
          .n === 0,
    );
    await until('audit', async () => (await h.audit('sweep.remove', since)).length === 1);
  });

  await h.see('a member outside the first page of the list is still named', async () => {
    unlimited();
    await h.go(`/admin/users?open=${q}-many51`);
    h.equal((await record().locator('h2').first().textContent()).trim(), 'Many 51', 'name');
    await h.go(`/admin/users?open=${boss}`);
    h.equal(
      await record().locator('summary', { hasText: 'Suspend account' }).count(),
      0,
      'suspend offered for an admin',
    );
  });
  await h.see('the members alike were never touched', async () => {
    h.equal(await others(), untouched, 'others');
  });
}
