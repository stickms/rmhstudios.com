/** What only a browser can say of VELUM 2099 (`testing/e2e/rust-games.mjs`): its canvas, its keys and its download. */
import { readFile } from "node:fs/promises";

const line = (page, name) => page.getByRole("button", { name });

/** Through the boot to the menu, and into a drive. */
async function drive(page, base, game) {
  await page.goto(base + game.path);
  await line(page, /SOLO DRIVE/).click({ timeout: 60_000 });
  await page.getByText("KM/H").waitFor();
}

export default {
  async "a drive begins, the car goes and the menu comes back"({
    page,
    base,
    game,
    wrong,
  }) {
    await drive(page, base, game);
    await page.keyboard.down("w");
    await page.waitForFunction(
      () => Number(document.querySelector(".nd-speed .v")?.textContent) > 20,
      null,
      {
        timeout: 60_000,
      },
    );
    await page.keyboard.up("w");
    // A picture: a city has many colours, a canvas with nothing on it one.
    const shot = await page.screenshot({
      clip: { x: 0, y: 200, width: 1000, height: 400 },
    });
    if (shot.length < 30_000)
      wrong.push(`the city is a picture of ${shot.length} bytes`);
    await page.keyboard.press("Escape");
    await line(page, /SOLO DRIVE/).waitFor();
  },

  async "a frame is captured and exported"({ page, base, game, wrong }) {
    await drive(page, base, game);
    await page.keyboard.press("c");
    await page.waitForTimeout(3000);
    await page.keyboard.press("Escape");
    const [download] = await Promise.all([
      page.waitForEvent("download", { timeout: 20_000 }),
      line(page, /EXPORT/).click(),
    ]);
    const zip = await readFile(await download.path());
    if (!/^neurodrive_data_\d+\.zip$/.test(download.suggestedFilename()))
      wrong.push(download.suggestedFilename());
    for (const part of [
      "manifest.json",
      "frames/frame_00000.jpg",
      "masks/mask_00000.png",
      '"steering_angle": 0',
    ])
      if (!zip.includes(part)) wrong.push(`the archive has no ${part}`);
    // The frame is a JPEG of something.
    const at = zip.indexOf(Buffer.from([0xff, 0xd8, 0xff]));
    if (at < 0 || zip.length < 4000)
      wrong.push(`no picture in ${zip.length} bytes`);
  },

  async "a cruise is begun and another car has its name"({
    page,
    base,
    game,
    wrong,
  }) {
    const room = {
      roomId: "ABCD",
      hostId: "me",
      players: [
        { id: "me", name: "Driver", colorIndex: 0, isHost: true, ready: true },
      ],
    };
    const sent = [];
    await page.routeWebSocket(/\/socket\//, (ws) => {
      const say = (name, data) => ws.send(`42${JSON.stringify([name, data])}`);
      ws.onMessage((message) => {
        const text = String(message);
        if (text.startsWith("40")) return ws.send('40{"sid":"me"}');
        if (!text.startsWith("42")) return;
        const [name] = JSON.parse(text.slice(text.indexOf("[")));
        sent.push(name);
        if (name === "velum:createLobby")
          say("velum:joined", { ...room, status: "WAITING" });
        if (name === "velum:startGame") say("velum:gameStarted", {});
        // Ahead of this car, which lines up in the first place.
        if (name === "velum:playerState")
          say("velum:playerState", {
            id: "b",
            name: "Nyx Vale",
            colorIndex: 1,
            x: -12.6,
            y: 0,
            z: -9,
            ry: 0,
          });
      });
      ws.send(
        '0{"sid":"e","upgrades":[],"pingInterval":25000,"pingTimeout":20000}',
      );
    });
    // A test server has no hub of its own: the page is told of one, which the router above answers.
    await page.route(`**${game.path}`, async (route) => {
      const answer = await route.fetch();
      const hub = JSON.stringify({ url: `${base}/`, protocol: "1" });
      await route.fulfill({
        response: answer,
        body: (await answer.text()).replace('"hub":null', `"hub":${hub}`),
      });
    });
    await page.goto(base + game.path);
    await line(page, /MULTIPLAYER/).click({ timeout: 60_000 });
    await line(page, /CREATE|创建/i).click();
    await line(page, /START/).click();
    await page.getByText("MULTIPLAYER LIVE").waitFor();
    await page.waitForTimeout(3000);
    if (!sent.includes("velum:playerState")) wrong.push("no state is sent");
    await page.screenshot({
      path: process.env.VELUM_SHOTS && `${process.env.VELUM_SHOTS}/cruise.png`,
    });
  },

  async "L lays the live stream over the picture"({ page, base, game, wrong }) {
    /** The server's answer, made once there is a page to draw it. */
    const magenta = [];
    let frames = 0;
    await page.routeWebSocket("ws://localhost:8765/ws", (ws) =>
      ws.onMessage((message) => {
        if (typeof message !== "string" && message.length > 1000) frames += 1;
        ws.send(magenta[0]);
      }),
    );
    await drive(page, base, game);
    magenta.push(
      Buffer.from(
        (
          await page.evaluate(() => {
            const canvas = Object.assign(document.createElement("canvas"), {
              width: 64,
              height: 64,
            });
            const pen = canvas.getContext("2d");
            pen.fillStyle = "#f0f";
            pen.fillRect(0, 0, 64, 64);
            return canvas.toDataURL("image/jpeg");
          })
        ).split(",")[1],
        "base64",
      ),
    );
    /** How red the ground under the car is, 0 to 255. */
    const red = async () => {
      const shot = await page.screenshot({
        clip: { x: 300, y: 620, width: 100, height: 40 },
      });
      return page.evaluate(async (data) => {
        // Not fetched from a `data:` address: the page's policy has something to say of that.
        const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
        const image = await createImageBitmap(
          new Blob([bytes], { type: "image/png" }),
        );
        const pen = new OffscreenCanvas(100, 40).getContext("2d");
        pen.drawImage(image, 0, 0);
        const pixels = pen.getImageData(0, 0, 100, 40).data;
        return (
          pixels.filter((_, i) => i % 4 === 0).reduce((a, b) => a + b, 0) / 4000
        );
      }, shot.toString("base64"));
    };
    const before = await red();
    await page.keyboard.press("l");
    await page.waitForTimeout(4000);
    const during = await red();
    await page.keyboard.press("l");
    await page.waitForTimeout(2000);
    const after = await red();
    if (frames < 2) wrong.push(`${frames} frames reached the server`);
    if (during - before < 60)
      wrong.push(`red went from ${before} to ${during}`);
    if (after - before > 20) wrong.push(`red stays at ${after} after L`);
  },

  async "the console keeps a setting"({ page, base, game }) {
    await page.goto(base + game.path);
    await line(page, /SETTINGS/).click({ timeout: 60_000 });
    await page.getByRole("textbox").fill("/fov 90");
    await page.keyboard.press("Enter");
    await page.getByText("fov = 90").waitFor();
    await page.reload();
    await line(page, /SETTINGS/).click({ timeout: 60_000 });
    await page.getByText(/fov \.+ 90/).waitFor();
  },
};
