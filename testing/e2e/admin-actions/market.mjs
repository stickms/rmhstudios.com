/** /admin/market: release and cancel a held listing, one another admin resolved first, and a server error. */
export default async function market(h) {
  const { page } = h;
  const seller = h.id('seller');
  await h.sql('insert into "user" (id, name, handle, email, "updatedAt") values ($1, $2, $3, $4, now())', [
    seller,
    h.long('Seller'),
    `e2e_seller_${Date.now().toString(36)}`.slice(0, 20),
    `${seller}@example.test`,
  ]);
  h.cleanup('delete from "user" where id = $1', [seller]);
  h.cleanup('delete from admin_audit_log where "targetId" like \'e2e-market-%\'', []);
  h.cleanup("delete from listing where id like 'e2e-market-%'", []);
  let n = 0;
  const seed = async (item, price, status = 'HELD', owner = seller) => {
    const id = h.id('listing');
    const inventory = h.id('owned');
    // A member owns one of each item: the second and later ones of a name belong to made-up ids.
    const itemId = item ?? `made.up.item.${'long'.repeat(8)}.${++n}`;
    await h.sql(`insert into user_inventory (id, "userId", "itemId", kind) values ($1, $2, $3, 'NAME_COLOR')`, [
      inventory,
      owner,
      itemId,
    ]);
    await h.sql(
      `insert into listing (id, kind, "sellerId", "priceCoins", status, "inventoryId", "itemId", "closedAt")
       values ($1, 'COSMETIC', $2, $3, $4::"ListingStatus", $5, $6, case when $4 = 'SOLD' then now() end)`,
      [id, owner, price, status, inventory, itemId],
    );
    h.cleanup('delete from user_inventory where id = $1', [inventory]);
    return { id, price: String(price) };
  };
  // A sale of one of them in the last month, by somebody else: the median.
  await seed('color.sunset', 120, 'SOLD', h.memberId);
  const release = await seed('color.sunset', 901001);
  const cancel = await seed('color.ocean', 902002);
  const taken = await seed('color.mint', 903003);
  const takenToo = await seed('color.crimson', 904004);
  const broken = await seed('color.violet', 905005);
  for (let i = 0; i < 30; i++) await seed(null, 100000 + i);
  const row = (of) =>
    page
      .locator('.dk-rows > li')
      .filter({ hasText: Number(of.price).toLocaleString('en-US') })
      .first();
  const get = (of) =>
    h.one(
      `select status, "closedAt" is not null as closed, "reviewedAt" is not null as reviewed from listing where id = $1`,
      [of.id],
    );
  const audits = async (since, of) =>
    (await h.audit('market.', since)).filter((a) => a.targetId === of.id).map((a) => a.action);

  await h.go('/admin/market');
  await h.shot('full', 1280);
  await h.shot('full', 390);
  await h.see('release puts it back on sale and is audited', async () => {
    const since = await h.now();
    await h.button('Release to sale', row(release)).click();
    await h.said('Listing is back on sale');
    await row(release).waitFor({ state: 'detached' });
    h.equal(await get(release), { status: 'ACTIVE', closed: false, reviewed: true }, 'listing');
    h.equal(await audits(since, release), ['market.held.release'], 'audit');
    h.equal((await get(cancel)).status, 'HELD', 'neighbour');
  });
  await h.see('cancel, by keyboard, closes it, keeps the item with the seller and is audited', async () => {
    const since = await h.now();
    await h.button('Cancel listing', row(cancel)).focus();
    await page.keyboard.press('Enter');
    await h.said('Listing canceled, item returned');
    await row(cancel).waitFor({ state: 'detached' });
    h.equal(await get(cancel), { status: 'CANCELED', closed: true, reviewed: false }, 'listing');
    h.equal(await audits(since, cancel), ['market.held.cancel'], 'audit');
  });
  for (const [button, of] of [
    ['Release to sale', taken],
    ['Cancel listing', takenToo],
  ]) {
    await h.see(`${button}: one already resolved is refused in words and leaves the queue`, async () => {
      const since = await h.now();
      await h.sql(`update listing set status = 'CANCELED' where id = $1`, [of.id]);
      await h.button(button, row(of)).click();
      await h.said('no longer under review');
      await row(of).waitFor({ state: 'detached' });
      h.equal((await get(of)).status, 'CANCELED', 'status');
      h.equal(await audits(since, of), [], 'audit');
    });
  }
  await h.see('a server error says so and changes nothing', async () => {
    await page.route('**/api/admin/market/*', (route) => route.fulfill({ status: 500, body: '{}' }));
    await h.button('Cancel listing', row(broken)).click();
    await h.said(/did not work/i);
    await page.unroute('**/api/admin/market/*');
    h.equal((await get(broken)).status, 'HELD', 'status');
    await row(broken).waitFor();
  });
}
