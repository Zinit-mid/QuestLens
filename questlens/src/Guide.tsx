import React from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AiSettings } from "./AiSettings";
const win = getCurrentWindow();
type Video = {
  id: { videoId: string };
  snippet: { title: string; description?: string };
};
type WebResult = {
  url?: string;
  api?: boolean;
  failed?: boolean;
  missing?: boolean;
  items?: Video[];
  error?: string;
};
type WebCommand = "api" | "start" | "stop" | "status" | "publish" | "lookup";
let heldImage = "";
const call = async (
  cmd: WebCommand,
  fields: Record<string, unknown> = {},
): Promise<WebResult> => {
  const encoded = new TextEncoder().encode(
    JSON.stringify({
      cmd,
      ...fields,
    }),
  );
  let str = "";
  for (let i = 0; i < encoded.length; i += 24000)
    str += String.fromCharCode(...encoded.subarray(i, i + 24000));
  const r: WebResult = JSON.parse(
    await invoke<string>("read_text", {
      image: "WEB:" + btoa(str),
    }),
  );
  if (r.error) throw Error(r.error);
  return r;
};
function token() {
  let t = localStorage.getItem("ql-web-token");
  if (!t) {
    t = crypto.randomUUID().replace(/-/g, "");
    localStorage.setItem("ql-web-token", t);
  }
  return t;
}
const button = (
  children: React.ReactNode,
  onClick: () => void,
  disabled = false,
) => (
  <button onClick={onClick} disabled={disabled}>
    {children}
  </button>
);
export function Panel({ compact = false }) {
  const [state, set] = React.useState<WebResult>({}),
    [msg, note] = React.useState(""),
    [key, edit] = React.useState("");
  async function run(cmd: WebCommand, more?: Record<string, unknown>) {
    try {
      note("");
      set(await call(cmd, more));
    } catch (e) {
      note(String(e));
    }
  }
  React.useEffect(() => {
    run("status");
    function sync(e: StorageEvent) {
      if (e.key === "ql-url") run("status");
    }
    window.addEventListener("storage", sync);
    return () => window.removeEventListener("storage", sync);
  }, []);
  return (
    <div
      style={{
        background: "#122634",
        padding: 13,
        marginTop: 10,
        borderRadius: 12,
        userSelect: "text",
        fontSize: 14,
      }}
    >
      <strong>{"Trang web điện thoại"}</strong>
      {state.url ? (
        <div>
          <div
            style={{
              overflowWrap: "anywhere",
              padding: 7,
            }}
          >
            {state.url}
          </div>
          {button("Sao chép link", () =>
            navigator.clipboard
              .writeText(state.url!)
              .then(() => note("Đã sao chép"))
              .catch(() => note("Chọn địa chỉ rồi nhấn Ctrl + C.")),
          )}
          {button("Dừng chia sẻ", async () => {
            await run("stop");
            localStorage.removeItem("ql-web-token");
            localStorage.setItem("ql-url", crypto.randomUUID());
          })}
        </div>
      ) : (
        button("Bật trang web", async () => {
          await run("start", {
            token: token(),
          });
          localStorage.setItem("ql-url", crypto.randomUUID());
        })
      )}
      <p>
        {
          "Mở link một lần trên điện thoại cùng mạng riêng. Trang tự nhận ảnh khi bấm Chia sẻ. Khi chia sẻ, các thiết bị cùng mạng có thể mở địa chỉ này. HTTP không mã hóa."
        }
      </p>
      {!compact && (
        <details>
          <summary
            style={{
              cursor: "pointer",
              color: "#81ebd2",
            }}
          >
            {"Tìm trên YouTube · " + (state.api ? "Đã bật" : "Tùy chọn")}
          </summary>
          <p>
            {
              "Danh mục có sẵn không cần khóa. Tìm trực tuyến chỉ gửi từ khóa và dùng hạn mức YouTube Data API v3. Khóa này giữ trong phiên."
            }
          </p>
          {!state.api && (
            <React.Fragment>
              <input
                type="password"
                style={{
                  background: "#071720",
                  padding: 8,
                  width: "100%",
                }}
                placeholder="YouTube Data API key"
                autoComplete="off"
                value={key}
                onChange={(e) => edit(e.target.value)}
              />
              <div>
                {"console.cloud.google.com/apis/library/youtube.googleapis.com"}
              </div>
            </React.Fragment>
          )}
          {button(
            state.api ? "Xóa khóa YouTube" : "Bật tìm trực tuyến",
            async () => {
              await run("api", {
                api: state.api ? "" : key.trim(),
              });
              edit("");
            },
            !state.api && !key.trim(),
          )}
        </details>
      )}
      {msg && <p>{msg}</p>}
    </div>
  );
}
function place(s: string) {
  const lines = s
    .split(/\r?\n/)
    .map((t) => t.trim())
    .filter(
      (t) =>
        t.length >= 4 &&
        t.length < 90 &&
        !/\d:|\d{3}|\b(am|pm|fps|gpu|cpu|ram|day|ngày|territory|monday|tuesday|wednesday|thursday|friday|saturday|sunday)\b|^thứ |^\d+\s*m\b|^crimson desert$/i.test(
          t,
        ) &&
        /[a-zA-ZÀ-ỹ]{3}/.test(t),
    );
  return (
    lines.find((t) => /\b(cave|grotto|cavern|hang)\b/i.test(t)) ||
    lines[0] ||
    ""
  ).replace(/ever\s*frost/i, "Everfrost");
}
async function chest(image: string) {
  const im = new Image();
  im.src = "data:image/png;base64," + image;
  await im.decode();
  const c = document.createElement("canvas"),
    scale = Math.min(1, 1600 / Math.max(im.width, im.height));
  const w = (c.width = Math.round(im.width * scale)),
    ht = (c.height = Math.round(im.height * scale));
  const ctx = c.getContext("2d")!;
  ctx.drawImage(im, 0, 0, w, ht);
  const rgba = ctx.getImageData(0, 0, w, ht).data,
    white = new Uint8Array(w * ht);
  for (let i = 0; i < white.length; i++) {
    const j = 4 * i;
    white[i] = Math.min(rgba[j], rgba[j + 1], rgba[j + 2]) > 150 ? 1 : 0;
  }
  for (let y = 1; y < ht - 9; y++)
    for (let x = 1; x < w - 10; x++) {
      const n = y * w + x;
      if (!white[n] || white[n - 1] || white[n - w]) continue;
      let k = 1;
      while (k <= 48 && white[n + k]) k++;
      if (k < 8 || k > 48) continue;
      const at = (dx: number, dy: number) =>
        white[(y + Math.round(k * dy)) * w + x + Math.round(k * dx)] || 0;
      if (!(
        at(0.2, 0.22) &&
        at(0.8, 0.22) &&
        at(0.1, 0.65) &&
        at(0.9, 0.65) &&
        at(0.2, 0.9) &&
        at(0.8, 0.9)
      ))
        continue;
      if (
        at(0.5, 0.65) ||
        at(0.5, 0.72) ||
        at(0.15, -0.15) ||
        at(0.8, -0.15) ||
        at(0.5, 1.2) ||
        at(-0.34, 0.65) ||
        at(1.34, 0.65)
      )
        continue;
      return true;
    }
  return false;
}
const terms: Record<string, string> = {
  "Tự nhận diện": "guide",
  Rương: "treasure chest entrance",
  "Hang động": "cave entrance",
  "Nhiệm vụ": "quest walkthrough",
  "Câu đố": "puzzle solution",
  "Đường đi": "how to reach",
  "Vật phẩm": "item location",
  Boss: "boss fight",
  Khác: "guide",
};
const seenVideos = new Map<
  string,
  { until: number; task: Promise<WebResult> }
>();
async function videos(query: string): Promise<WebResult> {
  const now = Date.now(),
    old = seenVideos.get(query);
  if (old && old.until > now) return old.task;
  const task: Promise<WebResult> = call("lookup", {
    query,
  }).catch(() => ({
    failed: true,
  }));
  if (seenVideos.size >= 24) seenVideos.delete(seenVideos.keys().next().value!);
  seenVideos.set(query, {
    until: now + 300000,
    task,
  });
  const response = await task;
  if (response.failed || response.missing || !response.items?.length)
    seenVideos.delete(query);
  return response;
}
export function Guide({
  image,
  text,
  read,
}: {
  image: string;
  text: string;
  read: () => Promise<string>;
}) {
  const [question, ask] = React.useState(""),
    [sharing, share] = React.useState(false);
  React.useEffect(() => {
    heldImage = "";
  }, []);
  const [open, set] = React.useState(false),
    [area, edit] = React.useState(""),
    [topic, choose] = React.useState("Tự nhận diện"),
    [answer, result] = React.useState(""),
    [msg, note] = React.useState(""),
    [thinking, wait] = React.useState(false),
    busy = thinking || sharing,
    [extra, attach] = React.useState(heldImage),
    [active, refresh] = React.useState(0);
  const [auto, trigger] = React.useState(0),
    mode = React.useRef(false),
    details = React.useRef<HTMLDetailsElement>(null);
  const live = React.useRef(true),
    sending = React.useRef(false);
  function vision() {
    mode.current = true;
    set(true);
    note(
      "Phân tích ảnh gốc bằng AI. Khi web đang bật, kết quả sẽ tự gửi sang điện thoại. Dịch vụ tính phí cần xác nhận bên dưới.",
    );
    trigger((x) => x + 1);
  }
  function translateVi() {
    ask(
      "Dịch toàn bộ chữ, hội thoại hoặc mô tả nhiệm vụ trong ảnh sang tiếng Việt tự nhiên, ngắn gọn. Giữ nguyên tên riêng địa danh hoặc nhân vật.",
    );
    mode.current = true;
    set(true);
    note(
      "Đang dịch ảnh sang tiếng Việt bằng AI. Khi web đang bật, bản dịch sẽ tự gửi sang iPad/điện thoại.",
    );
    trigger((x) => x + 1);
  }
  React.useEffect(() => {
    if (open && auto && details.current) details.current.open = true;
  }, [open, auto]);
  async function complete(value: string) {
    result(value);
    if (!value || !mode.current || !live.current) return;
    mode.current = false;
    try {
      if ((await call("status")).url) await send(value);
      else note("Đã phân tích ảnh. Bấm Chia sẻ để mở trang điện thoại.");
    } catch (e) {
      note(String(e));
    }
  }
  async function lens() {
    try {
      const a = Uint8Array.from(atob(image), (x) => x.charCodeAt(0));
      await navigator.clipboard.write([
        new ClipboardItem({
          "image/png": new Blob([a], {
            type: "image/png",
          }),
        }),
      ]);
      await invoke("read_text", {
        image: "LENS:",
      });
      note("Đã sao chép ảnh. Nhấn Ctrl + V trên Google Lens để gửi.");
    } catch (e) {
      note(
        "Không mở được Google Lens hoặc không thể sao chép ảnh. " + String(e),
      );
    }
  }
  React.useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);
  async function send(guidance: string) {
    if (sending.current || !live.current) return;
    sending.current = true;
    share(true);
    set(true);
    note("Đang gửi ảnh…");
    try {
      const time = Date.now(),
        t = token();
      async function publish(data: Record<string, unknown>) {
        if (!live.current || localStorage.getItem("ql-web-token") !== t)
          throw Error("Đã dừng chia sẻ.");
        await call("publish", {
          token: t,
          data: {
            time,
            image,
            answer: guidance,
            ...data,
          },
        });

        refresh((x) => x + 1);
        localStorage.setItem("ql-url", crypto.randomUUID());
      }
      await publish({
        working: true,
        area,
        topic,
      });
      const ocr = text || (guidance || area.trim() ? "" : await read()) || "";
      if (!live.current) return;
      const clean = guidance.replace(/[*`#]/g, "");
      const kind = clean.match(/^\s*KIND:[ \t]*([^\n]+)/im)?.[1]?.trim();
      const marker = clean
        .match(/^\s*TARGET:[ \t]*([^\n]{3,80})$/im)?.[1]
        ?.trim();
      const a =
        area.trim() ||
        (marker && !/http|unknown|none|không rõ|chưa rõ/i.test(marker)
          ? marker
          : "") ||
        place(ocr);
      const target =
        topic !== "Tự nhận diện"
          ? topic
          : kind && Object.hasOwn(terms, kind)
            ? kind
            : (await chest(image).catch(() => false))
              ? "Rương"
              : /\b(cave|grotto|cavern)\b/i.test(a)
                ? "Hang động"
                : /quest|nhiệm vụ/i.test(ocr)
                  ? "Nhiệm vụ"
                  : "Tự nhận diện";
      const query = 'Crimson Desert "' + a + '" ' + terms[target];
      const ok =
        a.length > 2 &&
        !/[?？]|https?:|\b(how to|where is|làm sao|ở đâu)\b/i.test(a) &&
        !/^(everfrost|duskwood|hernand|hernandian|demeniss|delesyia|pailune|pywel|unknown|crimson desert)$/i.test(
          a,
        );
      if (!live.current || localStorage.getItem("ql-web-token") !== t) return;
      const r = ok ? await videos(query) : {};
      await publish({
        area: a,
        topic: target,
        items: (r.items || [])
          .filter((i) => {
            const title = i.snippet?.title || "",
              summary = (i.snippet?.description || "").slice(0, 350);
            if (
              /\b(trailer|reaction|review|benchmark|fps test|patch notes|tier list|mod showcase|giveaway)\b/i.test(
                title,
              )
            )
              return false;
            if (!/crimson\s+desert/i.test(title + " " + summary)) return false;
            if (
              target === "Rương" &&
              /\b(boss fight|boss battle|skill tree|build guide)\b/i.test(
                title,
              ) &&
              !/chest|treasure|rương/i.test(title)
            )
              return false;
            return true;
          })
          .map((i) => ({
            id: i.id,
            snippet: {
              title: i.snippet?.title,
            },
          })),
        missing: r.missing,
        failed: r.failed,
      });
      note(
        "Đã gửi · " +
          target +
          " · " +
          (a || "Chưa rõ địa điểm") +
          (r.failed
            ? " · Lỗi tìm video. Kiểm tra khóa YouTube hoặc kết nối."
            : !ok
              ? " · Chụp bản đồ lớn hoặc điền tên địa điểm."
              : r.missing
                ? " · Chỉ tra danh mục trên máy."
                : ""),
      );
    } catch (e) {
      note(String(e));
    } finally {
      sending.current = false;
      share(false);
    }
  }
  return (
    <React.Fragment>
      {button("Chia sẻ", () => send(answer), busy)}
      {button("Dịch tiếng Việt", translateVi, busy)}
      {button("Tìm bằng ảnh", vision, busy)}
      {button(
        "Hướng dẫn",
        () => {
          mode.current = false;
          set(true);
        },
        busy,
      )}
      {open && (
        <div className="guide">
          <div className="guidehead">
            <strong
              className="grow cursor-move"
              onMouseDown={() => win.startDragging()}
            >
              {"◈　Hướng dẫn · Web"}
            </strong>
            {button("Quay lại", () => set(false), false)}
          </div>
          <div className="choices">
            <select
              aria-label="Mục tiêu"
              value={topic}
              disabled={busy}
              onChange={(e) => {
                choose(e.target.value);
                result("");
              }}
            >
              {Object.keys(terms).map((s) => (
                <option key={s}>{s}</option>
              ))}
            </select>
            <input
              value={area}
              disabled={busy}
              maxLength={160}
              onChange={(e) => {
                edit(e.target.value);
                result("");
              }}
              placeholder={place(text) || "Tên địa điểm hoặc nhiệm vụ"}
            />
          </div>
          <textarea
            aria-label="Câu hỏi cho AI"
            value={question}
            disabled={busy}
            maxLength={500}
            rows={2}
            style={{
              boxSizing: "border-box",
              width: "100%",
              color: "#efffff",
              background: "#0b1a26",
              padding: 10,
              borderRadius: 8,
            }}
            placeholder="Hỏi AI bằng tiếng Việt, ví dụ Lối vào rương nằm phía nào?"
            onChange={(e) => {
              ask(e.target.value);
              result("");
            }}
          />
          {button("Phân tích và trả lời", vision, busy)}
          {button("Chia sẻ lên web và tìm", () => send(answer), busy)}
          {msg && <p role="status">{msg}</p>}
          <Panel compact={true} key={active} />
          {button("Google Lens · Sao chép ảnh và mở", lens, busy)}
          {answer && (
            <div className="advice">
              {answer.replace(/^(?:TARGET|KIND):[^\n]*/gim, "").trim() ||
                answer}
            </div>
          )}
          <details ref={details}>
            <summary>{"Phân tích hình ảnh bằng AI"}</summary>
            {button(
              extra ? "Bỏ ảnh bổ sung" : "Giữ ảnh để so với lần chụp sau",
              () => {
                result("");
                heldImage = extra ? "" : image;
                attach(heldImage);
                note(
                  heldImage
                    ? "Đã giữ ảnh cho lần chụp kế tiếp. Chụp bản đồ lớn bằng Alt + S."
                    : "Đã bỏ ảnh bổ sung.",
                );
              },
              busy,
            )}
            {extra && (
              <img
                className="extra"
                src={"data:image/png;base64," + extra}
                alt="Ảnh bổ sung"
              />
            )}
            <AiSettings
              job={{
                image,
                extra,
                area,
                question,
                topic,
                text,
                wait,
                result: complete,
                auto: mode.current ? auto : 0,
              }}
              busy={busy}
            />
          </details>
        </div>
      )}
    </React.Fragment>
  );
}
