use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EngineKind {
    UnrealEngine4,
    UnrealEngine5,
    BlackSpace,
    GenericData,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStatus {
    NotScanned,
    UpToDate,
    UpdateDetected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameRecord {
    pub id: String,
    pub name: String,
    pub adapter_id: String,
    pub engine: EngineKind,
    pub install_path: String,
    pub save_path: Option<String>,
    pub detected_version: String,
    pub last_snapshot_hash: Option<String>,
    pub update_status: UpdateStatus,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGameInput {
    pub name: String,
    pub install_path: String,
    pub save_path: Option<String>,
    pub adapter_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModCategory {
    Localization,
    Resource,
    LootMap,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModStatus {
    Ready,
    Applied,
    NeedsMigration,
    Conflict,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModRecord {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub category: ModCategory,
    pub description: String,
    pub enabled: bool,
    pub status: ModStatus,
    pub game_version_built_for: String,
    pub blueprint_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewModInput {
    pub game_id: String,
    pub name: String,
    pub category: ModCategory,
    pub description: String,
    pub blueprint_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TranslationStatus {
    New,
    Translated,
    Changed,
    Reviewed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationEntry {
    pub id: String,
    pub game_id: String,
    pub entry_key: String,
    pub source_text: String,
    pub translated_text: String,
    pub source_hash: String,
    pub status: TranslationStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationDiffSummary {
    pub preserved_count: usize,
    pub changed_count: usize,
    pub added_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LootRarity {
    Legendary,
    Epic,
    Rare,
    Secret,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LootMarker {
    pub id: String,
    pub game_id: String,
    pub zone: String,
    pub title: String,
    pub rarity: LootRarity,
    pub x: f64,
    pub y: f64,
    pub notes: String,
    pub collected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    pub id: String,
    pub game_id: String,
    pub backup_type: String,
    pub backup_path: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub game_id: String,
    pub adapter_id: String,
    pub engine: EngineKind,
    pub files_indexed: usize,
    pub fingerprint_hash: String,
    pub update_detected: bool,
    pub hints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleModResult {
    pub mod_id: String,
    pub enabled: bool,
    pub disk_synced: bool,
    pub target_path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub game_id: String,
    pub migrated_count: usize,
    pub skipped_count: usize,
    pub details: Vec<String>,
}
