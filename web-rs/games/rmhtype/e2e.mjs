/**
 * What only a browser can say of RMHType (`testing/e2e/rust-games.mjs`). The race hub has to be running, and the pages
 * built with its address (`VITE_SOCKET_URL`); without it the checks that need it say nothing.
 */

import playwright from "playwright";

const KEPT = "rmhtype-settings";

/** True once the header says the hub is there. */
const connected = (page) =>
  page
    .getByRole("img", { name: "Connected" })
    .waitFor({ timeout: 10_000 })
    .then(
      () => true,
      () => false,
    );

const passage = (page) =>
  page.$eval(".rmhtype-passage", (el) =>
    [...el.querySelectorAll("span")].map((span) => span.textContent).join(""),
  );

/** Cookies of a member of this site's own database, made on the first run. */
async function signIn(base) {
  const account = {
    name: "Rust racer",
    email: "rust-racer@example.test",
    password: "rust-pages-local-only",
  };
  const site = await playwright.request.newContext();
  try {
    for (const way of ["sign-in", "sign-up", "sign-in"]) {
      const answer = await site.post(`${base}/api/auth/${way}/email`, {
        data: account,
      });
      const { cookies } = await site.storageState();
      if (answer.ok() && cookies.length) return cookies;
    }
  } finally {
    await site.dispose();
  }
  throw new Error("could not sign the second racer in");
}

export default {
  /** A ranked run, typed key by key into the field, and its figures come back from the hub. */
  async "a solo run is typed and scored"({ page, started, base, wrong }) {
    await page.goto(`${base}/rmhtype/solo`);
    await started(page);
    if (!(await connected(page))) return;
    await page.getByRole("button", { name: "Start Typing" }).click();
    const field = page.getByRole("textbox", { name: "Type the passage" });
    await field.waitFor({ timeout: 15_000 });
    await page.waitForFunction(() =>
      document.activeElement?.hasAttribute("data-solo-field"),
    );
    // Nothing is pasted into it.
    await page.evaluate(() => {
      const event = new ClipboardEvent("paste", {
        bubbles: true,
        cancelable: true,
      });
      document.querySelector("[data-solo-field]").dispatchEvent(event);
      window.__pasted = !event.defaultPrevented;
    });
    if (await page.evaluate(() => window.__pasted))
      wrong.push("paste is not refused");
    const text = await passage(page);
    await page.keyboard.type(text, { delay: 60 });
    await page
      .getByRole("heading", { name: "Results" })
      .waitFor({ timeout: 10_000 });
    const shown = await page.locator("main, .app-page").first().innerText();
    if (!/100%/.test(shown))
      wrong.push(`the result says ${shown.slice(0, 120)}`);
    await page.getByRole("button", { name: "Change Settings" }).click();
    await page.getByRole("switch", { name: "Race my best" }).click();
    const kept = await page.evaluate(
      (key) => JSON.parse(localStorage.getItem(key)),
      KEPT,
    );
    if (kept?.state.settings.raceGhost !== false || kept.version !== 0)
      wrong.push(`kept ${JSON.stringify(kept)}`);
  },

  async "two windows race"({ page, open, started, base, wrong }) {
    await page.goto(`${base}/rmhtype/multiplayer`);
    await started(page);
    if (!(await connected(page))) return;
    await page
      .getByRole("button", { name: "Create Room", exact: true })
      .click();
    await page.waitForURL(/\/rmhtype\/[A-Z0-9]{6}$/);
    await page.getByRole("heading", { name: /Players \(1\/8\)/ }).waitFor();
    await page.getByRole("textbox", { name: "Chat message" }).fill("hello");
    await page.keyboard.press("Enter");
    await page.getByRole("log").getByText("hello").waitFor();
    const code = page.url().split("/").pop();
    const other = await open();
    // A second member: the hub seats one of a member at a time.
    await other.context().clearCookies();
    await other.context().addCookies(await signIn(base));
    await other.goto(`${base}/rmhtype/${code}`);
    await started(other);
    await other.getByRole("button", { name: "Ready Up" }).click();
    await page
      .getByRole("button", { name: "Start Game" })
      .and(page.locator(":enabled"))
      .click();
    for (const racer of [page, other]) {
      await racer.waitForFunction(
        () => document.activeElement?.hasAttribute("data-race-field"),
        null,
        { timeout: 15_000 },
      );
    }
    const text = await passage(page);
    await Promise.all(
      [page, other].map((racer) =>
        racer
          .locator("[data-race-field]")
          .pressSequentially(text, { delay: 60, timeout: 90_000 }),
      ),
    );
    await page
      .getByRole("heading", { name: "Round 1 Results" })
      .waitFor({ timeout: 20_000 });
    if ((await page.getByText(/ pts$/).count()) !== 2)
      wrong.push("both players have no points");
    await page.getByRole("button", { name: "Leave" }).click();
    await page.waitForURL(`${base}/rmhtype`);
    await other.close();
  },

  async "a lesson is typed by keyboard"({ page, started, base, wrong }) {
    await page.goto(`${base}/rmhtype/lessons`);
    await started(page);
    await page
      .getByRole("link", { name: /^Lesson 1\D/ })
      .first()
      .click();
    await page.waitForURL("**/rmhtype/lessons/l01");
    const text = await passage(page);
    if (text.length < 20) wrong.push(`the drill is ${text}`);
    await page.waitForFunction(() =>
      document.activeElement?.hasAttribute("data-typing"),
    );
    await page.keyboard.type(text, { delay: 40 });
    await page.getByRole("heading", { name: "Lesson complete" }).waitFor();
    await page.getByText("Progress saved.").waitFor();
    await page.getByRole("link", { name: "All lessons" }).click();
    await page
      .getByText(/^Best \d+ WPM$/)
      .first()
      .waitFor();
  },

  async "a text is saved, practised and deleted"({ page, started, base }) {
    await page.goto(`${base}/rmhtype/texts`);
    await started(page);
    const title = `Rust check ${Date.now()}`;
    await page.getByRole("button", { name: "Add a text" }).click();
    await page.getByRole("textbox", { name: "Title" }).fill(title);
    await page
      .getByRole("textbox", { name: "Text", exact: true })
      .fill("a short text to practise on");
    await page.getByRole("button", { name: "Save text" }).click();
    await page.getByRole("heading", { name: title }).waitFor();
    const row = page.getByRole("listitem").filter({ hasText: title });
    await row.getByRole("link", { name: "Practise" }).click();
    const field = page.getByRole("textbox", { name: "Type the passage" });
    await field.waitFor();
    // Over 250 words a minute the site keeps no run.
    await page.keyboard.type("a short text to practise on", { delay: 80 });
    await page.getByRole("heading", { name: "Results" }).waitFor();
    await page.getByRole("button", { name: "Change Settings" }).click();
    await page.getByRole("heading", { name: "Your texts" }).waitFor();
    await page
      .getByRole("listitem")
      .filter({ hasText: title })
      .getByText("Runs 1")
      .waitFor();
    await page
      .getByRole("listitem")
      .filter({ hasText: title })
      .getByRole("button", { name: "Delete" })
      .click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Delete" })
      .click();
    await page
      .getByRole("listitem")
      .filter({ hasText: title })
      .waitFor({ state: "detached" });
  },

  async "every other page loads its figures"({ page, started, base }) {
    for (const [path, heading] of [
      ["progress", "Your progress"],
      ["challenges", "Challenges"],
      ["daily", "Daily challenge"],
    ]) {
      await page.goto(`${base}/rmhtype/${path}`);
      await started(page);
      await page
        .getByRole("heading", { name: heading, level: 1 })
        .first()
        .waitFor();
      await page.waitForLoadState("networkidle");
      await page.waitForFunction(
        () => !document.querySelector("[data-slot=skeleton]"),
      );
    }
  },

  /** A visitor is left to Node, which sends them to sign in. */
  async "a visitor is sent to sign in"({ open, base, wrong }) {
    const page = await open();
    await page.context().clearCookies();
    await page.goto(`${base}/rmhtype/solo`);
    if (!/\/login/.test(page.url()))
      wrong.push(`a visitor was drawn ${page.url()}`);
  },
};
