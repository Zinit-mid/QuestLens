import { useEffect, useState } from "react";
import { Code2, Cpu, Rocket } from "lucide-react";
import { api } from "../lib/bridge";
import type {
  GameRecord,
  GeneratedUe4ssMod,
  ResourceModConfig,
} from "../types";

const DEFAULT_CFG: ResourceModConfig = {
  modFolderName: "ModForge_Resources",
  scrapMultiplier: 2.0,
  ironMultiplier: 2.0,
  lumeniteMultiplier: 2.0,
  xpMultiplier: 1.5,
  autoLootEnabled: true,
  autoLootRadius: 1200,
  autoLootDeferMs: 200,
  grantHotkey: "F7",
  grantScrapAmount: 1000,
  grantLumeniteAmount: 5,
};

interface Props {
  game: GameRecord;
  onDeployed: () => void;
  onNotice: (msg: string) => void;
}

export function Ue4ssResourceBuilder({ game, onDeployed, onNotice }: Props) {
  const [cfg, setCfg] = useState<ResourceModConfig>(DEFAULT_CFG);
  const [preview, setPreview] = useState<GeneratedUe4ssMod | null>(null);
  const [codeTab, setCodeTab] = useState<"config" | "main" | "log">("config");
  const [ue4ssLog, setUe4ssLog] = useState<string>("");
  const [deploying, setDeploying] = useState(false);

  useEffect(() => {
    api.previewUe4ssResourceMod(cfg).then(setPreview).catch(() => {});
  }, [cfg]);

  const handleLoadLog = async () => {
    setCodeTab("log");
    try {
      const txt = await api.readUe4ssLog(game.id);
      setUe4ssLog(txt);
    } catch (err) {
      setUe4ssLog(String(err));
    }
  };

  const handleDeploy = async () => {
    setDeploying(true);
    try {
      const res = await api.deployUe4ssResourceMod(game.id, cfg);
      onDeployed();
      onNotice(
        `Đã xuất & kích hoạt mod UE4SS thành công tại: ${res.deployedPath}`
      );
    } catch (err) {
      onNotice(`Lỗi triển khai mod UE4SS: ${String(err)}`);
    } finally {
      setDeploying(false);
    }
  };

  return (
    <div className="grid gap-5 lg:grid-cols-12">
      {/* Left: Config controls */}
      <div className="space-y-4 rounded-xl border border-[#252d3f] bg-[#151923] p-5 lg:col-span-6">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="flex items-center gap-2 text-base font-semibold text-white">
              <Cpu className="h-4 w-4 text-amber-400" />
              Trình tạo Mod Tài nguyên UE4SS (Lua)
            </h3>
            <p className="mt-0.5 text-xs text-slate-400">
              Dùng UE4 reflection (không dùng địa chỉ cứng) nên bền vững qua các bản vá game.
            </p>
          </div>
        </div>

        <div className="space-y-1">
          <label className="text-xs font-medium text-slate-300">
            Tên thư mục Mod trong ue4ss/Mods/
          </label>
          <input
            value={cfg.modFolderName}
            onChange={(e) =>
              setCfg({ ...cfg, modFolderName: e.target.value })
            }
            className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 font-mono text-xs text-white outline-none focus:border-orange-500"
          />
        </div>

        <div className="grid grid-cols-2 gap-4">
          {(
            [
              { key: "scrapMultiplier", label: "Hệ số Scrap", max: 10 },
              { key: "ironMultiplier", label: "Hệ số Iron (các loại)", max: 10 },
              { key: "lumeniteMultiplier", label: "Hệ số Lumenite Crystal", max: 10 },
              { key: "xpMultiplier", label: "Hệ số Kinh nghiệm (XP)", max: 5 },
            ] as const
          ).map((item) => (
            <div
              key={item.key}
              className="rounded-lg border border-[#252d3f] bg-[#0f131c] p-3"
            >
              <div className="flex items-center justify-between text-xs">
                <span className="text-slate-300">{item.label}</span>
                <span className="font-mono font-bold text-amber-300">
                  x{cfg[item.key].toFixed(1)}
                </span>
              </div>
              <input
                type="range"
                min={1}
                max={item.max}
                step={0.5}
                value={cfg[item.key]}
                onChange={(e) =>
                  setCfg({ ...cfg, [item.key]: parseFloat(e.target.value) })
                }
                className="mt-2 w-full accent-orange-500"
              />
            </div>
          ))}
        </div>

        {/* Auto-Loot & Hotkey */}
        <div className="space-y-3 rounded-lg border border-[#252d3f] bg-[#0f131c] p-3.5">
          <div className="flex items-center justify-between">
            <div>
              <p className="text-xs font-semibold text-white">
                Tự động nhặt nguyên liệu xung quanh (Auto-Loot)
              </p>
              <p className="text-[11px] text-slate-400">
                Tự hút Scrap, Iron, Lumenite rơi trong bán kính cấu hình.
              </p>
            </div>
            <button
              type="button"
              onClick={() =>
                setCfg({ ...cfg, autoLootEnabled: !cfg.autoLootEnabled })
              }
              className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer rounded-full transition-colors ${
                cfg.autoLootEnabled ? "bg-orange-500" : "bg-slate-700"
              }`}
            >
              <span
                className={`inline-block h-5 w-5 translate-y-0.5 rounded-full bg-white shadow transition-transform ${
                  cfg.autoLootEnabled ? "translate-x-5" : "translate-x-0.5"
                }`}
              />
            </button>
          </div>

          <div className="grid grid-cols-3 gap-3 pt-1">
            <div>
              <label className="text-[11px] text-slate-400">Bán kính hút</label>
              <input
                type="number"
                value={cfg.autoLootRadius}
                onChange={(e) =>
                  setCfg({
                    ...cfg,
                    autoLootRadius: Math.max(200, Number(e.target.value) || 0),
                  })
                }
                className="mt-1 w-full rounded-md border border-[#2d364d] bg-[#0d0f14] px-2.5 py-1.5 font-mono text-xs text-white"
              />
            </div>
            <div>
              <label className="text-[11px] text-slate-400">Độ trễ (ms)</label>
              <input
                type="number"
                value={cfg.autoLootDeferMs}
                onChange={(e) =>
                  setCfg({
                    ...cfg,
                    autoLootDeferMs: Math.max(100, Number(e.target.value) || 200),
                  })
                }
                className="mt-1 w-full rounded-md border border-[#2d364d] bg-[#0d0f14] px-2.5 py-1.5 font-mono text-xs text-white"
              />
            </div>
            <div>
              <label className="text-[11px] text-slate-400">Phím tắt kích hoạt</label>
              <select
                value={cfg.grantHotkey}
                onChange={(e) =>
                  setCfg({ ...cfg, grantHotkey: e.target.value })
                }
                className="mt-1 w-full rounded-md border border-[#2d364d] bg-[#0d0f14] px-2.5 py-1.5 font-mono text-xs text-white"
              >
                <option value="F6">F6</option>
                <option value="F7">F7</option>
                <option value="F8">F8</option>
                <option value="F9">F9</option>
              </select>
            </div>
          </div>
        </div>

        <button
          disabled={deploying}
          onClick={handleDeploy}
          className="flex w-full items-center justify-center gap-2 rounded-xl bg-gradient-to-r from-orange-500 to-rose-600 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-orange-500/20 transition hover:brightness-110 disabled:opacity-50"
        >
          <Rocket className="h-4 w-4" />
          {deploying
            ? "Đang xuất file Lua..."
            : "Triển khai vào Game (ue4ss/Mods) & Lưu Blueprint"}
        </button>
      </div>

      {/* Right: Live Lua Preview */}
      <div className="flex flex-col rounded-xl border border-[#252d3f] bg-[#151923] p-5 lg:col-span-6">
        <div className="flex items-center justify-between border-b border-[#252d3f] pb-3">
          <span className="flex items-center gap-2 text-xs font-semibold text-slate-200">
            <Code2 className="h-4 w-4 text-sky-400" />
            Xem trước mã Lua tự sinh
          </span>
          <div className="flex gap-1.5">
            <button
              onClick={() => setCodeTab("config")}
              className={`rounded-md px-2.5 py-1 font-mono text-[11px] ${
                codeTab === "config"
                  ? "bg-orange-500/20 text-orange-300"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Scripts/config.lua
            </button>
            <button
              onClick={() => setCodeTab("main")}
              className={`rounded-md px-2.5 py-1 font-mono text-[11px] ${
                codeTab === "main"
                  ? "bg-orange-500/20 text-orange-300"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Scripts/main.lua
            </button>
            <button
              onClick={handleLoadLog}
              className={`rounded-md px-2.5 py-1 text-[11px] font-medium ${
                codeTab === "log"
                  ? "bg-emerald-500/20 text-emerald-300"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Log UE4SS
            </button>
          </div>
        </div>

        <pre className="mt-3 max-h-[420px] flex-1 overflow-auto rounded-lg bg-[#0d0f14] p-3.5 font-mono text-[11px] leading-relaxed text-emerald-200/90">
          {codeTab === "log"
            ? ue4ssLog || "Bấm tab 'Log UE4SS' sau khi mở game để kiểm tra mod đã nạp thành công chưa."
            : preview
              ? codeTab === "config"
                ? preview.configLua
                : preview.mainLua
              : "Đang sinh mã Lua..."}
        </pre>
      </div>
    </div>
  );
}
