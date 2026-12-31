/** What only a browser can say of the calculator (`testing/e2e/rust-games.mjs`). The model's answers are stood in for. */

const stream = (page, path, events) =>
  page.route(`**${path}`, (route) =>
    route.fulfill({
      status: 200,
      contentType: "text/event-stream",
      body: events
        .map((event) => `data: ${JSON.stringify(event)}\n\n`)
        .join(""),
    }),
  );

const GRAPH = {
  view: { xMin: -6, xMax: 6, yMin: -1.5, yMax: 1.5 },
  xTicks: [-6, -3, 0, 3, 6],
  yTicks: [-1, 0, 1],
  series: [
    {
      expression: "sin(x)",
      points: Array.from({ length: 121 }, (_, i) => [
        -6 + i / 10,
        Math.sin(-6 + i / 10),
      ]),
    },
  ],
  notes: "One period and a bit on each side.",
};

const key = (page, name) => page.getByRole("button", { name, exact: true });

export default {
  async "a sum at the caret, answered in pieces"({
    page,
    started,
    base,
    game,
    wrong,
  }) {
    await stream(page, "/api/rmhcalculator/compute", [
      { type: "thinking", text: "First row.\n\nSecond row, with π." },
      {
        type: "result",
        data: { result: "0.15", exact: "3/20", steps: ["Divide by 100"] },
      },
      { type: "done" },
    ]);
    await page.goto(base + game.path);
    await started(page);
    const field = page.locator("#rmhcalc-expr");
    await field.fill("12");
    await field.press("ArrowLeft");
    await key(page, "3").click();
    await key(page, "4").click();
    if ((await field.inputValue()) !== "1342")
      wrong.push(`typed at the caret: ${await field.inputValue()}`);
    if (
      !(await field.evaluate(
        (el) => el === document.activeElement && el.selectionStart === 3,
      ))
    )
      wrong.push("a press does not leave the caret after what it typed");
    // A character typed while a key has the keyboard goes to the field.
    await key(page, "5").focus();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("9");
    if (!(await field.inputValue()).includes("9"))
      wrong.push("typing on the keypad is lost");
    await field.fill("15%");
    await field.press("Enter");
    await page.locator(".rmhcalc-readout__num", { hasText: "0.15" }).waitFor();
    await page
      .locator(".rmhcalc-tape__row")
      .filter({ hasText: "Second row, with π." })
      .first()
      .waitFor({ state: "attached" });
    if (!(await page.locator(".rmhcalc-readout__exact math mfrac").count()))
      wrong.push("the exact form is not typeset");
    await key(page, "All clear").click();
    if ((await field.inputValue()) !== "") wrong.push("AC leaves the field");
    await field.press("Control+z");
    if ((await field.inputValue()) !== "15%")
      wrong.push(`undo after AC gives ${await field.inputValue()}`);
    await page.getByRole("radio", { name: "Chat" }).first().click();
    const model = await page.evaluate(() =>
      localStorage.getItem("rmhcalc:model"),
    );
    if (model !== "chat") wrong.push(`the model is kept as ${model}`);
  },

  async "a graph is plotted, read, saved and opened again"({
    page,
    started,
    base,
    game,
    wrong,
  }) {
    let asked = 0;
    await page.route("**/api/rmhcalculator/graph", (route) => {
      asked += 1;
      return route.fulfill({
        status: 200,
        contentType: "text/event-stream",
        body: `data: ${JSON.stringify({ type: "graph", data: GRAPH })}\n\ndata: {"type":"done"}\n\n`,
      });
    });
    await page.goto(`${base}${game.path}?tab=graph&f=sin(x)&min=-6&max=6`);
    await started(page);
    await page.getByText("This graph was shared with you").waitFor();
    if (asked) wrong.push("a link plotted by itself");
    await page.getByRole("button", { name: "Plot", exact: true }).click();
    const area = page.locator(".rmhcalc-plot__area");
    await area.waitFor();
    await page.waitForTimeout(300);
    const [box, viewBox] = await Promise.all([
      area.boundingBox(),
      page.locator(".rmhcalc-plot__svg").getAttribute("viewBox"),
    ]);
    if (Math.abs(Number(viewBox.split(" ")[2]) - box.width) > 2)
      wrong.push(`the drawing is ${viewBox} in ${box.width}`);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page
      .locator(".rmhcalc-reticle[data-shown]")
      .waitFor({ state: "attached" });
    await page.mouse.move(1, 1);
    await area.focus();
    await page.keyboard.press("End");
    await page
      .locator("[role=status]", { hasText: "y1 at x 6" })
      .waitFor({ state: "attached" });

    const name = `e2e ${Date.now()}`;
    await page.getByRole("button", { name: "Save graph" }).click();
    await page.getByRole("dialog").getByRole("textbox").fill(name);
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: `Open ${name}` }).waitFor();
    await page.reload();
    await started(page);
    await page.getByRole("tab", { name: "Graphing" }).click();
    await page.getByRole("button", { name: `Open ${name}` }).click();
    await page.locator(".rmhcalc-plot__svg").waitFor();
    if (asked !== 1)
      wrong.push(`opening a saved graph asked the model (${asked})`);
    await page.getByRole("button", { name: `Delete ${name}` }).click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Delete" })
      .click();
    await page
      .getByRole("button", { name: `Open ${name}` })
      .waitFor({ state: "detached" });
  },

  async "a notebook computes, saves and is deleted"({
    page,
    started,
    base,
    game,
    wrong,
  }) {
    await page.goto(base + game.path);
    await started(page);
    await page.getByRole("tab", { name: "Notebook" }).click();
    await page.getByRole("button", { name: "New", exact: true }).click();
    const editor = page.getByRole("textbox", { name: "Notebook lines" });
    await editor.fill("rent = $1,450 / 3\nrent * 12\n5 ft in cm\n1/0");
    for (const value of ["$483.33", "$5,800.00", "152.4 cm"])
      await page.locator(".rmhcalc-nb__value", { hasText: value }).waitFor();
    await page
      .locator(".rmhcalc-nb__status", { hasText: "Division by zero" })
      .waitFor();
    const name = `e2e ${Date.now()}`;
    await page.getByRole("textbox", { name: "Notebook title" }).fill(name);
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await page.getByText("Notebook saved").waitFor();
    await page.reload();
    await started(page);
    await page.getByRole("tab", { name: "Notebook" }).click();
    await page
      .getByRole("combobox", { name: "Choose a notebook" })
      .selectOption({ label: name });
    if (!(await editor.inputValue()).startsWith("rent = "))
      wrong.push(`the notebook reads ${await editor.inputValue()}`);
    await page.getByRole("button", { name: "Delete notebook" }).click();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "Delete notebook" })
      .click();
    await page.waitForTimeout(800);
    if (await page.locator("option", { hasText: name }).count())
      wrong.push("the notebook is still listed");
  },
};
