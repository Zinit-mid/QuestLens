import { useState } from "react";
import { Compass, FileSearch, FolderOpen, Globe, MapPin, Sparkles } from "lucide-react";
import { api, isTauriRuntime } from "../lib/bridge";
import type {
  GameRecord,
  LootRarity,
  RemnantWorld,
  RollMode,
  WorldAnalysisResult,
} from "../types";

const WORLD_LABELS: Record<RemnantWorld | "all", string> = {
  all: "Tất cả thế giới",
  earth: "Earth",
  rhom: "Rhom",
  corsus: "Corsus",
  yaesha: "Yaesha",
  reisum: "Reisum (DLC)",
  ward13: "Ward 13",
};

const RARITY_STYLE: Record<LootRarity, string> = {
  legendary: "bg-orange-500/20 text-orange-300 border-orange-500/40",
  epic: "bg-purple-500/20 text-purple-300 border-purple-500/40",
  rare: "bg-sky-500/20 text-sky-300 border-sky-500/40",
  secret: "bg-rose-500/20 text-rose-300 border-rose-500/40",
};

interface Props {
  game: GameRecord;
  onNotice: (msg: string) => void;
}

export function RemnantWorldAnalyzer({ game, onNotice }: Props) {
  const [savePathInput, setSavePathInput] = useState(game.savePath ?? "");
  const [analysis, setAnalysis] = useState<WorldAnalysisResult | null>(null);
  const [mode, setMode] = useState<RollMode>("campaign");
  const [worldFilter, setWorldFilter] = useState<RemnantWorld | "all">("all");
  const [missingOnly, setMissingOnly] = useState(false);
  const [loading, setLoading] = useState(false);

  const handlePickSave = async () => {
    if (!isTauriRuntime()) {
      onNotice("Hộp thoại chọn file chỉ hoạt động khi chạy bản Desktop Tauri.");
      return;
    }
    const picked = await api.pickSaveFile("Chọn file save_0.sav của Remnant");
    if (picked) {
      setSavePathInput(picked);
    }
  };

  const handleAnalyze = async () => {
    setLoading(true);
    try {
      const res = await api.analyzeRemnantWorld(
        game.id,
        savePathInput.trim() || null
      );
      setAnalysis(res);
      onNotice(
        `Đã quét xong: ${res.totalFound} mục (${res.missingCount} món chưa có${
          res.profileChecked ? " — đã đối chiếu profile.sav" : ""
        }).`
      );
    } catch (err) {
      onNotice(`Không thể đọc file save: ${String(err)}`);
    } finally {
      setLoading(false);
    }
  };

  const activeItems =
    analysis === null
      ? []
      : mode === "campaign"
        ? analysis.campaignItems
        : analysis.adventureItems;

  const filtered = activeItems.filter((item) => {
    if (worldFilter !== "all" && item.world !== worldFilter) return false;
    if (missingOnly && item.alreadyOwned) return false;
    return true;
  });

  return (
    <div className="space-y-4">
      <div className="rounded-xl border border-[#252d3f] bg-[#151923] p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="flex items-center gap-2 text-base font-semibold text-white">
              <Compass className="h-4 w-4 text-orange-400" />
              Remnant Save World Analyzer (Campaign & Adventure)
            </h3>
            <p className="mt-0.5 text-xs text-slate-400">
              Đọc trực tiếp <code className="text-slate-300">save_0.sav</code> và tự đối chiếu{" "}
              <code className="text-slate-300">profile.sav</code> để tô sáng những món đồ hiếm nhân vật bạn{" "}
              <span className="font-semibold text-emerald-300">chưa sở hữu</span>.
            </p>
          </div>
        </div>

        <div className="mt-3 flex flex-wrap gap-2">
          <input
            value={savePathInput}
            onChange={(e) => setSavePathInput(e.target.value)}
            placeholder="Đường dẫn file save_0.sav hoặc thư mục SaveGames (để trống = tự tìm)"
            className="min-w-[260px] flex-1 rounded-lg border border-[#2d364d] bg-[#0d0f14] px-3 py-2 font-mono text-xs text-slate-200 outline-none focus:border-orange-500"
          />
          <button
            type="button"
            onClick={handlePickSave}
            className="flex items-center gap-1.5 rounded-lg border border-[#2d364d] bg-[#1a202e] px-3 py-2 text-xs font-medium text-slate-200 transition hover:border-slate-500 hover:bg-[#222a3d]"
          >
            <FolderOpen className="h-4 w-4 text-sky-400" />
            Chọn file .sav
          </button>
          <button
            disabled={loading}
            onClick={handleAnalyze}
            className="flex items-center gap-1.5 rounded-lg bg-orange-500 px-4 py-2 text-xs font-semibold text-white shadow-md shadow-orange-500/20 transition hover:bg-orange-400 disabled:opacity-50"
          >
            <FileSearch className="h-4 w-4" />
            {loading ? "Đang quét..." : "Phân tích Save"}
          </button>
        </div>
      </div>

      {analysis && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#252d3f] bg-[#111520] px-4 py-3 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              <button
                onClick={() => setMode("campaign")}
                className={`rounded-lg px-3 py-1.5 font-semibold transition ${
                  mode === "campaign"
                    ? "bg-orange-500 text-white"
                    : "bg-[#1a202e] text-slate-300 hover:bg-[#242c3f]"
                }`}
              >
                Campaign ({analysis.campaignItems.length})
              </button>
              <button
                onClick={() => setMode("adventure")}
                className={`rounded-lg px-3 py-1.5 font-semibold transition ${
                  mode === "adventure"
                    ? "bg-orange-500 text-white"
                    : "bg-[#1a202e] text-slate-300 hover:bg-[#242c3f]"
                }`}
              >
                Adventure Mode ({analysis.adventureItems.length})
              </button>
              {analysis.profileChecked && (
                <label className="ml-2 flex cursor-pointer items-center gap-1.5 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1.5 text-[11px] font-medium text-emerald-300">
                  <input
                    type="checkbox"
                    checked={missingOnly}
                    onChange={(e) => setMissingOnly(e.target.checked)}
                    className="accent-emerald-500"
                  />
                  Chỉ hiện đồ chưa có ({analysis.missingCount})
                </label>
              )}
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              <Globe className="mr-1 h-3.5 w-3.5 text-slate-400" />
              {(
                ["all", "earth", "rhom", "corsus", "yaesha", "reisum"] as const
              ).map((w) => (
                <button
                  key={w}
                  onClick={() => setWorldFilter(w)}
                  className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition ${
                    worldFilter === w
                      ? "bg-sky-500/20 text-sky-300 ring-1 ring-sky-500/40"
                      : "bg-[#1a202e] text-slate-400 hover:text-slate-200"
                  }`}
                >
                  {WORLD_LABELS[w]}
                </button>
              ))}
            </div>
          </div>

          {filtered.length === 0 ? (
            <div className="rounded-xl border border-dashed border-[#2d364d] p-8 text-center text-xs text-slate-400">
              Không có sự kiện/vật phẩm nào khớp bộ lọc hiện tại.
            </div>
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {filtered.map((item) => (
                <div
                  key={`${item.mode}-${item.eventKey}`}
                  className={`rounded-xl border p-4 transition ${
                    item.alreadyOwned
                      ? "border-[#1f2636] bg-[#12151e] opacity-65"
                      : "border-[#252d3f] bg-[#151923] hover:border-orange-500/40"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="flex flex-wrap items-center gap-2">
                        <Sparkles className="h-4 w-4 text-orange-400" />
                        <span className="text-sm font-semibold text-white">
                          {item.reward}
                        </span>
                        {analysis.profileChecked &&
                          (item.alreadyOwned ? (
                            <span className="rounded bg-slate-700/70 px-1.5 py-0.5 text-[10px] font-medium text-slate-300">
                              Đã có
                            </span>
                          ) : (
                            <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-300">
                              CHƯA CÓ — NÊN LẤY
                            </span>
                          ))}
                      </div>
                      <p className="mt-1 flex items-center gap-1.5 text-xs text-slate-400">
                        <MapPin className="h-3.5 w-3.5 text-slate-500" />
                        <span className="font-medium text-slate-300">
                          {WORLD_LABELS[item.world]}
                        </span>
                        · {item.location} ({item.eventType})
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
                  <p className="mt-2.5 rounded-lg bg-[#0d0f14] p-2.5 text-xs text-slate-300">
                    {item.guide}
                  </p>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
