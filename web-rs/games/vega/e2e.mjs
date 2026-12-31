/** What only a browser can say of Vega (`testing/e2e/rust-games.mjs`). The member is one for all checks. */

const SAVE = "rmh:vega:run";
const menu = (page) => page.locator(".vg-menu");

/** The bench the tutorial would mark on the intake ward is near (5, 2); any free bench serves. */
async function cell(page, cx, cy) {
  const box = await page.locator("canvas[data-jelly-zone]").boundingBox();
  return {
    x: box.x + ((cx + 0.5) / 20) * box.width,
    y: box.y + ((cy + 0.5) / 13) * box.height,
  };
}

const serum = (page) =>
  page
    .locator(".vg-hud-stat", { hasText: "Serum" })
    .locator("span")
    .last()
    .innerText();

/** Past the first-run tutorial, and on a board with no dossier over it. */
async function begin(page) {
  await page.evaluate(() => {
    localStorage.setItem("rmh:vega:tutorial-done", "1");
    localStorage.removeItem("rmh:vega:run");
  });
  await page.reload();
  await page.getByRole("button", { name: "Begin intake" }).click();
  await page.locator("canvas[data-jelly-zone]").waitFor();
  await page.waitForTimeout(300);
}

/** One Synapse, one wave at double speed, held or not: it ends with the board waiting and the run saved. */
async function wave(page) {
  await page.locator('[data-vega-tower="SYNAPSE"]').click();
  for (const [x, y] of [
    [5, 2],
    [7, 2],
  ]) {
    const at = await cell(page, x, y);
    await page.mouse.click(at.x, at.y);
  }
  await page.getByRole("button", { name: "Double speed" }).click();
  await page.locator("[data-vega-start]").click();
  await page
    .getByRole("button", { name: "Start wave 2" })
    .waitFor({ timeout: 90_000 });
}

export default {
  async "a wave is held, saved, given up and filed"({
    page,
    started,
    base,
    game,
    wrong,
  }) {
    await page.goto(base + game.path);
    await started(page);
    await begin(page);
    await wave(page);
    const save = JSON.parse(
      (await page.evaluate((key) => localStorage.getItem(key), SAVE)) ?? "null",
    );
    if (save?.wave !== 1 || save.towers.length !== 2)
      wrong.push(`the save says ${JSON.stringify(save)}`);
    // The board and its icons are drawn.
    const blank = await page.evaluate(
      () =>
        [
          ...document.querySelectorAll(
            "canvas.vg-glyph, canvas[data-jelly-zone]",
          ),
        ].filter((canvas) => {
          const data = canvas
            .getContext("2d")
            .getImageData(0, 0, canvas.width, canvas.height).data;
          return !data.some((v, i) => i % 4 === 3 && v > 0);
        }).length,
    );
    if (blank) wrong.push(`${blank} canvases are empty`);
    const filed = page.waitForResponse(
      (answer) => answer.url().endsWith("/api/vega/score"),
      { timeout: 30_000 },
    );
    await page.getByRole("button", { name: "Pause" }).click();
    await page.getByRole("button", { name: "Close the case" }).click();
    const answer = await filed;
    if (!answer.ok())
      wrong.push(
        `the score was answered ${answer.status()} ${await answer.text()}`,
      );
    await page.getByText(/Report filed/).waitFor();
  },

  /** The save is one: a run goes from React to Rust and back. */
  async "a run goes on in both"({ page, started, base, react, game, wrong }) {
    if (!react) return;
    const resume = async (url) => {
      await page.goto(url);
      await page.getByRole("button", { name: /^Resume:/ }).click();
      await page.locator("canvas[data-jelly-zone]").waitFor();
    };
    await page.goto(react + game.path);
    await menu(page).waitFor();
    await begin(page);
    await wave(page);
    const inReact = await serum(page);
    const kept = await page.evaluate((key) => localStorage.getItem(key), SAVE);
    // Two ports are two origins: the save is carried across by hand.
    await page.goto(base + game.path);
    await started(page);
    await page.evaluate(
      ([key, value]) => localStorage.setItem(key, value),
      [SAVE, kept],
    );
    await resume(base + game.path);
    if ((await serum(page)) !== inReact)
      wrong.push(
        `React left ${inReact} serum, Rust goes on with ${await serum(page)}`,
      );
    await page.getByRole("button", { name: "Double speed" }).click();
    await page.locator("[data-vega-start]").click();
    await page
      .getByRole("button", { name: "Start wave 3" })
      .waitFor({ timeout: 90_000 });
    const inRust = await serum(page);
    const made = await page.evaluate((key) => localStorage.getItem(key), SAVE);
    await page.goto(react + game.path);
    await page.evaluate(
      ([key, value]) => localStorage.setItem(key, value),
      [SAVE, made],
    );
    await resume(react + game.path);
    if ((await serum(page)) !== inRust)
      wrong.push(
        `Rust left ${inRust} serum, React goes on with ${await serum(page)}`,
      );
  },

  async "the keyboard alone"({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    await begin(page);
    await page.locator("canvas[data-jelly-zone]").focus();
    const before = Number(await serum(page));
    for (const key of ["1", "ArrowRight", "ArrowLeft", "Enter"])
      await page.keyboard.press(key);
    await page.waitForTimeout(200);
    if (Number(await serum(page)) !== before - 60)
      wrong.push(`keys placed nothing: ${await serum(page)} serum`);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor();
    for (let i = 0; i < 5; i++) await page.keyboard.press("Tab");
    if (
      !(await page.evaluate(() =>
        document.activeElement?.closest("[role=dialog]"),
      ))
    )
      wrong.push("Tab leaves the dialog");
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "detached" });
    await page.keyboard.press(" ");
    await page
      .getByRole("button", { name: /Wave 1 in progress|Call wave 2/ })
      .waitFor();
  },

  /** A finger shows the instrument first and places it on the second tap, on a phone's screen. */
  async "two taps place"({ context: opened, base, game, wrong }) {
    const cookies = await opened.cookies();
    const context = await opened.browser().newContext({
      viewport: { width: 390, height: 844 },
      hasTouch: true,
      serviceWorkers: "block",
    });
    try {
      await context.addCookies(cookies);
      const page = await context.newPage();
      await page.goto(base + game.path);
      await page.evaluate(() =>
        localStorage.setItem("rmh:vega:tutorial-done", "1"),
      );
      await page.reload();
      await page.getByRole("button", { name: "Begin intake" }).tap();
      await page.locator('[data-vega-tower="SYNAPSE"]').tap();
      // The first specimen's dossier lies over a phone's board.
      await page.getByRole("button", { name: "Dismiss" }).tap();
      await page.waitForTimeout(400);
      const at = await cell(page, 5, 2);
      await page.touchscreen.tap(at.x, at.y);
      await page.waitForTimeout(200);
      const once = await serum(page);
      await page.touchscreen.tap(at.x, at.y);
      await page.waitForTimeout(200);
      if (once !== "260" || (await serum(page)) !== "200")
        wrong.push(`two taps gave ${once} then ${await serum(page)} serum`);
    } finally {
      await context.close();
    }
  },
};
