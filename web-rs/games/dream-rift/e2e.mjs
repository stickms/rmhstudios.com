/** What only a browser can say of Dream Rift (`testing/e2e/rust-games.mjs`). */

const canvas = (page) => page.locator("canvas[data-canvas]").first();
/** Whether anything but black has been drawn. */
const drawn = (page) =>
  canvas(page).evaluate((c) => {
    const data = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let lit = 0;
    for (let i = 0; i < data.length; i += 400)
      lit += data[i] + data[i + 1] + data[i + 2] > 30 ? 1 : 0;
    return lit;
  });

async function begin(page) {
  await page.getByRole("button", { name: "Single Player" }).click();
  await page.getByRole("button", { name: "Enter the Rift" }).click();
}

export default {
  /** A run starts, is drawn, is played with the keys, pauses and is left. */
  async "a run is drawn and paused"({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await begin(page);
    await page.waitForTimeout(2500);
    if ((await drawn(page)) < 50) wrong.push("nothing is drawn on the canvas");
    await page.keyboard.down("z");
    await page.keyboard.down("ArrowLeft");
    await page.waitForTimeout(600);
    await page.keyboard.up("ArrowLeft");
    await page.keyboard.up("z");
    await page.keyboard.press("Escape");
    await page
      .getByRole("dialog", { name: "PAUSED" })
      .waitFor({ timeout: 5000 });
    await page.getByRole("button", { name: "Quit to Menu" }).click();
    await page.getByRole("button", { name: "Single Player" }).waitFor();
  },

  /** What is chosen on one page is what the other starts with: the same storage. */
  async "preferences are one"({ page, started, base, react, game, wrong }) {
    if (!react) return;
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole("button", { name: "Single Player" }).click();
    await page.getByRole("button", { name: /Mira/ }).click();
    await page.getByRole("button", { name: "lunatic" }).click();
    const kept = () =>
      page.evaluate(() => [
        localStorage.getItem("dr.char"),
        localStorage.getItem("dr.difficulty"),
      ]);
    const rust = JSON.stringify(await kept());
    if (rust !== JSON.stringify(["mls", "lunatic"]))
      wrong.push(`Rust keeps ${rust}`);
  },

  async "the keyboard alone"({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole("button", { name: "How to Play" }).focus();
    await page.keyboard.press("Enter");
    await page.getByRole("dialog").waitFor();
    for (let i = 0; i < 4; i++) await page.keyboard.press("Tab");
    if (
      !(await page.evaluate(() =>
        document.activeElement?.closest("[role=dialog]"),
      ))
    )
      wrong.push("Tab leaves the dialog");
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "detached" });
    await page.getByRole("button", { name: "Settings" }).focus();
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "Rebind Bomb" }).focus();
    await page.keyboard.press("Enter");
    await page.keyboard.press("c");
    const binds = await page.evaluate(() =>
      JSON.parse(localStorage.getItem("dr.binds")),
    );
    if (binds?.bomb?.[0] !== "c")
      wrong.push(`Bomb is kept as ${JSON.stringify(binds?.bomb)}`);
  },
};
