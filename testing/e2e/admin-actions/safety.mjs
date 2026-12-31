/** /admin/safety: link rules added and removed, and a member looked at as they see the site. */
export default async function safety(h) {
  const { page } = h;
  const q = `e2es${h.id('s').split('-')[2]}`;
  h.now = async () => (await h.one("select (now() at time zone 'utc') as at")).at;
  h.cleanup('delete from link_domain_rule where domain like $1', [`${q}%`]);
  h.cleanup('delete from admin_audit_log where "targetId" like $1', [`${q}%`]);
  const seed = async (tag, name) => {
    const id = `${q}-${tag}`;
    await h.sql(
      `insert into "user" (id, name, username, handle, email, "updatedAt") values ($1, $2, $1, $3, $4, now())`,
      [id, name, `${q}_${tag}`, `${q}_${tag}@example.test`],
    );
    h.cleanup('delete from "user" where id = $1', [id]);
    return id;
  };
  await seed('before', 'Vee Same');
  const target = await seed('target', 'Vee Same');
  const long = await seed('long', h.long('Viewed'));
  const domain = `${q}-target.example.com`;
  const twin = `${q}-twin.example.com`;
  const rules = () =>
    h.sql('select domain, kind, note from link_domain_rule where domain like $1 order by domain', [`${q}%`]);
  for (let i = 0; i < 30; i++)
    await h.sql(`insert into link_domain_rule (domain, kind, note, "addedById") values ($1, 'ALLOW', $2, $3)`, [
      `${q}-${i}.${'very-long-label.'.repeat(5)}example.com`,
      h.long('note').slice(0, 200),
      h.adminId,
    ]);
  await h.sql(`insert into link_domain_rule (domain, kind, "addedById") values ($1, 'DENY', $2)`, [twin, h.adminId]);
  const row = (d) => page.locator('.dk-table tbody tr').filter({ has: page.getByText(d, { exact: true }) });
  const form = () => page.locator('form[data-to="/api/admin/link-rules"]');
  const add = () => form().getByRole('button', { name: 'Add rule' }).click();

  await h.go('/admin/safety');
  await h.see('rules at both widths', async () => {
    await h.shot('links', 390);
    await h.shot('links', 1280);
    const end = await row(twin)
      .getByRole('button')
      .evaluate((b) => b.getBoundingClientRect().right - innerWidth);
    h.assert(end <= 0, `Remove rule is ${end}px past the window`);
  });
  await h.see('a domain that is none, and a server error, add nothing', async () => {
    const count = (await rules()).length;
    await form().locator('[name=domain]').fill('ab');
    await add();
    await page.waitForTimeout(500);
    await form().locator('[name=domain]').fill('not a domain');
    await add();
    await h.said('Enter a bare domain');
    await page.route('**/api/admin/link-rules', (r) => r.fulfill({ status: 500, body: '{}' }));
    await form().locator('[name=domain]').fill(domain);
    await add();
    await h.said('That did not work');
    await page.unroute('**/api/admin/link-rules');
    h.equal((await rules()).length, count, 'rules');
  });
  await h.see('add a block rule with a note, audited', async () => {
    const since = await h.now();
    await form().locator('[name=domain]').fill(domain);
    await form().locator('[name=note]').fill('phishing');
    await add();
    await row(domain).waitFor();
    h.equal(
      (await rules()).filter((r) => r.domain === domain),
      [{ domain, kind: 'DENY', note: 'phishing' }],
      'rule',
    );
    h.equal(
      (await h.audit('linkrule.deny', since)).map((a) => a.targetId),
      [domain],
      'audit',
    );
    h.equal(await form().locator('[name=domain]').inputValue(), '', 'field');
  });
  await h.see('remove: the rule pressed and no other, audited', async () => {
    const count = (await rules()).length;
    const since = await h.now();
    await row(domain).getByRole('button', { name: 'Remove rule' }).focus();
    await page.keyboard.press('Enter');
    await row(domain).waitFor({ state: 'detached' });
    const left = await rules();
    h.equal([left.length, left.some((r) => r.domain === twin)], [count - 1, true], 'rules');
    h.equal(
      (await h.audit('linkrule.delete', since)).map((a) => a.targetId),
      [domain],
      'audit',
    );
  });
  await h.see('a rule another admin removed first: said, and gone from the list', async () => {
    await row(twin).waitFor();
    await h.sql('delete from link_domain_rule where domain = $1', [twin]);
    await row(twin).getByRole('button', { name: 'Remove rule' }).click();
    await h.said('That did not work');
    await row(twin).waitFor({ state: 'detached' });
  });
  const view = async (what) => {
    const field = page.locator('input[name=user]');
    await field.fill(what);
    await field.press('Enter');
    await page.waitForURL(/user=/);
  };
  await h.see('view as: the member asked for, audited', async () => {
    await h.go('/admin/safety?tab=view-as');
    const since = await h.now();
    await view(`${q}_target`);
    await page.getByRole('heading', { name: `${q}_target` }).waitFor();
    // The page's own move from one address to the next is over before the window is resized.
    await page.waitForTimeout(700);
    const log = await h.audit('user.view_as', since);
    h.assert(log.length >= 1 && log.every((a) => a.targetId === target), JSON.stringify(log));
    await h.shot('viewas', 390);
    await h.shot('viewas', 1280);
  });
  await h.see('view as: nobody is said, long name fits, Clear stays on the tab', async () => {
    await h.go('/admin/safety?tab=view-as');
    await view(`${q}_nobody`);
    await page.getByRole('alert').filter({ hasText: 'No such member' }).waitFor();
    await h.go(`/admin/safety?tab=view-as&user=${long}`);
    await h.shot('viewas-long', 390);
    await page.getByRole('link', { name: 'Clear' }).click();
    await page.waitForURL((url) => !url.searchParams.has('user') && url.searchParams.get('tab') === 'view-as');
    await page.locator('input[name=user]').waitFor();
    h.equal(await page.locator('input[name=user]').inputValue(), '', 'field');
  });
}
