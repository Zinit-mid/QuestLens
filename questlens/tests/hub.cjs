const { chromium } = require("playwright"),
  assert = require("node:assert/strict");
(async () => {
  const b = await chromium.launch({
    executablePath: process.env.CHROME_BIN || undefined,
  });
  try {
    for (const label of ["main", "selector", "hud"]) {
      const p = await b.newPage({ viewport: { width: 1024, height: 680 } });
      p.setDefaultTimeout(3000);
      p.on("pageerror", (e) => console.log(e));
      await p.addInitScript((label) => {
        const inputs =
          "Vuông Chéo Tròn Tam-giác L1 R1 Share Options L3 R3 PS Lên Phải Xuống Trái".split(
            " ",
          );
        window.calls = [];
        window.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label }, currentWebview: { label } },
          transformCallback: () => 1,
          invoke: async (op, v) => {
            if (v?.cmd !== "status") calls.push([op, v]);
            if (op === "pad") {
              if (v.cmd === "load")
                return {
                  inputs,
                  outputs: [...inputs, "Tắt"],
                  config: {
                    profiles: [
                      {
                        name: "Mặc định",
                        map: inputs.map((_, i) => i),
                        dead: 8,
                      },
                    ],
                    index: 0,
                  },
                };
              return {
                devices: [["123", "USB"]],
                selected: "123",
                profile: "Mặc định",
                log: ["Kết nối"],
                pad: {
                  names: inputs,
                  down: inputs.map((_, i) => i === 2),
                  extra: [false, false, false],
                  sticks: [128, 128, 128, 128],
                  triggers: [12, 88],
                  ready: true,
                },
              };
            }
            if (op === "lens" && v.cmd === "settings")
              return { buttons: [112, 0, 176], issues: [] };
            if (op === "hid")
              return {
                apps: [],
                found: [],
                hidden: [],
                active: false,
                inverse: false,
              };
          },
        };
      }, label);
      await p.goto("http://localhost:5178");
      if (label === "main") {
        const click = (x) =>
          p.getByRole("button", { name: x, exact: true }).first().click();
        await click("Tay Cầm Việt");
        await p
          .getByText("USB", { exact: true })
          .waitFor({ state: "attached" });
        await click("Hồ sơ");
        await click("Tạo bản sao");
        await p.locator("input:not([type])").fill("Crimson");
        await p.locator("select").nth(1).selectOption("15");
        await click("Lưu và áp dụng");
        const saved = await p.evaluate(
          () => calls.find(([k, v]) => v?.cmd === "save")[1].data,
        );
        assert.equal(saved.profiles[1].map[0], 15);
        assert.equal(saved.profiles[0].map[0], 0);
        await click("Kiểm tra");
        await click("Bắt đầu đo lại");
        await click("HidHide");
        await click("Nhật ký");
        await click("Cài đặt");
        await click("Lưu tổ hợp");
        assert.equal(await p.evaluate(() => document.body.scrollWidth), 1024);
      } else if (label === "selector") {
        await p.locator(".selectbox").waitFor();
        await p.mouse.move(512, 340);
        await p.mouse.down();
        await p.mouse.move(256, 170);
        await p.mouse.up();
        assert.deepEqual(
          await p.evaluate(
            () => calls.find(([k, v]) => v?.cmd === "crop")[1].region,
          ),
          [0.25, 0.25, 0.25, 0.25],
        );
      } else {
        await p.getByText("Đóng ×").click();
      }
      console.log(label, "PASS");
    }
  } finally {
    await b.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
