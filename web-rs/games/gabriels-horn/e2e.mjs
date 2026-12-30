/** What only a browser and a hub can say of Gabriel's Horn (`testing/e2e/rust-games.mjs`). */

const CODE = "gh:table-code";

const press = (page, name) =>
  page.getByRole("button", { name }).first().click();

/** Hosts a table with one computer player and deals. */
async function deal(page) {
  await press(page, /^Host$/);
  await page.getByText(/Seats 1 \/ 6/).waitFor({ timeout: 15_000 });
  await page.getByRole("radio", { name: "Easy" }).check();
  await press(page, /Add a bot/);
  await page.getByText(/Seats 2 \/ 6/).waitFor();
  await press(page, /^Deal$/);
  await page.getByText(/^Round \d+/).waitFor({ timeout: 15_000 });
}

/** Does what the table asks of this seat, on Rust's page or React's: the words are the same. */
const step = (page) =>
  page.evaluate(() => {
    const buttons = [...document.querySelectorAll("button:not([disabled])")];
    const named = (pattern) =>
      buttons.find((b) => pattern.test(b.textContent.trim()));
    if (named(/^Again$/)) return "over";
    // The horn as soon as the hub takes it, or the game has no end.
    const found =
      (Math.random() < 0.5 && named(/^Sound the horn$/)) ||
      named(/^Roll the dice$/) ||
      named(/^Pass$/) ||
      named(/^Lie$/) ||
      named(/^([3-9]|1[0-8])$/);
    found?.click();
    return found ? found.textContent.trim() : null;
  });

export default {
  async "a game with a bot, to its end"({ page, started, base, game, wrong }) {
    page.setDefaultTimeout(20_000);
    await page.goto(base + game.path);
    await started(page);
    await deal(page);
    if (!(await page.getByText("Practice table: not on the board").count()))
      wrong.push("a bot, and no practice line");
    if (await page.locator('.gh-die[data-hidden="false"]').count()) {
      const mine = await page
        .getByText(/Your turn|What did you roll|Pick somebody/)
        .count();
      if (mine) wrong.push("the dice are drawn for the one who rolled");
    }
    // Chat by the keyboard: Enter in the field sends.
    await page
      .getByRole("textbox", { name: "Message the table" })
      .fill("nine, I swear");
    await page.keyboard.press("Enter");
    await page.getByText(": nine, I swear").waitFor();
    if (!page.url().endsWith(game.path))
      wrong.push(`the form went to ${page.url()}`);
    let over = false;
    for (let i = 0; i < 900 && !over; i++) {
      over = (await step(page)) === "over";
      await page.waitForTimeout(250);
    }
    if (!over) throw new Error("the game never ends");
    await press(page, /^Again$/);
    await page.getByText(/Seats 2 \/ 6/).waitFor();
    await press(page, /^Leave$/);
    await page.getByRole("button", { name: "Find a table" }).waitFor();
  },

  async "two players at one table"({ page, open, started, base, game, wrong }) {
    page.setDefaultTimeout(20_000);
    await page.goto(base + game.path);
    await started(page);
    await press(page, /^Host$/);
    await page.getByText(/Seats 1 \/ 6/).waitFor({ timeout: 15_000 });
    // The same account in a second tab: the hub gives it a chair of its own while the first is at the table.
    const code = await page.evaluate(
      (key) => sessionStorage.getItem(key),
      CODE,
    );
    const other = await open();
    await other.goto(`${base}${game.path}?lobby=${code}`);
    await started(other);
    await page.getByText(/Seats 2 \/ 6/).waitFor();
    if (new URL(other.url()).search)
      wrong.push("the invite stays in the address");
    await press(other, /^Ready$/);
    await press(page, /^Deal$/);
    await Promise.all([
      page.getByText(/^Round \d+/).waitFor(),
      other.getByText(/^Round \d+/).waitFor(),
    ]);
    // Nothing is rolled for anybody until the one on turn says so.
    const roll = (p) => p.getByRole("button", { name: "Roll the dice" });
    await Promise.any([roll(page).waitFor(), roll(other).waitFor()]);
    await press((await roll(page).count()) ? page : other, /^Roll the dice$/);
    await Promise.all(
      [page, other].map((p) =>
        p.getByText(/What did you roll|Tell them a total/).waitFor(),
      ),
    );
    const hidden = await Promise.all(
      [page, other].map((p) =>
        p.locator('.gh-die[data-hidden="true"]').count(),
      ),
    );
    if (hidden.filter(Boolean).length !== 1)
      wrong.push(`one seat must be blind: ${hidden}`);
    // A reload in the middle of a hand walks back to it: the hub holds the seat while somebody else is at the table.
    // (Alone with bots, the table goes with its last person, on React's page too.)
    await other.reload();
    await started(other);
    await other.getByText(/^Round \d+/).waitFor({ timeout: 15_000 });
    await press(other, /^Leave$/);
    await other.getByRole("button", { name: "Find a table" }).waitFor();
    await press(page, /^Leave$/);
  },

  async "the keyboard alone"({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole("button", { name: "Read the rules" }).focus();
    await page.keyboard.press("Enter");
    await page.getByRole("dialog").waitFor();
    for (let i = 0; i < 4; i++) await page.keyboard.press("Tab");
    if (
      !(await page.evaluate(() =>
        document.activeElement?.closest("[role=dialog]"),
      ))
    )
      wrong.push("Tab leaves the rules");
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "detached" });
    await page.getByRole("textbox", { name: "Table code" }).fill("nosuch1");
    await page.keyboard.press("Enter");
    await page
      .getByText("No table with that code.")
      .waitFor({ timeout: 15_000 });
  },
};
