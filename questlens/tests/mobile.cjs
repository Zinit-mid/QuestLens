const assert = require("node:assert/strict");
const fs = require("node:fs");
const { chromium } = require("playwright");
const html = fs.readFileSync("dist/mobile.html", "utf8");
const origin = "http://127.0.0.1:41783";
const shot = {
  time: Date.now(),
  image:
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  topic: "Rương",
  area: "Everfrost",
  version: "1",
  items: [
    {
      id: { videoId: "123456789ab" },
      snippet: { title: "Crimson Desert chest trailer" },
    },
  ],
};
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_BIN || undefined,
  });
  try {
    for (const [width, path] of [
      [320, "/"],
      [390, "/index.html"],
      [820, "/legacy-link/"],
    ]) {
      const p = await browser.newPage({ viewport: { width, height: 840 } });
      p.setDefaultTimeout(4500);
      const errors = [];
      p.on("pageerror", (err) => errors.push(err.message));
      let data = { ...shot };
      const endpoint =
        path === "/legacy-link/" ? "/legacy-link/latest" : "/latest";
      const actionEndpoint =
        path === "/legacy-link/" ? "/legacy-link/action" : "/action";
      const actions = [];
      await p.route("**/*", (route) => {
        const url = new URL(route.request().url());
        if (url.origin !== origin) return route.abort();
        if (url.pathname === path)
          return route.fulfill({ body: html, contentType: "text/html" });
        if (url.pathname === actionEndpoint && route.request().method() === "POST") {
          actions.push(JSON.parse(route.request().postData() || "{}"));
          return route.fulfill({ json: { ok: true } });
        }
        if (url.pathname !== endpoint) return route.fulfill({ status: 404 });
        if (url.searchParams.get("v") === data.version)
          return route.fulfill({ status: 204 });
        return route.fulfill({ json: data });
      });
      await p.goto(origin + path);
      await p.waitForFunction(
        () => document.querySelector("#name").textContent === "Everfrost",
      );
      assert.equal(
        await p.locator("#matches a[href*='youtube.com']").count(),
        0,
      );
      data = { ...data, area: "Frostclaw Cave", version: "2" };
      await p.waitForFunction(
        () => document.querySelector("#name").textContent === "Frostclaw Cave",
      );
      assert.match(
        await p.locator("#matches a").first().getAttribute("href"),
        /605s/,
      );
      await p.locator("#edit").fill("Frozen Soul Cave");
      await p.locator("#find").click();
      assert.match(
        await p.locator("#matches a").first().getAttribute("href"),
        /566s/,
      );
      await p.locator("#analyze").click();
      await p.locator("#trans").click();
      await p.locator("#ask").fill("Đi lối nào?");
      await p.locator("#sendask").click();
      assert.equal(actions.length, 3);
      assert.equal(actions[0].cmd, "analyze");
      assert.equal(actions[1].cmd, "translate");
      assert.equal(actions[2].cmd, "ask");
      assert.equal(actions[2].question, "Đi lối nào?");
      assert(
        await p.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      );
      assert.deepEqual(errors, []);
      console.log("mobile", width, path, "PASS");
      await p.close();
    }
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
