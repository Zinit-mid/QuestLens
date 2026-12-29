import { Steam } from "./Steam";
import { WebUnlock } from "./WebUnlock";
import React, { useEffect, useState, useRef } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Controller } from "./Controller";
import { ModGameTab } from "./modgame/ModGameTab";
import "./style.css";
import { Guide, Panel } from "./Guide";
import { AiSettings } from "./AiSettings";
type Shot = {
  image?: string;
  error?: string;
  manual?: boolean;
  region?: number[];
  game?: string;
  auto?: string;
  answer?: string;
  time?: number;
  seq?: number;
};

const win = getCurrentWindow();
const tabs = {
  home: "QuestLens",
  modgame: "Mod Game",
  controller: "Tay Cầm Việt",
  steam: "Steam",
  web: "Truy cập Web",
  settings: "Cài đặt",
};
const actions = [
  "Chụp vùng game",
  "Khoanh vùng tự do",
  "Ẩn hoặc hiện Overlay",
  "Dịch nhanh phụ đề",
];
const keys = ["Q", "S", "H", "T"];
const lens = (cmd: string, extra = {}) => invoke("lens", { cmd, ...extra });
function Settings() {
  const [masks, set] = useState<number[]>([]),
    [message, note] = useState(""),
    [issues, warn] = useState<string[]>([]);
  useEffect(() => {
    invoke<{ buttons: number[]; issues: string[] }>("lens", { cmd: "settings" })
      .then((v) => {
        const b = [...v.buttons];
        while (b.length < 4) b.push(0);
        set(b.slice(0, 4));
        warn(v.issues);
      })
      .catch((e) => note(String(e)));
  }, []);
  return (
    <>
      <h1>Cài đặt</h1>
      <section className="mb-4">
        <h2>{"Trợ lý AI"}</h2>
        <p>
          {
            "Chọn nhà cung cấp cho Chia sẻ. Bạn có thể lưu khóa bằng tài khoản Windows hoặc chỉ giữ trong phiên."
          }
        </p>
        <AiSettings />
      </section>
      <section>
        <h2>{"Vùng nhiệm vụ & phụ đề"}</h2>
        <p>
          {
            "Alt + Q chụp vùng nhiệm vụ (mặc định góc dưới trái). Alt + T chụp vùng phụ đề (mặc định giữa dưới) và dịch thẳng sang tiếng Việt. Dùng Alt + S để khoanh vùng mới rồi lưu cho Alt + Q hoặc Alt + T."
          }
        </p>
        <div className="row my-3">
          <button
            className="chip"
            onClick={() =>
              lens("reset_region")
                .then(() => note("Đã đặt lại vùng Alt + Q."))
                .catch((C) => note(String(C)))
            }
          >
            {"Đặt lại vùng Alt + Q"}
          </button>
          <button
            className="chip"
            onClick={() =>
              lens("reset_subtitle_region")
                .then(() => note("Đã đặt lại vùng phụ đề Alt + T."))
                .catch((C) => note(String(C)))
            }
          >
            {"Đặt lại vùng Alt + T"}
          </button>
        </div>
        <div role="status">{message}</div>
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
      </section>
    </>
  );
}
function Hub() {
  const [tab, select] = useState(
    new URLSearchParams(location.search).get("tab") || "home",
  );
  const [status, note] = useState("");
  const [game, setGame] = useState(() => localStorage.getItem("ql-game") || "");
  const [silentMobile, setSilentMobile] = useState(
    () => localStorage.getItem("ql-silent-mobile") !== "0",
  );
  const syncPrefs = (patch: Record<string, unknown>) =>
    void invoke("ai_prefs", { prefs: patch }).catch(() => {});
  useEffect(() => {
    syncPrefs({ game: game.trim(), silent_mobile: silentMobile });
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
        <Updater />
        {tab === "home" ? (
          <>
            <section className="hero">
              <small>TRỢ LÝ CHƠI GAME　/　DXGI + AI</small>
              <h1>{game.trim() || "Mọi game PC"}</h1>
              <p>
                Alt + Q chụp vùng nhiệm vụ, Alt + T dịch nhanh phụ đề, Alt + S
                khoanh vùng tự do. Ảnh được gửi thẳng sang điện thoại/iPad để
                hỏi đáp và tra cứu mà không hiện khung đè lên game (nhấn Alt + H
                nếu muốn mở khung trên PC).
              </p>
              <div className="row mt-3">
                <input
                  aria-label="Game đang chơi"
                  value={game}
                  maxLength={80}
                  onChange={(e) => {
                    const val = e.target.value;
                    setGame(val);
                    localStorage.setItem("ql-game", val.trim());
                    syncPrefs({ game: val.trim() });
                  }}
                  placeholder="Tên game đang chơi (để trống để tự nhận diện)"
                  style={{ flex: 1, minWidth: 220 }}
                />
                {game && (
                  <button
                    className="chip"
                    onClick={() => {
                      setGame("");
                      localStorage.removeItem("ql-game");
                      syncPrefs({ game: "" });
                    }}
                  >
                    Tự nhận diện
                  </button>
                )}
              </div>
              <label className="row mt-3" style={{ gap: 8, cursor: "pointer" }}>
                <input
                  type="checkbox"
                  checked={silentMobile}
                  onChange={(e) => {
                    const on = e.target.checked;
                    setSilentMobile(on);
                    localStorage.setItem("ql-silent-mobile", on ? "1" : "0");
                    syncPrefs({ silent_mobile: on });
                  }}
                />
                <span>
                  Gửi thẳng sang điện thoại / iPad (không hiện khung QuestLens
                  đè lên game sau khi chụp)
                </span>
              </label>
            </section>
            <Panel />
            <div className="grid grid-cols-2 gap-3 my-4">
              {actions.map((a, i) => (
                <button
                  className="panel"
                  key={a}
                  onClick={() =>
                    lens(["quick", "select", "toggle", "translate"][i]).catch(
                      (e) => note(String(e)),
                    )
                  }
                >
                  <small>ALT + {keys[i]}</small>
                  <div>{a}</div>
                </button>
              ))}
            </div>
            <div className="grid grid-cols-2 gap-3">
              <button
                className="w-full panel"
                onClick={() => select("modgame")}
              >
                <span className="float-right">→</span>Mod Game
                <p>Tạo & quản lý mod Remnant, Crimson Desert.</p>
              </button>
              <button
                className="w-full panel"
                onClick={() => select("controller")}
              >
                <span className="float-right">→</span>Tay Cầm Việt
                <p>Chỉnh hồ sơ, gán nút và kiểm tra kết nối.</p>
              </button>
            </div>
          </>
        ) : tab === "modgame" ? (
          <ModGameTab />
        ) : tab === "steam" ? (
          <Steam />
        ) : tab === "web" ? (
          <WebUnlock />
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
  const [shots, setShots] = useState<Shot[]>([]);
  const [idx, setIdx] = useState(0);
  const shot = shots[idx] || {};
  const origin = useRef<number[] | undefined>(undefined);
  const [box, draw] = useState<number[]>();
  const seqRef = useRef(0);
  const close = () => lens("close");
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") void close();
    };
    window.addEventListener("keydown", key);
    const refresh = () =>
      void invoke<Shot>("lens", {
        cmd: selector ? "background" : "preview",
      }).then((v) => {
        seqRef.current += 1;
        const next: Shot = { ...v, seq: seqRef.current, time: Date.now() };
        if (selector) {
          setShots([next]);
          setIdx(0);
        } else {
          setShots((prev) => [next, ...prev].slice(0, 15));
          setIdx(0);
        }
      });
    const off = listen("refresh", refresh);
    refresh();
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
          if (shot.image && e.button === 0) {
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
        {shot.image && (
          <img
            draggable={false}
            alt=""
            style={{
              position: "absolute",
              inset: 0,
              width: "100%",
              height: "100%",
              pointerEvents: "none",
            }}
            src={"data:image/png;base64," + shot.image}
          />
        )}
        {!box ? (
          <b style={{ position: "relative" }}>
            {shot.image
              ? "Kéo để chọn vùng chụp　·　Esc để hủy"
              : "Đang tải ảnh…　·　Esc để hủy"}
          </b>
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
          ◈　QuestLens{shot.game ? " · " + shot.game : ""}
        </strong>
        {shots.length > 1 && (
          <select
            aria-label="Lịch sử chụp"
            value={idx}
            onChange={(e) => setIdx(+e.target.value)}
            style={{
              background: "#0c1b29",
              color: "#aef7df",
              border: "1px solid #2b4c63",
              borderRadius: 6,
              padding: "2px 6px",
              fontSize: 12,
            }}
          >
            {shots.map((s, i) => (
              <option key={s.seq || i} value={i}>
                {i === 0 ? "Mới nhất" : `Ảnh #${shots.length - i}`}
                {s.time
                  ? " · " +
                    new Date(s.time).toLocaleTimeString("vi-VN", {
                      hour: "2-digit",
                      minute: "2-digit",
                      second: "2-digit",
                    })
                  : ""}
              </option>
            ))}
          </select>
        )}
        <button onClick={close}>Đóng ×</button>
      </header>
      {shot.image ? (
        <img src={"data:image/png;base64," + shot.image} alt="Vùng vừa chụp" />
      ) : (
        <p>
          {shot.error ||
            "Alt + Q chụp nhanh vùng nhiệm vụ. Alt + T dịch nhanh phụ đề. Alt + S kéo chọn vùng."}
        </p>
      )}
      {shot.image && (
        <CaptureActions
          image={shot.image}
          manual={shot.manual}
          region={shot.region}
          game={shot.game}
          autoAction={idx === 0 ? shot.auto : ""}
          initialAnswer={shot.answer}
          onAnswer={(ans) => {
            const seq = shot.seq;
            setShots((prev) =>
              prev.map((s) => (s.seq === seq ? { ...s, answer: ans } : s)),
            );
          }}
          key={shot.seq}
        />
      )}
      <footer>
        <button onClick={() => lens("quick")}>Alt + Q　Chụp</button>
        <button onClick={() => lens("translate")}>Alt + T　Dịch nhanh</button>
        <button onClick={() => lens("select")}>Alt + S　Chọn vùng</button>
      </footer>
    </section>
  );
}
if (win.label !== "main") document.body.className = "overlay";
createRoot(document.getElementById("root")!).render(
  win.label === "main" ? <Hub /> : <Overlay />,
);

function Updater() {
  const [version, setVersion] = React.useState(""),
    [message, note] = React.useState(""),
    [busy, setBusy] = React.useState(false),
    check = async () => {
      setBusy(true);
      note(
        version
          ? "Đang tải và kiểm tra gói cập nhật…"
          : "Đang kiểm tra GitHub…",
      );
      try {
        const reply = await invoke<string>("update", {
          want: version,
        });
        if (reply === "restart") {
          note("Đang khởi động lại QuestLens…");
          return;
        }
        if (reply === "current") {
          note("Bạn đang dùng phiên bản mới nhất.");
          setVersion("");
        } else if (/^\d+\.\d+\.\d+$/.test(reply)) {
          setVersion(reply);
          note(
            "Có bản mới v" +
              reply +
              ". Hãy lưu hồ sơ tay cầm trước khi cài. Ứng dụng sẽ tự khởi động lại.",
          );
        } else throw Error("Phản hồi không hợp lệ.");
      } catch (reply) {
        setVersion("");
        note("Không thể cập nhật. " + String(reply));
      }
      setBusy(false);
    };
  return (
    <div className="updates">
      <div>
        <small>{"QUESTLENS　v0.6.1"}</small>
        <button disabled={busy} onClick={check}>
          {busy
            ? "Đang xử lý…"
            : version
              ? "Cài v" + version + " và mở lại"
              : "Kiểm tra cập nhật"}
        </button>
      </div>
      {message && (
        <div role="status">
          <span>{message}</span>
          {!busy && (
            <button
              onClick={() => {
                setVersion("");
                note("");
              }}
            >
              {version ? "Để sau" : "Đóng"}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
function CaptureActions({
  image,
  region,
  manual,
  game,
  autoAction,
  initialAnswer,
  onAnswer,
}: {
  image: string;
  region?: number[];
  manual?: boolean;
  game?: string;
  autoAction?: string;
  initialAnswer?: string;
  onAnswer?: (answer: string) => void;
}) {
  const [status, note] = React.useState(""),
    [busy, setBusy] = React.useState(false),
    [text, setText] = React.useState("");
  async function readText() {
    setBusy(true);
    note("Đang đọc chữ trên máy…");
    setText("");
    try {
      const source = new Image();
      source.src = "data:image/png;base64," + image;
      await source.decode();
      let bestText = "",
        best = -Infinity,
        success = false,
        err;
      // Try high contrast, sharpened luminance, then the unfiltered frame.
      for (let pass = 0; pass < 3; pass++) {
        const canvas = document.createElement("canvas"),
          scale = Math.min(
            pass === 0 ? 2 : 3,
            3000 / Math.max(source.width, source.height),
          );
        canvas.width = Math.max(1, Math.round(source.width * scale));
        canvas.height = Math.max(1, Math.round(source.height * scale));
        const ctx = canvas.getContext("2d", {
          willReadFrequently: true,
        })!;
        ctx.imageSmoothingQuality = "high";
        if (pass === 0) ctx.filter = "grayscale(1) contrast(185%) invert(100%)";
        ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
        if (pass === 1) {
          const pixels = ctx.getImageData(0, 0, canvas.width, canvas.height),
            a = pixels.data;
          const gray = new Uint8Array(a.length / 4);
          for (let i = 0; i < a.length; i += 4)
            gray[i / 4] = (a[i] * 3 + a[i + 1] * 6 + a[i + 2]) / 10;
          for (let i = canvas.width; i < gray.length - canvas.width; i++) {
            const v = gray[i],
              blur =
                (gray[i - 1] +
                  gray[i + 1] +
                  gray[i - canvas.width] +
                  gray[i + canvas.width]) /
                4;
            a[i * 4] =
              a[i * 4 + 1] =
              a[i * 4 + 2] =
                255 - (v + 1.4 * (v - blur) - 115) * 3;
          }
          ctx.putImageData(pixels, 0, 0);
        }
        try {
          const candidate = (
            await invoke<string>("read_text", {
              image: canvas.toDataURL().split(",")[1],
            })
          ).trim();
          success = true;
          const words = candidate.match(/[a-zA-ZÀ-ỹ]{3,}/g) || [];
          const score =
            words.reduce((sum, word) => sum + Math.min(9, word.length), 0) +
            (/\b(cave|grotto|everfrost|duskwood|quest|cavern)\b/i.test(
              candidate,
            )
              ? 22
              : 0) -
            2 * (candidate.match(/[^a-zA-ZÀ-ỹ0-9\s.,:!?'-]/g) || []).length;
          if (candidate && score > best) {
            bestText = candidate;
            best = score;
          }
          if (score >= 28 && words.length >= 3) break;
        } catch (e) {
          err = e;
        }
      }
      if (!success) throw err;
      setText(bestText);
      note(
        bestText
          ? ""
          : "Chưa thấy chữ. Thử Alt + S và khoanh sát dòng nhiệm vụ.",
      );
      return bestText;
    } catch (y) {
      note(String(y));
      return "";
    } finally {
      setBusy(false);
    }
  }
  return (
    <React.Fragment>
      <div
        className="readbuttons"
        style={{
          flexWrap: "wrap",
          gap: 4,
        }}
      >
        <button disabled={busy} onClick={readText}>
          {"Đọc chữ"}
        </button>
        <Guide
          image={image}
          text={text}
          read={readText}
          game={game}
          autoAction={autoAction}
          initialAnswer={initialAnswer}
          onAnswer={onAnswer}
        />
        {manual && region && (
          <>
            <button
              disabled={busy}
              onClick={() =>
                lens("pin", {
                  region,
                })
                  .then(() => note("Đã lưu vùng cho Alt + Q và tay cầm."))
                  .catch((y) => note(String(y)))
              }
            >
              {"Lưu cho Alt + Q"}
            </button>
            <button
              disabled={busy}
              onClick={() =>
                lens("pin_subtitle", {
                  region,
                })
                  .then(() => note("Đã lưu vùng phụ đề cho Alt + T."))
                  .catch((y) => note(String(y)))
              }
            >
              {"Lưu cho Alt + T"}
            </button>
          </>
        )}
        {text && (
          <button
            onClick={() =>
              navigator.clipboard
                .writeText(text)
                .then(() => note("Đã sao chép."))
                .catch(() => note("Chọn chữ rồi nhấn Ctrl + C."))
            }
          >
            {"Sao chép"}
          </button>
        )}
      </div>
      {text && (
        <textarea
          aria-label="Chữ nhận dạng"
          spellCheck={false}
          value={text}
          onChange={(y) => setText(y.target.value)}
        />
      )}
      {status && (
        <div className="readstatus" role="status">
          {status}
        </div>
      )}
    </React.Fragment>
  );
}
