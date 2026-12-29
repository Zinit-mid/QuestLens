import { useState } from "react";
import {
  Backpack,
  CheckCircle2,
  Compass,
  Map,
  RefreshCw,
  Rocket,
  Trash2,
} from "lucide-react";
import { api } from "../lib/bridge";
import type { CdModOutput, CdScanSummary, GameRecord } from "../types";

interface Props {
  game: GameRecord;
  onModChanged: () => void;
  onNotice: (msg: string) => void;
}

export function CrimsonDesertPanel({ game, onModChanged, onNotice }: Props) {
  const [scan, setScan] = useState<CdScanSummary | null>(null);
  const [lastOutput, setLastOutput] = useState<CdModOutput | null>(null);
  const [chestRadius, setChestRadius] = useState(1500);
  const [busyKey, setBusyKey] = useState<string | null>(null);

  const handleScan = async () => {
    setBusyKey("scan");
    try {
      const res = await api.cdScanGame(game.id);
      setScan(res);
      onNotice(`Đã quét xong nhóm 0008 (${res.filesIn0008} tệp Crimson Desert).`);
    } catch (err) {
      onNotice(`Lỗi quét Crimson Desert: ${String(err)}`);
    } finally {
      setBusyKey(null);
    }
  };

  const handleInventoryMod = async () => {
    setBusyKey("inv");
    try {
      const out = await api.cdGenerateInventoryMod(game.id);
      setLastOutput(out);
      onModChanged();
      onNotice("Đã tạo 2 file Mod Tăng Ô Chứa Đồ (DMM V3) trong thư mục ModForge_Mods/!");
    } catch (err) {
      onNotice(`Lỗi tạo Mod Túi đồ: ${String(err)}`);
    } finally {
      setBusyKey(null);
    }
  };

  const handleRareChestMod = async () => {
    setBusyKey("chest");
    try {
      const out = await api.cdGenerateRareChestMod(game.id, chestRadius);
      setLastOutput(out);
      onModChanged();
      onNotice(`Đã tạo Mod Hiện Rương Hiếm (${chestRadius}m) -> ModForge_Mods/RuongHiem.json!`);
    } catch (err) {
      onNotice(`Lỗi tạo Mod Rương Hiếm: ${String(err)}`);
    } finally {
      setBusyKey(null);
    }
  };

  const handleInstallZoom = async () => {
    setBusyKey("zoom_on");
    try {
      const out = await api.cdInstallChestZoomMod(game.id);
      setLastOutput(out);
      onModChanged();
      onNotice("Đã cài Mod Hiện Rương Khi Zoom Xa Bản Đồ vào mods/RuongZoom/!");
    } catch (err) {
      onNotice(`Lỗi cài Mod Zoom Rương: ${String(err)}`);
    } finally {
      setBusyKey(null);
    }
  };

  const handleDisableZoom = async () => {
    setBusyKey("zoom_off");
    try {
      const msg = await api.cdDisableChestZoomMod(game.id);
      onNotice(msg);
      if (scan) setScan({ ...scan, chestZoomInstalled: false });
    } catch (err) {
      onNotice(`Lỗi gỡ Mod Zoom Rương: ${String(err)}`);
    } finally {
      setBusyKey(null);
    }
  };

  return (
    <div className="space-y-5">
      {/* Header & 0008 Scanner */}
      <div className="rounded-2xl border border-[#252d3f] bg-[#151923] p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-base font-bold text-white">
              Crimson Desert — Bộ Mod BlackSpace Engine (tích hợp từ repo Việt Hóa)
            </h3>
            <p className="mt-0.5 text-xs text-slate-400">
              Đọc trực tiếp file gốc trong <code className="text-slate-300">0008/0.pamt</code> &amp;{" "}
              <code className="text-slate-300">0012/0.pamt</code> (ChaCha20 + LZ4). Khi game cập nhật bản vá mới, chỉ cần bấm tạo lại để khớp 100%.
            </p>
          </div>
          <button
            disabled={busyKey !== null}
            onClick={handleScan}
            className="flex items-center gap-1.5 rounded-lg border border-[#2d364d] bg-[#1a202e] px-3.5 py-2 text-xs font-semibold text-slate-200 transition hover:border-orange-500/50 hover:bg-[#232b3d] disabled:opacity-50"
          >
            <RefreshCw
              className={`h-4 w-4 text-orange-400 ${busyKey === "scan" ? "animate-spin" : ""}`}
            />
            Quét cấu trúc game (0008)
          </button>
        </div>

        {scan && (
          <div className="mt-3 rounded-xl border border-[#252d3f] bg-[#0f131c] p-3.5 text-xs text-slate-300">
            <ul className="space-y-1">
              {scan.reportLines.map((line, i) => (
                <li key={i}>{line}</li>
              ))}
            </ul>
          </div>
        )}
      </div>

      {/* 3 Mod Cards */}
      <div className="grid gap-4 lg:grid-cols-3">
        {/* Mod 1: Inventory Expansion */}
        <div className="flex flex-col justify-between rounded-2xl border border-[#252d3f] bg-[#151923] p-5">
          <div>
            <div className="flex items-center gap-2 text-sm font-bold text-white">
              <Backpack className="h-4 w-4 text-amber-400" />
              Mod Tăng Ô Chứa Đồ (DMM V3)
            </div>
            <p className="mt-2 text-xs text-slate-400">
              Xuất 2 file chuẩn DMM V3 theo tên trường (bền qua các bản cập nhật game):
            </p>
            <ul className="mt-2 space-y-1 text-[11px] text-slate-300">
              <li>• <b>TangO_1440_AnToan.json</b>: Balo &amp; kho thành phố 732 ô, kho trại/tủ 1440 ô.</li>
              <li>• <b>TangO_1440_TatCa.json</b>: Tất cả 1440 ô kể cả balo.</li>
            </ul>
          </div>
          <button
            disabled={busyKey !== null}
            onClick={handleInventoryMod}
            className="mt-4 flex w-full items-center justify-center gap-1.5 rounded-xl bg-amber-500/20 px-4 py-2.5 text-xs font-semibold text-amber-200 ring-1 ring-amber-500/40 transition hover:bg-amber-500/30 disabled:opacity-50"
          >
            <Rocket className="h-4 w-4" />
            {busyKey === "inv" ? "Đang đọc 0008..." : "Tạo Mod Tăng Ô Chứa Đồ"}
          </button>
        </div>

        {/* Mod 2: Rare Chest Map Radius */}
        <div className="flex flex-col justify-between rounded-2xl border border-[#252d3f] bg-[#151923] p-5">
          <div>
            <div className="flex items-center gap-2 text-sm font-bold text-white">
              <Compass className="h-4 w-4 text-emerald-400" />
              Mod Hiện Rương Hiếm Bản Đồ
            </div>
            <p className="mt-2 text-xs text-slate-400">
              Tự tìm bản ghi <code className="text-slate-300">TreasureBox</code> theo tên &amp; pattern trong{" "}
              <code className="text-slate-300">0008</code>, xuất <code className="text-emerald-300">RuongHiem.json</code> cho DMM.
            </p>
            <div className="mt-3 rounded-lg border border-[#252d3f] bg-[#0f131c] p-3">
              <div className="flex items-center justify-between text-xs">
                <span className="text-slate-300">Bán kính hiện rương:</span>
                <span className="font-mono font-bold text-emerald-300">
                  {chestRadius} m
                </span>
              </div>
              <input
                type="range"
                min={200}
                max={5000}
                step={100}
                value={chestRadius}
                onChange={(e) => setChestRadius(Number(e.target.value))}
                className="mt-2 w-full accent-emerald-500"
              />
            </div>
          </div>
          <button
            disabled={busyKey !== null}
            onClick={handleRareChestMod}
            className="mt-4 flex w-full items-center justify-center gap-1.5 rounded-xl bg-emerald-500/20 px-4 py-2.5 text-xs font-semibold text-emerald-200 ring-1 ring-emerald-500/40 transition hover:bg-emerald-500/30 disabled:opacity-50"
          >
            <Rocket className="h-4 w-4" />
            {busyKey === "chest"
              ? "Đang tìm pattern..."
              : `Tạo Mod Rương Hiếm (${chestRadius}m)`}
          </button>
        </div>

        {/* Mod 3: World Map Chest Zoom */}
        <div className="flex flex-col justify-between rounded-2xl border border-[#252d3f] bg-[#151923] p-5">
          <div>
            <div className="flex items-center gap-2 text-sm font-bold text-white">
              <Map className="h-4 w-4 text-sky-400" />
              Mod Hiện Rương Khi Zoom Xa
            </div>
            <p className="mt-2 text-xs text-slate-400">
              Vá trực tiếp <code className="text-slate-300">worldmapicon.thtml</code> (nhóm 0012) và cài vào{" "}
              <code className="text-sky-300">mods/RuongZoom/</code> để biểu tượng rương không bị ẩn khi thu nhỏ bản đồ thế giới.
            </p>
          </div>
          <div className="mt-4 flex gap-2">
            <button
              disabled={busyKey !== null}
              onClick={handleInstallZoom}
              className="flex flex-1 items-center justify-center gap-1.5 rounded-xl bg-sky-500/20 px-3 py-2.5 text-xs font-semibold text-sky-200 ring-1 ring-sky-500/40 transition hover:bg-sky-500/30 disabled:opacity-50"
            >
              <Rocket className="h-4 w-4" />
              {busyKey === "zoom_on" ? "Đang cài..." : "Cài vào mods/"}
            </button>
            <button
              disabled={busyKey !== null}
              onClick={handleDisableZoom}
              title="Gỡ Mod Zoom Rương"
              className="flex items-center justify-center rounded-xl border border-[#2d364d] bg-[#1a202e] px-3 py-2.5 text-xs text-slate-300 hover:border-rose-500/50 hover:text-rose-300 disabled:opacity-50"
            >
              <Trash2 className="h-4 w-4" />
            </button>
          </div>
        </div>
      </div>

      {/* Output Log */}
      {lastOutput && (
        <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/5 p-4 text-xs">
          <div className="flex items-center gap-2 font-semibold text-emerald-300">
            <CheckCircle2 className="h-4 w-4" />
            Kết quả xuất: {lastOutput.modName}
          </div>
          <div className="mt-2 space-y-1 font-mono text-[11px] text-slate-200">
            {lastOutput.outputFiles.map((f, i) => (
              <p key={i}>→ {f}</p>
            ))}
          </div>
          <ul className="mt-2 space-y-0.5 text-slate-300">
            {lastOutput.reportLines.map((l, i) => (
              <li key={i}>{l}</li>
            ))}
          </ul>
          <p className="mt-2.5 text-[11px] text-amber-200">
            Cách dùng: Với file <code>.json</code> trong <code>ModForge_Mods/</code>, kéo thả vào DMM (Definitive Mod Manager) rồi bấm <b>Mount Mods</b>. Riêng <b>RuongZoom</b> đã được cài sẵn trực tiếp vào thư mục <code>mods/</code>!
          </p>
        </div>
      )}
    </div>
  );
}
