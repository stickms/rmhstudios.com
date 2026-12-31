/** What only a browser can say of Altair (`testing/e2e/rust-games.mjs`). The classes are React's and Rust's alike. */

const button = (page, name) => page.getByRole("button", { name });

async function run(page) {
  await button(page, /^play$/i).click();
  await button(page, /Vanguard/).click();
  await button(page, "Begin Run").click();
  await button(page, "Pause").waitFor({ timeout: 25_000 });
}

/** The HUD's clock, in seconds. */
const clock = async (page) => {
  const text = await page.locator(".tabular-nums").first().innerText();
  const [minutes, seconds] = text.split(":").map(Number);
  return minutes * 60 + seconds;
};

const kept = (page, key) =>
  page.evaluate(
    (key) => JSON.parse(localStorage.getItem(key) ?? "null")?.state,
    key,
  );

export default {
  async "a run begins, is drawn, moves and pauses"({
    page,
    started,
    base,
    game,
    wrong,
  }) {
    await page.goto(base + game.path);
    await started(page);
    await run(page);
    const canvas = page.locator("canvas[data-canvas]");
    const before = await canvas.screenshot();
    await page.keyboard.down("d");
    await page.waitForTimeout(2500);
    await page.keyboard.up("d");
    if (before.equals(await canvas.screenshot()))
      wrong.push("nothing moves on the canvas");
    if ((await clock(page)) < 1) wrong.push("the clock stands still");
    await page.keyboard.press("Escape");
    await page.getByText("PAUSED").waitFor();
    const at = await clock(page);
    await page.waitForTimeout(1200);
    if ((await clock(page)) !== at) wrong.push("a paused run goes on");
    await button(page, "Quit to Menu").click();
    await button(page, /^play$/i).waitFor();
    const meta = await kept(page, "altair-meta");
    if (!(meta?.totalRunsPlayed >= 1))
      wrong.push(`the run was not counted: ${JSON.stringify(meta)}`);
  },

  /** The saves are one: what React kept is read by Rust, and what Rust keeps is read by React. */
  async "a save goes from React to Rust and back"({
    page,
    started,
    base,
    react,
    game,
    wrong,
  }) {
    if (!react) return;
    await page.goto(react + game.path);
    await button(page, /^play$/i).waitFor();
    await button(page, "Settings").click();
    await page.getByLabel("Zoom").fill("11");
    await page.waitForTimeout(200);
    const written = await kept(page, "altair-settings");
    // In use both pages are one origin. Here they are two, so what one kept is carried to the other.
    const carry = async (url) => {
      const state = await page.evaluate(() => localStorage.getItem("altair-settings"));
      await page.goto(url);
      await button(page, /^play$/i).waitFor();
      await page.waitForLoadState("networkidle");
      await page.evaluate((state) => localStorage.setItem("altair-settings", state), state);
      await page.reload();
    };
    await carry(base + game.path);
    await started(page);
    await button(page, "Settings").click();
    if ((await page.getByLabel("Zoom").inputValue()) !== "11")
      wrong.push("Rust does not read the zoom React kept");
    await page.getByLabel("Zoom").fill("13");
    await page.waitForTimeout(200);
    const after = await kept(page, "altair-settings");
    const lost = Object.keys(written ?? {}).filter(
      (key) => !(key in (after ?? {})),
    );
    if (lost.length) wrong.push(`Rust lost ${lost.join(", ")}`);
    await carry(react + game.path);
    await button(page, /^play$/i).waitFor();
    await button(page, "Settings").click();
    if ((await page.getByLabel("Zoom").inputValue()) !== "13")
      wrong.push("React does not read the zoom Rust kept");
    // The site's calls have no server here, and its router says so as it is left; that is React's page, not the game.
    const own = wrong.filter(
      (line) => !/Realtime URL|startViewportPrefetch/.test(line),
    );
    wrong.length = 0;
    wrong.push(...own);
  },

  async "the keyboard alone"({ page, started, base, game, wrong }) {
    await page.goto(base + game.path);
    await started(page);
    for (let i = 0; i < 7; i++) await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await page.getByRole("dialog").waitFor();
    for (let i = 0; i < 6; i++) await page.keyboard.press("Tab");
    if (
      !(await page.evaluate(() =>
        document.activeElement?.closest("[role=dialog]"),
      ))
    )
      wrong.push("Tab leaves the dialog");
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "detached" });
  },
};
