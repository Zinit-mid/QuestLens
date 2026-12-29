import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type WebStatus = {
  active: boolean;
  domains: string[];
  all_sites: boolean;
  doh: string;
  split_mode?: string;
  pac_url: string;
  port: number;
};

type ProbeResult = {
  ok: boolean;
  host: string;
  ip: string;
  ms: number;
  mode?: string;
  msg: string;
};

export function WebUnlock() {
  const [st, setSt] = useState<WebStatus>({
    active: false,
    domains: [],
    all_sites: false,
    doh: "cloudflare",
    split_mode: "record",
    pac_url: "http://127.0.0.1:41784/proxy.pac",
    port: 41784,
  });
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState("");
  const [probe, setProbe] = useState<ProbeResult | null>(null);

  async function call(
    cmd: string,
    extra: Record<string, unknown> = {},
    successMsg = "",
  ) {
    setBusy(true);
    try {
      const res = await invoke<WebStatus>("web_unlock", { cmd, ...extra });
      if (res) setSt(res);
      if (successMsg) setMsg(successMsg);
      else setMsg("");
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    void call("status");
  }, []);

  async function addDomain() {
    const val = input.trim();
    if (!val) return;
    setBusy(true);
    try {
      const res = await invoke<WebStatus>("web_unlock", {
        cmd: "add",
        domain: val,
      });
      setSt(res);
      setInput("");
      setMsg(
        st.active
          ? "Đã thêm tên miền và cập nhật ngay cho trình duyệt."
          : "Đã thêm tên miền. Bấm 'Bật mở khóa Web' để áp dụng.",
      );
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function testDomain(target: string) {
    const val = target.trim();
    if (!val) {
      setMsg("Hãy nhập tên miền để kiểm tra.");
      return;
    }
    setBusy(true);
    setProbe(null);
    setMsg(`Đang kiểm tra DoH + tách gói TLS cho ${val}…`);
    try {
      const res = await invoke<ProbeResult>("web_unlock", {
        cmd: "test",
        domain: val,
      });
      setProbe(res);
      if (res?.mode) {
        setSt((prev) => ({ ...prev, split_mode: res.mode }));
      }
      setMsg("");
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <h1>Truy cập Web</h1>
      <section className="hero">
        <small>DOH + TÁCH GÓI TLS (USER-SPACE)</small>
        <h2 style={{ marginTop: 6 }}>
          {st.active ? "● Đang bật mở khóa Web" : "○ Đang tắt"}
        </h2>
        <p>
          Xử lý lỗi chặn DNS và lỗi đặt lại kết nối{" "}
          <code>ERR_CONNECTION_RESET</code> (chặn SNI) bằng proxy cục bộ{" "}
          <code>127.0.0.1:{st.port}</code>. Không cài driver hệ thống (an toàn
          cho anti-cheat game), giữ nguyên mã hóa HTTPS và tự khôi phục khi tắt
          hoặc thoát QuestLens.
        </p>
        <div className="row mt-3" style={{ gap: 8 }}>
          {st.active ? (
            <button
              className="primary"
              disabled={busy}
              onClick={() =>
                void call("stop", {}, "Đã tắt và khôi phục cài đặt mạng Windows.")
              }
            >
              Tắt và khôi phục
            </button>
          ) : (
            <button
              className="primary"
              disabled={busy}
              onClick={() =>
                void call(
                  "start",
                  {},
                  "Đã bật! Hãy tải lại trang web bị chặn trên trình duyệt (Ctrl + F5).",
                )
              }
            >
              Bật mở khóa Web
            </button>
          )}
          <button
            disabled={busy}
            onClick={() => void call("status", {}, "Đã làm mới trạng thái.")}
          >
            Làm mới
          </button>
        </div>
      </section>

      {msg && (
        <p role="status" className="my-3" style={{ color: "#f2d59e" }}>
          {msg}
        </p>
      )}

      {probe && (
        <section
          className="my-3"
          style={{
            border: `1px solid ${probe.ok ? "#3d9a81" : "#b36b4b"}`,
          }}
        >
          <strong>
            {probe.ok ? "✓" : "✕"} {probe.host} ({probe.ip}) · {probe.ms} ms
          </strong>
          <p style={{ marginBottom: 0 }}>{probe.msg}</p>
        </section>
      )}

      <section className="my-4">
        <h2>Danh sách trang web cần mở khóa</h2>
        <p>
          Nhập tên miền gốc (ví dụ <code>example.com</code> — tự động áp dụng
          cho cả trang chủ và mọi mục con <code>*.example.com</code>). Game,
          Steam và các trang khác vẫn đi thẳng không qua proxy.
        </p>
        <div className="row mt-3" style={{ gap: 8 }}>
          <input
            aria-label="Tên miền cần mở khóa"
            value={input}
            maxLength={200}
            placeholder="Nhập tên miền hoặc dán URL (vd: example.com)"
            style={{ flex: 1, minWidth: 220 }}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                void addDomain();
              }
            }}
          />
          <button
            className="primary"
            disabled={busy || !input.trim()}
            onClick={() => void addDomain()}
          >
            + Thêm
          </button>
          <button
            disabled={busy || !input.trim()}
            onClick={() => void testDomain(input)}
          >
            Kiểm tra thử
          </button>
        </div>

        {st.domains.length === 0 ? (
          <p className="mt-3" style={{ opacity: 0.8 }}>
            Chưa có tên miền nào trong danh sách.
          </p>
        ) : (
          <div className="mt-3" style={{ display: "grid", gap: 8 }}>
            {st.domains.map((d) => (
              <div
                key={d}
                className="row justify-between"
                style={{
                  background: "#0d1b26",
                  padding: "8px 12px",
                  borderRadius: 10,
                  alignItems: "center",
                }}
              >
                <code>{d}</code>
                <div className="row" style={{ gap: 6 }}>
                  <button
                    className="chip"
                    disabled={busy}
                    onClick={() => void testDomain(d)}
                  >
                    Kiểm tra
                  </button>
                  <button
                    className="chip"
                    disabled={busy}
                    onClick={() =>
                      void call("remove", { domain: d }, `Đã xóa ${d}.`)
                    }
                  >
                    Xóa
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="my-4">
        <h2>Tùy chọn nâng cao</h2>
        <div className="row my-3" style={{ gap: 10, alignItems: "center" }}>
          <label htmlFor="doh-select">Máy chủ DNS bảo mật (DoH):</label>
          <select
            id="doh-select"
            value={st.doh}
            disabled={busy}
            onChange={(e) =>
              void call(
                "config",
                { doh: e.target.value },
                "Đã đổi máy chủ DoH.",
              )
            }
          >
            <option value="cloudflare">Cloudflare (1.1.1.1)</option>
            <option value="google">Google (8.8.8.8)</option>
          </select>
        </div>
        <div className="row my-3" style={{ gap: 10, alignItems: "center" }}>
          <label htmlFor="split-select">Kiểu tách gói giữa SNI:</label>
          <select
            id="split-select"
            value={st.split_mode || "record"}
            disabled={busy}
            onChange={(e) =>
              void call(
                "config",
                { split_mode: e.target.value },
                "Đã đổi kiểu tách gói SNI.",
              )
            }
          >
            <option value="record">Tách bản ghi TLS giữa SNI (mặc định)</option>
            <option value="tcp">Tách gói TCP giữa SNI (tương thích cao)</option>
          </select>
        </div>
        <label className="row mt-3" style={{ gap: 8, cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={st.all_sites}
            disabled={busy}
            onChange={(e) =>
              void call(
                "config",
                { all_sites: e.target.checked },
                e.target.checked
                  ? "Đã bật cho tất cả trang web trên trình duyệt (hữu ích khi trang con tải ảnh/video từ tên miền phụ khác)."
                  : "Đã chuyển về chỉ áp dụng cho danh sách tên miền đã thêm.",
              )
            }
          />
          <span>
            Áp dụng cho tất cả trang web trên trình duyệt (dùng khi trang con
            tải ảnh/video từ nhiều tên miền CDN khác nhau)
          </span>
        </label>
        <p className="mt-3" style={{ fontSize: 13, opacity: 0.85 }}>
          Lưu ý: Nếu bấm <strong>Kiểm tra</strong> mà báo bị chặn hẳn ở lớp IP
          (không nhận được TLS ServerHello), nhà mạng đang chặn trực tiếp địa
          chỉ IP máy chủ — khi đó cần dùng <strong>Cloudflare WARP (1.1.1.1)</strong>{" "}
          hoặc VPN.
        </p>
      </section>
    </>
  );
}
