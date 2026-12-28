import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
type Config = {
  profiles: { name: string; dead: number; map: number[] }[];
  index: number;
};
type ProfileData = { inputs: string[]; outputs: string[]; config: Config };
type Live = {
  devices: [string, string][];
  selected: string;
  pad?: {
    ready: boolean;
    sticks: number[];
    triggers: number[];
    down: boolean[];
    extra: boolean[];
    names: string[];
  };
  native: boolean;
  requested: boolean;
  active: boolean;
  diagnostic: string;
  message: string;
  profile: string;
  log: string[];
  test?: {
    counts: number[];
    released: boolean[];
    min: number[];
    max: number[];
  };
};
type Hid = {
  active: boolean;
  inverse: boolean;
  hidden: string[];
  apps: string[];
  found: [string, string][];
};

function Hide() {
  const [s, set] = useState<Hid>(),
    [msg, note] = useState(""),
    [busy, wait] = useState(false),
    [pending, setPending] = useState<{
      cmd: string;
      key: string;
      on: boolean;
      label: string;
    } | null>(null);
  async function exec(cmd: string, key = "", on = false) {
    setPending(null);
    wait(true);
    try {
      const v = await invoke<Hid>("hid", { cmd, key, on });
      set(v);
      note(v ? "" : "Đã yêu cầu cài đặt. Hãy kiểm tra thông báo Windows.");
    } catch (e) {
      note(String(e));
    } finally {
      wait(false);
    }
  }
  function change(cmd: string, key = "", on = false, label = "thay đổi HidHide") {
    if (cmd === "read") {
      void exec("read");
      return;
    }
    setPending({ cmd, key, on, label });
  }
  useEffect(() => {
    void exec("read");
  }, []);
  return (
    <fieldset disabled={busy}>
      <h2>HidHide</h2>
      <p>{msg}</p>
      {pending && (
        <div
          role="alert"
          style={{
            background: "#1b2c3b",
            border: "1px solid #598c96",
            borderRadius: 10,
            padding: 12,
            marginBottom: 12,
          }}
        >
          <p style={{ margin: "0 0 8px" }}>
            Áp dụng {pending.label} cho Windows? Thao tác này có thể ảnh hưởng
            đến tay cầm trong ứng dụng khác.
          </p>
          <div className="row" style={{ gap: 8 }}>
            <button
              type="button"
              className="primary"
              onClick={() => void exec(pending.cmd, pending.key, pending.on)}
            >
              Xác nhận áp dụng
            </button>
            <button type="button" onClick={() => setPending(null)}>
              Hủy
            </button>
          </div>
        </div>
      )}
      <button onClick={() => change("read")}>Kiểm tra lại</button>
      {!s ? (
        <button onClick={() => change("install", "", false, "cài trình điều khiển HidHide")}>
          Cài trình điều khiển
        </button>
      ) : (
        <>
          <button onClick={() => change("allow", "", false, "cho phép QuestLens")}>
            Cho phép QuestLens
          </button>
          <button onClick={() => change("add", "", false, "thêm ứng dụng vào HidHide")}>
            Thêm ứng dụng
          </button>
          <p>
            <label>
              <input
                type="checkbox"
                checked={s.active}
                onChange={() =>
                  change(
                    "active",
                    "",
                    !s.active,
                    !s.active ? "bật ẩn thiết bị" : "tắt ẩn thiết bị",
                  )
                }
              />{" "}
              Bật ẩn thiết bị
            </label>
            　
            <label>
              <input
                type="checkbox"
                checked={s.inverse}
                onChange={() =>
                  change(
                    "inverse",
                    "",
                    !s.inverse,
                    "đảo danh sách ứng dụng HidHide",
                  )
                }
              />{" "}
              Đảo danh sách ứng dụng
            </label>
          </p>
          {s.found.map(([id, name]) => (
            <label className="block my-3" key={id}>
              <input
                type="checkbox"
                checked={s.hidden.includes(id)}
                onChange={() =>
                  change(
                    "device",
                    id,
                    !s.hidden.includes(id),
                    `${!s.hidden.includes(id) ? "ẩn" : "bỏ ẩn"} ${name}`,
                  )
                }
              />{" "}
              Ẩn {name}
            </label>
          ))}
          {s.hidden
            .filter((id) => !s.found.some(([k]) => k === id))
            .map((id) => (
              <button
                key={id}
                onClick={() => change("device", id, false, `bỏ ẩn ${id}`)}
              >
                Bỏ ẩn · {id}
              </button>
            ))}
          {s.apps.map((path) => (
            <button
              key={path}
              onClick={() => change("remove", path, false, `gỡ ${path}`)}
            >
              ×　{path}
            </button>
          ))}
        </>
      )}
    </fieldset>
  );
}
export function Controller() {
  const [page, tab] = useState(0),
    [d, set] = useState<Live>(),
    [data, edit] = useState<ProfileData>(),
    [msg, note] = useState("");
  useEffect(() => {
    invoke<ProfileData>("pad", { cmd: "load" })
      .then(edit)
      .catch((e) => note(String(e)));
  }, []);
  useEffect(() => {
    let off = false,
      t: number;
    async function poll() {
      try {
        const r = await invoke<Live>("pad", { cmd: "status" });
        if (!off) set(r);
      } catch (e) {
        note(String(e));
      }
      if (!off)
        t = window.setTimeout(
          poll,
          document.hidden || page === 1 || page === 3
            ? 1000
            : page === 2
              ? 60
              : 180,
        );
    }
    void poll();
    return () => {
      off = true;
      clearTimeout(t);
    };
  }, [page]);
  const cfg = data?.config,
    p = cfg?.profiles[cfg.index],
    pad = d?.pad;
  const act = async (cmd: string, value?: unknown) => {
    try {
      const r = await invoke<Live>("pad", { cmd, data: value });
      if (r) set(r);
      note(cmd === "save" ? "Đã lưu và áp dụng hồ sơ." : "");
    } catch (e) {
      note(String(e));
    }
  };
  function dirty() {
    if (data) edit({ ...data });
    note("Chưa lưu thay đổi");
  }
  const names = [...(pad?.names || []), "L2", "R2", "Bàn rê"];
  const buttons = [...(pad?.down || []), ...(pad?.extra || [])];
  return (
    <>
      <div className="flex justify-between items-center">
        <h1>Tay Cầm Việt</h1>
        <small>{d?.devices.length || 0} THIẾT BỊ</small>
      </div>
      <nav>
        {["Thiết bị", "Hồ sơ", "Kiểm tra", "HidHide", "Nhật ký"].map((x, i) => (
          <button key={x} aria-pressed={page === i} onClick={() => tab(i)}>
            {x}
          </button>
        ))}
      </nav>
      {msg && <p role="status">{msg}</p>}
      <section>
        {(page === 0 || page === 2) && (
          <>
            <div className="row">
              <select
                aria-label="Chọn tay cầm"
                value={d?.selected || ""}
                disabled={!pad || d?.requested}
                onChange={(e) => act("select", e.target.value)}
              >
                {d?.devices.length ? (
                  d.devices.map(([id, name]) => (
                    <option key={id} value={id}>
                      {name}
                    </option>
                  ))
                ) : (
                  <option>Chưa có tay cầm</option>
                )}
              </select>
              <button onClick={() => act("scan")}>Quét lại</button>
            </div>
            {!pad ? (
              <p>
                {d?.diagnostic ||
                  "Kết nối tay cầm bằng USB, Bluetooth hoặc đầu thu, rồi nhấn một nút."}
              </p>
            ) : (
              <>
                <p>
                  {pad.ready ? "Đã nhận tín hiệu" : "Đang chờ tín hiệu"}　·　
                  {d?.profile}
                </p>
                <div className="row justify-evenly my-5">
                  {[0, 2].map((i) => (
                    <div key={i} className="text-center">
                      <div className="stick">
                        <i
                          style={{
                            left: 15 + pad.sticks[i] * 0.27 + "%",
                            top: 15 + pad.sticks[i + 1] * 0.27 + "%",
                          }}
                        />
                      </div>
                      {i ? "Phải" : "Trái"} · {pad.sticks[i]},{" "}
                      {pad.sticks[i + 1]}
                    </div>
                  ))}
                  <div>
                    {pad.triggers.map((v, i) => (
                      <div className="my-3" key={i}>
                        {i ? "R" : "L"}2　
                        <progress max="255" value={v} /> {v}
                      </div>
                    ))}
                  </div>
                </div>
                <div className="grid grid-cols-6 gap-2">
                  {buttons.map((on, i) => (
                    <div key={i} className={"key " + (on ? "on" : "")}>
                      {names[i]}
                      {page === 2 && d?.test && (
                        <div>
                          {d.test.counts[i]} {d.test.released[i] ? "✓" : ""}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
                {page === 2 ? (
                  <>
                    <button
                      className="primary mt-4"
                      onClick={() => act("test")}
                    >
                      Bắt đầu đo lại
                    </button>
                    {d?.test && (
                      <p>
                        Biên độ{" "}
                        {d.test.min
                          .map(
                            (v, i) =>
                              ["LX", "LY", "RX", "RY", "L2", "R2"][i] +
                              " " +
                              v +
                              "–" +
                              d.test!.max[i],
                          )
                          .join(" · ")}
                      </p>
                    )}
                  </>
                ) : d?.native ? (
                  <p>Đang dùng XInput trực tiếp.</p>
                ) : (
                  <button
                    className="primary mt-5"
                    disabled={!pad.ready && !d?.requested}
                    onClick={() => act("emulate")}
                  >
                    {d?.requested ? "Tắt" : "Bật"} giả lập Xbox 360
                  </button>
                )}
              </>
            )}
            <p>{d?.message}</p>
          </>
        )}
        {page === 1 && cfg && data && p && (
          <>
            <div className="row">
              <select
                aria-label="Hồ sơ"
                value={cfg.index}
                onChange={(e) => {
                  cfg.index = +e.target.value;
                  dirty();
                }}
              >
                {cfg.profiles.map((x, i) => (
                  <option value={i} key={i}>
                    {x.name}
                  </option>
                ))}
              </select>
              <button
                onClick={() => {
                  cfg.index =
                    cfg.profiles.push({
                      ...p,
                      map: [...p.map],
                      name: "Hồ sơ " + (cfg.profiles.length + 1),
                    }) - 1;
                  dirty();
                }}
              >
                Tạo bản sao
              </button>
              <button className="primary" onClick={() => act("save", cfg)}>
                Lưu và áp dụng
              </button>
            </div>
            <label className="row my-5">
              Tên hồ sơ
              <input
                maxLength={80}
                value={p.name}
                onChange={(e) => {
                  p.name = e.target.value;
                  dirty();
                }}
              />
            </label>
            <label className="row mb-5">
              Vùng chết cần analog
              <input
                type="range"
                min={0}
                max={40}
                value={p.dead}
                onChange={(e) => {
                  p.dead = +e.target.value;
                  dirty();
                }}
              />
              {p.dead}%
            </label>
            <div className="grid grid-cols-2 gap-x-8 gap-y-2">
              {data.inputs.map((x, i) => (
                <label className="row justify-between" key={i}>
                  {x}
                  <select
                    value={p.map[i]}
                    onChange={(e) => {
                      p.map[i] = +e.target.value;
                      dirty();
                    }}
                  >
                    {data.outputs.map((y, j) => (
                      <option key={j} value={j}>
                        {y}
                      </option>
                    ))}
                  </select>
                </label>
              ))}
            </div>
          </>
        )}
        {page === 3 && <Hide />}
        {page === 4 &&
          (d?.log.length
            ? d.log
                .slice()
                .reverse()
                .map((x, i) => <p key={i}>{x}</p>)
            : "Chưa có sự kiện.")}
      </section>
    </>
  );
}
