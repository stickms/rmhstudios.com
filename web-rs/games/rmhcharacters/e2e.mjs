/** What only a browser can say of RMH Dungeons & Finders (`testing/e2e/rust-games.mjs`). */

const account = { name: 'Rust characters', email: 'rust-characters@example.test', password: 'rust-pages-local-only' };

/** A member of this site's own database. */
async function signIn(page, base) {
  for (const way of ['sign-in', 'sign-up', 'sign-in']) {
    const answer = await page.context().request.post(`${base}/api/auth/${way}/email`, {
      data: account,
      headers: { origin: base },
    });
    if (answer.ok()) return;
    const wait = Number(answer.headers()['x-retry-after'] ?? 0);
    if (answer.status() === 429) await new Promise((done) => setTimeout(done, (wait + 1) * 1000));
  }
  throw new Error('could not sign in');
}

const put = (page) =>
  page.waitForResponse((a) => a.request().method() === 'PUT' && a.url().includes('/api/rmhcharacters/characters/'));

export default {
  async 'a character is made, built, saved and still there'({ page, started, base, game, wrong }) {
    await signIn(page, base);
    await page.goto(base + game.path);
    await started(page);
    const name = `Brom ${Date.now()}`;
    let saved = put(page);
    await page.getByRole('button', { name: 'New D&D 5e character' }).click();
    await page.getByRole('textbox', { name: 'Character name' }).fill(name);
    await page.getByRole('combobox', { name: 'Species' }).selectOption({ index: 1 });
    await page.getByRole('combobox', { name: 'Background' }).selectOption({ index: 1 });
    await page.getByRole('combobox', { name: 'Choose a class' }).selectOption('fighter');
    if (!(await saved).ok()) wrong.push('the save was refused');
    await page.getByRole('tab', { name: 'Sheet' }).focus();
    await page.getByRole('tab', { name: 'Sheet' }).press('Enter');
    await page.getByRole('textbox', { name: 'Free roll' }).fill('2d6+1');
    await page.getByRole('textbox', { name: 'Free roll' }).press('Enter');
    await page.getByText('Roll log (1)').waitFor();
    await page.getByRole('tab', { name: 'Sheet' }).press('ArrowRight');
    await page.getByRole('tab', { name: 'Spells' }).and(page.locator('[aria-selected=true]')).waitFor();
    saved = put(page);
    await page.getByRole('tab', { name: 'Story' }).click();
    await page.getByRole('textbox', { name: 'Backstory' }).fill('Born in a barn.\nLeft it.');
    await saved;
    await page.reload();
    await started(page);
    await page.getByRole('textbox', { name: 'Character name' }).waitFor();
    await page.getByRole('tab', { name: 'Story' }).click();
    const story = await page.getByRole('textbox', { name: 'Backstory' }).inputValue();
    if (story !== 'Born in a barn.\nLeft it.') wrong.push(`the backstory came back as ${JSON.stringify(story)}`);
    const download = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    await page.getByRole('button', { name: /Markdown sheet/ }).click();
    if (!(await download).suggestedFilename().endsWith('.md')) wrong.push('no Markdown file');
    await page.getByRole('button', { name: 'All characters' }).click();
    await page.getByRole('button', { name: `Delete ${name}` }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
    await page.getByText(name).waitFor({ state: 'detached' });
  },

  async 'a party is started and left'({ page, started, base, game }) {
    await signIn(page, base);
    await page.goto(`${base + game.path}#parties`);
    await started(page);
    await page.getByRole('textbox', { name: 'Party name' }).fill('Tuesday');
    await page.getByRole('button', { name: 'Start a party' }).click();
    await page.getByRole('heading', { name: 'Tuesday' }).waitFor();
    await page.getByRole('button', { name: 'Delete party' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Delete party' }).click();
    await page.getByRole('heading', { name: 'Parties' }).waitFor();
  },
};
