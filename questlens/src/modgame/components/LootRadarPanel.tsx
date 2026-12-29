import { useEffect, useState } from "react";
import { Compass, Pin, PinOff, Radar, Radio, Rocket } from "lucide-react";
import { api } from "../lib/bridge";
import type {
  GameRecord,
  LiveRadarState,
  LootRadarConfig,
  RadarBlip,
} from "../types";

const DEFAULT_RADAR_CFG: LootRadarConfig = {
  modFolderName: "ModForge_LootRadar",
  scanRadiusM: 120,
  scanIntervalMs: 700,
  toggleHotkey: "F8",
  detectChests: true,
  detectRingsAmulets: true,
  detectTomesSimulacrum: true,
  detectWeaponsArmor: true,
};

const CAT_META: Record<string, { label: string; color: string; badge: string }> = {
  simulacrum: {
    label: "Simulacrum",
    color: "#f97316",
    badge: "bg-orange-500/20 text-orange-300 border-orange-500/40",
  },
  tome: {
    label: "Tome (Điểm Trait)",
    color: "#38bdf8",
    badge: "bg-sky-500/20 text-sky-300 border-sky-500/40",
  },
  ring_amulet: {
    label: "Nhẫn / Dây chuyền",
    color: "#c084fc",
    badge: "bg-purple-500/20 text-purple-300 border-purple-500/40",
  },
  weapon_armor: {
    label: "Vũ khí / Giáp",
    color: "#facc15",
    badge: "bg-yellow-500/20 text-yellow-200 border-yellow-500/40",
  },
  chest: {
    label: "Rương",
    color: "#34d399",
    badge: "bg-emerald-500/20 text-emerald-300 border-emerald-500/40",
  },
  quest: {
    label: "Chìa khóa / Quest",
    color: "#fb7185",
    badge: "bg-rose-500/20 text-rose-300 border-rose-500/40",
  },
};

interface Props {
  game: GameRecord;
  onDeployed: () => void;
  onNotice: (msg: string) => void;
}

export function LootRadarPanel({ game, onDeployed, onNotice }: Props) {
  const [cfg, setCfg] = useState<LootRadarConfig>(DEFAULT_RADAR_CFG);
  const [radar, setRadar] = useState<LiveRadarState | null>(null);
  const [livePolling, setLivePolling] = useState(true);
  const [pinned, setPinned] = useState(false);
  const [deploying, setDeploying] = useState(false);

  useEffect(() => {
    if (!livePolling) return;
    let cancelled = false;
    const poll = async () => {
      try {
        const st = await api.readLiveRadarState(game.id, cfg.modFolderName);
        if (!cancelled) setRadar(st);
      } catch {
        // Ignore transient read while Lua is writing
      }
    };
    poll();
    const id = setInterval(poll, 750);
    return () => {
      cancelled = true;
      clearInterval(id);
    };
  }, [game.id, cfg.modFolderName, livePolling]);

  const handleDeploy = async () => {
    setDeploying(true);
    try {
      const res = await api.deployLootRadarMod(game.id, cfg);
      onDeployed();
      onNotice(
        `Đã cài Mod Radar Rương & Đồ xịn tại ${res.deployedPath}! Vào game và bấm ${cfg.toggleHotkey} nếu cần bật/tắt.`
      );
    } catch (err) {
      onNotice(`Lỗi cài Mod Radar: ${String(err)}`);
    } finally {
      setDeploying(false);
    }
  };

  const handleTogglePin = async () => {
    const next = !pinned;
    try {
      await api.setAlwaysOnTop(next);
      setPinned(next);
      onNotice(
        next
          ? "Đã ghim cửa sổ Radar nổi trên game (chuyển game sang Borderless Windowed để nhìn trực tiếp)."
          : "Đã bỏ ghim cửa sổ nổi."
      );
    } catch (err) {
      onNotice(`Không thể ghim cửa sổ: ${String(err)}`);
    }
  };

  const radiusM = radar?.scanRadiusM || cfg.scanRadiusM || 120;
  const blips = radar?.blips ?? [];
  const yawRad = ((radar?.playerYaw ?? 0) * Math.PI) / 180;

  // Project world (dx, dy) into player-relative radar coords where UP = forward
  const projectBlip = (b: RadarBlip) => {
    const fwd = b.dx * Math.cos(yawRad) + b.dy * Math.sin(yawRad);
    const right = -b.dx * Math.sin(yawRad) + b.dy * Math.cos(yawRad);
    const scale = 110 / radiusM;
    const clampedX = Math.max(-108, Math.min(108, right * scale));
    const clampedY = Math.max(-108, Math.min(108, -fwd * scale));
    return { cx: 130 + clampedX, cy: 130 + clampedY };
  };

  return (
    <div className="rounded-2xl border border-[#252d3f] bg-[#151923] p-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#252d3f] pb-4">
        <div>
          <h3 className="flex items-center gap-2 text-base font-bold text-white">
            <Radar className="h-5 w-5 text-emerald-400" />
            Radar Bản đồ & Vị trí Rương xịn / Đồ tốt (Live)
          </h3>
          <p className="mt-0.5 text-xs text-slate-400">
            Quét trực tiếp trong game (Rương, Nhẫn, Dây chuyền, Sách Trait, Simulacrum) và hiển thị khoảng cách + hướng theo thời gian thực.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={() => setLivePolling((v) => !v)}
            className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition ${
              livePolling
                ? "bg-emerald-500/15 text-emerald-300 ring-1 ring-emerald-500/40"
                : "bg-[#1e2536] text-slate-400"
            }`}
          >
            <Radio className={`h-3.5 w-3.5 ${livePolling ? "animate-pulse" : ""}`} />
            {livePolling ? "Đang nhận tín hiệu Live" : "Tạm dừng Radar"}
          </button>

          <button
            onClick={handleTogglePin}
            className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition ${
              pinned
                ? "bg-orange-500 text-white shadow-md shadow-orange-500/20"
                : "border border-[#2d364d] bg-[#1a202e] text-slate-200 hover:border-orange-500/50"
            }`}
          >
            {pinned ? <PinOff className="h-3.5 w-3.5" /> : <Pin className="h-3.5 w-3.5" />}
            {pinned ? "Bỏ ghim Overlay" : "Ghim nổi trên Game"}
          </button>
        </div>
      </div>

      <div className="mt-4 grid gap-5 lg:grid-cols-12">
        {/* Left: Live 2D Radar Minimap */}
        <div className="flex flex-col items-center rounded-xl border border-[#252d3f] bg-[#0d1017] p-4 lg:col-span-5">
          <svg
            viewBox="0 0 260 260"
            className="h-64 w-64 select-none"
            aria-label="Live Loot Radar Minimap"
          >
            {/* Background & range rings */}
            <circle cx="130" cy="130" r="115" fill="#0b0f17" stroke="#233047" strokeWidth="1.5" />
            <circle cx="130" cy="130" r="76" fill="none" stroke="#1b2638" strokeDasharray="3 4" />
            <circle cx="130" cy="130" r="38" fill="none" stroke="#1b2638" strokeDasharray="3 4" />

            {/* Crosshair */}
            <line x1="130" y1="15" x2="130" y2="245" stroke="#1b2638" strokeWidth="1" />
            <line x1="15" y1="130" x2="245" y2="130" stroke="#1b2638" strokeWidth="1" />

            {/* Forward vision cone */}
            <path
              d="M 130 130 L 82 28 A 115 115 0 0 1 178 28 Z"
              fill="rgba(52, 211, 153, 0.08)"
            />

            {/* Range labels */}
            <text x="134" y="95" fill="#475569" fontSize="8">
              {Math.round(radiusM / 3)}m
            </text>
            <text x="134" y="57" fill="#475569" fontSize="8">
              {Math.round((radiusM * 2) / 3)}m
            </text>
            <text x="134" y="24" fill="#64748b" fontSize="8">
              {radiusM}m
            </text>

            {/* Loot blips */}
            {blips.map((b, i) => {
              const { cx, cy } = projectBlip(b);
              const meta = CAT_META[b.category] ?? { color: "#e2e8f0" };
              return (
                <g key={`${b.name}-${i}`}>
                  <circle cx={cx} cy={cy} r="7" fill={meta.color} opacity="0.22" />
                  <circle cx={cx} cy={cy} r="4" fill={meta.color} stroke="#0d0f14" strokeWidth="1" />
                </g>
              );
            })}

            {/* Player center arrow pointing UP */}
            <polygon points="130,122 125,135 130,132 135,135" fill="#ffffff" />
          </svg>

          <div className="mt-2 flex flex-wrap justify-center gap-2 text-[10px]">
            {Object.entries(CAT_META).map(([key, m]) => (
              <span key={key} className="flex items-center gap-1 text-slate-400">
                <span
                  className="inline-block h-2 w-2 rounded-full"
                  style={{ backgroundColor: m.color }}
                />
                {m.label}
              </span>
            ))}
          </div>
        </div>

        {/* Right: Config + Live Blips List */}
        <div className="flex flex-col space-y-4 lg:col-span-7">
          {/* Quick Radar Config & Deploy */}
          <div className="rounded-xl border border-[#252d3f] bg-[#0f131c] p-3.5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-3 text-xs">
                <span className="text-slate-300">Bán kính quét:</span>
                <input
                  type="range"
                  min={40}
                  max={250}
                  step={10}
                  value={cfg.scanRadiusM}
                  onChange={(e) =>
                    setCfg({ ...cfg, scanRadiusM: Number(e.target.value) })
                  }
                  className="w-32 accent-emerald-500"
                />
                <span className="font-mono font-bold text-emerald-300">
                  {cfg.scanRadiusM}m
                </span>
              </div>

              <button
                disabled={deploying}
                onClick={handleDeploy}
                className="flex items-center gap-1.5 rounded-lg bg-gradient-to-r from-emerald-500 to-teal-500 px-3.5 py-1.5 text-xs font-semibold text-white shadow-md shadow-emerald-500/20 transition hover:brightness-110 disabled:opacity-50"
              >
                <Rocket className="h-3.5 w-3.5" />
                {deploying ? "Đang cài..." : `Cài Mod Radar vào Game (${cfg.toggleHotkey})`}
              </button>
            </div>

            <div className="mt-2.5 flex flex-wrap gap-3 text-[11px] text-slate-300">
              {(
                [
                  { key: "detectChests", label: "Rương (Chest)" },
                  { key: "detectRingsAmulets", label: "Nhẫn & Dây chuyền" },
                  { key: "detectTomesSimulacrum", label: "Tome & Simulacrum" },
                  { key: "detectWeaponsArmor", label: "Vũ khí & Giáp" },
                ] as const
              ).map((opt) => (
                <label key={opt.key} className="flex cursor-pointer items-center gap-1.5">
                  <input
                    type="checkbox"
                    checked={cfg[opt.key]}
                    onChange={(e) => setCfg({ ...cfg, [opt.key]: e.target.checked })}
                    className="accent-emerald-500"
                  />
                  {opt.label}
                </label>
              ))}
            </div>
          </div>

          {/* Live Detected Targets */}
          <div className="flex-1 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="flex items-center gap-1.5 font-semibold text-slate-200">
                <Compass className="h-4 w-4 text-emerald-400" />
                Đồ xịn & Rương phát hiện xung quanh ({blips.length})
              </span>
              <span className="text-[11px] text-slate-500">
                {radar?.active
                  ? "Đang đồng bộ với game"
                  : "Chưa nhận tín hiệu (hãy cài Mod Radar và mở game)"}
              </span>
            </div>

            {blips.length === 0 ? (
              <div className="rounded-xl border border-dashed border-[#2d364d] p-6 text-center text-xs text-slate-400">
                Chưa phát hiện rương hoặc đồ xịn nào trong phạm vi {radiusM}m.
                <br />
                Bấm <b>Cài Mod Radar vào Game</b> rồi mở Remnant — các chấm sáng sẽ tự hiện lên đây khi bạn di chuyển!
              </div>
            ) : (
              <div className="max-h-56 space-y-1.5 overflow-y-auto pr-1">
                {blips.map((b, idx) => {
                  const meta = CAT_META[b.category] ?? {
                    label: b.category,
                    badge: "bg-slate-700 text-slate-200 border-slate-600",
                  };
                  return (
                    <div
                      key={`${b.name}-${idx}`}
                      className="flex items-center justify-between gap-3 rounded-lg border border-[#252d3f] bg-[#0f131c] px-3 py-2 text-xs"
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="truncate font-semibold text-white">
                            {b.name}
                          </span>
                          <span
                            className={`rounded border px-1.5 py-0.5 text-[10px] font-medium ${meta.badge}`}
                          >
                            {meta.label}
                          </span>
                        </div>
                        <p className="mt-0.5 text-[11px] text-slate-400">
                          Hướng: <span className="text-emerald-300">{b.direction}</span>
                        </p>
                      </div>
                      <span className="shrink-0 font-mono text-sm font-bold text-orange-300">
                        {b.distanceM.toFixed(1)}m
                      </span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
