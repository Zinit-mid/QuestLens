use std::path::{Path, PathBuf};

use crate::models::EngineKind;

#[derive(Debug, Clone)]
pub struct AdapterDetection {
    pub adapter_id: String,
    pub engine: EngineKind,
    pub suggested_save_path: Option<String>,
    pub hints: Vec<String>,
}

/// Detects the best matching game adapter from a game installation directory.
pub fn detect_adapter(install_path: &Path, explicit_adapter: Option<&str>) -> AdapterDetection {
    if let Some(id) = explicit_adapter {
        return match id {
            "remnant_fta" => build_remnant_fta_detection(install_path),
            "crimson_desert" => build_crimson_desert_detection(install_path),
            _ => build_generic_detection(install_path),
        };
    }

    // 1. Remnant: From the Ashes (UE4)
    let remnant_exe = install_path
        .join("Remnant")
        .join("Binaries")
        .join("Win64")
        .join("Remnant-Win64-Shipping.exe");
    let remnant_paks = install_path.join("Remnant").join("Content").join("Paks");
    if remnant_exe.exists() || remnant_paks.exists() {
        return build_remnant_fta_detection(install_path);
    }

    // 2. Crimson Desert (BlackSpace Engine)
    let cd_bin64 = install_path.join("bin64");
    let cd_paz_0000 = install_path.join("0000");
    if cd_bin64.exists() && cd_paz_0000.exists() {
        return build_crimson_desert_detection(install_path);
    }

    build_generic_detection(install_path)
}

fn expand_local_appdata(suffix: &str) -> String {
    if let Ok(base) = std::env::var("LOCALAPPDATA") {
        if !base.trim().is_empty() {
            return format!(r"{}\{}", base.trim_end_matches('\\'), suffix);
        }
    }
    format!(r"%LOCALAPPDATA%\{}", suffix)
}

fn build_remnant_fta_detection(install_path: &Path) -> AdapterDetection {
    let mut hints = Vec::new();
    let paks_dir = install_path.join("Remnant").join("Content").join("Paks");
    let tilde_mods = paks_dir.join("~mods");
    let ue4ss_dir = install_path
        .join("Remnant")
        .join("Binaries")
        .join("Win64")
        .join("ue4ss");

    if tilde_mods.exists() {
        hints.push("Đã phát hiện thư mục ~mods (sẵn sàng cài gói .pak Việt hóa / DataTable)".into());
    } else {
        hints.push("Chưa có thư mục Remnant/Content/Paks/~mods — app sẽ tự tạo khi áp dụng mod".into());
    }

    if ue4ss_dir.exists() {
        hints.push("Đã phát hiện UE4SS (sẵn sàng chạy Lua script mod tài nguyên / auto-loot)".into());
    } else {
        hints.push("Khuyên cài UE4SS vào Remnant/Binaries/Win64 để bật Lua script mod".into());
    }

    AdapterDetection {
        adapter_id: "remnant_fta".to_string(),
        engine: EngineKind::UnrealEngine4,
        suggested_save_path: Some(expand_local_appdata(r"Remnant\Saved\SaveGames")),
        hints,
    }
}

fn build_crimson_desert_detection(install_path: &Path) -> AdapterDetection {
    let mut hints = Vec::new();
    let max_num = highest_numbered_paz_folder(install_path);
    if let Some(n) = max_num {
        let next = n + 1;
        hints.push(format!(
            "Phát hiện thư mục PAZ cao nhất: {:04} -> Mod ghi đè an toàn sẽ đặt tại {:04}",
            n, next
        ));
    } else {
        hints.push("Chưa tìm thấy thư mục số PAZ (0000..0035) — hãy kiểm tra lại thư mục gốc game".into());
    }

    let bin64 = install_path.join("bin64");
    let has_asi_loader = bin64.join("winmm.dll").exists() || bin64.join("version.dll").exists();
    if has_asi_loader {
        hints.push("Đã phát hiện Ultimate ASI Loader trong bin64/".into());
    } else {
        hints.push("Chưa có ASI Loader (winmm.dll/version.dll) trong bin64/ cho plugin minimap/camera".into());
    }

    AdapterDetection {
        adapter_id: "crimson_desert".to_string(),
        engine: EngineKind::BlackSpace,
        suggested_save_path: Some(expand_local_appdata(r"Pearl Abyss\CD\save")),
        hints,
    }
}

fn build_generic_detection(_install_path: &Path) -> AdapterDetection {
    AdapterDetection {
        adapter_id: "generic_data".to_string(),
        engine: EngineKind::GenericData,
        suggested_save_path: None,
        hints: vec![
            "Đang dùng Generic Adapter (hỗ trợ patch JSON/CSV/XML/INI và bản đồ tương tác)".into(),
        ],
    }
}

/// Scans numbered folders (e.g. 0000..0035) in Crimson Desert root directory.
pub fn highest_numbered_paz_folder(install_path: &Path) -> Option<u32> {
    let entries = std::fs::read_dir(install_path).ok()?;
    let mut max_val: Option<u32> = None;

    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        if !path.is_dir() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if name.len() == 4 && name.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(num) = name.parse::<u32>() {
                    max_val = Some(max_val.map_or(num, |cur| cur.max(num)));
                }
            }
        }
    }

    max_val
}
