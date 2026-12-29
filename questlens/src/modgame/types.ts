export type EngineKind =
  | "unreal_engine4"
  | "unreal_engine5"
  | "black_space"
  | "generic_data";

export type UpdateStatus = "not_scanned" | "up_to_date" | "update_detected";

export interface GameRecord {
  id: string;
  name: string;
  adapterId: string;
  engine: EngineKind;
  installPath: string;
  savePath: string | null;
  detectedVersion: string;
  lastSnapshotHash: string | null;
  updateStatus: UpdateStatus;
  createdAt: string;
  updatedAt: string;
}

export interface NewGameInput {
  name: string;
  installPath: string;
  savePath?: string | null;
  adapterId?: string | null;
}

export type ModCategory = "localization" | "resource" | "loot_map";

export type ModStatus = "ready" | "applied" | "needs_migration" | "conflict";

export interface ModRecord {
  id: string;
  gameId: string;
  name: string;
  category: ModCategory;
  description: string;
  enabled: boolean;
  status: ModStatus;
  gameVersionBuiltFor: string;
  blueprintJson: string;
  createdAt: string;
  updatedAt: string;
}

export interface NewModInput {
  gameId: string;
  name: string;
  category: ModCategory;
  description: string;
  blueprintJson: string;
}

export type TranslationStatus = "new" | "translated" | "changed" | "reviewed";

export interface TranslationEntry {
  id: string;
  gameId: string;
  entryKey: string;
  sourceText: string;
  translatedText: string;
  sourceHash: string;
  status: TranslationStatus;
}

export type LootRarity = "legendary" | "epic" | "rare" | "secret";

export interface LootMarker {
  id: string;
  gameId: string;
  zone: string;
  title: string;
  rarity: LootRarity;
  x: number;
  y: number;
  notes: string;
  collected: boolean;
}

export interface BackupRecord {
  id: string;
  gameId: string;
  backupType: string;
  backupPath: string;
  note: string;
  createdAt: string;
}

export interface ScanReport {
  gameId: string;
  adapterId: string;
  engine: EngineKind;
  filesIndexed: number;
  fingerprintHash: string;
  updateDetected: boolean;
  hints: string[];
}

export type RemnantWorld =
  | "earth"
  | "rhom"
  | "corsus"
  | "yaesha"
  | "reisum"
  | "ward13";

export type RollMode = "campaign" | "adventure";

export interface WorldRollItem {
  eventKey: string;
  mode: RollMode;
  world: RemnantWorld;
  eventType: string;
  location: string;
  reward: string;
  rarity: LootRarity;
  guide: string;
  alreadyOwned: boolean;
}

export interface WorldAnalysisResult {
  saveFile: string;
  profileChecked: boolean;
  campaignItems: WorldRollItem[];
  adventureItems: WorldRollItem[];
  totalFound: number;
  missingCount: number;
  rawTokensScanned: number;
}

export interface ResourceModConfig {
  modFolderName: string;
  scrapMultiplier: number;
  ironMultiplier: number;
  lumeniteMultiplier: number;
  xpMultiplier: number;
  autoLootEnabled: boolean;
  autoLootRadius: number;
  autoLootDeferMs: number;
  grantHotkey: string;
  grantScrapAmount: number;
  grantLumeniteAmount: number;
}

export interface GeneratedUe4ssMod {
  modFolderName: string;
  configLua: string;
  mainLua: string;
  deployedPath: string | null;
}

export interface ToggleModResult {
  modId: string;
  enabled: boolean;
  diskSynced: boolean;
  targetPath: string | null;
  message: string;
}

export interface MigrationReport {
  gameId: string;
  migratedCount: number;
  skippedCount: number;
  details: string[];
}

export interface AppUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseNotes: string;
  releaseUrl: string;
  installerDownloadUrl: string | null;
  installerName: string | null;
}

export interface DependencyStatus {
  id: string;
  name: string;
  installed: boolean;
  targetDir: string;
  description: string;
  autoInstallable: boolean;
}

export interface InstallDependencyResult {
  dependencyId: string;
  installedPath: string;
  filesExtracted: number;
  message: string;
}

export interface DiscoveredGame {
  name: string;
  installPath: string;
  savePath: string | null;
  adapterId: string;
  engine: EngineKind;
  source: string;
}

export interface LootRadarConfig {
  modFolderName: string;
  scanRadiusM: number;
  scanIntervalMs: number;
  toggleHotkey: string;
  detectChests: boolean;
  detectRingsAmulets: boolean;
  detectTomesSimulacrum: boolean;
  detectWeaponsArmor: boolean;
}

export interface DeployedRadarMod {
  modFolderName: string;
  deployedPath: string;
  radarStateFile: string;
}

export interface RadarBlip {
  name: string;
  category: string;
  distanceM: number;
  dx: number;
  dy: number;
  dz: number;
  direction: string;
}

export interface LiveRadarState {
  active: boolean;
  updatedAtMs: number;
  playerYaw: number;
  scanRadiusM: number;
  blips: RadarBlip[];
}

export interface CdScanSummary {
  filesIn0008: number;
  inventoryFound: boolean;
  inventorySlotsFound: number;
  rareChestTableFound: boolean;
  chestZoomInstalled: boolean;
  reportLines: string[];
}

export interface CdModOutput {
  modName: string;
  outputFiles: string[];
  reportLines: string[];
}
