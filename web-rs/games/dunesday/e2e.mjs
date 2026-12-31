/** What only a browser can say of Dunesday (`testing/e2e/rust-games.mjs`). The same words and classes serve React's page
 *  and Rust's, so most of this is asked of both. */

const DESK = ".ds-taskbar, .ds-tb, .ds-os-desk";
const PROGRAMS = [
  "Getting Started",
  "Planner",
  "Calendar",
  "Explorer",
  "Messenger",
  "Sync",
  "Media Player",
  "Notepad",
  "Paint",
  "Calculator",
  "Command Prompt",
  "Task Manager",
  "Internet Explorer",
  "Minesweeper",
  "Solitaire",
  "Spider",
  "Personali",
  "Aquarium",
  "About",
];

const win = (page) => page.locator(".ds-os-win--active");
const pause = (page, ms = 700) => page.waitForTimeout(ms);

async function logon(page, url) {
  await page.goto(url);
  await page.locator(".ds-logon-go").click({ timeout: 20_000 });
  await page.locator(DESK).first().waitFor({ timeout: 20_000 });
  await pause(page);
}

/** Through the Start menu's search, with the keyboard or with a finger. */
async function open(page, name, press = "click") {
  await page.locator("button.ds-orb7")[press]();
  const search = page.locator(".ds-sm-search input");
  await search.fill(name);
  await pause(page, 200);
  await search.press("Enter");
  await win(page).waitFor();
  await pause(page);
}

async function note(page, name, text) {
  await open(page, "Notepad");
  await win(page).locator("textarea").fill(text);
  await win(page).locator("textarea").press("Control+s");
  const field = page.locator(".ds-modal7 input");
  await field.fill(name);
  await field.press("Enter");
  await field.waitFor({ state: "detached" });
}

/** Takes back what was said of the console that this check means to happen. */
const forget = (wrong, what) =>
  wrong.splice(0, wrong.length, ...wrong.filter((line) => !what.test(line)));

const stored = (page) =>
  page.evaluate(() =>
    Object.fromEntries(
      Object.entries(localStorage).filter(([key]) =>
        key.startsWith("dunesday"),
      ),
    ),
  );

const read = (keys) => {
  const plan = JSON.parse(keys["dunesday:v1"]);
  const { state } = JSON.parse(keys["dunesday:os"]);
  return {
    watched: Object.keys(plan.watched ?? {}).sort(),
    settings: plan.settings,
    files: Object.values(state.vfs)
      .map((node) => node.name)
      .sort(),
    wallpaper: state.prefs.wallpaper,
  };
};

/** Another origin has its own storage, so what one page kept is carried to the other. */
async function carry(page, origin, keys) {
  await page.goto(`${origin}/robots.txt`);
  await page.evaluate((keys) => {
    for (const [key, value] of Object.entries(keys))
      localStorage.setItem(key, value);
    sessionStorage.clear();
  }, keys);
}

const tick = async (page) => {
  await open(page, "Calendar");
  await win(page)
    .getByRole("button", { name: /Watched/ })
    .first()
    .click();
  await pause(page);
};

export default {
  async "a desktop goes from React to Rust and back"({
    page,
    base,
    react,
    game,
    wrong,
  }) {
    if (!react) return;
    // The React server here has no hub for calls, and a bare document asks for an icon.
    const ignore = () =>
      forget(wrong, /Realtime URL is not configured|favicon\.ico/);
    const same = (what, a, b) => {
      if (JSON.stringify(a) !== JSON.stringify(b))
        wrong.push(
          `${what}: ${JSON.stringify(a).slice(0, 200)} became ${JSON.stringify(b).slice(0, 200)}`,
        );
    };
    await logon(page, react + game.path);
    await tick(page);
    await note(page, "From React", "written by React");
    await open(page, "Personali");
    await win(page)
      .getByRole("radio", { name: /Arrakis/ })
      .click();
    await pause(page, 1500);
    const first = await stored(page);

    await carry(page, base, first);
    await logon(page, base + game.path);
    const opened = read(await stored(page));
    for (const part of ["watched", "settings", "files", "wallpaper"])
      same(`Rust opens ${part}`, read(first)[part], opened[part]);
    await tick(page);
    await note(page, "From Rust", "written by Rust");
    await pause(page, 1500);
    const second = await stored(page);
    if (read(second).watched.length !== read(first).watched.length + 1)
      wrong.push("Rust did not add a watched title");

    await carry(page, react, second);
    await logon(page, react + game.path);
    await pause(page, 1500);
    const third = read(await stored(page));
    for (const part of ["watched", "settings", "files", "wallpaper"])
      same(`React opens ${part}`, read(second)[part], third[part]);
    await open(page, "Notepad");
    await win(page).locator("textarea").press("Control+o");
    for (const name of ["From React.txt", "From Rust.txt"])
      await page
        .getByText(name)
        .first()
        .waitFor()
        .catch(() => wrong.push(`React does not list ${name}`));
    ignore();
  },

  async "one press, one call"({ page, base, game, wrong }) {
    const calls = [];
    page.on("request", (request) => {
      const { pathname } = new URL(request.url());
      if (pathname.startsWith("/api/dunesday"))
        calls.push(
          `${request.method()} ${pathname.replace(/sync\/[\w-]+/, "sync/ID")}`,
        );
    });
    // The assistant costs money and answers as it likes: its answer here is made up.
    await page.route("**/api/dunesday/ask", async (route) => {
      await new Promise((done) => setTimeout(done, 600));
      await route.fulfill({ json: { answer: "Iron Man comes first." } });
    });
    const expect = async (what, list, wait = 1200) => {
      await pause(page, wait);
      const made = calls.splice(0);
      if (JSON.stringify(made) !== JSON.stringify(list))
        wrong.push(`${what} made ${JSON.stringify(made)}`);
    };
    await logon(page, base + game.path);
    await expect("logging on", []);
    await open(page, "Sync");
    await win(page).getByRole("button", { name: "Turn on sync" }).dblclick();
    await expect("turning sync on, pressed twice", ["POST /api/dunesday/sync"]);
    await open(page, "Calendar");
    // Both within the wait before a save, however slow the machine is at finding them.
    await win(page).evaluate(async (window) => {
      for (let i = 0; i < 2; i++) {
        [...window.querySelectorAll("button")]
          .find((b) => b.textContent.trim() === "Watched")
          .click();
        await new Promise((done) => setTimeout(done, 200));
      }
    });
    await expect("two ticks", ["PUT /api/dunesday/sync/ID"], 2800);
    await open(page, "Sync");
    // The server refuses an address that is not Discord's, so nothing is posted anywhere.
    await win(page)
      .locator("input[type=url], input[type=password], input[type=text]")
      .first()
      .fill("https://example.test/x");
    await win(page)
      .getByRole("button", { name: "Save", exact: true })
      .dblclick();
    await expect("saving the Discord settings", [
      "PUT /api/dunesday/sync/ID/discord",
    ]);
    await page.reload();
    await page.locator(DESK).first().waitFor();
    await expect("a reload", ["GET /api/dunesday/sync/ID"], 2500);
    await open(page, "Messenger");
    await win(page).locator("textarea").fill("What first?");
    await win(page).getByRole("button", { name: /Send/ }).dblclick();
    await expect("a question, sent twice", ["POST /api/dunesday/ask"]);
    await win(page).getByText("Iron Man comes first.").waitFor();
    await win(page).locator("textarea").fill("And then?");
    await win(page).locator("textarea").press("Enter");
    await expect("a question by Enter", ["POST /api/dunesday/ask"]);
    await open(page, "Sync");
    // It is asked twice, as React asks.
    await win(page).getByRole("button", { name: "Turn off sync" }).click();
    await expect("the first press of turning sync off", []);
    await win(page)
      .getByRole("button", { name: /^Click again/ })
      .click();
    await expect("turning sync off", ["DELETE /api/dunesday/sync/ID"]);
    // The refused address above is meant to be refused.
    forget(wrong, /\/discord|status of 400/);
  },

  async "every program opens, and a painted picture is kept"({
    page,
    base,
    game,
    wrong,
  }) {
    await logon(page, base + game.path);
    for (const name of PROGRAMS) {
      await open(page, name).catch(() => wrong.push(`${name} does not open`));
      const over = await page.evaluate(
        () => document.documentElement.scrollWidth - innerWidth,
      );
      if (over > 0) wrong.push(`${name}: ${over}px wider than the window`);
      await win(page).locator('.title-bar button[aria-label^="Close"]').click();
      await pause(page, 250);
      // Some programs ask before they close.
      if (await page.locator(".ds-modal7").count())
        await page.keyboard.press("Escape");
    }
    await open(page, "Paint");
    const canvas = win(page).locator("canvas").first();
    const box = await canvas.boundingBox();
    await page.mouse.move(box.x + 30, box.y + 30);
    await page.mouse.down();
    await page.mouse.move(box.x + 120, box.y + 90, { steps: 8 });
    await page.mouse.up();
    await pause(page);
    await page.keyboard.press("Control+s");
    const field = page
      .locator(".ds-modal7 input, .ds-os-win--active [role=dialog] input")
      .first();
    await field.fill("Stroke");
    await field.press("Enter");
    await pause(page, 1200);
    const painted = await page.evaluate(() => {
      const { state } = JSON.parse(localStorage.getItem("dunesday:os"));
      return Object.values(state.vfs).find((node) =>
        node.name.startsWith("Stroke"),
      )?.content;
    });
    if (!painted?.startsWith("data:image/png;base64,"))
      wrong.push(`the picture was kept as ${painted?.slice(0, 30)}`);
    // The stroke is in it: a sheet that is only white would be a PNG too.
    const dark = await page.evaluate(async (address) => {
      const picture = Object.assign(new Image(), { src: address });
      await picture.decode();
      const sheet = Object.assign(document.createElement("canvas"), {
        width: picture.width,
        height: picture.height,
      });
      sheet.getContext("2d").drawImage(picture, 0, 0);
      const { data } = sheet
        .getContext("2d")
        .getImageData(0, 0, picture.width, picture.height);
      return data.filter((value, i) => i % 4 === 0 && value < 128).length;
    }, painted);
    if (!(dark > 50))
      wrong.push(`the stroke is not in the picture (${dark} dark pixels)`);
    await open(page, "Explorer");
    await win(page).getByText("Pictures", { exact: true }).first().click();
    await win(page)
      .getByText(/^Stroke/)
      .first()
      .dblclick();
    await win(page)
      .locator("img, canvas")
      .first()
      .waitFor()
      .catch(() => wrong.push("Photos does not show it"));
  },

  async "what is dragged goes where it is dragged"({
    page,
    base,
    game,
    wrong,
  }) {
    await logon(page, base + game.path);
    const drag = async (from, x, y) => {
      const box = await from.boundingBox();
      const at = [
        box.x + Math.min(box.width / 2, 40),
        box.y + Math.min(box.height / 2, 10),
      ];
      await page.mouse.move(...at);
      await page.mouse.down();
      await page.mouse.move(at[0] + x, at[1] + y, { steps: 8 });
      await page.mouse.up();
      await pause(page, 500);
    };
    const moved = async (what, element, x, y) => {
      const before = await element.boundingBox();
      await drag(element, x, y);
      const after = await element.boundingBox();
      if (
        Math.abs(after.x - before.x - x) > 12 ||
        Math.abs(after.y - before.y - y) > 12
      )
        wrong.push(
          `${what} went ${Math.round(after.x - before.x)},${Math.round(after.y - before.y)}, not ${x},${y}`,
        );
    };
    const window = win(page);
    const before = await window.boundingBox();
    await drag(window.locator(".title-bar"), 120, 60);
    const after = await window.boundingBox();
    if (
      Math.abs(after.x - before.x - 120) > 12 ||
      Math.abs(after.y - before.y - 60) > 12
    )
      wrong.push(`the window went ${after.x - before.x},${after.y - before.y}`);
    await window.locator('.title-bar button[aria-label^="Close"]').click();
    await moved("a gadget", page.locator(".ds-gadget").first(), -300, 120);
    await page
      .locator(".ds-dicon")
      .filter({ hasText: "Read Me" })
      .dragTo(page.locator(".ds-dicon").filter({ hasText: "Recycle Bin" }));
    await pause(page, 500);
    if (await page.locator(".ds-dicon").filter({ hasText: "Read Me" }).count())
      wrong.push("the file is not recycled");

    // A card of the deal that may go somewhere is found by the game itself: here the stock is turned and a card held.
    await open(page, "Solitaire");
    const card = win(page)
      .locator("[data-drag]")
      .filter({ visible: true })
      .last();
    const held = await card.boundingBox();
    await page.mouse.move(held.x + held.width / 2, held.y + 12);
    await page.mouse.down();
    await page.mouse.move(held.x + held.width / 2 - 200, held.y - 150, {
      steps: 8,
    });
    await pause(page, 300);
    const now = await win(page).innerHTML();
    await page.mouse.up();
    if (!/drag|lift/.test(now)) wrong.push("a held card does not follow");
  },

  async "the other button, the wheel and the menus"({
    page,
    base,
    game,
    wrong,
  }) {
    await logon(page, base + game.path);
    await win(page).locator('.title-bar button[aria-label^="Close"]').click();
    await page.mouse.click(600, 500, { button: "right" });
    await page
      .getByRole("menuitem", { name: "Personalize" })
      .waitFor()
      .catch(() => wrong.push("no menu on the desktop"));
    await page.keyboard.press("Escape");
    await open(page, "Paint");
    const canvas = win(page).locator("canvas").first();
    const box = await win(page).locator("canvas").last().boundingBox();
    await page.mouse.move(box.x + 50, box.y + 40);
    await pause(page, 300);
    // A pixel either way: the sheet may lie on half a one.
    const said = /(\d+), (\d+)px/.exec(
      await win(page).locator(".ds-paint-status").innerText(),
    );
    if (!said || Math.abs(said[1] - 50) > 1 || Math.abs(said[2] - 40) > 1)
      wrong.push(`the pointer's place is said as ${said?.[0]}`);
    const pixel = () =>
      canvas.evaluate((c) =>
        [...c.getContext("2d").getImageData(80, 40, 1, 1).data].join(),
      );
    // Colour 2 is what the other button draws with: red, so that it shows.
    await win(page)
      .locator('[aria-label="#ed1c24"]')
      .first()
      .click({ button: "right" });
    await page.mouse.move(box.x + 30, box.y + 40);
    await page.mouse.down({ button: "right" });
    await page.mouse.move(box.x + 160, box.y + 40, { steps: 8 });
    await page.mouse.up({ button: "right" });
    await pause(page, 400);
    if ((await pixel()) !== "237,28,36,255")
      wrong.push(`the other button drew ${await pixel()}`);
    await page.keyboard.press("Control+z");
    await pause(page, 400);
    if ((await pixel()) !== "255,255,255,255")
      wrong.push("Ctrl+Z does not take it back");
    await page.keyboard.press("Control+y");
    await pause(page, 400);
    await page.keyboard.press("Control+s");
    const field = page
      .locator(".ds-modal7 input, .ds-os-win--active [role=dialog] input")
      .first();
    await field.fill("Red");
    await field.press("Enter");
    await pause(page, 1000);
    await open(page, "Explorer");
    await win(page).getByText("Pictures", { exact: true }).first().click();
    await win(page).getByText(/^Red/).first().dblclick();
    const stage = page.locator(".ds-photos-stage");
    const picture = stage.locator("img");
    await picture.waitFor();
    await pause(page);
    const before = await picture.boundingBox();
    await stage.hover();
    for (let i = 0; i < 6; i++) await page.mouse.wheel(0, -100);
    await pause(page);
    const zoomed = await picture.boundingBox();
    if (!(zoomed.width > before.width * 1.5))
      wrong.push(`the wheel zoomed ${before.width} to ${zoomed.width}`);
    const at = await stage.boundingBox();
    await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
    await page.mouse.down();
    await page.mouse.move(at.x + at.width / 2 + 40, at.y + at.height / 2, {
      steps: 5,
    });
    await page.mouse.up();
    await pause(page);
    const panned = await picture.boundingBox();
    if (Math.abs(panned.x - zoomed.x - 40) > 6)
      wrong.push(`a drag panned ${panned.x - zoomed.x}, not 40`);
  },

  async "the keyboard alone"({ page, base, game, wrong }) {
    await page.goto(base + game.path);
    const password = page.locator("#ds-logon-pw");
    await password.waitFor();
    await pause(page);
    if (!(await password.evaluate((el) => el === document.activeElement)))
      wrong.push("the password box has no focus");
    await page.keyboard.press("Enter");
    await page.locator(DESK).first().waitFor();
    await pause(page);
    await page.keyboard.press("Control+Escape");
    await pause(page);
    await page.keyboard.type("calc");
    await page.keyboard.press("Enter");
    await win(page).locator(".ds-calc").waitFor();
    await pause(page);
    for (const key of ["7", "*", "6", "Enter"]) await page.keyboard.press(key);
    await pause(page);
    const shown = await win(page).innerText();
    if (!shown.includes("42"))
      wrong.push("the calculator does not add by keys");
    for (const key of [
      "Escape",
      "1",
      "2",
      ".",
      "5",
      "+",
      "3",
      "Enter",
      "*",
      "4",
      "Enter",
    ])
      await page.keyboard.press(key);
    await pause(page);
    const fast = await win(page).locator(".ds-calc-display").innerText();
    if (fast.trim() !== "62")
      wrong.push(
        `typed fast, the calculator says ${fast.replace(/\s+/g, " ")}, not 62`,
      );
    for (let i = 0; i < 40; i++) {
      await page.keyboard.press("Shift+Tab");
      if (
        await page.evaluate(() =>
          document.activeElement
            ?.getAttribute("aria-label")
            ?.startsWith("Close"),
        )
      )
        break;
    }
    const before = await page.locator(".ds-os-win").count();
    await page.keyboard.press("Enter");
    await pause(page);
    if ((await page.locator(".ds-os-win").count()) !== before - 1)
      wrong.push("Tab and Enter do not close a window");
    await open(page, "About");
    await page.keyboard.press("Enter");
    await pause(page);
    if (await page.locator(".ds-os-win[data-app=about]").count())
      wrong.push("Enter does not press OK");
  },

  async "by touch, at 390"({ page, base, game, wrong }) {
    const browser = page.context().browser();
    const context = await browser.newContext({
      viewport: { width: 390, height: 844 },
      hasTouch: true,
    });
    await context.addCookies(await page.context().cookies());
    const finger = await context.newPage();
    finger.on("pageerror", (error) => wrong.push(`script: ${error}`));
    finger.setDefaultTimeout(8000);
    await finger.goto(`${base}/privacy`);
    await finger.evaluate(() =>
      localStorage.setItem("rmh-cookie-consent", "essential"),
    );
    await finger.goto(base + game.path);
    await finger.locator(".ds-logon-go").tap();
    await finger.locator(DESK).first().waitFor();
    await pause(finger);
    for (const name of ["Calculator", "Minesweeper", "Solitaire", "Planner"]) {
      await open(finger, name, "tap");
      if (name === "Calculator") {
        await win(finger).getByRole("button", { name: "7", exact: true }).tap();
        if (!(await win(finger).innerText()).includes("7"))
          wrong.push("a tap does not press a key");
      }
      if (name === "Minesweeper") {
        const before = await win(finger).innerHTML();
        await win(finger).locator("[role=gridcell], .ds-ms-cell").nth(40).tap();
        await pause(finger);
        if ((await win(finger).innerHTML()) === before)
          wrong.push("a tap opens no square");
      }
      const over = await finger.evaluate(
        () => document.documentElement.scrollWidth - innerWidth,
      );
      if (over > 0) wrong.push(`${name}: ${over}px wider than the screen`);
      await win(finger).locator('.title-bar button[aria-label^="Close"]').tap();
      await pause(finger, 300);
    }
    await context.close();
  },
};
