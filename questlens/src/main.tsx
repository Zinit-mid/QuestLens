import React, { useEffect, useState, useRef } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Controller } from "./Controller";
import "./style.css";

const win = getCurrentWindow();
const tabs = {
  home: "QuestLens",
  controller: "Tay Cầm Việt",
  settings: "Cài đặt",
};
const actions = [
  "Chụp vùng nhiệm vụ",
  "Khoanh vùng tự do",
  "Ẩn hoặc hiện Overlay",
];
const keys = ["Q", "S", "H"];
const lens = (cmd: string, extra = {}) => invoke("lens", { cmd, ...extra });
function Settings() {
  const [masks, set] = useState<number[]>([]),
    [message, note] = useState(""),
    [issues, warn] = useState<string[]>([]);
  useEffect(() => {
    invoke<{ buttons: number[]; issues: string[] }>("lens", { cmd: "settings" })
      .then((v) => {
        set(v.buttons);
        warn(v.issues);
      })
      .catch((e) => note(String(e)));
  }, []);
  return (
    <>
      <h1>Cài đặt</h1>
      <section>
        <h2>Phím tắt và tay cầm</h2>
        <p>
          Chọn từ hai nút cho mỗi lệnh, hoặc bỏ chọn tất cả để tắt. Back tương
          ứng với Share trên tay cầm PlayStation.
        </p>
        {issues.map((x) => (
          <p key={x}>{x}</p>
        ))}
        {masks.map((mask, i) => (
          <div className="my-5" key={i}>
            <strong>Alt + {keys[i]}　</strong>
            {actions[i]}
            <div className="row mt-2">
              {[
                "X",
                "A",
                "B",
                "Y",
                "LB",
                "RB",
                "Back",
                "Start",
                "LS",
                "RS",
                "Guide",
                "↑",
                "→",
                "↓",
                "←",
              ].map((x, j) => (
                <button
                  className="chip"
                  key={j}
                  aria-pressed={!!(mask & (1 << j))}
                  onClick={() => {
                    set(masks.map((v, k) => (k === i ? v ^ (1 << j) : v)));
                    note("Chưa lưu");
                  }}
                >
                  {x}
                </button>
              ))}
            </div>
          </div>
        ))}
        <button
          className="primary"
          onClick={() =>
            lens("save", { buttons: masks })
              .then(() => note("Đã lưu tổ hợp nút"))
              .catch((e) => note(String(e)))
          }
        >
          Lưu tổ hợp
        </button>
        <p>{message}</p>
      </section>
    </>
  );
}
function Hub() {
  const [tab, select] = useState(
    new URLSearchParams(location.search).get("tab") || "home",
  );
  const [status, note] = useState("");
  useEffect(() => {
    const off = [
      listen<string>("navigate", (e) => select(e.payload)),
      listen<string>("lens-error", (e) => note(e.payload)),
    ];
    return () => off.forEach((p) => void p.then((f) => f()));
  }, []);
  return (
    <div className="flex h-screen">
      <aside className="flex flex-col gap-2 p-4 w-52 shrink-0">
        <strong className="text-xl my-6 px-3">◈　QuestLens</strong>
        {Object.entries(tabs).map(([id, name]) => (
          <button key={id} aria-pressed={tab === id} onClick={() => select(id)}>
            {name}
          </button>
        ))}
        <button
          className="mt-auto"
          onClick={() =>
            invoke("minimize_to_tray").catch((e) => note(String(e)))
          }
        >
          ↘　Thu vào khay
        </button>
      </aside>
      <main className="grow p-7 overflow-auto" key={tab}>
        <header className="flex justify-between mb-4">
          <small>TRUNG TÂM TRÒ CHƠI</small>
          <small>v0.2.0　•　THỬ NGHIỆM</small>
        </header>
        {tab === "home" ? (
          <>
            <section className="hero">
              <small>CHỤP MÀN HÌNH　/　DXGI</small>
              <h1>Crimson Desert</h1>
              <p>
                Thu Hub vào khay rồi dùng phím tắt trong game trên màn hình
                chính. Ảnh gần nhất chỉ được giữ trong bộ nhớ.
              </p>
            </section>
            <div className="grid grid-cols-3 gap-3 my-4">
              {actions.map((a, i) => (
                <button
                  className="panel"
                  key={a}
                  onClick={() =>
                    lens(["quick", "select", "toggle"][i]).catch((e) =>
                      note(String(e)),
                    )
                  }
                >
                  <small>ALT + {keys[i]}</small>
                  <div>{a}</div>
                </button>
              ))}
            </div>
            <button
              className="w-full panel"
              onClick={() => select("controller")}
            >
              <span className="float-right">→</span>Tay Cầm Việt
              <p>Chỉnh hồ sơ, gán nút và kiểm tra kết nối.</p>
            </button>
          </>
        ) : tab === "controller" ? (
          <Controller />
        ) : (
          <Settings />
        )}
        <p role="alert">{status}</p>
      </main>
    </div>
  );
}
function Overlay() {
  const selector = win.label === "selector";
  const [shot, set] = useState<{ image?: string; error?: string }>({});
  const origin = useRef<number[] | undefined>(undefined);
  const [box, draw] = useState<number[]>();
  const close = () => lens("close");
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") void close();
    };
    window.addEventListener("keydown", key);
    const refresh = () =>
      void invoke<typeof shot>("lens", { cmd: "preview" }).then((v) =>
        set(v || {}),
      );
    const off = listen("refresh", refresh);
    if (!selector) refresh();
    return () => {
      window.removeEventListener("keydown", key);
      void off.then((f) => f());
    };
  }, []);
  function rect(e: React.PointerEvent) {
    const [x, y] = origin.current!;
    const a = Math.max(0, Math.min(innerWidth, e.clientX)),
      b = Math.max(0, Math.min(innerHeight, e.clientY));
    return [Math.min(x, a), Math.min(y, b), Math.abs(x - a), Math.abs(y - b)];
  }
  if (selector)
    return (
      <div
        className="selectbox"
        onContextMenu={(e) => {
          e.preventDefault();
          void close();
        }}
        onPointerDown={(e) => {
          if (e.button === 0) {
            origin.current = [e.clientX, e.clientY];
            e.currentTarget.setPointerCapture(e.pointerId);
          }
        }}
        onPointerMove={(e) => {
          if (origin.current) draw(rect(e));
        }}
        onPointerUp={(e) => {
          if (!origin.current) return;
          const [x, y, w, h] = rect(e);
          origin.current = undefined;
          draw(undefined);
          if (w >= 5 && h >= 5)
            void lens("crop", {
              region: [
                x / innerWidth,
                y / innerHeight,
                w / innerWidth,
                h / innerHeight,
              ],
            });
        }}
      >
        {!box ? (
          <b>Kéo để chọn vùng chụp　·　Esc để hủy</b>
        ) : (
          <div
            style={{
              position: "absolute",
              left: box[0],
              top: box[1],
              width: box[2],
              height: box[3],
              border: "2px solid #75f6cb",
              boxShadow: "0 0 0 9999px #0007",
            }}
          />
        )}
      </div>
    );
  return (
    <section className="hud">
      <header className="row justify-between">
        <strong
          className="grow cursor-move"
          onMouseDown={() => win.startDragging()}
        >
          ◈　QuestLens
        </strong>
        <button onClick={close}>Đóng ×</button>
      </header>
      {shot.image ? (
        <img src={"data:image/png;base64," + shot.image} alt="Vùng vừa chụp" />
      ) : (
        <p>
          {shot.error ||
            "Alt + Q chụp nhanh vùng nhiệm vụ. Alt + S cho phép kéo chọn vùng."}
        </p>
      )}
      <footer>
        <button onClick={() => lens("quick")}>Alt + Q　Chụp nhanh</button>
        <button onClick={() => lens("select")}>Alt + S　Chọn vùng</button>
      </footer>
    </section>
  );
}
if (win.label !== "main") document.body.className = "overlay";
createRoot(document.getElementById("root")!).render(
  win.label === "main" ? <Hub /> : <Overlay />,
);
