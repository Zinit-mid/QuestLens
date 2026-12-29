import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppUpdateInfo,
  BackupRecord,
  CdModOutput,
  CdScanSummary,
  DependencyStatus,
  DeployedRadarMod,
  DiscoveredGame,
  GameRecord,
  GeneratedUe4ssMod,
  InstallDependencyResult,
  LiveRadarState,
  LootMarker,
  LootRadarConfig,
  MigrationReport,
  ModRecord,
  NewGameInput,
  NewModInput,
  ResourceModConfig,
  ScanReport,
  ToggleModResult,
  TranslationEntry,
  WorldAnalysisResult,
} from "../types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// Local demo store used only when previewing in a standard browser without Tauri runtime.
const nowIso = () => new Date().toISOString();

let demoGames: GameRecord[] = [
  {
    id: "game-remnant-fta",
    name: "Remnant: From the Ashes",
    adapterId: "remnant_fta",
    engine: "unreal_engine4",
    installPath: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Remnant",
    savePath: "%LOCALAPPDATA%\\Remnant\\Saved\\SaveGames",
    detectedVersion: "UE4-Build-214",
    lastSnapshotHash: "a84f9e2c11d04b93",
    updateStatus: "up_to_date",
    createdAt: nowIso(),
    updatedAt: nowIso(),
  },
  {
    id: "game-crimson-desert",
    name: "Crimson Desert",
    adapterId: "crimson_desert",
    engine: "black_space",
    installPath: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Crimson Desert",
    savePath: "%LOCALAPPDATA%\\Pearl Abyss\\CD\\save",
    detectedVersion: "PAZ-0035",
    lastSnapshotHash: "f31c7b90e42a1088",
    updateStatus: "update_detected",
    createdAt: nowIso(),
    updatedAt: nowIso(),
  },
];

let demoMods: ModRecord[] = [
  {
    id: "mod-rfta-vi",
    gameId: "game-remnant-fta",
    name: "Việt hóa Remnant: From the Ashes",
    category: "localization",
    description: "Dịch hội thoại, mô tả vũ khí và Trait từ file .locres, xuất gói ~mods.",
    enabled: true,
    status: "applied",
    gameVersionBuiltFor: "UE4-Build-214",
    blueprintJson: JSON.stringify(
      {
        adapter: "remnant_fta",
        target: "Remnant/Content/Paks/~mods/VietHoa_P.pak",
        sourceFormat: "ue4_locres",
        preservePlaceholders: ["{0}", "%s", "<img"],
      },
      null,
      2
    ),
    createdAt: nowIso(),
    updatedAt: nowIso(),
  },
  {
    id: "mod-rfta-loot",
    gameId: "game-remnant-fta",
    name: "Tài nguyên x2 (Scrap, Iron & Lumenite)",
    category: "resource",
    description: "UE4SS Lua hook tăng lượng Scrap/Iron nhặt được và tỷ lệ rớt Lumenite.",
    enabled: true,
    status: "applied",
    gameVersionBuiltFor: "UE4-Build-214",
    blueprintJson: JSON.stringify(
      {
        adapter: "remnant_fta",
        runtime: "ue4ss_lua",
        rules: [
          { target: "DropTable.Scrap", op: "multiply", value: 2.0 },
          { target: "DropTable.LumeniteCrystal", op: "multiply", value: 1.5 },
        ],
      },
      null,
      2
    ),
    createdAt: nowIso(),
    updatedAt: nowIso(),
  },
  {
    id: "mod-cd-vi",
    gameId: "game-crimson-desert",
    name: "Việt hóa Crimson Desert (Incremental)",
    category: "localization",
    description: "Ghi đè bảng text vào thư mục PAZ mới nhất (tự tăng số khi game vá lỗi).",
    enabled: true,
    status: "needs_migration",
    gameVersionBuiltFor: "PAZ-0034",
    blueprintJson: JSON.stringify(
      {
        adapter: "crimson_desert",
        deployStrategy: "next_paz_folder",
        glossary: "pywel_glossary.json",
      },
      null,
      2
    ),
    createdAt: nowIso(),
    updatedAt: nowIso(),
  },
  {
    id: "mod-cd-res",
    gameId: "game-crimson-desert",
    name: "Tài nguyên & Túi đồ mở rộng (Pattern Patch)",
    category: "resource",
    description: "Dùng AOB Pattern Scanner để tự dò lại vị trí sau bản cập nhật game.",
    enabled: false,
    status: "needs_migration",
    gameVersionBuiltFor: "PAZ-0034",
    blueprintJson: JSON.stringify(
      {
        adapter: "crimson_desert",
        strategy: "pattern_scanner",
        rules: [{ target: "GatherYieldMultiplier", op: "set", value: 2.0 }],
      },
      null,
      2
    ),
    createdAt: nowIso(),
    updatedAt: nowIso(),
  },
];

let demoTranslations: TranslationEntry[] = [
  {
    id: "tr-1",
    gameId: "game-remnant-fta",
    entryKey: "ITEM_DRAGON_HEART_NAME",
    sourceText: "Dragon Heart",
    translatedText: "Trái Tim Rồng",
    sourceHash: "h1",
    status: "translated",
  },
  {
    id: "tr-2",
    gameId: "game-remnant-fta",
    entryKey: "ITEM_LUMENITE_DESC",
    sourceText: "A rare crystal dropped by Elite enemies. Used to upgrade boss weapons.",
    translatedText: "Tinh thể hiếm rơi từ kẻ địch Tinh Anh. Dùng để nâng cấp vũ khí Boss.",
    sourceHash: "h2",
    status: "translated",
  },
  {
    id: "tr-3",
    gameId: "game-remnant-fta",
    entryKey: "QUEST_WARD13_REACTOR",
    sourceText: "Activate the Ward 13 Reactor to restore power to the lower levels.",
    translatedText: "",
    sourceHash: "h3",
    status: "new",
  },
  {
    id: "tr-4",
    gameId: "game-crimson-desert",
    entryKey: "UI_PYWEL_CHEST_LEGENDARY",
    sourceText: "Ancient Pywel Reliquary",
    translatedText: "Rương Cổ Vật Pywel",
    sourceHash: "h4",
    status: "translated",
  },
  {
    id: "tr-5",
    gameId: "game-crimson-desert",
    entryKey: "ITEM_GREYMARE_ORE",
    sourceText: "Refined Greymane Iron Ore (Updated)",
    translatedText: "Quặng Sắt Greymane",
    sourceHash: "h5",
    status: "changed",
  },
];

let demoLootMarkers: LootMarker[] = [
  {
    id: "loot-1",
    gameId: "game-remnant-fta",
    zone: "Earth — Warren / Sunken Passage",
    title: "Chicago Typewriter (Sự kiện Liz & Liz)",
    rarity: "legendary",
    x: 28,
    y: 42,
    notes: "Cả 2 chị em Liz phải sống sót để nhận chìa khóa mở phòng chứa súng.",
    collected: false,
  },
  {
    id: "loot-2",
    gameId: "game-remnant-fta",
    zone: "Earth — Leto's Lab",
    title: "Leto's Armor Set",
    rarity: "secret",
    x: 64,
    y: 31,
    notes: "Tắt thuật toán máy dịch chuyển rồi đi qua cổng cho đến khi tới phòng giáp.",
    collected: true,
  },
  {
    id: "loot-3",
    gameId: "game-remnant-fta",
    zone: "Rhom — The Lost Gantry",
    title: "Beam Rifle",
    rarity: "epic",
    x: 72,
    y: 68,
    notes: "Sống sót qua đợt tấn công mở cửa hầm để lấy súng tia năng lượng.",
    collected: false,
  },
  {
    id: "loot-4",
    gameId: "game-crimson-desert",
    zone: "Pywel — Hernand Highlands",
    title: "Rương Vũ Khí Cổ Đại #01",
    rarity: "legendary",
    x: 38,
    y: 55,
    notes: "Ẩn sau thác nước phía Bắc pháo đài, có boss mini canh giữ.",
    collected: false,
  },
  {
    id: "loot-5",
    gameId: "game-crimson-desert",
    zone: "Pywel — Akapen Ruins",
    title: "Kho Khoáng Sản & Đá Cường Hóa Hiếm",
    rarity: "epic",
    x: 74,
    y: 26,
    notes: "Nên bật mod x2 tài nguyên trước khi khai thác khu vực này.",
    collected: false,
  },
];

let demoBackups: BackupRecord[] = [
  {
    id: "bkp-initial-rfta",
    gameId: "game-remnant-fta",
    backupType: "save",
    backupPath: "ModForge/games/game-remnant-fta/backups/save-initial",
    note: "Sao lưu gốc trước khi cài UE4SS",
    createdAt: nowIso(),
  },
];

export const api = {
  async listGames(): Promise<GameRecord[]> {
    if (isTauriRuntime()) return invoke("mf_list_games");
    return [...demoGames];
  },

  async registerGame(input: NewGameInput): Promise<GameRecord> {
    if (isTauriRuntime()) return invoke("mf_register_game", { input });
    const adapterId =
      input.adapterId ||
      (input.name.toLowerCase().includes("remnant")
        ? "remnant_fta"
        : input.name.toLowerCase().includes("crimson")
          ? "crimson_desert"
          : "generic_data");

    const engine =
      adapterId === "remnant_fta"
        ? "unreal_engine4"
        : adapterId === "crimson_desert"
          ? "black_space"
          : "generic_data";

    const created: GameRecord = {
      id: `game-${Date.now()}`,
      name: input.name,
      adapterId,
      engine,
      installPath: input.installPath,
      savePath: input.savePath ?? null,
      detectedVersion: "initial",
      lastSnapshotHash: null,
      updateStatus: "not_scanned",
      createdAt: nowIso(),
      updatedAt: nowIso(),
    };
    demoGames = [created, ...demoGames];
    return created;
  },

  async scanGame(gameId: string): Promise<ScanReport> {
    if (isTauriRuntime()) return invoke("mf_scan_game", { gameId });
    const game = demoGames.find((g) => g.id === gameId);
    if (!game) throw new Error("Game not found");

    const newHash = Math.random().toString(16).slice(2, 18);
    game.lastSnapshotHash = newHash;
    game.updateStatus = "up_to_date";
    game.updatedAt = nowIso();

    const hints =
      game.adapterId === "remnant_fta"
        ? [
            "Đã nhận diện Unreal Engine 4 (Remnant: From the Ashes)",
            "Sẵn sàng đóng gói .pak Việt hóa vào Remnant/Content/Paks/~mods",
            "Hỗ trợ Lua script tài nguyên qua UE4SS",
          ]
        : game.adapterId === "crimson_desert"
          ? [
              "Đã nhận diện BlackSpace Engine (Crimson Desert)",
              "Thư mục PAZ cao nhất: 0035 -> Gói mod mới sẽ ghi đè an toàn tại 0036",
              "Sẵn sàng quét Pattern Scanner sau khi game cập nhật",
            ]
          : ["Đang dùng Generic Data Adapter (JSON/CSV/XML/INI)"];

    return {
      gameId: game.id,
      adapterId: game.adapterId,
      engine: game.engine,
      filesIndexed: 142,
      fingerprintHash: newHash,
      updateDetected: false,
      hints,
    };
  },

  async listMods(gameId: string): Promise<ModRecord[]> {
    if (isTauriRuntime()) return invoke("mf_list_mods", { gameId });
    return demoMods.filter((m) => m.gameId === gameId);
  },

  async createMod(input: NewModInput): Promise<ModRecord> {
    if (isTauriRuntime()) return invoke("mf_create_mod", { input });
    const created: ModRecord = {
      id: `mod-${Date.now()}`,
      gameId: input.gameId,
      name: input.name,
      category: input.category,
      description: input.description,
      enabled: false,
      status: "ready",
      gameVersionBuiltFor: "latest",
      blueprintJson: input.blueprintJson,
      createdAt: nowIso(),
      updatedAt: nowIso(),
    };
    demoMods = [created, ...demoMods];
    return created;
  },

  async toggleMod(modId: string, enabled: boolean): Promise<ToggleModResult> {
    if (isTauriRuntime()) return invoke("mf_toggle_mod", { modId, enabled });
    const target = demoMods.find((m) => m.id === modId);
    demoMods = demoMods.map((m) =>
      m.id === modId
        ? { ...m, enabled, status: enabled ? "applied" : "ready", updatedAt: nowIso() }
        : m
    );
    return {
      modId,
      enabled,
      diskSynced: true,
      targetPath: "Remnant/Binaries/Win64/ue4ss/Mods/ModForge_Resources/enabled.txt",
      message: enabled
        ? `Đã tạo enabled.txt để bật "${target?.name ?? modId}"`
        : `Đã xóa enabled.txt để tắt "${target?.name ?? modId}"`,
    };
  },

  async pickFolder(title: string): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === "string" ? selected : null;
  },

  async pickSaveFile(title: string): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const selected = await open({
      directory: false,
      multiple: false,
      title,
      filters: [{ name: "Remnant Save File", extensions: ["sav"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  async listTranslations(gameId: string): Promise<TranslationEntry[]> {
    if (isTauriRuntime()) return invoke("mf_list_translations", { gameId });
    return demoTranslations.filter((t) => t.gameId === gameId);
  },

  async listLootMarkers(gameId: string): Promise<LootMarker[]> {
    if (isTauriRuntime()) return invoke("mf_list_loot_markers", { gameId });
    return demoLootMarkers.filter((l) => l.gameId === gameId);
  },

  async toggleLootCollected(markerId: string, collected: boolean): Promise<void> {
    if (isTauriRuntime()) return invoke("mf_toggle_loot_collected", { markerId, collected });
    demoLootMarkers = demoLootMarkers.map((l) =>
      l.id === markerId ? { ...l, collected } : l
    );
  },

  async backupSaveFiles(gameId: string, note: string): Promise<BackupRecord> {
    if (isTauriRuntime()) return invoke("mf_backup_save_files", { gameId, note });
    const rec: BackupRecord = {
      id: `bkp-${Date.now()}`,
      gameId,
      backupType: "save",
      backupPath: `ModForge/games/${gameId}/backups/save-${new Date().toISOString().slice(11, 19).replace(/:/g, "")}`,
      note,
      createdAt: nowIso(),
    };
    demoBackups = [rec, ...demoBackups];
    return rec;
  },

  async listBackups(gameId: string): Promise<BackupRecord[]> {
    if (isTauriRuntime()) return invoke("mf_list_backups", { gameId });
    return demoBackups.filter((b) => b.gameId === gameId);
  },

  async restoreBackup(backupId: string): Promise<string> {
    if (isTauriRuntime()) return invoke("mf_restore_backup", { backupId });
    const bkp = demoBackups.find((b) => b.id === backupId);
    return `Đã khôi phục Save từ bản sao lưu "${bkp?.note ?? backupId}" thành công.`;
  },

  async migrateGameMods(gameId: string): Promise<MigrationReport> {
    if (isTauriRuntime()) return invoke("mf_migrate_game_mods", { gameId });
    let count = 0;
    demoMods = demoMods.map((m) => {
      if (m.gameId === gameId) {
        count += 1;
        return { ...m, status: m.enabled ? "applied" : "ready", updatedAt: nowIso() };
      }
      return m;
    });
    demoGames = demoGames.map((g) =>
      g.id === gameId ? { ...g, updateStatus: "up_to_date", updatedAt: nowIso() } : g
    );
    return {
      gameId,
      migratedCount: count,
      skippedCount: 0,
      details: [`Đã đồng bộ lại ${count} mod cho bản game mới nhất.`],
    };
  },

  async deleteMod(modId: string): Promise<void> {
    if (isTauriRuntime()) return invoke("mf_delete_mod", { modId });
    demoMods = demoMods.filter((m) => m.id !== modId);
  },

  async analyzeRemnantWorld(
    gameId: string,
    explicitSaveFile?: string | null
  ): Promise<WorldAnalysisResult> {
    if (isTauriRuntime()) {
      return invoke("mf_analyze_remnant_world", {
        gameId,
        explicitSaveFile: explicitSaveFile || null,
      });
    }
    return {
      saveFile:
        explicitSaveFile ||
        "%LOCALAPPDATA%\\Remnant\\Saved\\SaveGames\\save_0.sav (Preview)",
      profileChecked: true,
      campaignItems: [
        {
          eventKey: "Quest_Event_LizAndLiz",
          mode: "campaign",
          world: "earth",
          eventType: "Sự kiện / Rương",
          location: "The Warren — Land's End",
          reward: "Chicago Typewriter + Warrior Trait",
          rarity: "legendary",
          guide:
            "Giữ cả 2 chị em Liz sống sót qua đợt quái để nhận chìa khóa mở phòng chứa súng.",
          alreadyOwned: false,
        },
        {
          eventKey: "Quest_SmallD_LetoLab",
          mode: "campaign",
          world: "earth",
          eventType: "Hầm bí mật",
          location: "Research Station Alpha (Leto's Lab)",
          reward: "Leto's Armor Set + Flicker Cloak",
          rarity: "secret",
          guide:
            "Tắt thuật toán trên máy tính dịch chuyển rồi bước qua cổng nhiều lần đến phòng giáp.",
          alreadyOwned: true,
        },
        {
          eventKey: "Quest_Event_LostGantry",
          mode: "campaign",
          world: "rhom",
          eventType: "Vũ khí hiếm",
          location: "The Lost Gantry",
          reward: "Beam Rifle",
          rarity: "legendary",
          guide:
            "Kích hoạt bảng điều khiển và trụ vững qua đợt tấn công để mở cửa lấy Beam Rifle.",
          alreadyOwned: false,
        },
        {
          eventKey: "Ring_DevouringLoop",
          mode: "campaign",
          world: "corsus",
          eventType: "Nhẫn hiếm",
          location: "Corsus Overworld",
          reward: "Devouring Loop (Crit x300% sát thương)",
          rarity: "legendary",
          guide:
            "Vật phẩm rơi ngẫu nhiên trên mặt đất khu vực Corsus — cực mạnh cho build Crit.",
          alreadyOwned: false,
        },
      ],
      adventureItems: [
        {
          eventKey: "Quest_Boss_Ravager",
          mode: "adventure",
          world: "yaesha",
          eventType: "World Boss",
          location: "The Ravager's Haunt",
          reward: "Scar of the Jungle God / Jungle God's Lullaby",
          rarity: "legendary",
          guide:
            "Bắn chuông ru ngủ Ravager (5-1-5-1-2-3-4-1) để nhận vũ khí cận chiến mà không cần đánh.",
          alreadyOwned: false,
        },
        {
          eventKey: "Quest_Event_StuckMerchant",
          mode: "adventure",
          world: "yaesha",
          eventType: "NPC / Giáp",
          location: "Stuck Merchant",
          reward: "Radiant Armor Set + Guardian's Ring",
          rarity: "epic",
          guide:
            "Mua 2 mảnh giáp ở xe hàng, lấy Strange Curio mở cửa lấy mũ Radiant.",
          alreadyOwned: true,
        },
      ],
      totalFound: 6,
      missingCount: 4,
      rawTokensScanned: 1842,
    };
  },

  async previewUe4ssResourceMod(
    config: ResourceModConfig
  ): Promise<GeneratedUe4ssMod> {
    if (isTauriRuntime()) {
      return invoke("mf_preview_ue4ss_resource_mod", { config });
    }
    return {
      modFolderName: config.modFolderName || "ModForge_Resources",
      configLua: `-- Auto-generated by ModForge Studio\nreturn {\n  ScrapMultiplier    = ${config.scrapMultiplier.toFixed(2)},\n  IronMultiplier     = ${config.ironMultiplier.toFixed(2)},\n  LumeniteMultiplier = ${config.lumeniteMultiplier.toFixed(2)},\n  XpMultiplier       = ${config.xpMultiplier.toFixed(2)},\n  AutoLootEnabled    = ${config.autoLootEnabled},\n  AutoLootRadius     = ${config.autoLootRadius},\n  GrantHotkey        = "${config.grantHotkey}",\n}`,
      mainLua: `-- UE4SS Runtime Reflection Hook (InventoryComponent:AddItem + AutoLoot)\nlocal Config = require("config")\n-- Ready to deploy into Remnant/Binaries/Win64/ue4ss/Mods/${config.modFolderName}/Scripts/main.lua`,
      deployedPath: null,
    };
  },

  async deployUe4ssResourceMod(
    gameId: string,
    config: ResourceModConfig
  ): Promise<GeneratedUe4ssMod> {
    if (isTauriRuntime()) {
      return invoke("mf_deploy_ue4ss_resource_mod", { gameId, config });
    }
    const preview = await api.previewUe4ssResourceMod(config);
    const created: ModRecord = {
      id: `mod-${Date.now()}`,
      gameId,
      name: `${preview.modFolderName} (Scrap x${config.scrapMultiplier} / Iron x${config.ironMultiplier} / Lumenite x${config.lumeniteMultiplier})`,
      category: "resource",
      description: `UE4SS Lua mod (AutoLoot=${config.autoLootEnabled ? "Bật" : "Tắt"}, Hotkey=${config.grantHotkey})`,
      enabled: true,
      status: "applied",
      gameVersionBuiltFor: "UE4-Build-214",
      blueprintJson: JSON.stringify(config, null, 2),
      createdAt: nowIso(),
      updatedAt: nowIso(),
    };
    demoMods = [created, ...demoMods];
    return {
      ...preview,
      deployedPath: `Remnant/Binaries/Win64/ue4ss/Mods/${preview.modFolderName}`,
    };
  },

  async checkAppUpdate(): Promise<AppUpdateInfo> {
    if (isTauriRuntime()) return invoke("mf_check_app_update");
    return {
      currentVersion: "0.1.0",
      latestVersion: "0.1.0",
      updateAvailable: false,
      releaseNotes: "Bạn đang dùng phiên bản mới nhất từ Zinit-mid/Mod-game.",
      releaseUrl: "https://github.com/Zinit-mid/Mod-game/releases",
      installerDownloadUrl: null,
      installerName: null,
    };
  },

  async downloadAndLaunchUpdate(
    downloadUrl: string,
    fileName: string
  ): Promise<string> {
    if (isTauriRuntime()) {
      return invoke("mf_download_and_launch_update", { downloadUrl, fileName });
    }
    return `Preview: sẽ tự tải ${fileName} từ ${downloadUrl} và chạy trình cài đặt.`;
  },

  async checkGameDependencies(gameId: string): Promise<DependencyStatus[]> {
    if (isTauriRuntime()) return invoke("mf_check_game_dependencies", { gameId });
    const g = demoGames.find((x) => x.id === gameId);
    if (g?.adapterId === "remnant_fta") {
      return [
        {
          id: "ue4ss",
          name: "RE-UE4SS Mod Loader (Thư viện chạy Mod Lua)",
          installed: false,
          targetDir: `${g.installPath}\\Remnant\\Binaries\\Win64`,
          description:
            "Bắt buộc để chạy mod tài nguyên (Scrap/Iron/Lumenite) và Auto-Loot trong Remnant: From the Ashes.",
          autoInstallable: true,
        },
        {
          id: "remnant_tilde_mods",
          name: "Thư mục gói mod ~mods",
          installed: true,
          targetDir: `${g.installPath}\\Remnant\\Content\\Paks\\~mods`,
          description: "Thư mục chứa các gói .pak.",
          autoInstallable: true,
        },
      ];
    }
    return [];
  },

  async installGameDependency(
    gameId: string,
    dependencyId: string
  ): Promise<InstallDependencyResult> {
    if (isTauriRuntime()) {
      return invoke("mf_install_game_dependency", { gameId, dependencyId });
    }
    return {
      dependencyId,
      installedPath: "Remnant/Binaries/Win64",
      filesExtracted: 24,
      message: `Đã tự động tải & cài đặt ${dependencyId} thành công (Preview)!`,
    };
  },

  async scanInstalledGames(): Promise<DiscoveredGame[]> {
    if (isTauriRuntime()) return invoke("mf_scan_installed_games");
    return [
      {
        name: "Remnant: From the Ashes",
        installPath: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Remnant",
        savePath: "C:\\Users\\Player\\AppData\\Local\\Remnant\\Saved\\SaveGames",
        adapterId: "remnant_fta",
        engine: "unreal_engine4",
        source: "Steam",
      },
      {
        name: "Crimson Desert",
        installPath: "D:\\SteamLibrary\\steamapps\\common\\Crimson Desert",
        savePath: "C:\\Users\\Player\\AppData\\Local\\Pearl Abyss\\CD\\save",
        adapterId: "crimson_desert",
        engine: "black_space",
        source: "Steam",
      },
    ];
  },

  async readUe4ssLog(gameId: string): Promise<string> {
    if (isTauriRuntime()) return invoke("mf_read_ue4ss_log", { gameId });
    return "=== UE4SS.log (Preview) ===\n[ModForge_Resources] ModForge_Resources loaded!\n[ModForge_Resources] Hooked OK: /Script/GunfireRuntime.InventoryComponent:AddItem";
  },

  async deployLootRadarMod(
    gameId: string,
    config: LootRadarConfig
  ): Promise<DeployedRadarMod> {
    if (isTauriRuntime()) return invoke("mf_deploy_loot_radar_mod", { gameId, config });
    const created: ModRecord = {
      id: `mod-${Date.now()}`,
      gameId,
      name: `Radar Rương & Đồ xịn (${config.scanRadiusM}m · Phím ${config.toggleHotkey})`,
      category: "loot_map",
      description: "Quét rương, nhẫn, dây chuyền, Tome, Simulacrum và hiển thị trực tiếp lên Radar Minimap.",
      enabled: true,
      status: "applied",
      gameVersionBuiltFor: "UE4-Build-214",
      blueprintJson: JSON.stringify(config, null, 2),
      createdAt: nowIso(),
      updatedAt: nowIso(),
    };
    demoMods = [created, ...demoMods];
    return {
      modFolderName: config.modFolderName,
      deployedPath: `Remnant/Binaries/Win64/Mods/${config.modFolderName}`,
      radarStateFile: `Remnant/Binaries/Win64/Mods/${config.modFolderName}/radar_state.json`,
    };
  },

  async readLiveRadarState(
    gameId: string,
    modFolderName?: string
  ): Promise<LiveRadarState> {
    if (isTauriRuntime()) {
      return invoke("mf_read_live_radar_state", {
        gameId,
        modFolderName: modFolderName ?? null,
      });
    }
    return {
      active: true,
      updatedAtMs: Date.now(),
      playerYaw: 0,
      scanRadiusM: 120,
      blips: [
        {
          name: "Simulacrum",
          category: "simulacrum",
          distanceM: 22.5,
          dx: 16,
          dy: -15,
          dz: 0,
          direction: "Phía trước",
        },
        {
          name: "Tome Of Knowledge",
          category: "tome",
          distanceM: 38.0,
          dx: -24,
          dy: 28,
          dz: 320,
          direction: "Bên trái (Tầng trên)",
        },
        {
          name: "Ring DevouringLoop",
          category: "ring_amulet",
          distanceM: 54.2,
          dx: 42,
          dy: 34,
          dz: 0,
          direction: "Bên phải",
        },
        {
          name: "Loot Chest Rare",
          category: "chest",
          distanceM: 14.8,
          dx: 10,
          dy: 11,
          dz: 0,
          direction: "Phía trước",
        },
      ],
    };
  },

  async setAlwaysOnTop(enabled: boolean): Promise<void> {
    if (isTauriRuntime()) return invoke("mf_set_always_on_top", { enabled });
  },

  async cdScanGame(gameId: string): Promise<CdScanSummary> {
    if (isTauriRuntime()) return invoke("mf_cd_scan_game", { gameId });
    return {
      filesIn0008: 1248,
      inventoryFound: true,
      inventorySlotsFound: 8,
      rareChestTableFound: true,
      chestZoomInstalled: false,
      reportLines: [
        "Đã quét nhóm 0008 của Crimson Desert (1248 tệp dữ liệu).",
        "• Ô chứa đồ: nhận diện 8/8 loại túi/kho (Balo, Kho trại, Kho thành phố, Tủ đồ...)",
        "• Bảng rương hiếm: levelgimmicksceneobjectinfo.staticinfobody sẵn sàng",
      ],
    };
  },

  async cdGenerateInventoryMod(gameId: string): Promise<CdModOutput> {
    if (isTauriRuntime()) return invoke("mf_cd_generate_inventory_mod", { gameId });
    return {
      modName: "Tăng ô chứa đồ (732 An toàn / 1440 Tất cả — DMM V3)",
      outputFiles: [
        "Crimson Desert/ModForge_Mods/TangO_1440_AnToan.json",
        "Crimson Desert/ModForge_Mods/TangO_1440_TatCa.json",
      ],
      reportLines: [
        "+ Túi đồ (balo): 240 ô -> 732 ô (An toàn) / 1440 ô",
        "+ Kho riêng ở trại: 1440 ô",
        "+ Kho thành phố / nồi Kuku: 732 ô / 1440 ô",
      ],
    };
  },

  async cdGenerateRareChestMod(
    gameId: string,
    radiusM: number
  ): Promise<CdModOutput> {
    if (isTauriRuntime()) {
      return invoke("mf_cd_generate_rare_chest_mod", { gameId, radiusM });
    }
    return {
      modName: `Hiện Rương Hiếm trên bản đồ (${radiusM} m)`,
      outputFiles: ["Crimson Desert/ModForge_Mods/RuongHiem.json"],
      reportLines: [
        `Đã tạo mod Hiện Rương Hiếm (${radiusM} m) khớp bản game hiện tại.`,
        "+ TreasureBox: tìm thấy đúng pattern bán kính",
        "+ TreasureBox_Sector: tìm thấy đúng pattern bán kính",
      ],
    };
  },

  async cdInstallChestZoomMod(gameId: string): Promise<CdModOutput> {
    if (isTauriRuntime()) return invoke("mf_cd_install_chest_zoom_mod", { gameId });
    return {
      modName: "Hiện Rương khi Zoom xa bản đồ (RuongZoom)",
      outputFiles: ["Crimson Desert/mods/RuongZoom"],
      reportLines: [
        "Đã cài trực tiếp vào Crimson Desert/mods/RuongZoom",
        "Biểu tượng rương giờ luôn hiển thị ngay cả khi thu nhỏ bản đồ thế giới.",
      ],
    };
  },

  async cdDisableChestZoomMod(gameId: string): Promise<string> {
    if (isTauriRuntime()) return invoke("mf_cd_disable_chest_zoom_mod", { gameId });
    return "Đã gỡ Mod Hiện Rương Khi Zoom Xa khỏi thư mục mods/.";
  },
};
