const { chromium } = require("playwright"),
  assert = require("node:assert/strict");
(async () => {
  const b = await chromium.launch({
    executablePath: process.env.CHROME_BIN || undefined,
  });
  const server = await import("vite").then((vite) =>
    vite.preview({ preview: { host: "127.0.0.1", port: 0 } }),
  );
  const origin = server.resolvedUrls.local[0];
  try {
    for (const label of ["main", "selector", "hud"]) {
      const p = await b.newPage({ viewport: { width: 1024, height: 680 } });
      p.setDefaultTimeout(8000);
      const errors = [];
      p.on("pageerror", (e) => errors.push(e.message));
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
            if (op === "steam_action") {
              if (v.key === "repair" || v.key === "open") calls.push([op, v]);
              return v.key === "status"
                ? "Steam đang chạy"
                : v.key === "repair"
                  ? "Đã áp dụng DNS 208.67.222.222."
                  : v.key === "open"
                    ? "Đã gửi lệnh mở Store. Hãy kiểm tra trong Steam."
                    : "off";
            }
            if (op === "steam_check") {
              if (localStorage.getItem("steam_ok_dns")) {
                return [
                  { name: "Store", ok: false, msg: "TCP bị từ chối", ms: 2040 },
                  { name: "DNS Store", ok: false, msg: "Bị chuyển hướng (127.0.0.1, ::1)", ms: 1 },
                  { name: "OpenDNS", ok: true, msg: "HTTP 200", resolved: true, ip: "208.67.222.222", ms: 340 },
                ];
              }
              return [
                { name: "Store", ok: false, msg: "Reset kết nối (-101)", ms: 45 },
                { name: "Google", ok: false, msg: "Reset kết nối (-101)", resolved: true, ip: "8.8.8.8", ms: 90 },
              ];
            }
            if (v?.cmd !== "status") calls.push([op, v]);
            if (op === "lens" && ["background", "preview"].includes(v.cmd)) {
              const canvas = document.createElement("canvas");
              canvas.width = 360;
              canvas.height = 150;
              canvas.getContext("2d").fillText("Frostclaw Cave", 10, 20);
              return {
                image: canvas.toDataURL().split(",")[1],
                manual: true,
                region: [0, 0, 0.5, 0.5],
              };
            }
            if (op === "ai_key")
              return {
                active: 1,
                slots: [1, 2].map((id) => ({ id, hint: "demo", pause: 0 })),
              };
            if (op === "vision") {
              if (
                v.provider === "router" &&
                (v.slot === 1 || localStorage.getItem("exhaust"))
              )
                throw "QUOTA:429";
              return {
                choices: [
                  {
                    message: {
                      content:
                        "Hướng dẫn mẫu\nKIND: Rương\nTARGET: Frostclaw Cave",
                    },
                  },
                ],
              };
            }
            if (op === "read_text") {
              if (!v.image.startsWith("WEB:")) return "Frostclaw Cave";
              const req = JSON.parse(
                new TextDecoder().decode(
                  Uint8Array.from(atob(v.image.slice(4)), (x) =>
                    x.charCodeAt(0),
                  ),
                ),
              );
              if (req.cmd === "publish") window.shared = req.data;
              return JSON.stringify({
                url: "http://localhost/test",
                missing: true,
              });
            }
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
            if (op === "web_unlock") {
              window._web = window._web || {
                active: false,
                domains: [],
                all_sites: false,
                doh: "cloudflare",
                pac_url: "http://127.0.0.1:41784/proxy.pac",
                port: 41784,
              };
              if (v.cmd === "add") window._web.domains.push(v.domain);
              if (v.cmd === "remove")
                window._web.domains = window._web.domains.filter((x) => x !== v.domain);
              if (v.cmd === "start") window._web.active = true;
              if (v.cmd === "stop") window._web.active = false;
              if (v.cmd === "test")
                return {
                  ok: true,
                  host: v.domain,
                  ip: "93.184.216.34",
                  ms: 35,
                  msg: "Thông suốt! DoH + tách gói TLS thành công.",
                };
              return { ...window._web, domains: [...window._web.domains] };
            }
            if (op === "hid")
              return {
                apps: [],
                found: [],
                hidden: [],
                active: false,
                inverse: false,
              };
            if (op === "mf_list_games")
              return [
                {
                  id: "game-remnant-fta",
                  name: "Remnant: From the Ashes",
                  adapterId: "remnant_fta",
                  engine: "unreal_engine4",
                  installPath: "C:\\Games\\Remnant",
                  savePath: null,
                  detectedVersion: "UE4-Build-214",
                  lastSnapshotHash: "abc123",
                  updateStatus: "up_to_date",
                  createdAt: "2026-01-01T00:00:00Z",
                  updatedAt: "2026-01-01T00:00:00Z",
                },
              ];
            if (
              op === "mf_list_mods" ||
              op === "mf_list_loot_markers" ||
              op === "mf_list_backups" ||
              op === "mf_check_game_dependencies"
            )
              return [];
          },
        };
      }, label);
      await p.goto(origin);
      await p.evaluate(() =>
        localStorage.setItem("ql-web-token", "0".repeat(32)),
      );
      if (label === "main") {
        const click = (x) =>
          p.getByRole("button", { name: x, exact: true }).first().click();
        await click("Mod Game");
        await p.getByText("Remnant: From the Ashes").first().waitFor();
        assert.equal(await p.evaluate(() => document.body.scrollWidth), 1024);
        await click("Steam");
        await p.getByText("DNS đã trả IP nhưng Store vẫn lỗi.").waitFor();
        assert.equal(await p.getByText("Sửa và mở Store trong Steam").isVisible(), false);
        await p.evaluate(() => localStorage.setItem("steam_ok_dns", "1"));
        await click("Kiểm tra lại");
        await p.getByText("Bị chuyển hướng (127.0.0.1, ::1)").waitFor();
        await click("Sửa và mở Store trong Steam");
        await p.getByRole("alertdialog", { name: "Xác nhận áp dụng DNS" }).waitFor();
        await click("Xác nhận áp dụng DNS");
        await p.waitForFunction(() =>
          calls.some(([op, v]) => op === "steam_action" && v.key === "repair" && v.arg === "208.67.222.222"),
        );
        await click("Thử lại và mở Store");
        await p.waitForFunction(() =>
          calls.some(([op, v]) => op === "steam_action" && v.key === "open"),
        );
        await p.evaluate(() => localStorage.removeItem("steam_ok_dns"));
        await click("Truy cập Web");
        await p.getByLabel("Tên miền cần mở khóa").fill("test-site.org");
        await click("+ Thêm");
        await p.getByText("test-site.org", { exact: true }).waitFor();
        await click("Bật mở khóa Web");
        await p.getByText("● Đang bật mở khóa Web").waitFor();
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
        await p.getByText("Tìm bằng ảnh", { exact: true }).click();
        await p.waitForFunction(() => window.shared?.area === "Frostclaw Cave");
        assert.equal(await p.evaluate(() => window.shared.topic), "Rương");
        assert.deepEqual(
          await p.evaluate(() =>
            calls.filter(([op]) => op === "vision").map(([, v]) => v.slot),
          ),
          [1, 2],
        );
        await p.getByText("Quay lại", { exact: true }).click();
        await p.getByText("Đọc chữ", { exact: true }).click();
        await p.waitForFunction(
          () => document.querySelector("textarea")?.value === "Frostclaw Cave",
        );
        await p.evaluate(() => {
          localStorage.setItem("exhaust", "1");
          localStorage.setItem("ql5.router.order", "ollama");
          localStorage.setItem("ql5.remember", "0");
        });
        await p.reload();
        await p.getByText("Tìm bằng ảnh", { exact: true }).click();
        await p.waitForFunction(() => window.shared?.area === "Frostclaw Cave");
        assert.deepEqual(
          await p.evaluate(() =>
            calls.filter(([op]) => op === "vision").map(([, v]) => v.provider),
          ),
          ["router", "router", "ollama"],
        );
        await p.evaluate(() => localStorage.setItem("ql5.provider", "openai"));
        await p.reload();
        await p.getByText("Tìm bằng ảnh", { exact: true }).click();
        await p
          .getByText("Xác nhận chi phí và bấm Gửi ảnh để tiếp tục.", {
            exact: true,
          })
          .waitFor();
        assert.equal(
          await p.evaluate(() => calls.some(([op]) => op === "vision")),
          false,
        );
        await p.getByText("Quay lại", { exact: true }).click();
        await p.getByText("Đóng ×").click();
      }
      assert.deepEqual(errors, []);
      console.log(label, "PASS");
    }
  } finally {
    server.httpServer.close();
    await b.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
