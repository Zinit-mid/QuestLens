import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Archive,
  CheckCircle2,
  Compass,
  Download,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Layers,
  MapPin,
  Package,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  Sparkles,
  Trash2,
  Wrench,
} from "lucide-react";
import "./modgame.css";
import { CrimsonDesertPanel } from "./components/CrimsonDesertPanel";
import { LootRadarPanel } from "./components/LootRadarPanel";
import { RemnantWorldAnalyzer } from "./components/RemnantWorldAnalyzer";
import { Ue4ssResourceBuilder } from "./components/Ue4ssResourceBuilder";
import { api, isTauriRuntime } from "./lib/bridge";
import type {
  BackupRecord,
  DependencyStatus,
  DiscoveredGame,
  GameRecord,
  LootMarker,
  ModCategory,
  ModRecord,
  ScanReport,
} from "./types";

type TabId = "mods" | "resources" | "loot_map";

const ENGINE_LABELS: Record<GameRecord["engine"], string> = {
  unreal_engine4: "Unreal Engine 4",
  unreal_engine5: "Unreal Engine 5",
  black_space: "BlackSpace Engine",
  generic_data: "Generic Data",
};

const CATEGORY_META: Record<
  ModCategory,
  { label: string; badge: string }
> = {
  localization: {
    label: "Việt hóa",
    badge: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  },
  resource: {
    label: "Tài nguyên",
    badge: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  },
  loot_map: {
    label: "Bản đồ / Rương",
    badge: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  },
};

const RARITY_STYLE: Record<LootMarker["rarity"], string> = {
  legendary: "bg-orange-500/20 text-orange-300 border-orange-500/40",
  epic: "bg-purple-500/20 text-purple-300 border-purple-500/40",
  rare: "bg-sky-500/20 text-sky-300 border-sky-500/40",
  secret: "bg-rose-500/20 text-rose-300 border-rose-500/40",
};

export function ModGameTab() {
  const [games, setGames] = useState<GameRecord[]>([]);
  const [selectedGameId, setSelectedGameId] = useState<string>("");
  const [activeTab, setActiveTab] = useState<TabId>("mods");

  const [mods, setMods] = useState<ModRecord[]>([]);
  const [lootMarkers, setLootMarkers] = useState<LootMarker[]>([]);
  const [backups, setBackups] = useState<BackupRecord[]>([]);
  const [deps, setDeps] = useState<DependencyStatus[]>([]);
  const [installingDepId, setInstallingDepId] = useState<string | null>(null);
  const [lastScan, setLastScan] = useState<ScanReport | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [showBackups, setShowBackups] = useState(false);

  // Modals
  const [showAddGame, setShowAddGame] = useState(false);
  const [addGameTab, setAddGameTab] = useState<"auto" | "manual">("auto");
  const [discoveredGames, setDiscoveredGames] = useState<DiscoveredGame[]>([]);
  const [scanningPcGames, setScanningPcGames] = useState(false);
  const [gameSearch, setGameSearch] = useState("");
  const [newGameName, setNewGameName] = useState("");
  const [newGamePath, setNewGamePath] = useState("");
  const [newGameSavePath, setNewGameSavePath] = useState("");
  const [newGameAdapter, setNewGameAdapter] = useState("auto");

  const [showAddMod, setShowAddMod] = useState(false);
  const [newModName, setNewModName] = useState("");
  const [newModCat, setNewModCat] = useState<ModCategory>("resource");
  const [newModDesc, setNewModDesc] = useState("");
  const [newModBlueprint, setNewModBlueprint] = useState(
    '{\n  "rules": [\n    { "target": "DropTable.Scrap", "op": "multiply", "value": 2.0 }\n  ]\n}'
  );

  const selectedGame = useMemo(
    () => games.find((g) => g.id === selectedGameId) ?? null,
    [games, selectedGameId]
  );

  const showNotice = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 5000);
  };

  useEffect(() => {
    api.listGames().then((list) => {
      setGames(list);
      if (list.length > 0) setSelectedGameId(list[0].id);
    });
  }, []);

  useEffect(() => {
    if (!selectedGameId) return;
    setLastScan(null);
    Promise.all([
      api.listMods(selectedGameId),
      api.listLootMarkers(selectedGameId),
      api.listBackups(selectedGameId),
      api.checkGameDependencies(selectedGameId),
    ]).then(([m, l, b, d]) => {
      setMods(m);
      setLootMarkers(l);
      setBackups(b);
      setDeps(d);
    });
  }, [selectedGameId]);

  const runPcGameScan = async () => {
    setScanningPcGames(true);
    try {
      const list = await api.scanInstalledGames();
      setDiscoveredGames(list);
    } catch (err) {
      showNotice(`Lỗi quét game trên máy: ${String(err)}`);
    } finally {
      setScanningPcGames(false);
    }
  };

  const openAddGameModal = () => {
    setAddGameTab("auto");
    setGameSearch("");
    setShowAddGame(true);
    runPcGameScan();
  };

  const handleSelectDiscoveredGame = async (dg: DiscoveredGame) => {
    const existing = games.find(
      (g) =>
        g.installPath.toLowerCase().replace(/\//g, "\\") ===
        dg.installPath.toLowerCase().replace(/\//g, "\\")
    );
    if (existing) {
      setSelectedGameId(existing.id);
      setShowAddGame(false);
      showNotice(`Đã mở "${existing.name}" để làm mod.`);
      return;
    }

    const created = await api.registerGame({
      name: dg.name,
      installPath: dg.installPath,
      savePath: dg.savePath,
      adapterId: dg.adapterId,
    });
    const refreshed = await api.listGames();
    setGames(refreshed);
    setSelectedGameId(created.id);
    setShowAddGame(false);
    showNotice(
      `Đã thêm "${created.name}" (${ENGINE_LABELS[created.engine]}) — sẵn sàng tạo mod!`
    );
  };

  const handleInstallDep = async (dep: DependencyStatus) => {
    if (!selectedGame) return;
    setInstallingDepId(dep.id);
    try {
      const res = await api.installGameDependency(selectedGame.id, dep.id);
      setDeps(await api.checkGameDependencies(selectedGame.id));
      showNotice(res.message);
    } catch (err) {
      showNotice(`Lỗi tự cài ${dep.name}: ${String(err)}`);
    } finally {
      setInstallingDepId(null);
    }
  };

  const handleScanGame = async () => {
    if (!selectedGame) return;
    setBusy(true);
    try {
      const report = await api.scanGame(selectedGame.id);
      setLastScan(report);
      const refreshed = await api.listGames();
      setGames(refreshed);
      setMods(await api.listMods(selectedGame.id));
      showNotice(
        report.updateDetected
          ? "Phát hiện game vừa cập nhật! Các mod đã được đánh dấu cần đồng bộ."
          : `Đã quét ${report.filesIndexed} file cấu trúc — game khớp với bản mod hiện tại.`
      );
    } catch (err) {
      showNotice(`Lỗi quét game: ${String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleBackupSave = async () => {
    if (!selectedGame) return;
    setBusy(true);
    try {
      const bkp = await api.backupSaveFiles(
        selectedGame.id,
        "Sao lưu thủ công từ ModForge Studio"
      );
      setBackups(await api.listBackups(selectedGame.id));
      showNotice(`Đã sao lưu Save thành công tại: ${bkp.backupPath}`);
    } catch (err) {
      showNotice(`Không thể sao lưu Save: ${String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleRestoreBackup = async (backupId: string) => {
    setBusy(true);
    try {
      const msg = await api.restoreBackup(backupId);
      setShowBackups(false);
      showNotice(msg);
    } catch (err) {
      showNotice(`Không thể khôi phục Save: ${String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleMigrateMods = async () => {
    if (!selectedGame) return;
    setBusy(true);
    try {
      const report = await api.migrateGameMods(selectedGame.id);
      setGames(await api.listGames());
      setMods(await api.listMods(selectedGame.id));
      showNotice(
        `Đã đồng bộ lại ${report.migratedCount} mod UE4SS và ${report.skippedCount} mod khác cho bản game mới!`
      );
    } catch (err) {
      showNotice(`Lỗi đồng bộ mod: ${String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteMod = async (mod: ModRecord) => {
    try {
      await api.deleteMod(mod.id);
      if (selectedGameId) {
        setMods(await api.listMods(selectedGameId));
      }
      showNotice(`Đã xóa mod "${mod.name}" và dọn sạch thư mục tương ứng.`);
    } catch (err) {
      showNotice(`Lỗi xóa mod: ${String(err)}`);
    }
  };

  const handleToggleMod = async (mod: ModRecord) => {
    try {
      const res = await api.toggleMod(mod.id, !mod.enabled);
      if (selectedGameId) {
        setMods(await api.listMods(selectedGameId));
      }
      showNotice(res.message);
    } catch (err) {
      showNotice(`Lỗi bật/tắt mod: ${String(err)}`);
    }
  };

  const handlePickGameFolder = async () => {
    if (!isTauriRuntime()) {
      showNotice("Hộp thoại chọn thư mục chỉ hoạt động khi chạy bản Desktop Tauri.");
      return;
    }
    const picked = await api.pickFolder("Chọn thư mục cài đặt game");
    if (picked) setNewGamePath(picked);
  };

  const handlePickSaveFolder = async () => {
    if (!isTauriRuntime()) {
      showNotice("Hộp thoại chọn thư mục chỉ hoạt động khi chạy bản Desktop Tauri.");
      return;
    }
    const picked = await api.pickFolder("Chọn thư mục Save game");
    if (picked) setNewGameSavePath(picked);
  };

  const handleToggleLoot = async (marker: LootMarker) => {
    await api.toggleLootCollected(marker.id, !marker.collected);
    if (selectedGameId) {
      setLootMarkers(await api.listLootMarkers(selectedGameId));
    }
  };

  const handleAddGame = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newGameName.trim() || !newGamePath.trim()) return;
    const created = await api.registerGame({
      name: newGameName.trim(),
      installPath: newGamePath.trim(),
      savePath: newGameSavePath.trim() || null,
      adapterId: newGameAdapter === "auto" ? null : newGameAdapter,
    });
    const refreshed = await api.listGames();
    setGames(refreshed);
    setSelectedGameId(created.id);
    setNewGameName("");
    setNewGamePath("");
    setNewGameSavePath("");
    setShowAddGame(false);
    showNotice(`Đã thêm game "${created.name}" (${ENGINE_LABELS[created.engine]})`);
  };

  const handleCreateMod = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedGame || !newModName.trim()) return;
    await api.createMod({
      gameId: selectedGame.id,
      name: newModName.trim(),
      category: newModCat,
      description: newModDesc.trim(),
      blueprintJson: newModBlueprint,
    });
    setMods(await api.listMods(selectedGame.id));
    setNewModName("");
    setNewModDesc("");
    setShowAddMod(false);
    showNotice("Đã tạo Mod Blueprint mới và lưu vào thư viện.");
  };

  const resourceMods = mods.filter((m) => m.category === "resource");
  const needsMigrationCount = mods.filter(
    (m) => m.status === "needs_migration"
  ).length;

  return (
    <div className="modgame-root flex h-[calc(100vh-118px)] min-h-[520px] w-full overflow-hidden rounded-2xl border border-[#252d3f] bg-[#0d0f14] text-slate-100">
      {/* Sidebar */}
      <aside className="flex w-56 shrink-0 flex-col border-r border-[#252d3f] bg-[#11141c]">
        <div className="flex items-center justify-between border-b border-[#252d3f] px-3.5 py-3.5">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-gradient-to-br from-orange-500 to-rose-600 shadow-lg shadow-orange-500/20">
              <Wrench className="h-4 w-4 text-white" />
            </div>
            <div>
              <h1 className="text-sm font-bold tracking-wide text-white">
                Mod Game
              </h1>
              <p className="text-[11px] text-slate-400">
                {isTauriRuntime() ? "ModForge · SQLite" : "Preview Mode"}
              </p>
            </div>
          </div>
        </div>

        <div className="flex items-center justify-between px-3.5 pb-2 pt-3.5">
          <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
            Thư viện ({games.length})
          </span>
          <button
            onClick={openAddGameModal}
            className="flex items-center gap-1 rounded-md bg-orange-500/15 px-2 py-1 text-xs font-medium text-orange-300 transition hover:bg-orange-500/25"
          >
            <FolderPlus className="h-3.5 w-3.5" />
            Quét / Thêm
          </button>
        </div>

        <nav className="flex-1 space-y-1.5 overflow-y-auto px-2.5 py-2">
          {games.map((g) => {
            const active = g.id === selectedGameId;
            return (
              <button
                key={g.id}
                onClick={() => setSelectedGameId(g.id)}
                className={`w-full rounded-xl border p-2.5 text-left transition ${
                  active
                    ? "border-orange-500/50 bg-[#1a202e] shadow-md"
                    : "border-transparent bg-[#151923]/60 hover:border-[#252d3f] hover:bg-[#181d2a]"
                }`}
              >
                <div className="flex items-start justify-between gap-2">
                  <span className="text-xs font-semibold text-white">
                    {g.name}
                  </span>
                  {g.updateStatus === "update_detected" ? (
                    <span
                      title="Game vừa cập nhật — cần đồng bộ mod"
                      className="mt-1 h-2.5 w-2.5 shrink-0 rounded-full bg-amber-400 shadow-[0_0_8px_#fbbf24]"
                    />
                  ) : (
                    <span
                      title="Đã đồng bộ"
                      className="mt-1 h-2.5 w-2.5 shrink-0 rounded-full bg-emerald-400"
                    />
                  )}
                </div>
                <div className="mt-1.5 flex items-center justify-between text-[11px] text-slate-400">
                  <span>{ENGINE_LABELS[g.engine]}</span>
                  <span className="font-mono text-slate-500">
                    {g.detectedVersion}
                  </span>
                </div>
              </button>
            );
          })}
        </nav>

        <div className="border-t border-[#252d3f] p-3 text-[11px] text-slate-400">
          <div className="flex items-center justify-between text-slate-300">
            <span className="flex items-center gap-1.5">
              <ShieldCheck className="h-4 w-4 text-emerald-400" />
              ModForge Core
            </span>
            <span className="text-[10px] text-slate-500">100% Local</span>
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex flex-1 flex-col overflow-hidden">
        {selectedGame ? (
          <>
            {/* Top Bar */}
            <header className="border-b border-[#252d3f] bg-[#131722] px-6 py-4">
              <div className="flex flex-wrap items-center justify-between gap-4">
                <div>
                  <div className="flex items-center gap-3">
                    <h2 className="text-xl font-bold text-white">
                      {selectedGame.name}
                    </h2>
                    <span className="rounded-full border border-[#2d364d] bg-[#1a202e] px-2.5 py-0.5 text-xs text-slate-300">
                      {ENGINE_LABELS[selectedGame.engine]}
                    </span>
                    {selectedGame.updateStatus === "update_detected" && (
                      <span className="flex items-center gap-1 rounded-full border border-amber-500/40 bg-amber-500/15 px-2.5 py-0.5 text-xs font-medium text-amber-300">
                        <AlertTriangle className="h-3.5 w-3.5" />
                        Phát hiện bản cập nhật game
                      </span>
                    )}
                  </div>
                  <div className="mt-1.5 flex flex-wrap items-center gap-4 text-xs text-slate-400">
                    <span className="flex items-center gap-1.5 font-mono">
                      <HardDrive className="h-3.5 w-3.5 text-slate-500" />
                      {selectedGame.installPath}
                    </span>
                  </div>
                </div>

                <div className="flex items-center gap-2.5">
                  <button
                    disabled={busy}
                    onClick={handleBackupSave}
                    className="flex items-center gap-1.5 rounded-lg border border-[#2d364d] bg-[#1a202e] px-3 py-2 text-xs font-medium text-slate-200 transition hover:border-slate-500 hover:bg-[#222a3d] disabled:opacity-50"
                  >
                    <Archive className="h-4 w-4 text-emerald-400" />
                    Backup Save
                  </button>
                  <button
                    onClick={() => setShowBackups(true)}
                    className="flex items-center gap-1.5 rounded-lg border border-[#2d364d] bg-[#1a202e] px-3 py-2 text-xs font-medium text-slate-200 transition hover:border-slate-500 hover:bg-[#222a3d]"
                  >
                    <RotateCcw className="h-4 w-4 text-sky-400" />
                    Khôi phục ({backups.length})
                  </button>
                  <button
                    disabled={busy}
                    onClick={handleScanGame}
                    className="flex items-center gap-1.5 rounded-lg bg-orange-500 px-3.5 py-2 text-xs font-semibold text-white shadow-md shadow-orange-500/20 transition hover:bg-orange-400 disabled:opacity-50"
                  >
                    <RefreshCw
                      className={`h-4 w-4 ${busy ? "animate-spin" : ""}`}
                    />
                    Quét bản cập nhật
                  </button>
                </div>
              </div>

              {/* Auto-Dependency Installer Bar */}
              {deps.length > 0 && (
                <div className="mt-3 flex flex-wrap items-center gap-2 rounded-lg border border-[#252d3f] bg-[#0f131c] px-3 py-2 text-xs">
                  <span className="font-semibold text-slate-300">
                    Thư viện cần thiết:
                  </span>
                  {deps.map((dep) => (
                    <div
                      key={dep.id}
                      className="flex items-center gap-2 rounded-md border border-[#252d3f] bg-[#151923] px-2.5 py-1"
                    >
                      {dep.installed ? (
                        <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                      ) : (
                        <AlertTriangle className="h-3.5 w-3.5 text-amber-400" />
                      )}
                      <span
                        className={
                          dep.installed ? "text-slate-300" : "text-amber-200"
                        }
                      >
                        {dep.name}
                      </span>
                      {!dep.installed && dep.autoInstallable && (
                        <button
                          disabled={installingDepId === dep.id}
                          onClick={() => handleInstallDep(dep)}
                          className="ml-1 flex items-center gap-1 rounded bg-orange-500 px-2 py-0.5 text-[11px] font-semibold text-white transition hover:bg-orange-400 disabled:opacity-50"
                        >
                          <Download className="h-3 w-3" />
                          {installingDepId === dep.id
                            ? "Đang tải..."
                            : "Tự tải & cài"}
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              )}

              {/* Adapter Hints Banner */}
              {lastScan && (
                <div className="mt-3 rounded-lg border border-[#252d3f] bg-[#0f131c] p-3 text-xs">
                  <div className="flex items-center justify-between text-slate-300">
                    <span className="font-semibold">
                      Kết quả quét Adapter ({lastScan.adapterId})
                    </span>
                    <span className="font-mono text-slate-500">
                      Hash: {lastScan.fingerprintHash.slice(0, 12)}...
                    </span>
                  </div>
                  <ul className="mt-1.5 space-y-1 text-slate-400">
                    {lastScan.hints.map((h, i) => (
                      <li key={i}>• {h}</li>
                    ))}
                  </ul>
                </div>
              )}

              {/* Tabs */}
              <div className="mt-4 flex gap-2">
                {(
                  [
                    {
                      id: "mods",
                      label: `Quản lý Mod (${mods.length})`,
                      icon: Layers,
                    },
                    {
                      id: "resources",
                      label:
                        selectedGame.adapterId === "crimson_desert"
                          ? "Mod Crimson Desert (Túi & Rương)"
                          : `Tài nguyên & UE4SS (${resourceMods.length})`,
                      icon: Package,
                    },
                    {
                      id: "loot_map",
                      label:
                        selectedGame.adapterId === "remnant_fta"
                          ? "World Analyzer & Rương xịn"
                          : `Bản đồ & Rương xịn (${lootMarkers.length})`,
                      icon: Compass,
                    },
                  ] as const
                ).map((tab) => {
                  const Icon = tab.icon;
                  const active = activeTab === tab.id;
                  return (
                    <button
                      key={tab.id}
                      onClick={() => setActiveTab(tab.id)}
                      className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-semibold transition ${
                        active
                          ? "bg-orange-500/20 text-orange-300 ring-1 ring-orange-500/40"
                          : "text-slate-400 hover:bg-[#1a202e] hover:text-slate-200"
                      }`}
                    >
                      <Icon className="h-4 w-4" />
                      {tab.label}
                    </button>
                  );
                })}
              </div>
            </header>

            {/* Tab Body */}
            <div className="flex-1 overflow-y-auto p-6">
              {activeTab === "mods" && (
                <div className="space-y-4">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <h3 className="text-base font-semibold text-white">
                        Danh sách Mod Blueprint đã lưu
                      </h3>
                      <p className="text-xs text-slate-400">
                        Bật/tắt tự động tạo/xóa <code className="text-slate-300">enabled.txt</code> không làm hỏng file gốc.{" "}
                        {needsMigrationCount > 0 && (
                          <span className="text-amber-300">
                            Có {needsMigrationCount} mod cần đồng bộ theo bản game mới.
                          </span>
                        )}
                      </p>
                    </div>
                    <div className="flex items-center gap-2">
                      {needsMigrationCount > 0 && (
                        <button
                          disabled={busy}
                          onClick={handleMigrateMods}
                          className="flex items-center gap-1.5 rounded-lg bg-amber-500/20 px-3 py-2 text-xs font-semibold text-amber-200 ring-1 ring-amber-500/40 transition hover:bg-amber-500/30 disabled:opacity-50"
                        >
                          <Sparkles className="h-4 w-4 text-amber-400" />
                          Đồng bộ lại toàn bộ Mod ({needsMigrationCount})
                        </button>
                      )}
                      <button
                        onClick={() => {
                          if (
                            selectedGame.adapterId === "remnant_fta" ||
                            selectedGame.adapterId === "crimson_desert"
                          ) {
                            setActiveTab("resources");
                          } else {
                            setShowAddMod(true);
                          }
                        }}
                        className="flex items-center gap-1.5 rounded-lg bg-orange-500 px-3.5 py-2 text-xs font-semibold text-white shadow-md shadow-orange-500/20 transition hover:bg-orange-400"
                      >
                        <Plus className="h-4 w-4" />
                        Tạo Mod mới
                      </button>
                    </div>
                  </div>

                  {mods.length === 0 ? (
                    <div className="rounded-xl border border-dashed border-[#2d364d] p-8 text-center text-xs text-slate-400">
                      Chưa có mod nào. Bấm{" "}
                      <button
                        onClick={() =>
                          selectedGame.adapterId === "remnant_fta"
                            ? setActiveTab("resources")
                            : setShowAddMod(true)
                        }
                        className="font-semibold text-orange-400 underline"
                      >
                        Tạo Mod mới
                      </button>{" "}
                      để chọn thông số bằng thanh trượt (không cần viết code).
                    </div>
                  ) : (
                    <div className="grid gap-3">
                      {mods.map((mod) => {
                        let parsed: Record<string, unknown> | null = null;
                        try {
                          parsed = JSON.parse(mod.blueprintJson);
                        } catch {
                          parsed = null;
                        }
                        const isUe4ssConfig =
                          parsed && typeof parsed.scrapMultiplier === "number";
                        const isRadarConfig =
                          parsed && typeof parsed.scanRadiusM === "number";
                        const hotkey =
                          (parsed?.grantHotkey as string | undefined) ||
                          (parsed?.toggleHotkey as string | undefined) ||
                          "F7";

                        return (
                          <div
                            key={mod.id}
                            className="rounded-xl border border-[#252d3f] bg-[#151923] p-4 transition hover:border-[#344059]"
                          >
                            <div className="flex items-start justify-between gap-4">
                              <div className="space-y-1.5">
                                <div className="flex flex-wrap items-center gap-2">
                                  <span className="text-sm font-semibold text-white">
                                    {mod.name}
                                  </span>
                                  <span
                                    className={`rounded-md border px-2 py-0.5 text-[11px] font-medium ${
                                      CATEGORY_META[mod.category].badge
                                    }`}
                                  >
                                    {CATEGORY_META[mod.category].label}
                                  </span>
                                  <span
                                    className={`rounded-md px-2 py-0.5 text-[11px] font-medium ${
                                      mod.enabled
                                        ? "bg-emerald-500/15 text-emerald-300"
                                        : "bg-slate-700/60 text-slate-400"
                                    }`}
                                  >
                                    {mod.enabled ? "Đang bật trong game" : "Đang tắt"}
                                  </span>
                                  {mod.status === "needs_migration" && (
                                    <span className="flex items-center gap-1 rounded-md border border-amber-500/40 bg-amber-500/15 px-2 py-0.5 text-[11px] text-amber-300">
                                      <Sparkles className="h-3 w-3" />
                                      Cần cập nhật theo game mới
                                    </span>
                                  )}
                                </div>
                                {mod.description && (
                                  <p className="text-xs text-slate-400">
                                    {mod.description}
                                  </p>
                                )}
                              </div>

                              <div className="flex items-center gap-2.5">
                                <button
                                  onClick={() => handleToggleMod(mod)}
                                  title={mod.enabled ? "Tắt mod" : "Bật mod"}
                                  className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer rounded-full transition-colors ${
                                    mod.enabled ? "bg-orange-500" : "bg-slate-700"
                                  }`}
                                >
                                  <span
                                    className={`inline-block h-5 w-5 translate-y-0.5 rounded-full bg-white shadow transition-transform ${
                                      mod.enabled
                                        ? "translate-x-5"
                                        : "translate-x-0.5"
                                    }`}
                                  />
                                </button>
                                <button
                                  onClick={() => handleDeleteMod(mod)}
                                  title="Xóa mod"
                                  className="rounded-lg p-1.5 text-slate-500 transition hover:bg-rose-500/15 hover:text-rose-400"
                                >
                                  <Trash2 className="h-4 w-4" />
                                </button>
                              </div>
                            </div>

                            {isUe4ssConfig && parsed ? (
                              <div className="mt-3 space-y-2.5">
                                <div className="flex flex-wrap gap-2 text-[11px]">
                                  <span className="rounded-md bg-amber-500/15 px-2.5 py-1 font-semibold text-amber-300">
                                    Scrap x{Number(parsed.scrapMultiplier).toFixed(1)}
                                  </span>
                                  <span className="rounded-md bg-sky-500/15 px-2.5 py-1 font-semibold text-sky-300">
                                    Iron x{Number(parsed.ironMultiplier).toFixed(1)}
                                  </span>
                                  <span className="rounded-md bg-purple-500/15 px-2.5 py-1 font-semibold text-purple-300">
                                    Lumenite x{Number(parsed.lumeniteMultiplier).toFixed(1)}
                                  </span>
                                  <span className="rounded-md bg-emerald-500/15 px-2.5 py-1 font-semibold text-emerald-300">
                                    Auto-Loot: {parsed.autoLootEnabled ? "Bật" : "Tắt"}
                                  </span>
                                  <span className="rounded-md bg-[#1f2638] px-2.5 py-1 font-mono text-slate-200">
                                    Phím tắt: {hotkey}
                                  </span>
                                </div>
                                <div className="rounded-lg border border-emerald-500/20 bg-emerald-500/5 px-3 py-2 text-xs text-slate-300">
                                  <span className="font-semibold text-emerald-300">
                                    Cách dùng:{" "}
                                  </span>
                                  Giữ công tắc mod đang <b>BẬT</b> → Vào game chơi bình thường. Mod tự nhân tài nguyên &amp; XP; nhấn phím <kbd className="rounded bg-[#1f2638] px-1.5 py-0.5 font-mono text-[11px] text-orange-300">{hotkey}</kbd> để hút đồ xung quanh.
                                </div>
                              </div>
                            ) : isRadarConfig && parsed ? (
                              <div className="mt-3 space-y-2.5">
                                <div className="flex flex-wrap gap-2 text-[11px]">
                                  <span className="rounded-md bg-emerald-500/15 px-2.5 py-1 font-semibold text-emerald-300">
                                    Bán kính quét: {Number(parsed.scanRadiusM)}m
                                  </span>
                                  <span className="rounded-md bg-orange-500/15 px-2.5 py-1 font-semibold text-orange-300">
                                    Rương · Nhẫn · Tome · Simulacrum
                                  </span>
                                  <span className="rounded-md bg-[#1f2638] px-2.5 py-1 font-mono text-slate-200">
                                    Phím tắt: {hotkey}
                                  </span>
                                </div>
                                <div className="rounded-lg border border-emerald-500/20 bg-emerald-500/5 px-3 py-2 text-xs text-slate-300">
                                  <span className="font-semibold text-emerald-300">
                                    Cách dùng:{" "}
                                  </span>
                                  Mở tab <b>World Analyzer &amp; Rương xịn</b> → bấm <b>Ghim nổi trên Game</b> → vào game Remnant chơi bình thường. Radar tự hiển thị rương &amp; đồ xịn quanh bạn (bấm <kbd className="rounded bg-[#1f2638] px-1.5 py-0.5 font-mono text-[11px] text-orange-300">{hotkey}</kbd> để bật/tắt nhanh).
                                </div>
                              </div>
                            ) : (
                              <div className="mt-3 rounded-lg border border-amber-500/25 bg-amber-500/5 px-3 py-2 text-xs text-amber-200">
                                Bản nháp Blueprint chưa xuất script UE4SS. Hãy xóa bản này và tạo mới ở tab{" "}
                                <button
                                  onClick={() => setActiveTab("resources")}
                                  className="font-semibold text-orange-300 underline"
                                >
                                  Tài nguyên &amp; UE4SS
                                </button>{" "}
                                hoặc{" "}
                                <button
                                  onClick={() => setActiveTab("loot_map")}
                                  className="font-semibold text-emerald-300 underline"
                                >
                                  World Analyzer &amp; Rương xịn
                                </button>
                                .
                              </div>
                            )}

                            <details className="mt-2.5 text-[11px] text-slate-500">
                              <summary className="cursor-pointer hover:text-slate-300">
                                Xem thông số kỹ thuật (Blueprint JSON)
                              </summary>
                              <pre className="mt-2 overflow-x-auto rounded-lg bg-[#0d0f14] p-3 font-mono text-[11px] text-slate-300">
                                {mod.blueprintJson}
                              </pre>
                            </details>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              )}

              {activeTab === "resources" && (
                <div className="space-y-6">
                  {selectedGame.adapterId === "remnant_fta" ? (
                    <Ue4ssResourceBuilder
                      game={selectedGame}
                      onDeployed={async () => {
                        setMods(await api.listMods(selectedGame.id));
                      }}
                      onNotice={showNotice}
                    />
                  ) : selectedGame.adapterId === "crimson_desert" ? (
                    <CrimsonDesertPanel
                      game={selectedGame}
                      onModChanged={async () => {
                        setMods(await api.listMods(selectedGame.id));
                      }}
                      onNotice={showNotice}
                    />
                  ) : (
                    <div>
                      <h3 className="text-base font-semibold text-white">
                        Rule-based Resource Patcher
                      </h3>
                      <p className="text-xs text-slate-400">
                        Hỗ trợ tạo patch JSON/CSV/XML/INI cho game Generic Data.
                      </p>
                    </div>
                  )}

                  {resourceMods.length > 0 && (
                    <div className="space-y-3">
                      <h4 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                        Mod Tài nguyên đã lưu ({resourceMods.length})
                      </h4>
                      <div className="grid gap-3">
                        {resourceMods.map((rm) => (
                          <div
                            key={rm.id}
                            className="rounded-xl border border-[#252d3f] bg-[#151923] p-4"
                          >
                            <div className="flex items-center justify-between">
                              <h4 className="text-sm font-semibold text-white">
                                {rm.name}
                              </h4>
                              <span className="text-xs text-amber-300">
                                {rm.enabled ? "Đang bật" : "Đang tắt"}
                              </span>
                            </div>
                            <p className="mt-1 text-xs text-slate-400">
                              {rm.description}
                            </p>
                            <pre className="mt-3 rounded-lg bg-[#0d0f14] p-3 font-mono text-[11px] text-amber-200/90">
                              {rm.blueprintJson}
                            </pre>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
              )}

              {activeTab === "loot_map" && (
                <div className="space-y-6">
                  {selectedGame.adapterId === "remnant_fta" && (
                    <>
                      <LootRadarPanel
                        game={selectedGame}
                        onDeployed={async () => {
                          setMods(await api.listMods(selectedGame.id));
                        }}
                        onNotice={showNotice}
                      />
                      <RemnantWorldAnalyzer
                        game={selectedGame}
                        onNotice={showNotice}
                      />
                    </>
                  )}

                  <div className="flex items-center justify-between">
                    <div>
                      <h3 className="text-base font-semibold text-white">
                        Danh sách Rương xịn & Đồ tốt đánh dấu
                      </h3>
                      <p className="text-xs text-slate-400">
                        Lưu trạng thái đã nhặt vào SQLite cục bộ (giữ nguyên khi game cập nhật).
                      </p>
                    </div>
                    <span className="rounded-lg border border-[#252d3f] bg-[#151923] px-3 py-1.5 text-xs text-slate-300">
                      Đã nhặt: {lootMarkers.filter((l) => l.collected).length} /{" "}
                      {lootMarkers.length}
                    </span>
                  </div>

                  <div className="grid gap-3 md:grid-cols-2">
                    {lootMarkers.map((item) => (
                      <div
                        key={item.id}
                        className={`rounded-xl border p-4 transition ${
                          item.collected
                            ? "border-[#1f2636] bg-[#12151e] opacity-65"
                            : "border-[#252d3f] bg-[#151923]"
                        }`}
                      >
                        <div className="flex items-start justify-between gap-3">
                          <div>
                            <div className="flex items-center gap-2">
                              <MapPin className="h-4 w-4 text-orange-400" />
                              <span
                                className={`text-sm font-semibold ${
                                  item.collected
                                    ? "line-through text-slate-400"
                                    : "text-white"
                                }`}
                              >
                                {item.title}
                              </span>
                            </div>
                            <p className="mt-1 text-xs text-slate-400">
                              Khu vực: {item.zone} · Tọa độ ({item.x}, {item.y})
                            </p>
                          </div>
                          <span
                            className={`rounded-md border px-2 py-0.5 text-[10px] font-semibold uppercase ${
                              RARITY_STYLE[item.rarity]
                            }`}
                          >
                            {item.rarity}
                          </span>
                        </div>
                        <p className="mt-2.5 text-xs text-slate-300">
                          {item.notes}
                        </p>
                        <div className="mt-3 flex justify-end">
                          <button
                            onClick={() => handleToggleLoot(item)}
                            className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                              item.collected
                                ? "bg-emerald-500/15 text-emerald-300"
                                : "bg-[#1f2638] text-slate-200 hover:bg-[#29324a]"
                            }`}
                          >
                            <CheckCircle2 className="h-3.5 w-3.5" />
                            {item.collected ? "Đã nhặt" : "Đánh dấu đã nhặt"}
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </>
        ) : (
          <div className="flex flex-1 flex-col items-center justify-center gap-4 p-8 text-center">
            <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-orange-500/15 ring-1 ring-orange-500/30">
              <Search className="h-7 w-7 text-orange-400" />
            </div>
            <div>
              <h2 className="text-lg font-bold text-white">
                Chưa có game nào trong thư viện ModForge
              </h2>
              <p className="mt-1 max-w-md text-xs text-slate-400">
                Bấm nút bên dưới để tự động quét toàn bộ game đã cài trên máy (Steam, Epic Games, các ổ đĩa Games...) rồi nhấp trực tiếp vào game bạn muốn làm mod.
              </p>
            </div>
            <button
              onClick={openAddGameModal}
              className="flex items-center gap-2 rounded-xl bg-gradient-to-r from-orange-500 to-rose-600 px-5 py-2.5 text-xs font-semibold text-white shadow-lg shadow-orange-500/20 transition hover:brightness-110"
            >
              <Search className="h-4 w-4" />
              Quét toàn bộ Game trên máy
            </button>
          </div>
        )}
      </main>

      {/* Toast */}
      {toast && (
        <div className="fixed bottom-5 right-5 z-50 rounded-xl border border-orange-500/40 bg-[#1a202e] px-4 py-3 text-xs font-medium text-slate-100 shadow-2xl">
          {toast}
        </div>
      )}

      {/* Add / Auto-Scan Game Modal */}
      {showAddGame && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4">
          <div className="flex max-h-[85vh] w-full max-w-2xl flex-col rounded-2xl border border-[#252d3f] bg-[#151923] p-5 shadow-2xl">
            <div className="flex items-center justify-between border-b border-[#252d3f] pb-3">
              <div>
                <h3 className="text-base font-bold text-white">
                  Chọn Game để làm Mod
                </h3>
                <p className="mt-0.5 text-[11px] text-slate-400">
                  App tự tìm thư mục game trên các ổ đĩa — chỉ cần nhấp vào game bạn muốn mod.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setShowAddGame(false)}
                className="rounded-lg px-2.5 py-1 text-xs text-slate-400 hover:bg-[#1f2638] hover:text-white"
              >
                Đóng
              </button>
            </div>

            <div className="mt-3 flex items-center justify-between gap-2">
              <div className="flex gap-1.5">
                <button
                  type="button"
                  onClick={() => setAddGameTab("auto")}
                  className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition ${
                    addGameTab === "auto"
                      ? "bg-orange-500 text-white"
                      : "bg-[#1a202e] text-slate-300 hover:bg-[#232b3d]"
                  }`}
                >
                  Quét tự động trên máy ({discoveredGames.length})
                </button>
                <button
                  type="button"
                  onClick={() => setAddGameTab("manual")}
                  className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition ${
                    addGameTab === "manual"
                      ? "bg-orange-500 text-white"
                      : "bg-[#1a202e] text-slate-300 hover:bg-[#232b3d]"
                  }`}
                >
                  Nhập thủ công
                </button>
              </div>

              {addGameTab === "auto" && (
                <button
                  type="button"
                  disabled={scanningPcGames}
                  onClick={runPcGameScan}
                  className="flex items-center gap-1.5 rounded-lg border border-[#2d364d] bg-[#1a202e] px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:border-slate-500 disabled:opacity-50"
                >
                  <RefreshCw
                    className={`h-3.5 w-3.5 text-orange-400 ${
                      scanningPcGames ? "animate-spin" : ""
                    }`}
                  />
                  {scanningPcGames ? "Đang quét..." : "Quét lại"}
                </button>
              )}
            </div>

            {addGameTab === "auto" ? (
              <div className="mt-3 flex min-h-0 flex-1 flex-col space-y-3">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-slate-500" />
                  <input
                    value={gameSearch}
                    onChange={(e) => setGameSearch(e.target.value)}
                    placeholder="Tìm nhanh tên game (VD: Remnant, Crimson Desert...)"
                    className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] py-2 pl-9 pr-3 text-xs text-white outline-none focus:border-orange-500"
                  />
                </div>

                <div className="flex-1 space-y-2 overflow-y-auto pr-1">
                  {scanningPcGames ? (
                    <div className="py-10 text-center text-xs text-slate-400">
                      Đang quét thư viện Steam, Epic Games và các ổ đĩa trên máy...
                    </div>
                  ) : discoveredGames.filter((g) =>
                      g.name.toLowerCase().includes(gameSearch.toLowerCase())
                    ).length === 0 ? (
                    <div className="rounded-xl border border-dashed border-[#2d364d] p-8 text-center text-xs text-slate-400">
                      Không tìm thấy game khớp từ khóa. Bạn có thể chuyển sang tab{" "}
                      <button
                        type="button"
                        onClick={() => setAddGameTab("manual")}
                        className="font-semibold text-orange-400 underline"
                      >
                        Nhập thủ công
                      </button>{" "}
                      để chọn thư mục riêng.
                    </div>
                  ) : (
                    discoveredGames
                      .filter((g) =>
                        g.name.toLowerCase().includes(gameSearch.toLowerCase())
                      )
                      .map((dg) => {
                        const alreadyAdded = games.some(
                          (g) =>
                            g.installPath.toLowerCase().replace(/\//g, "\\") ===
                            dg.installPath.toLowerCase().replace(/\//g, "\\")
                        );
                        return (
                          <button
                            key={dg.installPath}
                            type="button"
                            onClick={() => handleSelectDiscoveredGame(dg)}
                            className="flex w-full items-center justify-between gap-3 rounded-xl border border-[#252d3f] bg-[#0f131c] p-3.5 text-left transition hover:border-orange-500/60 hover:bg-[#171d2b]"
                          >
                            <div className="min-w-0 flex-1">
                              <div className="flex flex-wrap items-center gap-2">
                                <span className="text-sm font-semibold text-white">
                                  {dg.name}
                                </span>
                                <span className="rounded bg-sky-500/15 px-1.5 py-0.5 text-[10px] font-medium text-sky-300">
                                  {dg.source}
                                </span>
                                <span className="rounded bg-[#1e2536] px-1.5 py-0.5 text-[10px] text-slate-300">
                                  {ENGINE_LABELS[dg.engine]}
                                </span>
                                {alreadyAdded && (
                                  <span className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                                    Đã thêm
                                  </span>
                                )}
                              </div>
                              <p className="mt-1 truncate font-mono text-[11px] text-slate-400">
                                {dg.installPath}
                              </p>
                            </div>
                            <span className="shrink-0 rounded-lg bg-orange-500/20 px-3 py-1.5 text-xs font-semibold text-orange-300">
                              {alreadyAdded ? "Mở Mod" : "Làm Mod ->"}
                            </span>
                          </button>
                        );
                      })
                  )}
                </div>
              </div>
            ) : (
              <form onSubmit={handleAddGame} className="mt-4 space-y-4">
                <div className="space-y-1">
                  <label className="text-xs text-slate-300">Tên game</label>
                  <input
                    required
                    value={newGameName}
                    onChange={(e) => setNewGameName(e.target.value)}
                    placeholder="VD: Remnant: From the Ashes"
                    className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 text-xs text-white outline-none focus:border-orange-500"
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs text-slate-300">
                    Thư mục cài đặt game (PC)
                  </label>
                  <div className="flex gap-2">
                    <input
                      required
                      value={newGamePath}
                      onChange={(e) => setNewGamePath(e.target.value)}
                      placeholder="C:\SteamLibrary\steamapps\common\Remnant"
                      className="flex-1 rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 font-mono text-xs text-white outline-none focus:border-orange-500"
                    />
                    <button
                      type="button"
                      onClick={handlePickGameFolder}
                      className="flex items-center gap-1 rounded-lg border border-[#2d364d] bg-[#1a202e] px-2.5 py-2 text-xs text-slate-200 hover:border-slate-500 hover:bg-[#242c3f]"
                    >
                      <FolderOpen className="h-3.5 w-3.5 text-sky-400" />
                      Chọn
                    </button>
                  </div>
                </div>
                <div className="space-y-1">
                  <label className="text-xs text-slate-300">
                    Thư mục Save (tùy chọn — để trống tự gợi ý)
                  </label>
                  <div className="flex gap-2">
                    <input
                      value={newGameSavePath}
                      onChange={(e) => setNewGameSavePath(e.target.value)}
                      placeholder="Tự động nhận diện từ LocalAppData"
                      className="flex-1 rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 font-mono text-xs text-white outline-none focus:border-orange-500"
                    />
                    <button
                      type="button"
                      onClick={handlePickSaveFolder}
                      className="flex items-center gap-1 rounded-lg border border-[#2d364d] bg-[#1a202e] px-2.5 py-2 text-xs text-slate-200 hover:border-slate-500 hover:bg-[#242c3f]"
                    >
                      <FolderOpen className="h-3.5 w-3.5 text-emerald-400" />
                      Chọn
                    </button>
                  </div>
                </div>
                <div className="space-y-1">
                  <label className="text-xs text-slate-300">Engine Adapter</label>
                  <select
                    value={newGameAdapter}
                    onChange={(e) => setNewGameAdapter(e.target.value)}
                    className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 text-xs text-white outline-none focus:border-orange-500"
                  >
                    <option value="auto">Tự động nhận diện từ thư mục</option>
                    <option value="remnant_fta">
                      Remnant: From the Ashes (UE4 / UE4SS)
                    </option>
                    <option value="crimson_desert">
                      Crimson Desert (BlackSpace / PAZ)
                    </option>
                    <option value="generic_data">
                      Generic Data (JSON/CSV/XML)
                    </option>
                  </select>
                </div>
                <div className="flex justify-end gap-2 pt-2">
                  <button
                    type="button"
                    onClick={() => setShowAddGame(false)}
                    className="rounded-lg px-3 py-2 text-xs text-slate-400 hover:text-white"
                  >
                    Hủy
                  </button>
                  <button
                    type="submit"
                    className="rounded-lg bg-orange-500 px-4 py-2 text-xs font-semibold text-white hover:bg-orange-400"
                  >
                    Lưu Game
                  </button>
                </div>
              </form>
            )}
          </div>
        </div>
      )}

      {/* Add Mod Modal */}
      {showAddMod && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
          <form
            onSubmit={handleCreateMod}
            className="w-full max-w-lg space-y-4 rounded-2xl border border-[#252d3f] bg-[#151923] p-5 shadow-2xl"
          >
            <h3 className="text-base font-bold text-white">
              Tạo Mod Blueprint mới
            </h3>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1">
                <label className="text-xs text-slate-300">Tên mod</label>
                <input
                  required
                  value={newModName}
                  onChange={(e) => setNewModName(e.target.value)}
                  placeholder="VD: x3 Iron & Scrap"
                  className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 text-xs text-white outline-none focus:border-orange-500"
                />
              </div>
              <div className="space-y-1">
                <label className="text-xs text-slate-300">Loại mod</label>
                <select
                  value={newModCat}
                  onChange={(e) => setNewModCat(e.target.value as ModCategory)}
                  className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 text-xs text-white outline-none focus:border-orange-500"
                >
                  <option value="localization">Việt hóa</option>
                  <option value="resource">Tài nguyên / Chỉ số</option>
                  <option value="loot_map">Bản đồ / Rương xịn</option>
                </select>
              </div>
            </div>
            <div className="space-y-1">
              <label className="text-xs text-slate-300">Mô tả</label>
              <input
                value={newModDesc}
                onChange={(e) => setNewModDesc(e.target.value)}
                placeholder="Mô tả ngắn công dụng mod..."
                className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 text-xs text-white outline-none focus:border-orange-500"
              />
            </div>
            <div className="space-y-1">
              <label className="text-xs text-slate-300">
                Công thức Blueprint (JSON)
              </label>
              <textarea
                rows={5}
                value={newModBlueprint}
                onChange={(e) => setNewModBlueprint(e.target.value)}
                className="w-full rounded-lg border border-[#2d364d] bg-[#0d0f14] p-3 font-mono text-xs text-amber-200 outline-none focus:border-orange-500"
              />
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={() => setShowAddMod(false)}
                className="rounded-lg px-3 py-2 text-xs text-slate-400 hover:text-white"
              >
                Hủy
              </button>
              <button
                type="submit"
                className="rounded-lg bg-orange-500 px-4 py-2 text-xs font-semibold text-white hover:bg-orange-400"
              >
                Tạo Mod
              </button>
            </div>
          </form>
        </div>
      )}
      {/* Backups & Restore Modal */}
      {showBackups && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
          <div className="w-full max-w-lg space-y-4 rounded-2xl border border-[#252d3f] bg-[#151923] p-5 shadow-2xl">
            <div className="flex items-center justify-between">
              <h3 className="text-base font-bold text-white">
                Lịch sử Backup & Khôi phục Save
              </h3>
              <button
                onClick={() => setShowBackups(false)}
                className="text-xs text-slate-400 hover:text-white"
              >
                Đóng
              </button>
            </div>

            {backups.length === 0 ? (
              <p className="rounded-lg border border-dashed border-[#2d364d] p-6 text-center text-xs text-slate-400">
                Chưa có bản sao lưu Save nào cho game này. Hãy bấm &ldquo;Backup Save&rdquo; trước khi thử mod mới.
              </p>
            ) : (
              <div className="max-h-72 space-y-2 overflow-y-auto">
                {backups.map((bkp) => (
                  <div
                    key={bkp.id}
                    className="flex items-center justify-between gap-3 rounded-xl border border-[#252d3f] bg-[#0f131c] p-3"
                  >
                    <div className="min-w-0">
                      <p className="truncate text-xs font-semibold text-white">
                        {bkp.note || "Sao lưu Save"}
                      </p>
                      <p className="mt-0.5 truncate font-mono text-[10px] text-slate-400">
                        {bkp.backupPath}
                      </p>
                      <p className="mt-0.5 text-[10px] text-slate-500">
                        {new Date(bkp.createdAt).toLocaleString("vi-VN")}
                      </p>
                    </div>
                    <button
                      disabled={busy}
                      onClick={() => handleRestoreBackup(bkp.id)}
                      className="flex shrink-0 items-center gap-1 rounded-lg bg-sky-500/20 px-3 py-1.5 text-xs font-semibold text-sky-300 ring-1 ring-sky-500/40 transition hover:bg-sky-500/30 disabled:opacity-50"
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                      Khôi phục
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
