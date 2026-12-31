/** /admin/appeals: overturn and uphold a strike, and one another admin decided first. */
export default async function appeals(h) {
  const { page } = h;
  const seed = async (reason) => {
    const id = h.id('strike');
    await h.sql(
      `insert into user_strike (id, "userId", "adminId", reason, "appealStatus", "appealText", "appealedAt")
       values ($1, $2, $3, $4, 'PENDING', 'please look again', now())`,
      [id, h.memberId, h.adminId, reason],
    );
    h.cleanup('delete from user_strike where id = $1', [id]);
    return id;
  };
  const first = await seed(h.long('overturn me'));
  const second = await seed('decided elsewhere');
  await h.go('/admin/appeals');
  await h.shot('full', 1280);
  await h.shot('full', 390);

  await h.see('overturn voids the strike and is audited', async () => {
    const since = await h.now();
    const row = h.row('overturn me');
    await row.locator('textarea').fill('our mistake');
    await h.button('Overturn strike', row).click();
    await h.said('Strike removed');
    await row.waitFor({ state: 'detached' });
    const strike = await h.one('select "appealStatus", "appealNote" from user_strike where id = $1', [first]);
    h.equal(strike, { appealStatus: 'OVERTURNED', appealNote: 'our mistake' }, 'strike');
    h.assert((await h.audit('appeal', since)).length === 1, 'no audit row');
  });
  await h.see('an appeal another admin decided is refused in words', async () => {
    await h.sql(`update user_strike set "appealStatus" = 'UPHELD' where id = $1`, [second]);
    const row = h.row('decided elsewhere');
    await h.button('Overturn strike', row).click();
    await h.said(/already|decided|not/i);
    const strike = await h.one('select "appealStatus" from user_strike where id = $1', [second]);
    h.equal(strike.appealStatus, 'UPHELD', 'status');
  });
  await h.see('a server error says so and changes nothing', async () => {
    const id = await seed('server error');
    await h.go('/admin/appeals');
    await page.route('**/api/admin/appeals/*', (route) => route.fulfill({ status: 500, body: '{}' }));
    await h.button('Uphold strike', h.row('server error')).click();
    await h.said(/did not work|went wrong|failed/i);
    await page.unroute('**/api/admin/appeals/*');
    h.equal((await h.one('select "appealStatus" from user_strike where id = $1', [id])).appealStatus, 'PENDING');
  });
}
