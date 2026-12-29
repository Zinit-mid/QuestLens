use std::sync::Mutex;

use modforge_core::crimson_desert::{CdModOutput, CdScanSummary};
use modforge_core::deps::{DependencyStatus, InstallDependencyResult};
use modforge_core::game_scanner::{
    scan_installed_games as core_scan_installed_games, DiscoveredGame,
};
use modforge_core::loot_radar::{DeployedRadarMod, LiveRadarState, LootRadarConfig};
use modforge_core::models::{
    BackupRecord, GameRecord, LootMarker, MigrationReport, ModRecord, NewGameInput, NewModInput,
    ScanReport, ToggleModResult,
};
use modforge_core::remnant_save::WorldAnalysisResult;
use modforge_core::ue4ss_generator::{GeneratedUe4ssMod, ResourceModConfig};
use modforge_core::ModForgeService;
use tauri::{Manager, State};

pub struct ModGameState {
    service: Mutex<ModForgeService>,
}

pub fn setup(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?.join("modforge");
    let service = ModForgeService::open(data_dir)?;
    app.manage(ModGameState {
        service: Mutex::new(service),
    });
    Ok(())
}

#[tauri::command]
pub fn mf_list_games(state: State<'_, ModGameState>) -> Result<Vec<GameRecord>, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.list_games().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_register_game(
    state: State<'_, ModGameState>,
    input: NewGameInput,
) -> Result<GameRecord, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.register_game(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_scan_game(state: State<'_, ModGameState>, game_id: String) -> Result<ScanReport, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.scan_game(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_list_mods(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<Vec<ModRecord>, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.list_mods(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_create_mod(
    state: State<'_, ModGameState>,
    input: NewModInput,
) -> Result<ModRecord, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.create_mod(input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_toggle_mod(
    state: State<'_, ModGameState>,
    mod_id: String,
    enabled: bool,
) -> Result<ToggleModResult, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.toggle_mod(&mod_id, enabled).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_delete_mod(state: State<'_, ModGameState>, mod_id: String) -> Result<(), String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.delete_mod(&mod_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_migrate_game_mods(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<MigrationReport, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.migrate_game_mods(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_list_loot_markers(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<Vec<LootMarker>, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.list_loot_markers(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_toggle_loot_collected(
    state: State<'_, ModGameState>,
    marker_id: String,
    collected: bool,
) -> Result<(), String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.toggle_loot_collected(&marker_id, collected)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_backup_save_files(
    state: State<'_, ModGameState>,
    game_id: String,
    note: String,
) -> Result<BackupRecord, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.backup_save_files(&game_id, &note)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_list_backups(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<Vec<BackupRecord>, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.list_backups(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_restore_backup(
    state: State<'_, ModGameState>,
    backup_id: String,
) -> Result<String, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.restore_backup(&backup_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_analyze_remnant_world(
    state: State<'_, ModGameState>,
    game_id: String,
    explicit_save_file: Option<String>,
) -> Result<WorldAnalysisResult, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.analyze_remnant_world(&game_id, explicit_save_file.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_preview_ue4ss_resource_mod(
    state: State<'_, ModGameState>,
    config: ResourceModConfig,
) -> Result<GeneratedUe4ssMod, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    Ok(svc.preview_ue4ss_resource_mod(&config))
}

#[tauri::command]
pub fn mf_deploy_ue4ss_resource_mod(
    state: State<'_, ModGameState>,
    game_id: String,
    config: ResourceModConfig,
) -> Result<GeneratedUe4ssMod, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.deploy_ue4ss_resource_mod(&game_id, &config)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_check_game_dependencies(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<Vec<DependencyStatus>, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.check_dependencies(&game_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_install_game_dependency(
    state: State<'_, ModGameState>,
    game_id: String,
    dependency_id: String,
) -> Result<InstallDependencyResult, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.install_dependency(&game_id, &dependency_id)
}

#[tauri::command]
pub fn mf_scan_installed_games() -> Vec<DiscoveredGame> {
    core_scan_installed_games()
}

#[tauri::command]
pub fn mf_read_ue4ss_log(state: State<'_, ModGameState>, game_id: String) -> Result<String, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.read_ue4ss_log(&game_id)
}

#[tauri::command]
pub fn mf_deploy_loot_radar_mod(
    state: State<'_, ModGameState>,
    game_id: String,
    config: LootRadarConfig,
) -> Result<DeployedRadarMod, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.deploy_loot_radar_mod(&game_id, &config)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_read_live_radar_state(
    state: State<'_, ModGameState>,
    game_id: String,
    mod_folder_name: Option<String>,
) -> Result<LiveRadarState, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.read_live_radar_state(&game_id, mod_folder_name.as_deref())
}

#[tauri::command]
pub fn mf_set_always_on_top(window: tauri::Window, enabled: bool) -> Result<(), String> {
    window
        .set_always_on_top(enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mf_cd_scan_game(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<CdScanSummary, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.cd_scan_game(&game_id)
}

#[tauri::command]
pub fn mf_cd_generate_inventory_mod(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<CdModOutput, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.cd_generate_inventory_mod(&game_id)
}

#[tauri::command]
pub fn mf_cd_generate_rare_chest_mod(
    state: State<'_, ModGameState>,
    game_id: String,
    radius_m: u32,
) -> Result<CdModOutput, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.cd_generate_rare_chest_mod(&game_id, radius_m)
}

#[tauri::command]
pub fn mf_cd_install_chest_zoom_mod(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<CdModOutput, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.cd_install_chest_zoom_mod(&game_id)
}

#[tauri::command]
pub fn mf_cd_disable_chest_zoom_mod(
    state: State<'_, ModGameState>,
    game_id: String,
) -> Result<String, String> {
    let svc = state.service.lock().map_err(|e| e.to_string())?;
    svc.cd_disable_chest_zoom_mod(&game_id)
}
