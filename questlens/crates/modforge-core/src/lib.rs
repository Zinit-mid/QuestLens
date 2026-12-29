pub mod adapters;
pub mod backup;
pub mod cd_format;
pub mod crimson_desert;
pub mod db;
pub mod deps;
pub mod game_scanner;
pub mod loot_radar;
pub mod models;
pub mod remnant_save;
pub mod snapshot;
pub mod ue4ss_generator;
pub mod updater;

use std::path::{Path, PathBuf};

use chrono::Utc;
use uuid::Uuid;

use crate::adapters::detect_adapter;
use crate::backup::copy_recursive;
use crate::crimson_desert::{
    disable_cd_chest_zoom_mod, generate_cd_inventory_mod, generate_cd_rare_chest_mod,
    install_cd_chest_zoom_mod, scan_cd_game, CdModOutput, CdScanSummary,
};
use crate::db::{Database, DbResult};
use crate::deps::{
    check_game_dependencies, install_remnant_dependency, read_ue4ss_log, DependencyStatus,
    InstallDependencyResult,
};
use crate::loot_radar::{
    deploy_loot_radar_mod as core_deploy_loot_radar_mod,
    read_live_radar_state as core_read_live_radar_state, DeployedRadarMod, LiveRadarState,
    LootRadarConfig,
};
use crate::models::{
    BackupRecord, GameRecord, LootMarker, MigrationReport, ModCategory, ModRecord, ModStatus,
    NewGameInput, NewModInput, ScanReport, ToggleModResult, TranslationDiffSummary,
    TranslationEntry, UpdateStatus,
};
use crate::remnant_save::{analyze_save_file, locate_remnant_save_file, WorldAnalysisResult};
use crate::snapshot::{compute_game_fingerprint, diff_translations};
use crate::ue4ss_generator::{
    deploy_ue4ss_mod, generate_ue4ss_resource_mod, resolve_ue4ss_mods_dir, set_ue4ss_mod_enabled,
    sync_mods_txt, GeneratedUe4ssMod, ResourceModConfig,
};

pub struct ModForgeService {
    pub db: Database,
    pub workspace_dir: PathBuf,
}

impl ModForgeService {
    pub fn open(workspace_dir: impl AsRef<Path>) -> DbResult<Self> {
        let workspace_dir = workspace_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&workspace_dir)?;
        let db = Database::open(&workspace_dir.join("studio.db"))?;
        Ok(Self { db, workspace_dir })
    }

    pub fn register_game(&self, input: NewGameInput) -> DbResult<GameRecord> {
        let install_path = Path::new(&input.install_path);
        let detection = detect_adapter(install_path, input.adapter_id.as_deref());
        let now = Utc::now().to_rfc3339();

        let game = GameRecord {
            id: Uuid::new_v4().to_string(),
            name: input.name,
            adapter_id: detection.adapter_id,
            engine: detection.engine,
            install_path: input.install_path,
            save_path: input.save_path.or(detection.suggested_save_path),
            detected_version: "initial".to_string(),
            last_snapshot_hash: None,
            update_status: UpdateStatus::NotScanned,
            created_at: now.clone(),
            updated_at: now,
        };

        self.db.insert_game(&game)?;
        Ok(game)
    }

    /// Scans a game directory, calculates its structural fingerprint,
    /// and flags all mods as `NeedsMigration` if the game updated since last scan.
    pub fn scan_game(&self, game_id: &str) -> DbResult<ScanReport> {
        let game = self.db.get_game(game_id)?;
        let install_path = Path::new(&game.install_path);
        let detection = detect_adapter(install_path, Some(&game.adapter_id));

        let (fingerprint_hash, files_indexed) = compute_game_fingerprint(install_path)?;

        let update_detected = match &game.last_snapshot_hash {
            Some(prev) => prev != &fingerprint_hash,
            None => false,
        };

        let next_status = if update_detected {
            self.db.mark_game_mods_needs_migration(game_id)?;
            UpdateStatus::UpdateDetected
        } else {
            UpdateStatus::UpToDate
        };

        self.db
            .update_game_snapshot(game_id, &fingerprint_hash, &next_status)?;

        Ok(ScanReport {
            game_id: game.id,
            adapter_id: detection.adapter_id,
            engine: detection.engine,
            files_indexed,
            fingerprint_hash,
            update_detected,
            hints: detection.hints,
        })
    }

    pub fn create_mod(&self, input: NewModInput) -> DbResult<ModRecord> {
        let game = self.db.get_game(&input.game_id)?;
        let now = Utc::now().to_rfc3339();

        let record = ModRecord {
            id: Uuid::new_v4().to_string(),
            game_id: input.game_id,
            name: input.name,
            category: input.category,
            description: input.description,
            enabled: false,
            status: ModStatus::Ready,
            game_version_built_for: game
                .last_snapshot_hash
                .unwrap_or_else(|| game.detected_version),
            blueprint_json: input.blueprint_json,
            created_at: now.clone(),
            updated_at: now,
        };

        self.db.insert_mod(&record)?;
        Ok(record)
    }

    pub fn sync_translations(
        &self,
        game_id: &str,
        incoming_sources: &[(String, String)],
    ) -> DbResult<(Vec<TranslationEntry>, TranslationDiffSummary)> {
        let existing = self.db.list_translations(game_id)?;
        let (merged, summary) = diff_translations(game_id, &existing, incoming_sources);
        self.db.upsert_translations(&merged)?;
        Ok((merged, summary))
    }

    pub fn backup_save_files(&self, game_id: &str, note: &str) -> DbResult<BackupRecord> {
        let game = self.db.get_game(game_id)?;
        let save_path_str = game
            .save_path
            .ok_or_else(|| crate::db::DbError::NotFound("Chưa cấu hình đường dẫn Save".into()))?;

        let timestamp = Utc::now().format("%Y%m%d-%H%M%S").to_string();
        let dest = self
            .workspace_dir
            .join("games")
            .join(&game.id)
            .join("backups")
            .join(format!("save-{}", timestamp));

        copy_recursive(Path::new(&save_path_str), &dest)?;

        let record = BackupRecord {
            id: Uuid::new_v4().to_string(),
            game_id: game.id,
            backup_type: "save".to_string(),
            backup_path: dest.to_string_lossy().to_string(),
            note: note.to_string(),
            created_at: Utc::now().to_rfc3339(),
        };

        self.db.insert_backup(&record)?;
        Ok(record)
    }

    pub fn list_games(&self) -> DbResult<Vec<GameRecord>> {
        self.db.list_games()
    }

    pub fn list_mods(&self, game_id: &str) -> DbResult<Vec<ModRecord>> {
        self.db.list_mods_for_game(game_id)
    }

    pub fn toggle_mod(&self, mod_id: &str, enabled: bool) -> DbResult<ToggleModResult> {
        let mod_rec = self.db.get_mod(mod_id)?;
        let game = self.db.get_game(&mod_rec.game_id)?;

        let mut disk_synced = false;
        let mut target_path = None;
        let mut message = if enabled {
            format!("Đã bật mod \"{}\".", mod_rec.name)
        } else {
            format!("Đã tắt mod \"{}\".", mod_rec.name)
        };

        // For UE4SS mods (Remnant: From the Ashes), automatically create/delete enabled.txt on disk
        if game.adapter_id == "remnant_fta" {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&mod_rec.blueprint_json) {
                let folder = val
                    .get("modFolderName")
                    .and_then(|v| v.as_str())
                    .or_else(|| {
                        if val.get("runtime").and_then(|v| v.as_str()) == Some("ue4ss_lua") {
                            Some("ModForge_Resources")
                        } else {
                            None
                        }
                    });

                if let Some(folder_name) = folder {
                    let enabled_file = set_ue4ss_mod_enabled(
                        Path::new(&game.install_path),
                        folder_name,
                        enabled,
                    )?;
                    disk_synced = true;
                    target_path = Some(enabled_file.to_string_lossy().to_string());
                    message = if enabled {
                        format!("Đã tạo enabled.txt để bật mod UE4SS ({})", folder_name)
                    } else {
                        format!(
                            "Đã xóa enabled.txt để tắt mod UE4SS ({}) — giữ nguyên script cấu hình",
                            folder_name
                        )
                    };
                }
            }
        }

        self.db.toggle_mod(mod_id, enabled)?;

        Ok(ToggleModResult {
            mod_id: mod_id.to_string(),
            enabled,
            disk_synced,
            target_path,
            message,
        })
    }

    pub fn list_loot_markers(&self, game_id: &str) -> DbResult<Vec<LootMarker>> {
        self.db.list_loot_markers(game_id)
    }

    pub fn toggle_loot_collected(&self, marker_id: &str, collected: bool) -> DbResult<()> {
        self.db.toggle_loot_collected(marker_id, collected)
    }

    /// Reads a Remnant: From the Ashes `.sav` file (explicit path or auto-located in game save_path)
    /// and returns all rolled Campaign and Adventure events, bosses, and rare items.
    pub fn analyze_remnant_world(
        &self,
        game_id: &str,
        explicit_save_file: Option<&str>,
    ) -> DbResult<WorldAnalysisResult> {
        let save_path = if let Some(p) = explicit_save_file.filter(|s| !s.trim().is_empty()) {
            PathBuf::from(p)
        } else {
            let game = self.db.get_game(game_id)?;
            let dir_str = game.save_path.ok_or_else(|| {
                crate::db::DbError::NotFound("Chưa cấu hình thư mục Save của Remnant".into())
            })?;
            let dir = PathBuf::from(dir_str);
            if dir.is_file() {
                dir
            } else {
                locate_remnant_save_file(&dir).ok_or_else(|| {
                    crate::db::DbError::NotFound(format!(
                        "Không tìm thấy file save_0.sav trong {}",
                        dir.display()
                    ))
                })?
            }
        };

        let result = analyze_save_file(&save_path)?;
        Ok(result)
    }

    pub fn preview_ue4ss_resource_mod(&self, cfg: &ResourceModConfig) -> GeneratedUe4ssMod {
        generate_ue4ss_resource_mod(cfg)
    }

    /// Generates and deploys a UE4SS Lua resource mod into the game's `ue4ss/Mods` folder
    /// and records its Blueprint in SQLite so it can be regenerated after updates.
    pub fn deploy_ue4ss_resource_mod(
        &self,
        game_id: &str,
        cfg: &ResourceModConfig,
    ) -> DbResult<GeneratedUe4ssMod> {
        let game = self.db.get_game(game_id)?;
        let deployed = deploy_ue4ss_mod(Path::new(&game.install_path), cfg)?;

        let blueprint_json = serde_json::to_string_pretty(cfg).unwrap_or_else(|_| "{}".into());
        let now = Utc::now().to_rfc3339();
        let mod_rec = ModRecord {
            id: Uuid::new_v4().to_string(),
            game_id: game.id,
            name: format!(
                "{} (Scrap x{:.1} / Iron x{:.1} / Lumenite x{:.1})",
                deployed.mod_folder_name,
                cfg.scrap_multiplier,
                cfg.iron_multiplier,
                cfg.lumenite_multiplier
            ),
            category: ModCategory::Resource,
            description: format!(
                "UE4SS Lua mod (AutoLoot={}, Hotkey={})",
                if cfg.auto_loot_enabled { "Bật" } else { "Tắt" },
                cfg.grant_hotkey
            ),
            enabled: true,
            status: ModStatus::Applied,
            game_version_built_for: game
                .last_snapshot_hash
                .unwrap_or_else(|| game.detected_version),
            blueprint_json,
            created_at: now.clone(),
            updated_at: now,
        };
        self.db.insert_mod(&mod_rec)?;

        Ok(deployed)
    }

    /// Re-applies / regenerates all saved UE4SS resource mod blueprints after a game update
    /// and clears their `needs_migration` status in SQLite.
    pub fn migrate_game_mods(&self, game_id: &str) -> DbResult<MigrationReport> {
        let game = self.db.get_game(game_id)?;
        let mods = self.db.list_mods_for_game(game_id)?;
        let target_version = game
            .last_snapshot_hash
            .clone()
            .unwrap_or_else(|| game.detected_version.clone());

        let mut migrated_count = 0usize;
        let mut skipped_count = 0usize;
        let mut details = Vec::new();

        for m in mods {
            if game.adapter_id == "remnant_fta" {
                if let Ok(cfg) = serde_json::from_str::<ResourceModConfig>(&m.blueprint_json) {
                    deploy_ue4ss_mod(Path::new(&game.install_path), &cfg)?;
                    if !m.enabled {
                        set_ue4ss_mod_enabled(
                            Path::new(&game.install_path),
                            &cfg.mod_folder_name,
                            false,
                        )?;
                    }
                    self.db.mark_mod_migrated(&m.id, &target_version, m.enabled)?;
                    migrated_count += 1;
                    details.push(format!(
                        "Đã đồng bộ lại script UE4SS cho \"{}\"",
                        m.name
                    ));
                    continue;
                }
            }

            // Generic blueprint fallback: mark aligned with current game version
            self.db.mark_mod_migrated(&m.id, &target_version, m.enabled)?;
            skipped_count += 1;
            details.push(format!(
                "Đã đánh dấu tương thích cho \"{}\" (không cần sinh lại file)",
                m.name
            ));
        }

        if let Some(hash) = game.last_snapshot_hash {
            self.db
                .update_game_snapshot(game_id, &hash, &UpdateStatus::UpToDate)?;
        }

        Ok(MigrationReport {
            game_id: game.id,
            migrated_count,
            skipped_count,
            details,
        })
    }

    /// Deletes a mod from SQLite and removes its UE4SS folder on disk (if applicable).
    pub fn delete_mod(&self, mod_id: &str) -> DbResult<()> {
        let mod_rec = self.db.get_mod(mod_id)?;
        let game = self.db.get_game(&mod_rec.game_id)?;

        if game.adapter_id == "remnant_fta" {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&mod_rec.blueprint_json) {
                if let Some(folder_name) = val.get("modFolderName").and_then(|v| v.as_str()) {
                    let mods_dir = resolve_ue4ss_mods_dir(Path::new(&game.install_path));
                    let mod_root = mods_dir.join(folder_name);
                    if mod_root.exists() {
                        let _ = std::fs::remove_dir_all(&mod_root);
                    }
                    let _ = sync_mods_txt(&mods_dir, folder_name, false);
                }
            }
        }

        self.db.delete_mod(mod_id)
    }

    pub fn list_backups(&self, game_id: &str) -> DbResult<Vec<BackupRecord>> {
        self.db.list_backups(game_id)
    }

    /// Restores a previously saved backup back into the game's configured `save_path`.
    pub fn restore_backup(&self, backup_id: &str) -> DbResult<String> {
        let backup = self.db.get_backup(backup_id)?;
        let game = self.db.get_game(&backup.game_id)?;
        let save_path = game.save_path.ok_or_else(|| {
            crate::db::DbError::NotFound("Game chưa cấu hình thư mục Save để khôi phục".into())
        })?;

        let copied = copy_recursive(Path::new(&backup.backup_path), Path::new(&save_path))?;
        Ok(format!(
            "Đã khôi phục {} file Save về {} thành công.",
            copied, save_path
        ))
    }

    pub fn check_dependencies(&self, game_id: &str) -> DbResult<Vec<DependencyStatus>> {
        let game = self.db.get_game(game_id)?;
        Ok(check_game_dependencies(&game))
    }

    pub fn install_dependency(
        &self,
        game_id: &str,
        dependency_id: &str,
    ) -> Result<InstallDependencyResult, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        install_remnant_dependency(Path::new(&game.install_path), dependency_id)
    }

    pub fn read_ue4ss_log(&self, game_id: &str) -> Result<String, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        read_ue4ss_log(Path::new(&game.install_path))
    }

    pub fn deploy_loot_radar_mod(
        &self,
        game_id: &str,
        cfg: &LootRadarConfig,
    ) -> DbResult<DeployedRadarMod> {
        let game = self.db.get_game(game_id)?;
        let deployed = core_deploy_loot_radar_mod(Path::new(&game.install_path), cfg)?;

        let blueprint_json = serde_json::to_string_pretty(cfg).unwrap_or_else(|_| "{}".into());
        let now = Utc::now().to_rfc3339();
        let mod_rec = ModRecord {
            id: Uuid::new_v4().to_string(),
            game_id: game.id,
            name: format!(
                "Radar Rương & Đồ xịn ({}m · Phím {})",
                cfg.scan_radius_m, cfg.toggle_hotkey
            ),
            category: ModCategory::LootMap,
            description: "Quét rương, nhẫn, dây chuyền, Tome of Knowledge, Simulacrum và hiển thị trực tiếp lên Radar Minimap.".into(),
            enabled: true,
            status: ModStatus::Applied,
            game_version_built_for: game
                .last_snapshot_hash
                .unwrap_or_else(|| game.detected_version),
            blueprint_json,
            created_at: now.clone(),
            updated_at: now,
        };
        self.db.insert_mod(&mod_rec)?;

        Ok(deployed)
    }

    pub fn read_live_radar_state(
        &self,
        game_id: &str,
        mod_folder_name: Option<&str>,
    ) -> Result<LiveRadarState, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        let folder = mod_folder_name.unwrap_or("ModForge_LootRadar");
        core_read_live_radar_state(Path::new(&game.install_path), folder)
    }

    // --- Crimson Desert (BlackSpace Engine) ---

    pub fn cd_scan_game(&self, game_id: &str) -> Result<CdScanSummary, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        scan_cd_game(Path::new(&game.install_path))
    }

    pub fn cd_generate_inventory_mod(&self, game_id: &str) -> Result<CdModOutput, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        let out = generate_cd_inventory_mod(Path::new(&game.install_path))?;
        let now = Utc::now().to_rfc3339();
        let _ = self.db.insert_mod(&ModRecord {
            id: Uuid::new_v4().to_string(),
            game_id: game.id,
            name: out.mod_name.clone(),
            category: ModCategory::Resource,
            description: "Xuất 2 file TangO_1440_AnToan.json & TangO_1440_TatCa.json chuẩn DMM V3 vào thư mục ModForge_Mods/.".into(),
            enabled: true,
            status: ModStatus::Applied,
            game_version_built_for: game
                .last_snapshot_hash
                .unwrap_or_else(|| game.detected_version),
            blueprint_json: serde_json::json!({
                "cdModType": "inventory_dmm_v3",
                "outputFiles": out.output_files
            })
            .to_string(),
            created_at: now.clone(),
            updated_at: now,
        });
        Ok(out)
    }

    pub fn cd_generate_rare_chest_mod(
        &self,
        game_id: &str,
        radius_m: u32,
    ) -> Result<CdModOutput, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        let out = generate_cd_rare_chest_mod(Path::new(&game.install_path), radius_m)?;
        let now = Utc::now().to_rfc3339();
        let _ = self.db.insert_mod(&ModRecord {
            id: Uuid::new_v4().to_string(),
            game_id: game.id,
            name: out.mod_name.clone(),
            category: ModCategory::LootMap,
            description: format!(
                "Hiện rương hiếm (TreasureBox) trên bản đồ trong bán kính {} m — xuất RuongHiem.json vào ModForge_Mods/.",
                radius_m
            ),
            enabled: true,
            status: ModStatus::Applied,
            game_version_built_for: game
                .last_snapshot_hash
                .unwrap_or_else(|| game.detected_version),
            blueprint_json: serde_json::json!({
                "cdModType": "rare_chest_map",
                "radiusM": radius_m,
                "outputFiles": out.output_files
            })
            .to_string(),
            created_at: now.clone(),
            updated_at: now,
        });
        Ok(out)
    }

    pub fn cd_install_chest_zoom_mod(&self, game_id: &str) -> Result<CdModOutput, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        let out = install_cd_chest_zoom_mod(Path::new(&game.install_path))?;
        let now = Utc::now().to_rfc3339();
        let _ = self.db.insert_mod(&ModRecord {
            id: Uuid::new_v4().to_string(),
            game_id: game.id,
            name: out.mod_name.clone(),
            category: ModCategory::LootMap,
            description: "Cài trực tiếp vào mods/RuongZoom/ — giữ biểu tượng rương luôn hiện khi thu nhỏ bản đồ thế giới.".into(),
            enabled: true,
            status: ModStatus::Applied,
            game_version_built_for: game
                .last_snapshot_hash
                .unwrap_or_else(|| game.detected_version),
            blueprint_json: serde_json::json!({
                "cdModType": "chest_zoom",
                "outputFiles": out.output_files
            })
            .to_string(),
            created_at: now.clone(),
            updated_at: now,
        });
        Ok(out)
    }

    pub fn cd_disable_chest_zoom_mod(&self, game_id: &str) -> Result<String, String> {
        let game = self.db.get_game(game_id).map_err(|e| e.to_string())?;
        disable_cd_chest_zoom_mod(Path::new(&game.install_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EngineKind, ModCategory, TranslationStatus};
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn analyzes_remnant_save_campaign_and_adventure_rolls() {
        let tmp = TempDir::new().unwrap();
        let save_dir = tmp.path().join("SaveGames");
        fs::create_dir_all(&save_dir).unwrap();

        // Simulated binary .sav containing UE4 ASCII asset paths
        let fake_sav = b"\x00\x01GVAS\x00/Game/Campaign_Main/Quest_Campaign_Main.Quest_Campaign_Main_C\x00\
            /Game/World_City/Quests/Quest_Event_LizAndLiz/Quest_Event_LizAndLiz\x00\
            /Game/World_City/Quests/Quest_Boss_Singe/Quest_Boss_Singe\x00\
            /Game/World_Wasteland/Quests/Quest_Event_LostGantry\x00\
            /Game/World_Swamp/Items/Ring_DevouringLoop\x00\
            /Game/World_Jungle/Quests/Quest_AdventureMode/Quest_AdventureMode_Jungle_C\x00\
            /Game/World_Jungle/Quests/Quest_Boss_Ravager/Quest_Boss_Ravager\x00\
            /Game/World_Jungle/Quests/Quest_Event_StuckMerchant\x00";
        fs::write(save_dir.join("save_0.sav"), fake_sav).unwrap();
        // Simulated profile.sav where the character already unlocked Chicago Typewriter
        fs::write(
            save_dir.join("profile.sav"),
            b"\x00GVAS\x00/Game/Weapons/Weapon_ChicagoTypewriter\x00",
        )
        .unwrap();

        let service = ModForgeService::open(tmp.path().join("ws")).unwrap();
        let game = service
            .register_game(NewGameInput {
                name: "Remnant: From the Ashes".into(),
                install_path: tmp.path().to_string_lossy().into(),
                save_path: Some(save_dir.to_string_lossy().into()),
                adapter_id: Some("remnant_fta".into()),
            })
            .unwrap();

        let report = service.analyze_remnant_world(&game.id, None).unwrap();
        assert!(report.profile_checked);
        assert_eq!(report.campaign_items.len(), 4);
        assert_eq!(report.adventure_items.len(), 2);
        assert_eq!(report.missing_count, 5);

        let liz = report
            .campaign_items
            .iter()
            .find(|i| i.event_key == "Quest_Event_LizAndLiz")
            .unwrap();
        assert!(liz.already_owned);

        let gantry = report
            .campaign_items
            .iter()
            .find(|i| i.event_key == "Quest_Event_LostGantry")
            .unwrap();
        assert!(!gantry.already_owned);
    }

    #[test]
    fn migrates_mods_deletes_mod_and_restores_save_backup() {
        let tmp = TempDir::new().unwrap();
        let game_dir = tmp.path().join("Remnant");
        let save_dir = tmp.path().join("SaveGames");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&save_dir).unwrap();
        fs::write(save_dir.join("save_0.sav"), b"original-save-v1").unwrap();

        let service = ModForgeService::open(tmp.path().join("ws")).unwrap();
        let game = service
            .register_game(NewGameInput {
                name: "Remnant: From the Ashes".into(),
                install_path: game_dir.to_string_lossy().into(),
                save_path: Some(save_dir.to_string_lossy().into()),
                adapter_id: Some("remnant_fta".into()),
            })
            .unwrap();

        // Backup save, mutate save, then restore backup
        let bkp = service.backup_save_files(&game.id, "Before mod").unwrap();
        assert_eq!(service.list_backups(&game.id).unwrap().len(), 1);
        fs::write(save_dir.join("save_0.sav"), b"corrupted-save").unwrap();
        service.restore_backup(&bkp.id).unwrap();
        assert_eq!(
            fs::read(save_dir.join("save_0.sav")).unwrap(),
            b"original-save-v1"
        );

        // Deploy UE4SS mod, flag as needs_migration, migrate, then delete
        let cfg = ResourceModConfig::default();
        let deployed = service.deploy_ue4ss_resource_mod(&game.id, &cfg).unwrap();
        let mod_root = PathBuf::from(deployed.deployed_path.unwrap());
        service.db.mark_game_mods_needs_migration(&game.id).unwrap();

        let mig = service.migrate_game_mods(&game.id).unwrap();
        assert_eq!(mig.migrated_count, 1);
        let mods = service.list_mods(&game.id).unwrap();
        assert_eq!(mods[0].status, ModStatus::Applied);

        service.delete_mod(&mods[0].id).unwrap();
        assert!(service.list_mods(&game.id).unwrap().is_empty());
        assert!(!mod_root.exists());
    }

    #[test]
    fn deploys_ue4ss_lua_resource_mod_files_and_records_blueprint() {
        let tmp = TempDir::new().unwrap();
        let game_dir = tmp.path().join("Remnant");
        fs::create_dir_all(&game_dir).unwrap();

        let service = ModForgeService::open(tmp.path().join("ws")).unwrap();
        let game = service
            .register_game(NewGameInput {
                name: "Remnant: From the Ashes".into(),
                install_path: game_dir.to_string_lossy().into(),
                save_path: None,
                adapter_id: Some("remnant_fta".into()),
            })
            .unwrap();

        let cfg = ResourceModConfig {
            mod_folder_name: "ModForge_MyFarm".into(),
            scrap_multiplier: 3.0,
            iron_multiplier: 2.5,
            lumenite_multiplier: 2.0,
            xp_multiplier: 1.5,
            auto_loot_enabled: true,
            auto_loot_radius: 1500,
            auto_loot_defer_ms: 250,
            grant_hotkey: "F8".into(),
            grant_scrap_amount: 2000,
            grant_lumenite_amount: 10,
        };

        let deployed = service.deploy_ue4ss_resource_mod(&game.id, &cfg).unwrap();
        let mod_root = PathBuf::from(deployed.deployed_path.unwrap());
        assert!(mod_root.join("enabled.txt").is_file());
        assert!(mod_root.join("Scripts").join("config.lua").is_file());
        assert!(mod_root.join("Scripts").join("main.lua").is_file());

        let config_txt = fs::read_to_string(mod_root.join("Scripts").join("config.lua")).unwrap();
        assert!(config_txt.contains("ScrapMultiplier     = 3.00"));
        assert!(config_txt.contains("GrantHotkey         = \"F8\""));

        let mods = service.list_mods(&game.id).unwrap();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].category, ModCategory::Resource);
        assert!(mods[0].enabled);

        // Disabling mod removes enabled.txt while keeping Scripts/main.lua intact
        let off = service.toggle_mod(&mods[0].id, false).unwrap();
        assert!(off.disk_synced);
        assert!(!mod_root.join("enabled.txt").exists());
        assert!(mod_root.join("Scripts").join("main.lua").is_file());

        // Re-enabling mod recreates enabled.txt
        let on = service.toggle_mod(&mods[0].id, true).unwrap();
        assert!(on.disk_synced);
        assert!(mod_root.join("enabled.txt").is_file());
    }

    #[test]
    fn detects_remnant_fta_and_flags_update_on_pak_change() {
        let tmp = TempDir::new().unwrap();
        let workspace = tmp.path().join("workspace");
        let game_dir = tmp.path().join("RemnantFromTheAshes");
        let paks_dir = game_dir.join("Remnant").join("Content").join("Paks");
        fs::create_dir_all(&paks_dir).unwrap();
        fs::write(paks_dir.join("Remnant-WindowsNoEditor.pak"), b"v1-pak-header").unwrap();

        let service = ModForgeService::open(&workspace).unwrap();
        let game = service
            .register_game(NewGameInput {
                name: "Remnant: From the Ashes".into(),
                install_path: game_dir.to_string_lossy().into(),
                save_path: None,
                adapter_id: None,
            })
            .unwrap();

        assert_eq!(game.adapter_id, "remnant_fta");
        assert_eq!(game.engine, EngineKind::UnrealEngine4);

        let first_scan = service.scan_game(&game.id).unwrap();
        assert!(!first_scan.update_detected);
        assert_eq!(first_scan.files_indexed, 1);

        let mod_rec = service
            .create_mod(NewModInput {
                game_id: game.id.clone(),
                name: "Việt hóa Remnant FTA".into(),
                category: ModCategory::Localization,
                description: "Dịch hội thoại và mô tả vũ khí".into(),
                blueprint_json: r#"{"format":"ue4_locres"}"#.into(),
            })
            .unwrap();
        assert_eq!(mod_rec.status, ModStatus::Ready);

        // Simulate Steam game update changing the base .pak
        fs::write(
            paks_dir.join("Remnant-WindowsNoEditor.pak"),
            b"v2-pak-header-updated",
        )
        .unwrap();

        let second_scan = service.scan_game(&game.id).unwrap();
        assert!(second_scan.update_detected);

        let mods = service.list_mods(&game.id).unwrap();
        assert_eq!(mods[0].status, ModStatus::NeedsMigration);
    }

    #[test]
    fn detects_crimson_desert_and_next_paz_slot() {
        let tmp = TempDir::new().unwrap();
        let workspace = tmp.path().join("workspace");
        let game_dir = tmp.path().join("CrimsonDesert");
        fs::create_dir_all(game_dir.join("bin64")).unwrap();
        fs::create_dir_all(game_dir.join("0000")).unwrap();
        fs::create_dir_all(game_dir.join("0035")).unwrap();

        let service = ModForgeService::open(&workspace).unwrap();
        let game = service
            .register_game(NewGameInput {
                name: "Crimson Desert".into(),
                install_path: game_dir.to_string_lossy().into(),
                save_path: None,
                adapter_id: None,
            })
            .unwrap();

        assert_eq!(game.adapter_id, "crimson_desert");
        assert_eq!(game.engine, EngineKind::BlackSpace);

        let report = service.scan_game(&game.id).unwrap();
        assert!(report.hints.iter().any(|h| h.contains("0036")));
    }

    #[test]
    fn incremental_translation_diff_preserves_unchanged_strings() {
        let tmp = TempDir::new().unwrap();
        let service = ModForgeService::open(tmp.path().join("ws")).unwrap();
        let game = service
            .register_game(NewGameInput {
                name: "Remnant: From the Ashes".into(),
                install_path: tmp.path().to_string_lossy().into(),
                save_path: None,
                adapter_id: Some("remnant_fta".into()),
            })
            .unwrap();

        let v1_sources = vec![
            ("ITEM_DRAGON_HEART".into(), "Dragon Heart".into()),
            ("ITEM_SCRAP".into(), "Scrap Metal".into()),
        ];
        let (mut entries, summary1) = service.sync_translations(&game.id, &v1_sources).unwrap();
        assert_eq!(summary1.added_count, 2);

        // User translates both entries
        for e in &mut entries {
            e.translated_text = if e.entry_key == "ITEM_DRAGON_HEART" {
                "Trái Tim Rồng".into()
            } else {
                "Phế Liệu".into()
            };
            e.status = TranslationStatus::Translated;
        }
        service.db.upsert_translations(&entries).unwrap();

        // Game updates: ITEM_DRAGON_HEART unchanged, ITEM_SCRAP modified, ITEM_LUMINOUS added
        let v2_sources = vec![
            ("ITEM_DRAGON_HEART".into(), "Dragon Heart".into()),
            ("ITEM_SCRAP".into(), "Refined Scrap Metal".into()),
            ("ITEM_LUMINOUS".into(), "Lumenite Crystal".into()),
        ];
        let (merged, summary2) = service.sync_translations(&game.id, &v2_sources).unwrap();
        assert_eq!(summary2.preserved_count, 1);
        assert_eq!(summary2.changed_count, 1);
        assert_eq!(summary2.added_count, 1);

        let dragon = merged
            .iter()
            .find(|e| e.entry_key == "ITEM_DRAGON_HEART")
            .unwrap();
        assert_eq!(dragon.translated_text, "Trái Tim Rồng");
        assert_eq!(dragon.status, TranslationStatus::Translated);
    }
}
